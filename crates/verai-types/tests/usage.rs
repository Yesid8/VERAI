//! The use of variables: PT-3 on usage maps, and the regressions F-01, RV-01 to RV-04 and RV-07 of
//! H.8.

mod common;

use common::{codes, example, programs, verdict_of_library};
use verai_core::{Atom, Id, Mult, print};
use verai_syntax::{Diag, FileId, Span};
use verai_types::Usage;

const NONE: [&str; 0] = [];

/// A generator of random numbers that is the same everywhere (xorshift).
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % n as u64).expect("small")
    }

    fn mult(&mut self) -> Mult {
        Mult::ALL[self.below(3)]
    }
}

const VARS: [&str; 5] = ["a", "b", "c", "d", "e"];

/// How often a map uses each of [`VARS`]: what the laws are about.
type Table = [Mult; 5];

fn table(u: &Usage) -> Table {
    assert!(u.iter().all(|(x, _)| VARS.contains(&x.as_str())));
    VARS.map(|x| u.get(&Id::new(x)))
}

/// One use of `VARS[i]`, scaled by `m`.
fn once(i: usize, m: Mult) -> Usage {
    let at = Span::point(FileId(2), i);
    Usage::of(&Atom::Var(Id::new(VARS[i])), at).scale(m)
}

fn usage(r: &mut Random) -> Usage {
    (0..r.below(7)).fold(Usage::default(), |u, _| {
        let (i, m) = (r.below(VARS.len()), r.mult());
        if r.below(2) == 0 {
            u.add(once(i, m))
        } else {
            once(i, m).max(u)
        }
    })
}

fn zip(a: Table, b: Table, f: fn(Mult, Mult) -> Mult) -> Table {
    std::array::from_fn(|i| f(a[i], b[i]))
}

/// PT-3: the operations are those of `Mult` at each variable, and have the laws of 2.2.
#[test]
fn pt3_usage_maps_have_the_laws_of_multiplicities() {
    let mut r = Random(0x5eed_0301);
    for _ in 0..20_000 {
        let (a, b, c) = (usage(&mut r), usage(&mut r), usage(&mut r));
        let (ta, tb, tc) = (table(&a), table(&b), table(&c));
        let (m, n) = (r.mult(), r.mult());
        let add = |x: &Usage, y: &Usage| x.clone().add(y.clone());
        let max = |x: &Usage, y: &Usage| x.clone().max(y.clone());
        let scale = |m: Mult, x: &Usage| x.clone().scale(m);

        assert_eq!(table(&add(&a, &b)), zip(ta, tb, Mult::add));
        assert_eq!(table(&max(&a, &b)), zip(ta, tb, Mult::max));
        assert_eq!(table(&scale(m, &a)), ta.map(|x| m.mul(x)));

        // `+` and `max` are commutative and associative, and the empty map is neutral.
        for op in [&add as &dyn Fn(&Usage, &Usage) -> Usage, &max] {
            assert_eq!(table(&op(&a, &b)), table(&op(&b, &a)));
            assert_eq!(table(&op(&op(&a, &b), &c)), table(&op(&a, &op(&b, &c))));
            assert_eq!(table(&op(&a, &Usage::default())), ta);
            // Scaling distributes over both.
            assert_eq!(
                table(&scale(m, &op(&a, &b))),
                table(&op(&scale(m, &a), &scale(m, &b)))
            );
        }
        assert_eq!(table(&max(&a, &a)), ta);
        assert_eq!(table(&scale(m, &scale(n, &a))), table(&scale(m.mul(n), &a)));
        assert_eq!(table(&scale(Mult::One, &a)), ta);
        assert_eq!(table(&scale(Mult::Zero, &a)), [Mult::Zero; 5]);
        assert_eq!(
            table(&add(&scale(m, &a), &scale(n, &a))),
            table(&scale(m.add(n), &a))
        );
        // `+` distributes over `max`, so a use after a branch may be counted inside each arm.
        assert_eq!(
            table(&add(&max(&a, &b), &c)),
            table(&max(&add(&a, &c), &add(&b, &c)))
        );
        // Every operation is monotone, and one alternative is never more than both in turn.
        let leq = |x: Table, y: Table| x.iter().zip(y).all(|(x, y)| x.leq(y));
        assert!(leq(ta, table(&max(&a, &b))));
        assert!(leq(table(&max(&a, &b)), table(&add(&a, &b))));
        assert!(leq(table(&add(&a, &c)), table(&add(&max(&a, &b), &c))));
        assert!(leq(table(&scale(m, &a)), table(&scale(m, &max(&a, &b)))));
        assert_eq!(tc, table(&c));
    }
}

/// PT-3: a context may be split among the parts of a term in any way, and in any grouping.
#[test]
fn pt3_every_split_of_a_context_adds_up_to_it() {
    /// Adds the uses in the groups that `r` makes.
    fn split(r: &mut Random, uses: &[(usize, Mult)]) -> Usage {
        match uses {
            [] => Usage::default(),
            [(i, m)] => once(*i, *m),
            _ => {
                let at = 1 + r.below(uses.len() - 1);
                let (left, right) = uses.split_at(at);
                split(r, left).add(split(r, right))
            }
        }
    }
    let mut r = Random(0x5eed_0302);
    for _ in 0..20_000 {
        let mut uses: Vec<(usize, Mult)> = (0..r.below(9))
            .map(|_| (r.below(VARS.len()), r.mult()))
            .collect();
        let mut whole = [Mult::Zero; 5];
        for (i, m) in &uses {
            whole[*i] = whole[*i].add(*m);
        }
        assert_eq!(table(&split(&mut r, &uses)), whole);
        for i in (1..uses.len()).rev() {
            uses.swap(i, r.below(i + 1));
        }
        assert_eq!(table(&split(&mut r, &uses)), whole);
        let m = r.mult();
        assert_eq!(
            table(&split(&mut r, &uses).scale(m)),
            whole.map(|x| m.mul(x))
        );
    }
}

