//! The command line: what each command writes, and its exit status (0 accepted, 1 rejected, 2 not decided).

mod common;

use common::repo;
use std::process::{Command, Output};

fn aurac(args: &[&str]) -> (i32, String, String) {
    let Output {
        status,
        stdout,
        stderr,
    } = Command::new(env!("CARGO_BIN_EXE_aurac"))
        .args(args)
        .current_dir(repo("."))
        .output()
        .expect("aurac runs");
    let text = |b: Vec<u8>| String::from_utf8_lossy(&b).replace("\r\n", "\n");
    (status.code().unwrap_or(-1), text(stdout), text(stderr))
}

const THEME: &str = "testsuite/aura/examples/e00.aura";

#[test]
fn an_accepted_program_gives_0_and_says_what_was_not_checked() {
    let (status, out, err) = aurac(&["check", THEME, "testsuite/aura/examples/e04.aura"]);
    assert_eq!((status, err.as_str()), (0, ""));
    assert!(out.contains("Not checked yet: "), "{out}");
}

#[test]
fn a_rejected_program_gives_1_and_its_place() {
    let file = "testsuite/aura/golden/UI-603/event-in-a-send.aura";
    let (status, out, err) = aurac(&["check", file]);
    assert_eq!((status, out.as_str()), (1, ""));
    assert!(
        err.starts_with(&format!("{file}:17:37: error UI-603: ")),
        "{err}"
    );
    assert!(err.ends_with("aurac: rejected, with 1 error\n"), "{err}");
}

#[test]
fn what_cannot_be_decided_gives_2() {
    for args in [
        &["check", THEME, "--profile", "e"][..],
        &["check", THEME, "--profile", "x"],
        &["check"],
        &["check", "no-such-file.aura"],
        &["check", THEME, "--fast"],
        &["build", THEME],
        &["frobnicate"],
        &["fmt"],
        &["doc-check", "no-such-directory"],
        &[],
    ] {
        let (status, out, err) = aurac(args);
        assert_eq!((status, out.as_str()), (2, ""), "{args:?}: {err}");
        assert!(err.starts_with("aurac: "), "{args:?}: {err}");
    }
}

#[test]
fn doc_check_and_fmt_succeed() {
    let (status, out, err) = aurac(&["doc-check"]);
    assert_eq!((status, err.as_str()), (0, ""), "{out}");
    let (status, out, _) = aurac(&["fmt", THEME]);
    assert_eq!(status, 0);
    assert!(out.starts_with("theme Light {"), "{out}");
    let file = "testsuite/aura/golden/UI-720/more.aura";
    let (status, _, err) = aurac(&["fmt", file]);
    let said = "aurac: `fmt` does not keep comments yet: 3 comments left out\n";
    assert_eq!((status, err.as_str()), (0, said));
}
