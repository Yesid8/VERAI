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

/// A copy of the specification in which `file` has `from` replaced by `to` (once).
fn faulty(name: &str, file: &str, from: &str, to: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("spec-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    for entry in std::fs::read_dir(spec_dir()).expect("the specification") {
        let path = entry.expect("an entry").path();
        if path.extension().is_some_and(|x| x == "md") {
            let mut text = std::fs::read_to_string(&path).expect("a file of the specification");
            if path.file_name().is_some_and(|n| n == file) {
                assert_eq!(text.matches(from).count(), 1, "{from:?} in {file}");
                text = text.replacen(from, to, 1);
            }
            std::fs::write(dir.join(path.file_name().expect("a name")), text).expect("a copy");
        }
    }
    dir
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
