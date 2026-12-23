//! The evidence that the checker is right (H.8): PT-1, PT-2, PT-4 and DT-2, on programs that nobody
//! wrote. The regressions RV-05, RV-10 and RV-18 are here too.
//!
//! `VERAI_EVIDENCE=n` runs every random test n times longer, on programs that the usual run does not
//! see. `tools/rules_off.py` switches off the rules of the checker one at a time and looks at which of
//! these tests fail: a rule that can be off without any failure is a rule that nothing tests.

mod generate;
mod mutate;
mod names;
mod random;
mod slow;
mod small;

use generate::PROLOGUE;
use mutate::{DOUBLE, Mutator};
use random::Random;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use verai_core::{Id, Program, print};
use verai_elab::Problem;
use verai_eval::{
    Host, HostAction, Machine, Outcome, PrimResult, Rehearsal, Store, Suspended, Tags, Value,
};
use verai_syntax::Diag;
use verai_types::{Checked, check_program};

/// What a test counts, by name.
type Tally = BTreeMap<String, usize>;

fn count(t: &mut Tally, what: &str) {
    *t.entry(what.into()).or_insert(0) += 1;
}

/// A stack on which every pass can run, so that none makes a thread of its own.
const BIG: usize = verai_types::STACK_SIZE + (64 << 20);

/// Runs `one` for the numbers below `n`, times `VERAI_EVIDENCE`, and adds up what it counts.
fn each(n: u64, one: impl Fn(u64, &mut Tally) + Sync) -> Tally {
    let longer = std::env::var("VERAI_EVIDENCE").map_or(1, |n| n.parse().expect("a number"));
    let (next, n) = (AtomicU64::new(0), n * longer);
    let work = || {
        let mut t = Tally::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= n {
                return t;
            }
            one(i, &mut t);
        }
    };
    std::thread::scope(|s| {
        let threads = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(4);
        let all: Vec<_> = (0..threads)
            .map(|_| s.spawn(|| verai_syntax::on_stack(BIG, work)))
            .collect();
        let mut sum = Tally::new();
        for t in all {
            match t.join() {
                Ok(t) => t
                    .into_iter()
                    .for_each(|(k, n)| *sum.entry(k).or_insert(0) += n),
                Err(e) => std::panic::resume_unwind(e),
            }
        }
        sum
    })
}

/// Fails unless each thing was counted as often as it must, times `VERAI_EVIDENCE`.
fn at_least(t: &Tally, wanted: &[(&str, usize)]) {
    println!("{t:#?}");
    for (what, n) in wanted {
        let got = t.get(*what).copied().unwrap_or(0);
        assert!(
            got >= *n,
            "`{what}` was counted {got} times, and {n} are needed"
        );
    }
}

/// The core of the program number `i`, or why the elaborator rejects it.
fn elaborated(i: u64) -> (generate::Generated, Result<Program, String>) {
    let g = generate::program(i, 8);
    let core = match verai_elab::program("", &[&g.text]) {
        Ok(e) => Ok(e.program),
        Err(ps) => Err(match &ps[0] {
            Problem::Diag(d) => d.to_string(),
            Problem::NotYet { msg, .. } => msg.clone(),
        }),
    };
    (g, core)
}

/// The number of the first definition that is not of the prologue.
fn first(p: &Program) -> usize {
    p.defs
        .iter()
        .position(|d| d.id.as_str() == "f0")
        .expect("f0")
}

fn show(ds: &[Diag]) -> String {
    ds.iter().map(|d| format!("{d}\n")).collect()
}

/// A host that declares the primitives that a change to a program added, which nothing calls.
struct Idle(String);

impl Host for Idle {
    fn prelude_extension(&self) -> &str {
        &self.0
    }

    fn prim(&mut self, id: &Id, _: &[Value], _: &mut Store, _: &mut Tags) -> PrimResult {
        panic!("`{id}` is called")
    }

    fn handle(&mut self, e: &Id, _: &Id, _: Value, _: Suspended, _: &mut Tags) -> HostAction {
        panic!("`{e}` has no handler")
    }
}

