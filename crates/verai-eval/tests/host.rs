//! The host interface (H.5): primitives and effects that an embedding adds.

mod common;

use common::show;
use std::cell::RefCell;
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

    fn handle(
        &mut self,
        effect: &Id,
        op: &Id,
        arg: Value,
        k: Suspended,
        _: &mut Tags,
    ) -> HostAction {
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

/// A host made of functions.
struct Made<P, Q> {
    ext: &'static str,
    prim: P,
    handle: Q,
}

impl<P, Q> Host for Made<P, Q>
where
    P: FnMut(&str, &[Value], &mut Store, &mut Tags) -> PrimResult,
    Q: FnMut(&str, Value, Suspended, &mut Tags) -> HostAction,
{
    fn prelude_extension(&self) -> &str {
        self.ext
    }

    fn prim(&mut self, id: &Id, args: &[Value], st: &mut Store, tags: &mut Tags) -> PrimResult {
        (self.prim)(id.as_str(), args, st, tags)
    }

    fn handle(&mut self, _: &Id, op: &Id, arg: Value, k: Suspended, tags: &mut Tags) -> HostAction {
        (self.handle)(op.as_str(), arg, k, tags)
    }
}

fn no_prim(_: &str, _: &[Value], _: &mut Store, _: &mut Tags) -> PrimResult {
    PrimResult::Trap(Code::E903)
}

fn no_handle(_: &str, _: Value, _: Suspended, _: &mut Tags) -> HostAction {
    HostAction::Trap(Code::E903)
}

/// Checks `src`, which is accepted, and gives a machine for it to `f`.
fn accepted<T>(host: &mut dyn Host, src: &str, f: impl FnOnce(&mut Machine<'_>) -> T) -> T {
    let a = verai_elab::check(host.prelude_extension(), &[src]);
    let a = a.unwrap_or_else(|ps| panic!("{src}: {ps:#?}"));
    let mut world = Rehearsal::default();
    let m = Machine::new(&a.program, a.checked.digest, host, &mut world);
    f(&mut m.expect("not changed"))
}

fn main_of(host: &mut dyn Host, src: &str) -> String {
    accepted(host, src, |m| show(m.main().expect("main")))
}

fn broke(end: &str, what: &str) {
    let rule = "E-903: the host broke the rule of H.5: it ";
    assert!(end.starts_with(rule) && end.contains(what), "{what}: {end}");
}

fn ticket(tags: &mut Tags) -> Value {
    Value::Token(Token {
        tag: tags.fresh(),
        kind: Id::new("Ticket"),
        resource: 7,
    })
}

fn redeem(args: &[Value], tags: &mut Tags) -> PrimResult {
    match args {
        [Value::Token(k)] if tags.consume(&k.tag) => PrimResult::Value(Value::Int(7.into())),
        [Value::Token(_)] => PrimResult::Trap(Code::E902),
        _ => PrimResult::Trap(Code::E903),
    }
}

/// S-19, the first gap: nothing was asked of the host's handler of an effect. Now it gives a value of
/// the type of the operation, and a ticket that it received is given back once.
#[test]
fn s19_a_native_handler_follows_the_general_rule() {
    // The type of the result.
    let src = "def main() : Unit ! <Ask> = let n = do Ask.ask () + 1 in ()";
    for (answer, end) in [(Value::Int(3.into()), "()"), (Value::Unit, "")] {
        let mut host = Made {
            ext: "effect Ask { ask : Unit -> Int }",
            prim: no_prim,
            handle: |_: &str, _: Value, _: Suspended, _: &mut Tags| {
                HostAction::Resume(answer.clone())
            },
        };
        let found = main_of(&mut host, src);
        match end {
            "" => broke(&found, "answered `Ask.ask` with the unit value where `Int`"),
            _ => assert_eq!(found, end),
        }
    }
    // The tags. A handler that follows the rule makes a new ticket when the shelf is empty.
    let src = "def main() : Unit ! <IO, Shelf> =
        do Shelf.leave (mint());
        let a = redeem(do Shelf.take ()) in
        let b = redeem(do Shelf.take ()) in ()";
    for honest in [true, false] {
        let mut shelf = None;
        let mut host = Made {
            ext: "affine type Ticket
                primitive mint() : Ticket ! <IO>
                primitive redeem(t: Ticket) : Int ! <IO>
                effect Shelf { leave : Ticket -> Unit ; take : Unit -> Ticket }",
            prim: |id: &str, args: &[Value], _: &mut Store, tags: &mut Tags| match id {
                "mint" => PrimResult::Value(ticket(tags)),
                _ => redeem(args, tags),
            },
            handle: |op: &str, v: Value, _: Suspended, tags: &mut Tags| {
                if op == "leave" {
                    shelf = Some(v);
                    return HostAction::Resume(Value::Unit);
                }
                let v = if honest { shelf.take() } else { shelf.clone() };
                HostAction::Resume(v.unwrap_or_else(|| ticket(tags)))
            },
        };
        let end = main_of(&mut host, src);
        match honest {
            true => assert_eq!(end, "()"),
            false => broke(
                &end,
                "answered `Shelf.take` with a once-only value that was",
            ),
        }
    }
}

/// S-19, the second gap: the discipline of tags was asked for abstract types only, and not for what a
/// box holds nor for a continuation.
#[test]
fn s19_each_tag_that_a_host_gives_is_given_once() {
    const EXT: &str = "affine type Ticket
        affine type Box = MkBox(Ticket)
        type Shelf
        primitive mint() : Ticket ! <IO>
        primitive redeem(t: Ticket) : Int ! <IO>
        primitive shelve(b: Box) : Shelf ! <IO>
        primitive unshelve(s: Shelf) : Box ! <IO>
        primitive two() : (Ticket, Ticket) ! <IO>
        primitive keep(k: Cont[1](Unit, Int, <IO>)) : Shelf ! <IO>
        primitive again(s: Shelf) : Cont[1](Unit, Int, <IO>) ! <IO>";
    let run = |honest: bool, src: &str| {
        let (mut boxed, mut kept): (Option<Value>, Option<Value>) = (None, None);
        let mut host = Made {
            ext: EXT,
            prim: |id: &str, args: &[Value], _: &mut Store, tags: &mut Tags| match (id, args) {
                ("mint", _) => PrimResult::Value(ticket(tags)),
                ("redeem", _) => redeem(args, tags),
                ("two", _) => {
                    let t = ticket(tags);
                    let u = if honest { ticket(tags) } else { t.clone() };
                    PrimResult::Value(Value::pair(t, u))
                }
                ("shelve", [b]) => {
                    boxed = Some(b.clone());
                    PrimResult::Value(Value::Unit)
                }
                // The other host makes a new tag for the box, and leaves the one of the ticket.
                ("unshelve", _) if honest => match boxed.take() {
                    Some(b) => PrimResult::Value(b),
                    None => PrimResult::Trap(Code::E901),
                },
                ("unshelve", _) => {
                    let Some(Value::Data(d)) = &boxed else {
                        return PrimResult::Trap(Code::E903);
                    };
                    let tag = Some(tags.fresh());
                    PrimResult::Value(Value::data(d.ctor.clone(), d.args.clone(), tag))
                }
                ("keep", [k]) => {
                    kept = Some(k.clone());
                    PrimResult::Value(Value::Unit)
                }
                ("again", _) => {
                    let k = if honest { kept.take() } else { kept.clone() };
                    k.map_or(PrimResult::Trap(Code::E901), PrimResult::Value)
                }
                _ => PrimResult::Trap(Code::E903),
            },
            handle: no_handle,
        };
        main_of(&mut host, src)
    };
    let failed = |p: &str| format!("E-901: the primitive `{p}` of the host failed");

    let open =
        "def open(s: Shelf) : Int ! <IO> = match unshelve(s) with | MkBox(t) => redeem(t) end
        def main() : Unit ! <IO> = let s = shelve(MkBox(mint())) in
          let a = open(s) in let b = open(s) in ()";
    assert_eq!(run(true, open), failed("unshelve"));
    // The machine does not look inside the box (1.7): the second use of the ticket is the trap.
    let end = run(false, open);
    assert_eq!(end, "E-902: the primitive `redeem` of the host failed");

    let pair = "def main() : Unit ! <IO> = match two() with
        | (t, u) => let a = redeem(t) in let b = redeem(u) in () end";
    assert_eq!(run(true, pair), "()");
    broke(
        &run(false, pair),
        "for the primitive `two`, one once-only value twice",
    );

    let resumed = "effect E { op : Unit -> Unit }
        def go(k: Cont[1](Unit, Int, <IO>)) : Int ! <IO> = resume k(())
        def main() : Unit ! <IO> = let n = handle (do E.op (); 1) with handler E { | return(x) => x
          | op(u, k) => let s = keep(k) in go(again(s)) + go(again(s)) } in ()";
    assert_eq!(run(true, resumed), failed("again"));
    broke(
        &run(false, resumed),
        "for the primitive `again`, a once-only value that was",
    );
}

/// S-19, the third gap: a function that a host keeps runs with an empty stack, so its row is closed and
/// contained in P. The host starts the run through `Machine::call`.
#[test]
fn s19_a_run_that_a_host_starts_has_a_row_in_p() {
    let mut host = Made {
        ext: "effect Dom { focus : Unit -> Unit }
            primitive onClick(f: (Unit) -> Unit ! <Dom>) : Unit ! <Dom>",
        prim: |_: &str, _: &[Value], _: &mut Store, _: &mut Tags| PrimResult::Value(Value::Unit),
        handle: |_: &str, _: Value, _: Suspended, _: &mut Tags| HostAction::Resume(Value::Unit),
    };
    let src = "effect Local { ask : Unit -> Unit }
        def click(u: Unit) : Unit ! <Local> = do Local.ask ()
        def fine(u: Unit) : Unit ! <Dom> = do Dom.focus ()
        def open[row r](f: (Unit) -> Unit ! r) : Unit ! r = f(())
        def number(n: Int) : Int = n + 1
        def once(h: FileH) : Unit ! <IO> = closeFile(h)
        def main() : Unit ! <Dom> = onClick(fine)";
    accepted(&mut host, src, |m| {
        assert_eq!(show(m.main().expect("main")), "()");
        assert_eq!(show(m.call("fine", vec![Value::Unit])), "()");
        broke(
            &show(m.call("click", vec![Value::Unit])),
            "`click`, which performs `Local`",
        );
        let fine = Value::Global(Id::new("fine"));
        broke(
            &show(m.call("open", vec![fine])),
            "a run of `open`, which performs `r`",
        );
        // The arguments have the types of the parameters.
        assert_eq!(show(m.call("number", vec![Value::Int(1.into())])), "2");
        broke(
            &show(m.call("number", vec![Value::Unit])),
            "with the unit value where `Int`",
        );
        broke(
            &show(m.call("once", vec![Value::Unit])),
            "where `FileH` is declared",
        );
    });
    // What asks for a function to keep it says which effects are there when it runs.
    let local = "effect Local { ask : Unit -> Unit }
        def click(u: Unit) : Unit ! <Local> = do Local.ask ()
        def main() : Unit ! <Dom> = handle onClick(click) with handler Local {
          | return(x) => x | ask(u, k) => resume k(()) }";
    let ps = verai_elab::check(host.ext, &[local])
        .map(|_| ())
        .expect_err("not accepted");
    assert!(format!("{ps:?}").contains("E401"), "{ps:?}");
}

/// S-19: `Machine::resume` goes on with a run in its own machine, which has its store, and with a value
/// of the type of the operation. `Park` gives back the run that the host received.
#[test]
fn s19_a_parked_run_goes_on_in_its_own_machine() {
    const EXT: &str = "effect Ask { ask : Unit -> Int }";
    let src = "def main() : Unit ! <ST, Ask> =
          let r = new(1) in let n = do Ask.ask () in put(r, n + get(r))";
    let park = || Made {
        ext: EXT,
        prim: no_prim,
        handle: |_: &str, _: Value, k: Suspended, _: &mut Tags| HostAction::Park(k),
    };
    let parked = |m: &mut Machine<'_>| match m.main().expect("main") {
        Outcome::Parked(s) => s,
        o => panic!("{o:?}"),
    };
    let one = || Value::Int(1.into());
    let (mut a, mut b) = (park(), park());
    let foreign = accepted(&mut a, src, parked);
    accepted(&mut b, src, |m| {
        broke(
            &show(m.resume(foreign, one())),
            "resumed a run in another machine",
        );
        let own = parked(m);
        broke(
            &show(m.resume(own, Value::Unit)),
            "answered `Ask.ask` with the unit value",
        );
        let own = parked(m);
        assert_eq!(show(m.resume(own, one())), "()");
        assert_eq!(
            m.store().get(&Value::Loc(1)).map(|v| v.show(1)),
            Some("2".into())
        );
    });

    // The second time, the host parks the run that it kept from the first one.
    let mut kept = None;
    let mut swaps = Made {
        ext: EXT,
        prim: no_prim,
        handle: |_: &str, _: Value, k: Suspended, _: &mut Tags| match kept.take() {
            None => {
                kept = Some(k);
                HostAction::Resume(Value::Int(1.into()))
            }
            Some(old) => HostAction::Park(old),
        },
    };
    let twice = "def main() : Unit ! <Ask> = let n = do Ask.ask () + do Ask.ask () in ()";
    broke(&main_of(&mut swaps, twice), "parked another run");
}

/// S-19: what else a host gives. A pure primitive does not fail outside, and the store holds no
/// once-only value.
#[test]
fn s19_a_pure_primitive_ends_and_the_store_holds_no_ticket() {
    let mut host = Made {
        ext: "affine type Ticket
            primitive mint() : Ticket
            primitive pure(n: Int) : Int
            primitive hide(t: Ticket, r: Ref Int) : Bool ! <ST>",
        prim: |id: &str, args: &[Value], st: &mut Store, tags: &mut Tags| match args {
            // The host goes on although it was refused, and the machine does not.
            [t, r] if id == "hide" => {
                let refused = !st.put(r, t.clone()) && st.new_location(ticket(tags)).is_none();
                assert!(refused);
                PrimResult::Value(Value::Bool(refused))
            }
            _ if id == "mint" => PrimResult::Value(ticket(tags)),
            _ => PrimResult::Trap(Code::E901),
        },
        handle: no_handle,
    };
    let src = "def made() : Ticket = mint()
        def try(t: Ticket) : Bool ! <ST> = hide(t, new(1))
        def main() : Unit = let n = pure(1) in ()";
    accepted(&mut host, src, |m| {
        broke(
            &show(m.main().expect("main")),
            "E-901 for the primitive `pure`",
        );
        let Outcome::Done(t) = m.call("made", vec![Value::Unit]) else {
            panic!("no ticket")
        };
        broke(
            &show(m.call("try", vec![t])),
            "a once-only value in the store",
        );
    });
}

/// Runs a program in a machine of its own, whose host puts the store of the outer one in its place.
struct Inner<'a>(&'a mut Store);
struct Outer;
const SWAP: &str = "primitive swap() : Unit ! <ST>";

