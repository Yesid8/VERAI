//! `veraic doc-check` (D23, RV-16): green on the specification, and red on a copy of it with one
//! fault of each kind it must catch.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn spec_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec/verai-5.1")
}

fn doc_check(dir: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_veraic"))
        .arg("doc-check")
        .arg(dir)
        .output()
        .expect("cannot run veraic")
}

/// The files of the tests that the text of SOUNDNESS.md names as `path::name`.
fn named_tests(record: &str) -> std::collections::BTreeSet<&str> {
    let lists = record
        .lines()
        .filter_map(|l| l.strip_prefix("- Regression: "));
    let named = lists.flat_map(|l| l.split(','));
    named
        .filter_map(|r| Some(r.trim().split_once("::")?.0))
        .collect()
}

/// A copy of the specification, with SOUNDNESS.md and the tests it names where the repository has them,
/// in which `file` has `from` replaced by `to` (once).
fn faulty(name: &str, file: &str, from: &str, to: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("spec-{name}"));
    let dir = root.join("docs/spec/verai-5.1");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let repo = spec_dir().join("../../..");
    let mut copies = vec![(repo.join("SOUNDNESS.md"), root.join("SOUNDNESS.md"))];
    let record = std::fs::read_to_string(repo.join("SOUNDNESS.md")).expect("the record");
    for test in named_tests(&record) {
        let copy = root.join(test);
        std::fs::create_dir_all(copy.parent().expect("a directory")).expect("a test directory");
        copies.push((repo.join(test), copy));
    }
    for entry in std::fs::read_dir(spec_dir()).expect("the specification") {
        let path = entry.expect("an entry").path();
        if path.extension().is_some_and(|x| x == "md") {
            let copy = dir.join(path.file_name().expect("a name"));
            copies.push((path, copy));
        }
    }
    let mut changed = 0;
    for (path, copy) in copies {
        let mut text = std::fs::read_to_string(&path).expect("a file of the repository");
        if path.file_name().is_some_and(|n| n == file) {
            assert_eq!(text.matches(from).count(), 1, "{from:?} in {file}");
            text = text.replacen(from, to, 1);
            changed += 1;
        }
        std::fs::write(copy, text).expect("a copy");
    }
    assert_eq!(changed, 1, "{file}");
    dir
}

/// Without a fault the copy passes, so each fault below is what makes it fail.
#[test]
fn a_copy_without_faults_passes() {
    let out = doc_check(&faulty(
        "none",
        "README.md",
        "# VERAI 5.1\n",
        "# VERAI 5.1\n",
    ));
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{err}");
}