/// Runs `main` of `p` for a number of steps, and says how it ended.
fn run(p: &Program, digest: u64) -> String {
    let added = p.prims.iter().filter(|q| q.id.as_str().starts_with("prim"));
    let added = added.map(|q| format!("primitive {}() : Unit\n", q.id));
    let (mut host, mut world) = (Idle(added.collect()), Rehearsal::default());
    let mut m = Machine::new(p, digest, &mut host, &mut world).expect("the program was changed");
    m.steps(20_000);
    m.limit(64 << 20);
    match m.main().expect("a program with `main`") {
        Outcome::Done(_) => "ends".into(),
        Outcome::Trap(d) => format!("trap {}", d.code()),
        Outcome::Stuck { msg, .. } => format!("stuck: {msg}"),
        Outcome::Exhausted { .. } => "is stopped".into(),
        Outcome::Parked(_) => "parked".into(),
    }
}

/// PT-2 and PT-4 on a program that the checker accepts: it does not get stuck, and does not use a
/// once-only value twice. Division by zero is an error of the contracts, which are not checked yet.
fn runs_well(p: &Program, checked: &Checked, name: &str, t: &mut Tally) {
    let end = run(p, checked.digest);
    assert!(
        ["ends", "is stopped", "trap E-901", "trap E-904"].contains(&end.as_str()),
        "COUNTEREXAMPLE, {name}: an accepted program ends with {end}\n{}",
        print::program(p)
    );
    count(t, &end);
}

/// DT-2 on one program: the two checkers give the same verdict.
fn same_verdict(p: &Program, name: &str, t: &mut Tally) -> Option<Checked> {
    let (fast, slow) = (check_program(p), slow::check(p));
    match (fast, slow) {
        (Ok(c), Ok(())) => {
            count(t, "accepted by both");
            Some(c)
        }
        (Err(ds), Err(why)) => {
            count(t, "rejected by both");
            count(t, &format!("rejected with {}", why.code));
            if !ds.iter().any(|d| d.code().as_str() == why.code) {
                count(t, "rejected with different codes");
            }
            None
        }
        (Ok(_), Err(why)) => {
            let what = format!("only the slow one rejects: {} {}", why.code, why.why);
            differ(p, name, &what, t);
            None
        }
        (Err(ds), Ok(())) => {
            differ(
                p,
                name,
                &format!("only the slow one accepts: {}", show(&ds)),
                t,
            );
            None
        }
    }
}

/// A disagreement. `VERAI_KEEP_GOING` counts them all instead of stopping at the first.
fn differ(p: &Program, name: &str, what: &str, t: &mut Tally) {
    assert!(
        std::env::var_os("VERAI_KEEP_GOING").is_some(),
        "DT-2, {name}: {what}\n{}",
        print::program(p)
    );
    println!("==== {name}: {}", what.replace('\n', " "));
    count(t, "DISAGREE");
}

/// PT-1, PT-2 and PT-4 on programs written by the generator, and how many of them use each construct.
#[test]
fn pt1_pt2_pt4_generated_programs() {
    let t = each(600, |i, t| {
        let g = generate::program(i, 8);
        let accepted = match verai_elab::check("", &[&g.text]) {
            Ok(a) => a,
            Err(ps) => {
                for p in &ps {
                    let Problem::Diag(d) = p else { continue };
                    // PT-1
                    assert!(d.code().as_str() != "E-903", "program {i}: {d}\n{}", g.text);
                    count(t, &format!("rejected with {}", d.code()));
                    if std::env::var("SHOW").is_ok_and(|c| c == d.code().as_str()) {
                        let at = d.span().start();
                        let (before, after) = g.text.split_at(at);
                        println!(
                            "---- program {i}: {d}\n{} >>> {after}",
                            &before[PROLOGUE.len()..]
                        );
                    }
                }
                return;
            }
        };
        count(t, "accepted");
        g.uses.iter().for_each(|u| count(t, u));
        runs_well(
            &accepted.program,
            &accepted.checked,
            &format!("program {i}"),
            t,
        );
    });
    // About two thirds of what the usual run counts.
    at_least(
        &t,
        &[
            ("accepted", 480),
            ("ends", 400),
            ("a binding of multiplicity 0", 280),
            ("a branch", 330),
            ("a call of a definition with a row variable", 20),
            ("a call of a function value", 60),
            ("a call of a generated definition", 100),
            ("a clause that ends with a resumption", 130),
            ("a clause that goes on after a resumption", 80),
            ("a clause that keeps its continuation for later", 80),
            ("a clause that may drop its continuation", 70),
            ("a continuation resumed twice", 60),
            ("a continuation that is moved", 50),
            ("a file", 170),
            ("a file that is used", 30),
            ("a function value", 260),
            ("a handler in a variable", 90),
            ("a handler whose answer is a function", 50),
            ("a match on an affine value", 170),
            ("a multishot handler", 130),
            ("a multishot operation", 40),
            (
                "a multishot operation with a once-only variable in scope",
                20,
            ),
            ("a multishot row variable", 60),
            ("a one-shot handler", 190),
            ("a one-shot operation", 70),
            ("a one-shot row variable", 80),
            ("a reference", 100),
            ("a resumption of a one-shot continuation", 6),
            ("a written multiplicity 1", 90),
            ("an argument of multiplicity 0", 100),
            (
                "an erased call of a total definition that matches on an affine type",
                50,
            ),
            ("an erased computation with parts", 50),
            ("an instance that refines the type of its argument", 20),
            ("an instantiation", 120),
            ("main allocates and does input or output", 180),
        ],
    );
}