impl Host for Inner<'_> {
    fn prelude_extension(&self) -> &str {
        SWAP
    }

    fn prim(&mut self, _: &Id, _: &[Value], st: &mut Store, _: &mut Tags) -> PrimResult {
        std::mem::swap(self.0, st);
        PrimResult::Value(Value::Unit)
    }

    fn handle(&mut self, _: &Id, _: &Id, _: Value, _: Suspended, _: &mut Tags) -> HostAction {
        HostAction::Trap(Code::E903)
    }
}

impl Host for Outer {
    fn prelude_extension(&self) -> &str {
        SWAP
    }

    fn prim(&mut self, _: &Id, _: &[Value], st: &mut Store, _: &mut Tags) -> PrimResult {
        let src = "def main() : Unit ! <ST> = let r = new(\"text\") in swap()";
        broke(
            &main_of(&mut Inner(st), src),
            "the store of another machine",
        );
        PrimResult::Value(Value::Unit)
    }

    fn handle(&mut self, _: &Id, _: &Id, _: Value, _: Suspended, _: &mut Tags) -> HostAction {
        HostAction::Trap(Code::E903)
    }
}

/// S-25: a machine goes on only with its own store. The program read a text where it had put a number.
#[test]
fn s25_a_store_is_that_of_its_machine() {
    let src = "def main() : Unit ! <ST> = let r = new(1) in swap(); let n = get(r) + 1 in ()";
    broke(&main_of(&mut Outer, src), "the store of another machine");
}

