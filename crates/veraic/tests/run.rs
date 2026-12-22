//! `veraic check` and `veraic run --unchecked` from the command line, and the golden programs of testsuite/golden/run/:
//! each NAME.verai with what it writes and its exit status in NAME.out. `UPDATE_GOLDEN=1` writes the
//! .out files again; the difference is then read by a person before it is committed.

use std::path::PathBuf;
use std::process::{Command, Output};

fn testsuite(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testsuite")
        .join(rel)
}

/// Runs veraic in the directory `dir` of the test suite.
fn veraic(dir: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_veraic"))
        .args(args)
        .current_dir(testsuite(dir))
        .output()
        .expect("cannot run veraic")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

#[test]
fn the_golden_programs_write_what_they_must() {
    let dir = testsuite("golden/run");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .expect("cannot list golden/run")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(".verai").map(String::from))
        .collect();
    names.sort();
    assert!(names.len() >= 9, "{names:?}");
    for name in names {
        let o = veraic(
            "golden/run",
            &["run", "--unchecked", &format!("{name}.verai")],
        );
        let got = format!(
            "{}--- standard error\n{}--- exit status {}\n",
            text(&o.stdout),
            text(&o.stderr),
            o.status.code().expect("an exit status")
        );
        let path = dir.join(format!("{name}.out"));
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            std::fs::write(&path, &got).expect("cannot write a golden file");
        }
        let want = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(got, text(&want), "{name}");
    }
}

#[test]
fn e10_prints_its_line() {
    let args = ["run", "--unchecked", "e02.verai", "e10.verai"];
    let o = veraic("examples", &args);
    assert_eq!(text(&o.stdout), "ticks: 2\n");
    assert_eq!((text(&o.stderr).as_str(), o.status.code()), ("", Some(0)));
}

#[test]
fn an_error_is_shown_in_its_own_file() {
    // E.10 without E.2, after another file.
    let o = veraic(
        "examples",
        &["run", "--unchecked", "e01.verai", "e10.verai"],
    );
    let err = text(&o.stderr);
    assert!(err.starts_with("e10.verai:2:11: error E-201: "), "{err}");
    assert_eq!(o.status.code(), Some(1));
    // A program without `main` cannot be started.
    let o = veraic("examples", &["run", "--unchecked", "e02.verai"]);
    let err = text(&o.stderr);
    assert!(err.starts_with("e02.verai:1:1: error E-209: "), "{err}");
    assert_eq!(o.status.code(), Some(1));
}

#[test]
fn what_run_cannot_do_yet_and_wrong_usage_exit_with_2() {
    for (args, why) in [
        (vec!["run", "e10.verai"], "comes with a later stage"),
        (vec!["run"], "needs a file"),
        (vec!["run", "--unchecked"], "needs a file"),
        (
            vec!["run", "--fast", "e10.verai"],
            "unknown option `--fast`",
        ),
        (
            vec!["run", "--unchecked", "no-such-file.verai"],
            "cannot read",
        ),
    ] {
        let o = veraic("examples", &args);
        let err = text(&o.stderr);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {err}");
        assert!(err.contains(why), "{args:?}: {err}");
    }
}

/// `veraic check` writes nothing when it accepts a program without warnings, and does not run it.
#[test]
fn check_gives_the_verdict_and_does_not_run() {
    let o = veraic("examples", &["check", "e02.verai", "e10.verai"]);
    let said = (text(&o.stdout), text(&o.stderr), o.status.code());
    assert_eq!(said, (String::new(), String::new(), Some(0)));

    let o = veraic("golden/run", &["check", "twice.verai"]);
    let err = text(&o.stderr);
    assert!(err.starts_with("twice.verai:10:18: error E-301: "), "{err}");
    assert_eq!((text(&o.stdout).as_str(), o.status.code()), ("", Some(1)));
}

/// A warning is written, and the program is accepted.
#[test]
fn a_warning_does_not_change_the_exit_status() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let main = dir.join("empty-main.verai");
    std::fs::write(&main, "def main() : Unit = ()\n").expect("cannot write a file");
    let main = main.to_str().expect("a path in UTF-8");
    for command in [&["check"][..], &["run", "--unchecked"]] {
        let o = veraic(
            "golden/W-310",
            &[command, &["parameter.verai", main]].concat(),
        );
        let err = text(&o.stderr);
        assert!(err.contains(": warning W-310: "), "{err}");
        assert_eq!(o.status.code(), Some(0), "{err}");
    }
}

/// A type a thousand and more levels deep needs more stack than the system gives to a program, even to drop
/// it. Found by the audit AT-1, round 2.
#[test]
fn a_long_chain_of_aliases_does_not_exhaust_the_stack() {
    let n = 2000;
    let mut src = "alias A0 = Int\n".to_string();
    for i in 1..=n {
        src += &format!("alias A{i} = (x: Int) -> A{}\n", i - 1);
    }
    src += &format!("def f(x: A{n}) : A{n} = x\ndef main() : Unit = ()\n");
    let file = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("aliases.verai");
    std::fs::write(&file, src).expect("cannot write a file");
    let o = veraic(
        "examples",
        &["check", file.to_str().expect("a path in UTF-8")],
    );
    assert_eq!((text(&o.stderr).as_str(), o.status.code()), ("", Some(0)));
}
