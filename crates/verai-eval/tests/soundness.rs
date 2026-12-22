//! The programs of testsuite/soundness/ (SOUNDNESS.md) and those of F-04. Each header says what the
//! checker must say of the program, and what the machine does with it if it runs all the same.

mod common;

use common::{eval, read};
use verai_elab::Problem;

/// Checks the program at `path`, runs its `run` whatever the verdict, and compares both with its header.
fn is_as_it_says(path: &str) {
    let src = read(path);
    let header = |key: &str| {
        let line = src.lines().find_map(|l| l.strip_prefix(key));
        line.unwrap_or_else(|| panic!("{path}: no `{key}`"))
    };
    let verdict = match verai_elab::check("", &[&src, "def main() : Unit = ()"]) {
        Ok(_) => vec!["none".to_string()],
        Err(ps) => {
            let code = |p: &Problem| match p {
                Problem::Diag(d) => d.code().to_string(),
                Problem::NotYet { msg, .. } => msg.clone(),
            };
            ps.iter().map(code).collect()
        }
    };
    assert_eq!(verdict, [header("-- EXPECTED: ")], "{path}");
    let end = eval(&[&src], "run");
    let end = end.split_once(": ").map_or(end.as_str(), |(code, _)| code);
    assert_eq!(end, header("-- UNCHECKED: "), "{path}");
}

#[test]
fn s09_an_erased_let_spends_no_resource() {
    is_as_it_says("testsuite/soundness/s09-erased-let.verai");
}

#[test]
fn f04_variables_and_lets() {
    for name in [
        "erased-variable",
        "over-use",
        "let-one",
        "let-many",
        "accepted",
    ] {
        is_as_it_says(&format!("testsuite/audit/f04-{name}.verai"));
    }
}