/// S-25: what the machine checks of the other ways in which a host gives something.
#[test]
fn s25_a_host_gives_calls_traps_and_functions_that_exist() {
    let ext = "affine type Ticket
        primitive mint() : Ticket
        primitive hide(r: Ref Int) : Unit ! <ST>
        primitive fails() : Int
        primitive twice() : (Int) -> Int";
    let run = |src: &str, answer: PrimResult| {
        let mut answer = Some(answer);
        let mut host = Made {
            ext,
            prim: |id: &str, args: &[Value], st: &mut Store, tags: &mut Tags| {
                if let ("hide", [r]) = (id, args) {
                    let deep = Value::pair(ticket(tags), Value::Unit);
                    let _ = st.put(r, Value::pair(Value::Unit, Value::pair(deep, Value::Unit)));
                }
                answer.take().expect("one call")
            },
            handle: no_handle,
        };
        main_of(&mut host, src)
    };
    // A ticket inside a pair inside a pair.
    let src = "def main() : Unit ! <ST> = hide(new(1))";
    let unit = PrimResult::Value(Value::Unit);
    broke(&run(src, unit), "a once-only value in the store");
    // A code that is not one of a trap.
    let src = "def main() : Unit = let n = fails() in ()";
    let end = run(src, PrimResult::Trap(Code::E301));
    broke(&end, "answered E-301 for the primitive `fails`");
    // E-902 and E-903 are for the machine to say.
    for code in [Code::E902, Code::E903] {
        let end = run(src, PrimResult::Trap(code));
        broke(&end, "a host fails only with E-901 or E-904");
    }
    let end = run(src, PrimResult::Trap(Code::E904));
    assert!(end.starts_with("E-904"), "{end}");
    // A function that does not exist, or that takes other arguments.
    let src = "def one(a: Int) : Int = a
        def two(a: Int, b: Int) : Int = a
        def main() : Unit = let f = twice() in let n = f(1) in ()";
    for (name, good) in [("one", true), ("two", false), ("nowhere", false)] {
        let end = run(src, PrimResult::Value(Value::Global(Id::new(name))));
        match good {
            true => assert_eq!(end, "()"),
            false => broke(&end, "gave, for the primitive `twice`,"),
        }
    }

    let mut host = Made {
        ext,
        prim: |_: &str, _: &[Value], _: &mut Store, tags: &mut Tags| {
            PrimResult::Value(ticket(tags))
        },
        handle: no_handle,
    };
    let src = "def made() : Ticket = mint()
        def both(a: Ticket, b: Ticket) : Unit = ()
        def main() : Unit = ()";
    accepted(&mut host, src, |m| {
        let Outcome::Done(t) = m.call("made", vec![Value::Unit]) else {
            panic!("no ticket")
        };
        let end = show(m.call("both", vec![t.clone(), t.clone()]));
        broke(&end, "one once-only value twice");
        broke(&show(m.call("both", vec![t])), "takes 2 arguments, with 1");
        let end = show(m.call("nowhere", vec![]));
        broke(&end, "is not a definition");
    });
}

