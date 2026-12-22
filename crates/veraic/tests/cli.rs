//! `veraic parse` and `veraic fmt` from the command line: what they print, and the exit status
//! (0 success, 1 the program has an error, 2 the command is used wrongly).

use std::path::PathBuf;
use std::process::{Command, Output};

fn veraic(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_veraic"))
        .args(args)
        .output()
        .expect("cannot run veraic")
}

/// A file with `text` in the test directory of cargo.
fn file(name: &str, text: &str) -> String {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, text).expect("cannot write a test file");
    path.to_string_lossy().into_owned()
}

fn code(o: &Output) -> i32 {
    o.status.code().expect("an exit status")
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n")
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn parse_says_nothing_about_a_program_that_parses() {
    let f = file("good.verai", "def f(x: Int) : Int = x + 1\n");
    let o = veraic(&["parse", &f]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(o.stdout.is_empty() && o.stderr.is_empty());
}

#[test]
fn a_syntax_error_is_a_diagnostic_with_its_code_and_position() {
    let f = file("bad.verai", "def f() : Int = 1\n\ndef g() : Int = (1 +)\n");
    let o = veraic(&["parse", &f]);
    assert_eq!(code(&o), 1);
    let err = stderr(&o);
    assert!(
        err.starts_with(&format!("{f}:3:21: error E-103: expected an expression")),
        "{err}"
    );
    let fmt = veraic(&["fmt", &f]);
    assert_eq!(code(&fmt), 1);
    assert!(fmt.stdout.is_empty());
}

#[test]
fn a_lexical_error_and_a_note() {
    let f = file("lexical.verai", "def f() : Int = 1 $ 2\n");
    let o = veraic(&["parse", &f]);
    assert_eq!(code(&o), 1);
    assert!(stderr(&o).contains(":1:19: error E-101"), "{}", stderr(&o));
    let f = file("unclosed.verai", "def f() : Int = g(1, 2\n");
    let o = veraic(&["parse", &f]);
    assert_eq!(code(&o), 1);
    let err = stderr(&o);
    assert!(err.contains(":1:18: error E-104: unclosed `(`"), "{err}");
    assert!(err.contains("\n  note: "), "{err}");
}

#[test]
fn fmt_writes_the_formatted_program_and_keeps_comments() {
    let f = file(
        "messy.verai",
        "-- a comment\ndef  f(x:Int):Int=let y=x in   y+1 -- the end\n",
    );
    let o = veraic(&["fmt", &f]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(
        stdout(&o),
        "-- a comment\ndef f(x: Int) : Int =\n  let y = x in\n  y + 1 -- the end\n"
    );
    // The file itself is not changed.
    assert!(
        std::fs::read_to_string(&f)
            .expect("the file")
            .contains("def  f")
    );
}

#[test]
fn wrong_usage_exits_with_2() {
    let f = file("usage.verai", "def f() : Int = 1\n");
    for args in [
        vec![],
        vec!["parse"],
        vec!["parse", f.as_str(), f.as_str()],
        vec!["frobnicate", f.as_str()],
        vec!["check"],
        vec!["check", "--fast", f.as_str()],
        vec!["check", "no-such-file.verai"],
        vec!["vc", f.as_str()],
        vec!["parse", "no-such-file.verai"],
    ] {
        let o = veraic(&args);
        assert_eq!(code(&o), 2, "{args:?}: {}", stderr(&o));
        assert!(stderr(&o).contains("usage: veraic"), "{args:?}");
    }
    let help = veraic(&["--help"]);
    assert_eq!(code(&help), 0);
    assert!(stdout(&help).starts_with("usage: veraic parse FILE"));
}

#[test]
fn every_example_of_appendix_e_parses_from_the_command_line() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    for n in 1..=10 {
        let path = root.join(format!("testsuite/examples/e{n:02}.verai"));
        let o = veraic(&["parse", &path.to_string_lossy()]);
        assert_eq!(code(&o), 0, "E.{n}: {}", stderr(&o));
    }
}
