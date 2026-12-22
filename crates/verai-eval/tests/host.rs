//! The host interface (H.5): primitives and effects that an embedding adds.

mod common;

use common::show;
use verai_core::Id;
use verai_eval::{
    Host, HostAction, Machine, Outcome, PrimResult, Rehearsal, Store, Suspended, Tags, Token, Value,
};
use verai_syntax::Code;

/// Adds a ticket that is used once, a counter that a primitive keeps in the store, and an effect.
#[derive(Default)]
struct Shop {
    sold: usize,
    asked: Vec<String>,
    /// What to do with the next operations.
    park: bool,
    /// Keeps the suspended run although it answers at once.
    steal: bool,
    stolen: Option<Suspended>,
}

impl Host for Shop {
    fn prelude_extension(&self) -> &str {
        "affine type Ticket
         permission Till
         primitive sell(c: Cap[Till]) : Ticket ! <IO>
         primitive redeem(t: Ticket) : Int ! <IO>
         primitive tally(r: Ref Int) : Int ! <ST>
         effect Ask { ask : Str -> Str }"
    }

    fn prim(&mut self, id: &Id, args: &[Value], st: &mut Store, tags: &mut Tags) -> PrimResult {
        match (id.as_str(), args) {
            ("sell", [Value::Cap(_)]) => {
                self.sold += 1;
                let (tag, kind, resource) = (tags.fresh(), Id::new("Ticket"), self.sold);
                PrimResult::Value(Value::Token(Token {
                    tag,
                    kind,
                    resource,
                }))
            }
            ("redeem", [Value::Token(t)]) if tags.consume(&t.tag) => {
                PrimResult::Value(Value::Int((t.resource as i64).into()))
            }
            ("redeem", [Value::Token(_)]) => PrimResult::Trap(Code::E902),
            ("tally", [r]) => match st.get(r).cloned() {
                Some(Value::Int(n)) if st.put(r, Value::Int(n.plus(&1.into()))) => {
                    PrimResult::Value(Value::Int(n))
                }
                _ => PrimResult::Trap(Code::E903),
            },
            _ => PrimResult::Trap(Code::E903),
        }
    }

    fn handle(&mut self, effect: &Id, op: &Id, arg: Value, k: Suspended) -> HostAction {
        self.asked.push(format!("{effect}.{op} {}", arg.show(3)));
        if self.park {
            return HostAction::Park(k);
        }
        if self.steal {
            self.stolen = Some(k);
        }
        match arg {
            Value::Str(s) if s.as_str() == "fail" => HostAction::Trap(Code::E901),
            v => HostAction::Resume(v),
        }
    }
}

const PROGRAM: &str = "
def main(t: Cap[Till], c: Cap[Console]) : Unit ! <IO, ST, Ask> =
  let r = new(5) in
  let a = tally(r) in
  let ticket = sell(t) in
  let name = do Ask.ask \"name\" in
  print(name ++ intToStr(a + get(r) + redeem(ticket)), c)
def twice(t: Cap[Till]) : Int ! <IO> = let k = sell(t) in redeem(k) + redeem(k)
def fail() : Str ! <Ask> = do Ask.ask \"fail\"
def mine() : Str = handle do Ask.ask \"x\" with handler Ask {
  | return(x) => x | ask(s, k) => resume k(\"mine\") }";

fn with(shop: &mut Shop, world: &mut Rehearsal, f: impl FnOnce(&mut Machine<'_>)) {
    let e = verai_elab::program(shop.prelude_extension(), &[PROGRAM]);
    let p = e.unwrap_or_else(|ps| panic!("{ps:#?}")).program;
    let mut m = Machine::new(&p, p.digest(), shop, world).expect("not changed");
    f(&mut m);
}

#[test]
fn a_host_adds_primitives_and_answers_its_effects() {
    let (mut shop, mut world) = (Shop::default(), Rehearsal::default());
    with(&mut shop, &mut world, |m| {
        assert_eq!(show(m.main().expect("main")), "()");
        let till = vec![Value::Cap(Id::new("Till"))];
        let end = show(m.call("twice", till));
        assert_eq!(end, "E-902: the primitive `redeem` of the host failed");
        let end = show(m.call("fail", vec![Value::Unit]));
        assert_eq!(end, "E-901: the host's handler of `Ask.ask` failed");
        // A handler of the program comes first.
        assert_eq!(show(m.call("mine", vec![Value::Unit])), "\"mine\"");
    });
    assert_eq!(world.printed, ["name12"]);
    assert_eq!(shop.asked, ["Ask.ask \"name\"", "Ask.ask \"fail\""]);
}

#[test]
fn a_parked_run_goes_on_later() {
    let mut shop = Shop {
        park: true,
        ..Shop::default()
    };
    let mut world = Rehearsal::default();
    with(&mut shop, &mut world, |m| {
        let Ok(Outcome::Parked(s)) = m.main() else {
            panic!("not parked")
        };
        // Another run in between does not disturb it.
        assert_eq!(show(m.call("mine", vec![Value::Unit])), "\"mine\"");
        assert_eq!(
            show(m.resume(s, Value::Str("Ana".to_string().into()))),
            "()"
        );
    });
    assert_eq!(world.printed, ["Ana12"]);
}

/// A host cannot make a run go on twice.
#[test]
fn a_run_that_the_host_suspended_goes_on_at_most_once() {
    let mut shop = Shop {
        steal: true,
        ..Shop::default()
    };
    let mut world = Rehearsal::default();
    with(&mut shop, &mut world, |m| {
        assert_eq!(show(m.main().expect("main")), "()")
    });
    let stolen = shop.stolen.take().expect("a suspended run");
    with(&mut shop, &mut world, |m| {
        let end = show(m.resume(stolen, Value::Unit));
        assert_eq!(end, "E-902: a run that the host suspended is resumed twice");
    });
    assert_eq!(world.printed.len(), 1);
}
