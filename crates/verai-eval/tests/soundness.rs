//! The programs of testsuite/soundness/ (SOUNDNESS.md) and those of F-04. Each header says what the
//! checker must say of the program, and what the machine does with it if it runs unchecked. The first
//! is checked from issue #54 on, which brings the count of uses; until then only the second is.

mod common;

use common::{eval, read};

/// Runs `run` of the program at `path` and compares the end with its header.
fn runs_as_it_says(path: &str) {
    let src = read(path);
    let header = |key: &str| {
        let line = src.lines().find_map(|l| l.strip_prefix(key));
        line.unwrap_or_else(|| panic!("{path}: no `{key}`"))
    };
    assert!(!header("-- EXPECTED: ").is_empty(), "{path}");
    let end = eval(&[&src], "run");
    let end = end.split_once(": ").map_or(end.as_str(), |(code, _)| code);
    assert_eq!(end, header("-- UNCHECKED: "), "{path}");
}

#[test]
fn s09_an_erased_let_spends_no_resource() {
    runs_as_it_says("testsuite/soundness/s09-erased-let.verai");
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
        runs_as_it_says(&format!("testsuite/audit/f04-{name}.verai"));
    }
}
