//! The depth and the length of a run are limited by memory, not by the stack of the interpreter.

mod common;

use common::{core, eval, show};
use verai_eval::{Machine, NoHost, Outcome, Rehearsal, Value};

#[test]
fn a_deep_recursion_ends_with_its_value() {
    let src = "
def down(n: Int) : Int = if n = 0 then 0 else 1 + down(n - 1)
def it() : Int = down(50000)";
    assert_eq!(eval(&[src], "it"), "50000");
}

#[test]
fn a_loop_in_tail_position_takes_no_memory() {
    let src = "
effect E { op : Int -> Int }
def count(n: Int, a: Int) : Int = if n = 0 then a else count(n - 1, a + 1)
def ops(n: Int) : Int ! <E> = if n = 0 then 0 else (do E.op n; ops(n - 1))
def it() : (Int, Int) = (count(20000, 0),
  handle ops(20000) with handler E { | return(x) => x | op(x, k) => resume k(x) })";
    let p = core(&[src]);
    let (mut host, mut world) = (NoHost, Rehearsal::default());
    let mut m = Machine::new(&p, p.digest(), &mut host, &mut world).expect("not changed");
    m.limit(1 << 16);
    assert_eq!(show(m.call("it", vec![Value::Unit])), "(20000, 0)");
}

/// Long lists, nested pairs, chains of closures and stacks of handlers: built, compared, matched and
/// dropped.
#[test]
fn long_chains_of_values_are_built_compared_and_dropped() {
    let src = "
effect E { op : Int -> Int }
type Nest = End | Wrap((Int, Nest))
def list(n: Int, xs: List Int) : List Int = if n = 0 then xs else list(n - 1, Cons(n, xs))
def nest(n: Int, x: Nest) : Nest = if n = 0 then x else nest(n - 1, Wrap((n, x)))
def compose(n: Int, f: (x: Int) -> Int) : (x: Int) -> Int =
  if n = 0 then f else compose(n - 1, fn(x: Int) : Int => 1 + f(x))
def handlers(n: Int) : Int ! <E> =
  if n = 0 then do E.op 1 else handle handlers(n - 1) with handler E {
    | return(x) => x + 1 | op(x, k) => let y = do E.op x in resume k(y) }
def it() : (Bool, (Bool, (Int, Int))) =
  (list(20000, Nil) = list(20000, Nil),
   (nest(20000, End) = nest(20000, Wrap((0, End))),
    (compose(20000, fn(x: Int) : Int => x)(5),
     handle handlers(300) with handler E { | return(x) => x | op(x, k) => resume k(x) })))";
    assert_eq!(eval(&[src], "it"), "(true, (false, (20005, 301)))");
}

/// What has no end stops with a message, whatever it is that grows.
#[test]
fn a_run_without_end_is_stopped_before_it_takes_all_the_memory() {
    let grow = [
        "def it() : Int = 1 + it()",
        "def f(xs: List Int) : Int = f(Cons(1, xs)) def it() : Int = f(Nil)",
        "def f(s: Str) : Int = f(s ++ s) def it() : Int = f(\"abc\")",
        "def f(n: Int) : Int = f(n * n) def it() : Int = f(3)",
        "def f(r: Ref Int) : Int ! <ST> = f(new(1)) def it() : Int ! <ST> = f(new(0))",
        "def f(p: (Int, (u: Unit) -> Int)) : Int = f((1, fn(u: Unit) : Int => let (a, b) = p in a))
         def it() : Int = f((1, fn(u: Unit) : Int => 1))",
        "effect E { op : Int -> Int }
         def it() : Int = handle (1 + it()) with handler E { | return(x) => x | op(x, k) => 1 }",
        // Each continuation holds the one before it.
        "effect E { op : Int -> Int }
         def f(n: Int) : Int ! <E> = 1 + do E.op n
         def it() : Int = handle f(1) with handler E { | return(x) => x | op(x, k) => 1 + resume k(it()) }",
    ];
    for src in grow {
        let p = core(&[src]);
        let (mut host, mut world) = (NoHost, Rehearsal::default());
        let mut m = Machine::new(&p, p.digest(), &mut host, &mut world).expect("not changed");
        m.limit(1 << 20);
        let end = m.call("it", vec![Value::Unit]);
        assert!(matches!(end, Outcome::Exhausted { .. }), "{src}: {end:?}");
    }
}