/// PT-4 and RV-05: an accepted program changed so that it uses a once-only value twice is rejected.
/// That the changes do what they say is seen by running some of the results: they trap.
#[test]
fn pt4_rv05_double_uses_are_rejected() {
    let t = each(300, |i, t| {
        let Ok(p) = elaborated(i).1 else { return };
        if check_program(&p).is_err() {
            return;
        }
        for (n, (what, code)) in DOUBLE.iter().enumerate() {
            let mut q = p.clone();
            let mut r = Random::new(i);
            let mut m = Mutator {
                r: &mut r,
                fresh: 0,
            };
            if !m.double(&mut q, first(&p), n) {
                return;
            }
            let name = format!("program {i}, change `{what}`");
            let Err(ds) = check_program(&q) else {
                panic!("COUNTEREXAMPLE, {name}: accepted\n{}", print::program(&q))
            };
            assert!(
                ds.iter().any(|d| d.code().as_str() == *code),
                "{name}: {code} was expected\n{}\n{}",
                show(&ds),
                print::program(&q)
            );
            assert!(same_verdict(&q, &name, &mut Tally::new()).is_none());
            count(t, what);
            if run(&q, q.digest()) == "trap E-902" {
                count(t, &format!("{what}: it traps"));
            }
        }
    });
    let traps: Vec<String> = DOUBLE
        .iter()
        .map(|(w, _)| format!("{w}: it traps"))
        .collect();
    let wanted = DOUBLE.iter().map(|(w, _)| (*w, 100));
    let wanted: Vec<_> = wanted
        .chain(traps.iter().map(|w| (w.as_str(), 5)))
        .collect();
    at_least(&t, &wanted);
}

/// DT-2, on every program of a small language up to a size.
#[test]
fn dt2_every_small_term() {
    let bodies = small::bodies();
    let n = u64::try_from(bodies.len()).expect("a number");
    let t = each(n, |i, t| {
        let Some(b) = usize::try_from(i).ok().and_then(|i| bodies.get(i)) else {
            return;
        };
        let (p, name) = (small::program(b), format!("term {i}"));
        if let Some(c) = same_verdict(&p, &name, t) {
            runs_well(&p, &c, &name, t);
        }
    });
    println!("{n} terms");
    at_least(
        &t,
        &[("accepted by both", 1000), ("rejected by both", 1000)],
    );
}

/// Definitions whose types speak of variables, where a type is compared as it is (C.6): with a name that
/// is taken for another one, two of them are equal that are not.
const DEPENDENT: &str = "
effect Ask { ask : Unit -> Int }
type Box a = Box(a)
def main() : Unit = ()
def made(u: Unit) : (y: Int, z: Int) -> Hnd(Ask, Ref {v: Int | v > y}, Ref {v: Int | v > y}, <>) =
  fn(a: Int, b: Int) => handler Ask { | return(x) => x | ask(q, k) => resume k(0) }
def cast(y: Int, r: Ref {v: Int | v > y}) : (z: Int) -> Ref {v: Int | v > y} = fn(a: Int) => r
def twice(y: Int, r: Ref {v: Int | v > y}) : (z: Int) -> (j: Int) -> Ref {v: Int | v > y} =
  fn(a: Int) => fn(b: Int) => r
