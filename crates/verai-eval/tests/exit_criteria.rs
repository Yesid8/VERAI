//! The exit criteria of stage 1 (I.2), one test for each.

mod common;

use common::{call_in, core, eval, example, main_in, read, show};
use std::sync::Arc;
use verai_core::{Atom, Id, Lit, Mult, PrimOp, Term, TermKind};
use verai_eval::{Machine, NoHost, Outcome, Rehearsal};
use verai_syntax::ast::BinOp;
use verai_syntax::{Code, FileId, Span};

#[test]
fn run_counter_of_e2_evaluates_to_2() {
    assert_eq!(eval(&[&example(2)], "runCounter"), "2");
}

#[test]
fn all_sums_of_e4_evaluates_to_the_stated_list() {
    // `append` is defined in E.6.
    let sums = eval(&[&example(4), &example(6)], "allSums");
    assert_eq!(sums, "Cons(11, Cons(21, Cons(12, Cons(22, Nil))))");
}

#[test]
fn e10_prints_its_line() {
    let mut world = Rehearsal::default();
    let end = main_in(&mut world, &[&example(2), &example(10)]).expect("no main");
    assert_eq!(show(end), "()");
    assert_eq!(world.printed, ["ticks: 2"]);
}

/// The evaluation half of F-06: the innermost of two handlers for one effect answers, and an
/// operation in one of its clauses goes to the one outside.
#[test]
fn nested_handlers_for_one_effect_bind_innermost() {
    let src = read("testsuite/audit/f06-nested-handlers.verai");
    assert_eq!(eval(&[&src], "innermost"), "\"inner\"");
    assert_eq!(eval(&[&src], "outside"), "\"outer\"");
    assert_eq!(eval(&[&src], "clause"), "\"outer, through inner\"");
    assert_eq!(eval(&[&src], "resumed"), "(\"inner\", \"inner\")");
    assert_eq!(eval(&[&src], "between"), "\"inner, past Other\"");
}

fn at() -> Span {
    Span::point(FileId(0), 0)
}

fn var(x: &str) -> Atom {
    Atom::Var(Id::new(x))
}

fn prim(op: PrimOp, args: Vec<Atom>) -> Term {
    let (tys, rows) = (Vec::new(), Vec::new());
    let kind = TermKind::Prim {
        op,
        tys,
        rows,
        args,
    };
    Term::new(kind, at())
}

fn named(p: &str, args: Vec<Atom>) -> Term {
    prim(PrimOp::Named(Id::new(p)), args)
}

fn let_in(x: &str, rhs: Term, body: Term) -> Term {
    let kind = TermKind::Let {
        x: Id::new(x),
        m: Mult::Many,
        ty: None,
        rhs: Arc::new(rhs),
        body: Arc::new(body),
    };
    Term::new(kind, at())
}

fn run_term(t: Term) -> Outcome {
    let p = core(&[]);
    let (mut host, mut world) = (NoHost, Rehearsal::default());
    let mut m = Machine::new(&p, p.digest(), &mut host, &mut world).expect("not changed");
    m.run_term_for_tests(Arc::new(t))
}

/// `let h = openFile("a.txt", cap) in let _ = closeFile(h) in closeFile(h)`, built by hand. The
/// capability cannot be written in a term, so the term is the body of a function that takes it.
#[test]
fn a_core_term_that_closes_a_handle_twice_traps_with_e902() {
    let path = Atom::Lit(Lit::Str("a.txt".into()));
    let close = || named("closeFile", vec![var("h")]);
    let twice = let_in("_", close(), close());
    let body = let_in("h", named("openFile", vec![path, var("cap")]), twice);
    let mut p = core(&["def f(cap: Cap[FS]) : Unit ! <IO> = ()"]);
    let f = p.defs.iter_mut().find(|d| d.id.as_str() == "f").expect("f");
    f.body = Arc::new(body);
    let (mut host, mut world) = (NoHost, Rehearsal::default());
    world.files.insert("a.txt".into(), "text".into());
    let mut m = Machine::new(&p, p.digest(), &mut host, &mut world).expect("not changed");
    let end = m.call("f", vec![verai_eval::Value::Cap(Id::new("FS"))]);
    let Outcome::Trap(d) = end else {
        panic!("{end:?}")
    };
    assert_eq!(d.code(), Code::E902);
    // The first `closeFile` did run.
    assert!(world.open.is_empty() && world.files["a.txt"] == "text");
}

