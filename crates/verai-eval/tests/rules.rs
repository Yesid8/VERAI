//! The rules of B.3 and B.4 beyond the exit criteria: continuations, tags, the store, stuck runs and
//! `main`.

mod common;

use common::{core, eval, main_in, show};
use std::sync::Arc;
use verai_core::{Arm, Atom, CorePat, Id, Lit, Mult, PrimOp, Term, TermKind};
use verai_eval::{Machine, NoHost, Outcome, Rehearsal};
use verai_syntax::ast::BinOp;
use verai_syntax::{Code, FileId, Span};

const EFFECTS: &str = "
effect One { op : Int -> Int }
multishot effect Many { flip : Unit -> Bool }
affine type Box = Full(Int) | Empty
def unbox(b: Box) : Int = match b with | Full(n) => n | Empty => 0 end
";

fn value(defs: &str) -> String {
    eval(&[EFFECTS, defs], "it")
}

#[test]
fn a_one_shot_continuation_goes_on_once_and_a_multishot_one_as_often_as_wanted() {
    let twice = "def it() : Int = handle do One.op 1 with handler One {
        | return(x) => x | op(x, k) => (resume k(x)) + (resume k(x)) }";
    let end = value(twice);
    assert_eq!(
        end,
        "E-902: the continuation of a one-shot effect is resumed twice"
    );
    let many = "def it() : Int = handle (if do Many.flip () then 1 else 20) with handler Many {
        | return(x) => x | flip(u, k) => (resume k(true)) + (resume k(false)) + (resume k(true)) }";
    assert_eq!(value(many), "22");
    // Dropping a continuation is not an event (B.4).
    let never = "def it() : Int = handle 1 + do One.op 1 with handler One {
        | return(x) => x | op(x, k) => 7 }";
    assert_eq!(value(never), "7");
}

/// The multishot gate, at run time: a handle opened before a choice is closed by each resumption.
#[test]
fn the_leaky_program_of_e4_traps_when_it_runs() {
    let src = "def it() : Int = handle (let b = Full(3) in let c = do Many.flip () in unbox(b))
        with handler Many { | return(x) => x | flip(u, k) => (resume k(true)) + (resume k(false)) }";
    assert_eq!(
        value(src),
        "E-902: a once-only value, `Full`, is matched twice"
    );
}

#[test]
fn a_once_only_value_is_consumed_by_a_match_and_by_nothing_else() {
    let twice = "def it() : Int = let b = Full(3) in unbox(b) + unbox(b)";
    assert_eq!(
        value(twice),
        "E-902: a once-only value, `Full`, is matched twice"
    );
    let moved =
        "def it() : Int = let b = Full(3) in let (c, n) = (b, 1) in let d = c in unbox(d) + n";
    assert_eq!(value(moved), "4");
}

/// An arm that binds a once-only value whole, after an earlier arm looked into it.
#[test]
fn an_arm_can_take_whole_a_once_only_value_that_the_match_looked_into() {
    let src = "
affine type Two = Two(Box, Box)
def pick(b: Box) : Int = match b with | Full(0) => 100 | c => unbox(c) end
def pair(p: (Box, Int)) : Int = match p with | (Full(0), n) => n | (b, 5) => unbox(b) | q =>
  let (b, n) = q in unbox(b) + n end
def deep(t: Two) : Int = match t with | Two(Full(0), _) => 0 | Two(a, Empty) => unbox(a) | u =>
  match u with | Two(a, b) => unbox(a) * unbox(b) end end
def it() : List Int = Cons(pick(Full(0)), Cons(pick(Full(4)), Cons(pick(Empty),
  Cons(pair((Full(0), 9)), Cons(pair((Full(8), 5)), Cons(pair((Full(8), 1)),
  Cons(deep(Two(Full(0), Empty)), Cons(deep(Two(Full(6), Empty)), Cons(deep(Two(Full(6), Full(7))),
  Nil)))))))))";
    let want = [100, 4, 0, 9, 8, 9, 0, 6, 42];
    let mut list = "Nil".to_string();
    for n in want.iter().rev() {
        list = format!("Cons({n}, {list})");
    }
    assert_eq!(value(src), list);
}

