//! The golden tests of testsuite/golden/ (H.8), run through `veraic`. Each directory is named after
//! a code of F.5 and holds programs that trigger it; each program starts with a header:
//!
//! ```text
//! -- Golden test of E-103 (...): what it exercises.
//! -- EXPECTED: E-103
//! -- AT: LINE:COLUMN
//! ```
//!
//! For a code of the lexical and syntactic group, `veraic parse FILE` must exit with 1, report only
//! diagnostics with that code, and report the first one at LINE:COLUMN. Every code of that group
//! except E-106 has at least three such programs (Annex I.2, stage 0; D-011). The codes of the other
//! groups are checked by `veraic check`, which comes with stage 2; until then their directories, if
//! any, are listed and skipped.

use std::path::{Path, PathBuf};
use std::process::Command;
use verai_syntax::{Code, Group};

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testsuite/golden")
}

/// The value of the header line `-- KEY: value`.
fn header<'a>(src: &'a str, key: &str, path: &Path) -> &'a str {
    let prefix = format!("-- {key}: ");
    src.lines()
        .take_while(|l| l.starts_with("--"))
        .find_map(|l| l.strip_prefix(&prefix))
        .unwrap_or_else(|| panic!("{}: no `{prefix}` line in the header", path.display()))
        .trim()
}

/// Runs `veraic parse` on `path`; returns, for each diagnostic, its position and code.
fn diagnostics(path: &Path) -> (i32, Vec<(String, String)>) {
    let out = Command::new(env!("CARGO_BIN_EXE_veraic"))
        .arg("parse")
        .arg(path)
        .output()
        .expect("cannot run veraic");
    let stderr = String::from_utf8_lossy(&out.stderr);
    let shown = path.to_string_lossy();
    let diags = stderr
        .lines()
        .filter(|l| !l.starts_with("  note:"))
        .map(|l| {
            let rest = l
                .strip_prefix(&format!("{shown}:"))
                .unwrap_or_else(|| panic!("unexpected output line {l:?}"));
            let mut parts = rest.splitn(3, ':');
            let line = parts.next().expect("a line");
            let column = parts.next().expect("a column");
            let code = parts
                .next()
                .and_then(|r| r.split_whitespace().nth(1))
                .map(|c| c.trim_end_matches(':'))
                .expect("a code");
            (format!("{line}:{column}"), code.to_string())
        })
        .collect();
    (out.status.code().expect("an exit status"), diags)
}

#[test]
fn every_golden_test_of_a_lexical_or_syntactic_code_gives_its_code_at_its_place() {
    let mut per_code: Vec<(Code, usize)> = Vec::new();
    let mut dirs: Vec<_> = std::fs::read_dir(golden_dir())
        .expect("testsuite/golden")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for dir in dirs {
        let name = dir
            .file_name()
            .expect("a name")
            .to_string_lossy()
            .to_string();
        // The printed cores of Appendix E, compared by crates/verai-elab/tests/core.rs, and the programs
        // with their output, compared by run.rs.
        if name == "core" || name == "run" {
            continue;
        }
        let code = Code::lookup(&name)
            .unwrap_or_else(|| panic!("testsuite/golden/{name} is not a code of F.5"));
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .expect("a golden directory")
            .map(|e| e.expect("an entry").path())
            .filter(|p| p.extension().is_some_and(|x| x == "verai"))
            .collect();
        files.sort();
        if code.group() != Group::LexicalAndSyntactic {
            eprintln!(
                "skipped: the {} golden tests of {name} need `veraic check` (stage 2)",
                files.len()
            );
            continue;
        }
        for path in &files {
            let src = std::fs::read_to_string(path).expect("a golden test");
            assert_eq!(header(&src, "EXPECTED", path), name, "{}", path.display());
            let at = header(&src, "AT", path);
            let (status, diags) = diagnostics(path);
            assert_eq!(
                status,
                1,
                "{}: veraic parse did not reject it",
                path.display()
            );
            assert!(!diags.is_empty(), "{}: no diagnostic", path.display());
            for (pos, got) in &diags {
                assert_eq!(got, &name, "{} at {pos}", path.display());
            }
            assert_eq!(diags[0].0, at, "{}: the first diagnostic", path.display());
        }
        per_code.push((code, files.len()));
    }
    for &code in Code::ALL {
        if code.group() != Group::LexicalAndSyntactic || code == Code::E106 {
            continue;
        }
        let n = per_code
            .iter()
            .find(|(c, _)| *c == code)
            .map_or(0, |&(_, n)| n);
        assert!(
            n >= 3,
            "{code} has {n} golden tests; stage 0 asks for three (I.2)"
        );
    }
}