#[test]
fn division_by_zero_traps_with_e904() {
    let int = |n: i64| Atom::Lit(Lit::Int(n.into()));
    for op in [BinOp::Div, BinOp::Mod] {
        let args = vec![int(1), int(0)];
        let op = PrimOp::Bin(op);
        let end = run_term(prim(op, args));
        assert!(
            matches!(&end, Outcome::Trap(d) if d.code() == Code::E904),
            "{end:?}"
        );
    }
    // The same from source, in unchecked mode (P.5).
    let bad = "def bad() : Int = 1 / (2 - 2)";
    assert_eq!(eval(&[bad], "bad"), "E-904: `/` by zero");
}

/// F-09: the core term evaluated is the one that was checked. The machine compares the hash that the
/// check gives with that of the program it is given, and runs nothing if they differ.
#[test]
fn f09_a_program_changed_after_it_was_checked_does_not_run() {
    let mut p = core(&[&example(2), &example(10)]);
    let checked = p.digest();
    let (mut host, mut world) = (NoHost, Rehearsal::default());
    assert!(Machine::new(&p, checked, &mut host, &mut world).is_ok());

    // What the pass that F-09 is about did: a term is replaced by one that computes the same.
    let main = p
        .defs
        .iter_mut()
        .find(|d| d.id.as_str() == "main")
        .expect("main");
    let unit = Term::atom(Atom::Lit(Lit::Unit), at());
    main.body = Arc::new(let_in("$9", unit, (*main.body).clone()));
    let refused = Machine::new(&p, checked, &mut host, &mut world).map(|_| ());
    assert_eq!(refused.map_err(|d| d.code()), Err(Code::E903));
    assert!(world.printed.is_empty());
}

/// Every program that the machine runs has a value of its own for each example that stage 1 can run.
#[test]
fn the_other_examples_of_appendix_e_run_too() {
    let all: Vec<String> = (1..=10).map(example).collect();
    let mut files: Vec<&str> = all.iter().map(String::as_str).collect();
    let calls = "
def e1() : (Int, Int) = (use(7, 0), max(use(7, 2), 1))
def e6() : Int = concatLen(Cons(1, Nil), Cons(2, Cons(3, Nil)))
def e7() : List Int = pair2(1, 2)
def e8() : (Int, Int) = handle readTwice() with handler Counter {
  | return(x) => x | tick(u, k) => resume k(()) | read(u, k) => resume k(5) }
def e9() : (Int, Int) = (nth(replicate(3, 8), 2), above(1, 2))
def dead() : Int = nth(Nil, 0)
def log(cap: Cap[FS]) : Int ! <IO> = logged(fn(u: Unit) : Int => 7, cap)";
    files.push(calls);
    assert_eq!(eval(&files, "e1"), "(0, 3)");
    assert_eq!(eval(&files, "e6"), "3");
    assert_eq!(eval(&files, "e7"), "Cons(1, Cons(2, Nil))");
    assert_eq!(eval(&files, "e8"), "(5, 5)");
    assert_eq!(eval(&files, "e9"), "(8, 2)");
    assert_eq!(
        eval(&files, "dead"),
        "E-904: this call of `absurd` was reached"
    );

    let mut world = Rehearsal::default();
    world.files.insert("in.txt".into(), "text".into());
    world.files.insert("a.txt".into(), "four".into());
    let fs = || vec![verai_eval::Value::Cap(Id::new("FS"))];
    assert_eq!(show(call_in(&mut world, &files, "good", fs())), "()");
    assert_eq!(show(call_in(&mut world, &files, "copyFile", fs())), "()");
    assert_eq!(world.files["out.txt"], "text");
    assert_eq!(show(call_in(&mut world, &files, "size", fs())), "4");
    // `logged` of E.8 makes its file, and `copyFile` may run again over the copy.
    assert_eq!(show(call_in(&mut world, &files, "log", fs())), "7");
    assert_eq!(world.files["log.txt"], "called");
    world.files.insert("in.txt".into(), "new".into());
    assert_eq!(show(call_in(&mut world, &files, "copyFile", fs())), "()");
    assert_eq!(world.files["out.txt"], "new");
    // Without its source, `copyFile` traps and does not touch the copy.
    world.files.remove("in.txt");
    let end = show(call_in(&mut world, &files, "copyFile", fs()));
    assert_eq!(
        end,
        "E-901: `openFile` of \"in.txt\": there is no such file"
    );
    assert_eq!(world.files["out.txt"], "new");
    assert!(world.open.is_empty(), "a file was left open");
}