#[test]
fn closures_keep_their_variables_and_references_are_shared() {
    let src = "
def adder(n: Int) : (m: Int) -> Int = fn(m: Int) : Int => m + n
def it() : (Int, Int) ! <ST> =
  let f = adder(10) in let g = adder(20) in
  let r = new(1) in let s = r in
  put(s, get(r) + f(1)); (g(get(r)), get(s))";
    assert_eq!(value(src), "(32, 12)");
}

/// A stuck run says at which expression and why, and has no code (B.6). A program that is stuck is
/// ill-typed, so the elaborator rejects its source, and the terms are built by hand.
#[test]
fn a_run_with_no_rule_to_apply_says_where_and_why() {
    let var = |x: &str| Atom::Var(Id::new(x));
    let int = |n: i64| Atom::Lit(Lit::Int(n.into()));
    let unbox = || Atom::Global(Id::new("unbox"));
    let atom = |a: Atom| Arc::new(Term::atom(a, span(1)));
    // The place that the run has to name.
    let here = |kind: TermKind| Term::new(kind, span(9));
    let prim = |op: BinOp, a: Atom, b: Atom| TermKind::Prim {
        op: PrimOp::Bin(op),
        tys: Vec::new(),
        rows: Vec::new(),
        args: vec![a, b],
    };
    let let_in = |x: &str, rhs: TermKind, body: TermKind| {
        let kind = TermKind::Let {
            x: Id::new(x),
            m: Mult::Many,
            ty: None,
            rhs: Arc::new(Term::new(rhs, span(1))),
            body: Arc::new(here(body)),
        };
        Term::new(kind, span(1))
    };
    let full = |args: Vec<Atom>| TermKind::Con {
        ctor: Id::new("Full"),
        args,
    };
    let arm = |pat: CorePat| Arm {
        pat,
        body: atom(int(0)),
    };
    let cases = [
        // let x = 1 in x(2)
        (
            let_in(
                "x",
                TermKind::Atom(int(1)),
                TermKind::App {
                    f: var("x"),
                    args: vec![int(2)],
                },
            ),
            "this is applied to arguments, and it is an integer",
        ),
        // unbox(Full(1), 2)
        (
            let_in(
                "b",
                full(vec![int(1)]),
                TermKind::App {
                    f: unbox(),
                    args: vec![var("b"), int(2)],
                },
            ),
            "this function takes 1 arguments, and it is given 2",
        ),
        // 1 + "a"
        (
            here(prim(BinOp::Add, int(1), Atom::Lit(Lit::Str("a".into())))),
            "`+` needs an integer, and this is a string",
        ),
        // do One.op 1
        (
            here(TermKind::Do {
                effect: Id::new("One"),
                op: Id::new("op"),
                arg: int(1),
            }),
            "no handler of `One` is around `One.op`",
        ),
        // if 1 then 2 else 3
        (
            here(TermKind::If {
                c: int(1),
                t: atom(int(2)),
                e: atom(int(3)),
            }),
            "a condition needs a truth value, and this is an integer",
        ),
        // ?rest
        (
            here(TermKind::Hole(Id::new("rest"))),
            "the hole `?rest` is not filled yet",
        ),
        // get(3)
        (
            here(TermKind::Get(int(3))),
            "`get` needs a reference, and this is an integer",
        ),
        // let k = 3 in resume k(1)
        (
            let_in(
                "k",
                TermKind::Atom(int(3)),
                TermKind::Resume {
                    k: var("k"),
                    arg: int(1),
                },
            ),
            "`resume` needs a continuation, and this is an integer",
        ),
        // match 3 with | Full(n) => 0 | Empty => 0 end
        (
            here(TermKind::Match {
                scrut: int(3),
                arms: vec![
                    arm(CorePat::Con(Id::new("Full"), vec![Id::new("n")])),
                    arm(CorePat::Con(Id::new("Empty"), Vec::new())),
                ],
            }),
            "no arm of this match covers `3`",
        ),
        // unbox = unbox
        (
            here(prim(BinOp::Eq, unbox(), unbox())),
            "`=` cannot compare a function with a function",
        ),
    ];
    for (t, why) in cases {
        let mut p = core(&[&format!("{EFFECTS}def it() : Int = 0")]);
        p.defs.last_mut().expect("it").body = Arc::new(t);
        let (mut host, mut world) = (NoHost, Rehearsal::default());
        let mut m = Machine::new(&p, p.digest(), &mut host, &mut world).expect("not changed");
        let end = m.call("it", vec![verai_eval::Value::Unit]);
        let Outcome::Stuck { span: at, msg } = end else {
            panic!("{why}: {end:?}")
        };
        assert_eq!(msg, why);
        assert_eq!(at, span(9), "{why}");
    }
}