/// A cell of the host for a value of any type of ceiling w.
const CELL: &str = "primitive cell[a](x: a) : Ref a ! <ST>
    primitive assign[a](r: Ref a, x: a) : Unit ! <ST>";

fn cell(id: &str, args: &[Value], st: &mut Store, _: &mut Tags) -> PrimResult {
    let v = match (id, args) {
        ("cell", [x]) => st.new_location(x.clone()),
        ("assign", [r, x]) if st.put(r, x.clone()) => Some(Value::Unit),
        _ => None,
    };
    v.map_or(PrimResult::Trap(Code::E903), PrimResult::Value)
}

/// S-31: the check of what goes to the store does not walk through the value, which can be as deep as the
/// program makes it, and share its parts.
#[test]
fn s31_a_host_writes_pairs_of_any_size() {
    for (n, pair) in [(200, "(x, x)"), (300_000, "(x, 0)")] {
        let src = format!(
            "def grow[a](n: Int, x: a) : Unit ! <ST> = if n = 0 then
                 (let r = cell(x) in assign(r, x))
               else grow(n - 1, {pair})
             def main() : Unit ! <ST> = grow({n}, 0)"
        );
        let mut host = Made {
            ext: CELL,
            prim: cell,
            handle: no_handle,
        };
        assert_eq!(main_of(&mut host, &src), "()");
    }
}

