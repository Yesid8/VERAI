//! The programs of testsuite/soundness/ (SOUNDNESS.md) and those of F-04. Each header says what the
//! checker must say of the program, and what the machine does with it if it runs all the same.

mod common;

use common::{eval, read};
use verai_elab::Problem;

/// Checks the program at `path`, runs its `run` whatever the verdict, and compares both with its header.
fn is_as_it_says(path: &str) {
    let src = read(path);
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
    assert_eq!(verdict, [header(path, &src, "-- EXPECTED: ")], "{path}");
    ends_as_it_says(path);
}

/// What the header of the program at `path` says after `key`.
fn header<'a>(path: &str, src: &'a str, key: &str) -> &'a str {
    let line = src.lines().find_map(|l| l.strip_prefix(key));
    line.unwrap_or_else(|| panic!("{path}: no `{key}`"))
}

/// Runs `run` of the program at `path` without checking it, and compares the end with its header.
fn ends_as_it_says(path: &str) {
    let src = read(path);
    let end = eval(&[&src], "run");
    let end = end.split_once(": ").map_or(end.as_str(), |(code, _)| code);
    assert_eq!(end, header(path, &src, "-- UNCHECKED: "), "{path}");
}

#[test]
fn s09_an_erased_let_spends_no_resource() {
    is_as_it_says("testsuite/soundness/s09-erased-let.verai");
}

/// A program whose verdict needs refinements: the header has it, and nothing gives it before stage 3.
fn waits_for_stage_3(path: &str) {
    let src = read(path);
    assert_eq!(header(path, &src, "-- STAGE: "), "3", "{path}");
    header(path, &src, "-- EXPECTED: ");
    ends_as_it_says(path);
}

#[test]
fn s17_what_proves_that_a_function_ends_may_not_unfold_it() {
    waits_for_stage_3("testsuite/soundness/s17-unfold-cycle.verai");
}

#[test]
fn s18_unfold_takes_only_arguments_of_the_parameter_types() {
    waits_for_stage_3("testsuite/soundness/s18-unfold-constructor.verai");
    waits_for_stage_3("testsuite/soundness/s18-unfold-list.verai");
}

#[test]
fn s28_a_definition_is_not_a_symbol_of_the_logic() {
    waits_for_stage_3("testsuite/soundness/s28-symbol-of-an-operator.verai");
    waits_for_stage_3("testsuite/soundness/s28-symbol-of-a-tester.verai");
}

#[test]
fn s29_the_name_in_an_exact_result_is_new() {
    waits_for_stage_3("testsuite/soundness/s29-exact-result.verai");
}

#[test]
fn s30_a_context_keeps_its_hypotheses() {
    waits_for_stage_3("testsuite/soundness/s30-hypotheses.verai");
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
