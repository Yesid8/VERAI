//! What the tests of the machine share.
#![allow(dead_code)]

use verai_core::Program;
use verai_eval::{Machine, NoHost, Outcome, Rehearsal, Value};

/// The text of a file of the repository.
pub fn read(rel: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {rel}: {e}"))
}

/// Example `n` of Appendix E.
pub fn example(n: usize) -> String {
    read(&format!("testsuite/examples/e{n:02}.verai"))
}

pub fn core(files: &[&str]) -> Program {
    let e = verai_elab::program("", files).unwrap_or_else(|ps| panic!("{ps:#?}"));
    e.program
}

/// Calls `def` with `args` in `world`.
pub fn call_in(world: &mut Rehearsal, files: &[&str], def: &str, args: Vec<Value>) -> Outcome {
    let p = core(files);
    let mut host = NoHost;
    let mut m = Machine::new(&p, p.digest(), &mut host, world).expect("the program was changed");
    m.call(def, args)
}

/// What calling `def` with `()` gives, written as the language writes it; a run that does not end
/// with a value is `E-xxx: ...` or `stuck: ...`.
pub fn eval(files: &[&str], def: &str) -> String {
    show(call_in(
        &mut Rehearsal::default(),
        files,
        def,
        vec![Value::Unit],
    ))
}

pub fn show(o: Outcome) -> String {
    match o {
        Outcome::Done(v) => v.show(64),
        Outcome::Trap(d) => format!("{}: {}", d.code(), d.msg()),
        Outcome::Stuck { msg, .. } => format!("stuck: {msg}"),
        Outcome::Exhausted { msg, .. } => format!("exhausted: {msg}"),
        Outcome::Parked(_) => "parked".into(),
    }
}

/// Runs `main` in `world`.
pub fn main_in(world: &mut Rehearsal, files: &[&str]) -> Result<Outcome, verai_syntax::Diag> {
    let p = core(files);
    let mut host = NoHost;
    Machine::new(&p, p.digest(), &mut host, world)?.main()
}