fn span(n: usize) -> Span {
    Span::point(FileId(2), n)
}

#[test]
fn main_gets_a_capability_for_each_parameter() {
    let src = "def main(t: Cap[Clock], c: Cap[Console]) : Unit ! <IO> = print(intToStr(now(t)), c)";
    let mut world = Rehearsal::default();
    world.time = 12;
    assert_eq!(show(main_in(&mut world, &[src]).expect("main")), "()");
    assert_eq!(world.printed, ["12"]);
    for ok in [
        "def main() : Unit = ()",
        "def main(c: Cap[FS]) : Unit ! <IO, ST> = ()",
    ] {
        assert!(main_in(&mut Rehearsal::default(), &[ok]).is_ok(), "{ok}");
    }
}

/// RV-10: `main` may allocate and print. PT-2 covers it with the programs that it makes
/// (tests/evidence/), and a user effect in the row of `main` is in the next test.
#[test]
fn rv10_a_program_that_allocates_and_prints_is_accepted_and_runs() {
    let src = "def main(c: Cap[Console]) : Unit ! <IO, ST> =
      let r = new(\"hello\") in put(r, \"hello again\"); print(get(r), c)";
    assert!(verai_elab::check("", &[src]).is_ok());
    let mut world = Rehearsal::default();
    assert_eq!(
        main_in(&mut world, &[src]).map(show).ok().as_deref(),
        Some("()")
    );
    assert_eq!(world.printed, ["hello again"]);
}

#[test]
fn a_main_that_cannot_be_started_is_e209() {
    let cases = [
        "def other() : Unit = ()",
        "def main() : Int = 1",
        "def main(n: Int) : Unit = ()",
        "def main(u: Unit) : Unit = ()",
        "def main(a: Cap[FS], b: Cap[FS]) : Unit = ()",
        "def main[a]() : Unit = ()",
        "def main[row r]() : Unit ! <IO | r> = ()",
        "effect Counter { tick : Unit -> Unit } def main() : Unit ! <IO, Counter> = ()",
        // Rows are multisets, and `<IO, IO>` is not within `<IO, ST>` (found by DT-2).
        "def main() : Unit ! <IO, IO> = ()",
        "def main() : Unit ! <ST, IO, ST> = ()",
    ];
    for src in cases {
        // The elaborator reports a `main` with a wrong signature, and the machine that there is none.
        let end = match verai_elab::program("", &[src]) {
            Err(ps) => match &ps[..] {
                [verai_elab::Problem::Diag(d)] => d.code(),
                _ => panic!("{src}: {ps:?}"),
            },
            Ok(_) => main_in(&mut Rehearsal::default(), &[src])
                .map(show)
                .expect_err(src)
                .code(),
        };
        assert_eq!(end, Code::E209, "{src}");
    }
}

/// The span of a definition is not part of what the digest is of.
#[test]
fn the_digest_does_not_see_positions() {
    let (a, b) = ("def f() : Int = 1", "\n\n  def f()   : Int = 1");
    assert_eq!(core(&[a]).digest(), core(&[b]).digest());
}