#[test]
fn the_specification_passes() {
    let out = doc_check(&spec_dir());
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn every_kind_of_fault_is_caught() {
    let cases = [
        (
            "keyword",
            "04-grammar-and-prelude.md",
            "Keywords: `affine alias",
            "Keywords: `alias",
            "the keywords of A.1 differ",
        ),
        (
            "reserved",
            "04-grammar-and-prelude.md",
            "Reserved type names: `Int Bool",
            "Reserved type names: `Bool Int",
            "the reserved type names of A.1 differ",
        ),
        (
            "terminal",
            "04-grammar-and-prelude.md",
            "| '{' ident '=' expr",
            "| '{|' ident '=' expr",
            "`{|` of A.2 to A.6 is not a `Sym`",
        ),
        (
            "meaning",
            "08-protocol-and-diagnostics.md",
            "| E-101 | Unexpected character |",
            "| E-101 | Unexpected characters |",
            "the meaning of E-101 differs",
        ),
        (
            "reduction",
            "05-semantics.md",
            "(put)          <put",
            "(set)          <put",
            "the rules of B.3 and B.4 differ",
        ),
        (
            "primitive",
            "04-grammar-and-prelude.md",
            "primitive now(c",
            "primitive time(c",
            "the primitives of P.1 differ",
        ),
        (
            "row",
            "08-protocol-and-diagnostics.md",
            "| E-107 | Nesting depth exceeds the limit |\n",
            "",
            "the rows of F.5 differ",
        ),
        (
            "section",
            "02-refinements.md",
            "## 4.6 Bounded quantifiers",
            "## 4.6 Bounded quantifiers\n\nSee H.99.",
            "section H.99 is not defined",
        ),
        (
            "code",
            "02-refinements.md",
            "## 4.6 Bounded quantifiers",
            "## 4.6 Bounded quantifiers\n\nThis is E-599.",
            "diagnostic code E-599 is not defined",
        ),
        (
            "test",
            "02-refinements.md",
            "## 4.6 Bounded quantifiers",
            "## 4.6 Bounded quantifiers\n\nSee PT-9 and F-11.",
            "test or regression PT-9 is not defined",
        ),
        (
            "statement",
            "02-refinements.md",
            "## 4.6 Bounded quantifiers",
            "## 4.6 Bounded quantifiers\n\nBy Theorems 3.1 and 3.9.",
            "statement Theorem 3.9 is not defined",
        ),
        (
            "rule",
            "02-refinements.md",
            "## 4.6 Bounded quantifiers",
            "## 4.6 Bounded quantifiers\n\nBy (T-Bogus) and the rule (Lett).",
            "rule (T-Bogus) is not defined",
        ),
        (
            "rule after the word rule",
            "02-refinements.md",
            "## 4.6 Bounded quantifiers",
            "## 4.6 Bounded quantifiers\n\nBy the rule (Lett).",
            "rule (Lett) is not defined",
        ),
        (
            "decision",
            "02-refinements.md",
            "## 4.6 Bounded quantifiers",
            "## 4.6 Bounded quantifiers\n\nAs D99 says.",
            "decision D99 is not defined",
        ),
        (
            "link",
            "README.md",
            "## How to read cross-references",
            "## How to read cross-references\n\nSee [the map](missing.md).",
            "the link to missing.md names no file",
        ),
        (
            "regression of H.8",
            "SOUNDNESS.md",
            "- Regression: RV-13\n",
            "- Regression: RV-13, RV-99\n",
            "the regression `RV-99` of S-05 does not exist",
        ),
        (
            "regression in a file",
            "patterns.rs",
            "fn compiled_patterns_choose_the_arm",
            "fn compiled_patterns_pick_the_arm",
            "of S-08 does not exist",
        ),
        (
            "regression that is not a test",
            "patterns.rs",
            "#[test]\nfn compiled_patterns",
            "fn compiled_patterns",
            "of S-08 does not exist",
        ),
        (
            "no regression",
            "SOUNDNESS.md",
            "- Regression: RV-12\n",
            "",
            "S-04 names no regression",
        ),
        (
            "state",
            "SOUNDNESS.md",
            "- State: fixed in the specification (D21)\n",
            "- State: solved (D21)\n",
            "the state of S-05 is neither `open` nor `fixed`",
        ),
        (
            "deleted entry",
            "SOUNDNESS.md",
            "## S-03 (",
            "### S-03 (",
            "the entry after S-02 is not S-03",
        ),
        (
            "reference of the record",
            "SOUNDNESS.md",
            // The heading makes the place the only one, whatever the other entries claim.
            "## S-04 (2026-11-24) — A handler passed through a variable lost its effects\n- Claim: V2\n",
            "## S-04 (2026-11-24) — A handler passed through a variable lost its effects\n- Claim: Theorem 3.9\n",
            "statement Theorem 3.9 is not defined",
        ),
    ];
    for (name, file, from, to, expected) in cases {
        let out = doc_check(&faulty(name, file, from, to));
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{name}: not caught\n{err}");
        assert!(err.contains(expected), "{name}: {err}");
    }
}

#[test]
fn a_directory_that_cannot_be_read_is_wrong_usage() {
    let out = doc_check(Path::new("no-such-directory"));
    assert_eq!(out.status.code(), Some(2));
}