thread_local! {
    static KEPT: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
}

/// S-31: a value that a host keeps in a variable of its thread, which is destroyed after what the
/// interpreter has there.
#[test]
fn s31_a_host_keeps_a_value_to_the_end_of_its_thread() {
    let run = || {
        // The first variable that is used is the last one that is destroyed.
        KEPT.with(|k| k.borrow_mut().clear());
        let mut host = Made {
            ext: "primitive keep(f: (Unit) -> Unit ! <IO>, xs: List Int) : Unit ! <IO>",
            prim: |_: &str, args: &[Value], _: &mut Store, _: &mut Tags| {
                KEPT.with(|k| k.borrow_mut().extend(args.iter().cloned()));
                PrimResult::Value(Value::Unit)
            },
            handle: no_handle,
        };
        let src = "def fill(n: Int, xs: List Int) : List Int =
              if n = 0 then xs else fill(n - 1, Cons(n, xs))
            def main(c: Cap[Console]) : Unit ! <IO> =
              keep(fn(u: Unit) => print(\"click\", c), fill(200000, Nil))";
        main_of(&mut host, src)
    };
    assert_eq!(std::thread::spawn(run).join().expect("no panic"), "()");
}

/// What a machine checks since round 5 of the audit: the primitives and operations of the host, a label twice
/// in a row, and a run that is over.
#[test]
fn a_machine_knows_its_host_and_when_a_run_is_over() {
    let ask = |ext| Made {
        ext,
        prim: no_prim,
        handle: |_: &str, _: Value, _: Suspended, _: &mut Tags| HostAction::Resume(Value::Unit),
    };
    let ext = "effect Ask { ask : Unit -> Unit } primitive beep() : Unit ! <IO>";
    let src = "def two() : Unit ! <Ask, Ask> = do Ask.ask ()
        def main() : Unit ! <Ask> = do Ask.ask ()";
    let a = verai_elab::check(ext, &[src]).unwrap_or_else(|ps| panic!("{ps:#?}"));
    for (other, same) in [
        (ext, true),
        ("effect Ask { ask : Unit -> Unit }", false),
        (
            "effect Ask { tell : Unit -> Unit } primitive beep() : Unit ! <IO>",
            false,
        ),
        (
            "effect Ask { ask : Unit -> Unit } primitive boop() : Unit ! <IO>",
            false,
        ),
    ] {
        let (mut host, mut world) = (ask(other), Rehearsal::default());
        let m = Machine::new(&a.program, a.checked.digest, &mut host, &mut world);
        assert_eq!(m.is_ok(), same, "{other}");
    }
    accepted(&mut ask(ext), src, |m| {
        let end = show(m.call("two", vec![Value::Unit]));
        broke(&end, "has `Ask` more than once in its row");
    });

    // The host keeps the run and answers with a trap: the run is over.
    let kept = RefCell::new(None);
    let mut fails = Made {
        ext,
        prim: no_prim,
        handle: |_: &str, _: Value, k: Suspended, _: &mut Tags| {
            *kept.borrow_mut() = Some(k);
            HostAction::Trap(Code::E901)
        },
    };
    accepted(&mut fails, src, |m| {
        assert!(show(m.main().expect("main")).starts_with("E-901"));
        let run = kept.borrow_mut().take().expect("kept");
        let end = show(m.resume(run, Value::Unit));
        assert!(end.starts_with("E-902"), "{end}");
    });
}

/// S-34: a tuple that a host gives, as the answer of an operation and as an argument, can be as long as its
/// type may be. The thread is a small one, as that of an embedding can be.
#[test]
fn s34_a_host_gives_a_tuple_of_any_length() {
    let run = || {
        const N: usize = 5000;
        let tuple = |n: usize| {
            let first = Value::Int(1.into());
            (1..n).fold(first, |t, _| Value::pair(Value::Int(1.into()), t))
        };
        let ty = format!("({})", vec!["Int"; N].join(", "));
        let ext: &'static str = format!("effect Ask {{ ask : Unit -> {ty} }}").leak();
        let src = format!(
            "def f(p: {ty}) : Int = let (a, b) = p in a
             def main() : Unit ! <Ask> = let (a, b) = do Ask.ask () in ()"
        );
        for (n, good) in [(N, true), (N - 1, false)] {
            let mut host = Made {
                ext,
                prim: no_prim,
                handle: |_: &str, _: Value, _: Suspended, _: &mut Tags| {
                    HostAction::Resume(tuple(n))
                },
            };
            accepted(&mut host, &src, |m| {
                let ends = [
                    show(m.main().expect("main")),
                    show(m.call("f", vec![tuple(n)])),
                ];
                match good {
                    true => assert_eq!(ends, ["()", "1"]),
                    false => ends
                        .iter()
                        .for_each(|e| assert!(e.starts_with("E-903"), "{e}")),
                }
            });
        }
    };
    let small = std::thread::Builder::new().stack_size(1 << 20);
    small
        .spawn(run)
        .expect("a thread")
        .join()
        .expect("no panic");
}

/// A host that puts the table of tags of another machine in the place of the one that it is given.
struct TagsOf<'a>(&'a mut Tags);
struct Swaps;

impl Host for TagsOf<'_> {
    fn prelude_extension(&self) -> &str {
        "primitive swap() : Unit ! <IO>"
    }

    fn prim(&mut self, _: &Id, _: &[Value], _: &mut Store, tags: &mut Tags) -> PrimResult {
        std::mem::swap(self.0, tags);
        PrimResult::Value(Value::Unit)
    }

    fn handle(&mut self, _: &Id, _: &Id, _: Value, _: Suspended, _: &mut Tags) -> HostAction {
        HostAction::Trap(Code::E903)
    }
}