def taken(y: Int, z: Int, f: (n: Int, r: Ref {v: Int | v > n}) -> Ref {v: Int | v > n}, r: Ref {v: Int | v > y})
  : Ref {v: Int | v > y} = f(y, r)
def passed(y: Int, z: Int, b: Box {v: Int | v = y}) : (n: Int, c: Box {v: Int | v = n}) -> Box {v: Int | v = n} =
  let g: (n: Int, c: Box {v: Int | v = n}) -> Box {v: Int | v = n} = fn(m: Int, c: Box {v: Int | v = m}) => c in
  match b with | Box(x) => g end
def bound(n: Int, m: Int) : (List {v: Int | v < n}, Int) =
  let xs: List {v: Int | v < n} = Nil in
  let ys: List {j: Int | j < n} = match xs with | Nil => xs | Cons(h, t) => t end in (ys, m)
";

/// DT-2 on names: a name changed to `_`, to none or to another one in scope (S-20).
#[test]
fn dt2_changed_names() {
    let e = verai_elab::program("", &[DEPENDENT]).unwrap_or_else(|ps| panic!("{ps:#?}"));
    let from = e.program.defs.iter().position(|d| d.id.as_str() == "made");
    let from = from.expect("made");
    let t = each(20_000, |i, t| {
        let mut p = e.program.clone();
        // One definition at a time, so that the others do not hide a verdict.
        let one = from + usize::try_from(i).expect("small") % (p.defs.len() - from);
        let mut d = p.defs.swap_remove(one);
        if d.id.as_str() != "passed" && i % 3 != 0 {
            mutate::unname(&mut d, i % 3 == 1);
        }
        p.defs.truncate(from);
        p.defs.push(d);
        let mut r = Random::new(i);
        let mut m = Mutator {
            r: &mut r,
            fresh: 0,
        };
        for _ in 0..1 + i % 2 {
            m.rename(&mut p, from);
        }
        same_verdict(&p, &format!("names {i}"), t);
    });
    at_least(
        &t,
        &[("accepted by both", 2000), ("rejected by both", 2000)],
    );
}

/// DT-2 on names in types: the two checkers agree, and neither verdict changes when each binder gets a name
/// of its own. A program that repeats a name where C.1 does not allow it (E-203), or that mentions `_`
/// (E-501), is rejected for it, whatever the other one gives.
#[test]
fn dt2_names_in_types() {
    let base = names::Base::new();
    let t = each(10_000, |i, t| {
        let Some((p, q)) = base.program(i) else {
            count(t, "too large");
            return;
        };
        let name = format!("names in types {i}");
        let found = check_program(&p);
        let names = |ds: &Vec<Diag>| ["E-203", "E-501"].contains(&ds[0].code().as_str());
        let repeats = found.as_ref().is_err_and(names);
        same_verdict(&p, &name, t);
        let unique = same_verdict(&q, &format!("{name}, renamed"), t);
        assert!(
            repeats || found.is_ok() == unique.is_some(),
            "{name}: the verdict depends on a name\n{}\n{}",
            print::program(&p),
            print::program(&q)
        );
    });
    at_least(
        &t,
        &[("accepted by both", 10_000), ("rejected by both", 2000)],
    );
}

/// DT-2, PT-2 and PT-4 on core programs changed at random. RV-18.
#[test]
fn dt2_rv18_random_changes() {
    let t = each(400, |i, t| {
        let Ok(p) = elaborated(i).1 else { return };
        let from = first(&p);
        if let Some(c) = same_verdict(&p, &format!("program {i}"), t) {
            runs_well(&p, &c, &format!("program {i}"), t);
        }
        let mut r = Random::new(i);
        for n in 0..8 {
            let mut q = p.clone();
            let mut m = Mutator {
                r: &mut r,
                fresh: 0,
            };
            for _ in 0..1 + n / 4 {
                m.program(&mut q, from);
            }
            if q == p {
                continue;
            }
            count(t, "changed programs");
            let name = format!("program {i}, change {n}");
            if let Some(c) = same_verdict(&q, &name, t) {
                count(t, "changed programs that are accepted");
                runs_well(&q, &c, &name, t);
            }
        }
    });
    at_least(
        &t,
        &[
            ("changed programs", 2000),
            ("changed programs that are accepted", 200),
        ],
    );
}