/// The diagnostics of example `n` with `extra` after it, with the examples that it needs.
fn with_example(n: usize, needs: &[usize], extra: &str) -> Vec<Diag> {
    let mut files = vec![format!("{}\n{extra}", example(n))];
    files.extend(needs.iter().map(|&m| example(m)));
    let refs: Vec<&str> = files.iter().map(String::as_str).collect();
    verdict_of_library(&refs)
}

/// F-01 and RV-01: `leaky` of E.4 is E-305 at the operation, and names the file; `fine` is accepted.
/// That `allSums` evaluates to its list is in `crates/verai-eval/tests/exit_criteria.rs`.
#[test]
fn f01_rv01_a_file_cannot_be_held_across_a_multishot_operation() {
    let leaky = "def leaky(cap: Cap[FS]) : Unit ! <IO, Choice> =
  let h = openFile(\"a.txt\", cap) in
  let c = do Choice.pick Cons(1, Cons(2, Nil)) in
  closeFile(h)";
    let ds = with_example(4, &[6], leaky);
    let [d] = &ds[..] else { panic!("{ds:#?}") };
    assert_eq!(d.code().as_str(), "E-305");
    assert!(d.msg().contains("`h`") && d.msg().contains("Choice"), "{d}");
    let src = format!("{}\n{leaky}", example(4));
    let at = &src[d.span().start()..];
    assert!(at.starts_with("do Choice.pick"), "{at}");
    assert!(with_example(4, &[6], "").is_empty());
}

/// F-01 and RV-02: `bad` of E.5 and its variant with a function value are E-307; a clause may capture a
/// reference, which is unrestricted.
#[test]
fn f01_rv02_a_clause_and_a_function_value_capture_no_file() {
    let bad = "def bad(cap: Cap[FS]) : Int ! <IO, ST> =
  let h = openFile(\"a.txt\", cap) in
  let c = new(0) in
  handle prog() with handler Counter {
    | return(x) => x
    | tick(u, k) => closeFile(h); resume k(())
    | read(u, k) => resume k(get(c))
  }";
    let closure = "def g(cap: Cap[FS]) : Unit ! <IO> =
  let h = openFile(\"a.txt\", cap) in
  let f = fn(u: Unit) : Unit ! <IO> => closeFile(h) in f(()); f(())";
    for (src, needs) in [(bad, &[2][..]), (closure, &[])] {
        let ds = with_example(5, needs, src);
        let [d] = &ds[..] else { panic!("{ds:#?}") };
        assert_eq!(d.code().as_str(), "E-307");
        assert!(d.msg().contains("`h`"), "{d}");
    }
    assert!(with_example(2, &[], "").is_empty());
}

/// RV-03: the variants of E.3 are rejected and no accepted program of E.3 writes a multiplicity.
#[test]
fn rv03_a_file_is_used_once_with_no_annotation() {
    let mut got: Vec<String> = Vec::new();
    for (name, src) in programs("examples") {
        if name.starts_with("e03-rejected") {
            got.push(codes(&[&src]).join(" "));
        }
    }
    assert_eq!(got, ["E-301", "E-306", "E-308", "E-308", "E-301"]);
    let accepted = example(3);
    assert_eq!(codes(&[&accepted]), NONE);
    for written in [":0", ":1", ":w", "-0->", "-1->", "-w->"] {
        let mut code = accepted.lines().filter(|l| !l.starts_with("--"));
        assert!(!code.any(|l| l.contains(written)), "{written}");
    }
}

/// RV-04: what a pattern binds has the multiplicity that its type allows.
#[test]
fn rv04_patterns_bind_at_the_ceiling() {
    let sum = "def f(p: (Int, Int)) : Int = match p with | (x, y) => x + x end";
    assert_eq!(codes(&[sum]), NONE);
    // `copyFile` of E.3 gets a string and a file from a pair. The string may be used again.
    let twice = |second: &str| {
        format!(
            "def f(cap: Cap[FS]) : Int ! <IO> =
               let (s, h) = readFile(openFile(\"in.txt\", cap)) in
               closeFile(h); {second}; strLen(s) + strLen(s)"
        )
    };
    assert_eq!(codes(&[&twice("()")]), NONE);
    assert_eq!(codes(&[&twice("closeFile(h)")]), ["E-301"]);
}

/// RV-07: a binding that nothing uses is not erased, so its right-hand side may have effects.
#[test]
fn rv07_a_multiplicity_is_never_inferred_as_zero() {
    let src = "effect Counter { tick : Unit -> Unit }
def f() : Int ! <Counter> = let _ = do Counter.tick () in 1
def g() : Int ! <Counter> = let unused = do Counter.tick () in 1
def h(unused: Int) : Int = (fn(alsoUnused: Int) => 1)(2)
def main() : Unit = ()";
    assert_eq!(codes(&[src]), NONE);
    let e = verai_elab::program("", &[src]).expect("it elaborates");
    for d in &e.program.defs {
        let text = print::def(d);
        assert!(!text.contains(":0 "), "{text}");
    }
    // Only a program that says so erases a binding, and then the row counts.
    let erased = src.replace("let _ =", "let _:0 =");
    assert_eq!(codes(&[&erased]), ["E-309"]);
}