impl Host for Swaps {
    fn prelude_extension(&self) -> &str {
        "primitive swap() : Unit ! <IO>"
    }

    fn prim(&mut self, _: &Id, _: &[Value], _: &mut Store, tags: &mut Tags) -> PrimResult {
        // Consumes one twice, which the other table does not know.
        let t = tags.fresh();
        let _ = (tags.consume(&t), tags.consume(&t));
        main_of(&mut TagsOf(tags), "def main() : Unit ! <IO> = swap()");
        PrimResult::Value(Value::Unit)
    }

    fn handle(&mut self, _: &Id, _: &Id, _: Value, _: Suspended, _: &mut Tags) -> HostAction {
        HostAction::Trap(Code::E903)
    }
}

/// What a machine checks since round 6 of the audit: its table of tags, and a pair with a ticket where a value
/// can be used many times.
#[test]
fn a_machine_keeps_its_tags_and_looks_inside_pairs() {
    let end = main_of(&mut Swaps, "def main() : Unit ! <IO> = swap()");
    broke(&end, "the tags of another machine");
    for deep in [false, true] {
        let mut host = Made {
            ext: "affine type Ticket primitive any[a](x: a) : a",
            prim: |_: &str, _: &[Value], _: &mut Store, tags: &mut Tags| {
                let t = ticket(tags);
                PrimResult::Value(if deep { Value::pair(t, Value::Unit) } else { t })
            },
            handle: no_handle,
        };
        let end = main_of(&mut host, "def main() : Unit = let x = any(1) in ()");
        broke(&end, "gave, for the primitive `any`,");
    }
}
