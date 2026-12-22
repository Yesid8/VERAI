//! What the tests of the checker share.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use verai_elab::{FIRST_FILE, Problem, program};
use verai_syntax::{Code, Diag};
use verai_types::check_program;

/// A path in the test suite.
pub fn testsuite(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testsuite")
        .join(rel)
}

pub fn read(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
        .replace("\r\n", "\n")
}

/// The `.verai` files of a directory of the test suite, in order, with their names.
pub fn programs(rel: &str) -> Vec<(String, String)> {
    let dir = std::fs::read_dir(testsuite(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    let mut out: Vec<(String, String)> = dir
        .map(|f| f.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "verai"))
        .map(|p| {
            (
                p.file_name().expect("a name").to_string_lossy().into(),
                read(&p),
            )
        })
        .collect();
    out.sort();
    out
}

/// Example `n` of Appendix E.
pub fn example(n: usize) -> String {
    read(&testsuite(&format!("examples/e{n:02}.verai")))
}

/// What the elaborator and the core checker say of a program: every diagnostic, warnings included.
///
/// The elaborator reports the errors of names, types and effects (D-022), so one of the core checker
/// is E-903, a defect of the elaborator, but for the codes that only the core checker reports.
pub fn verdict(files: &[&str]) -> Vec<Diag> {
    let e = match program("", files) {
        Ok(e) => e,
        Err(ps) => return ps.into_iter().map(diag).collect(),
    };
    let mut out = e.warnings;
    if let Err(ds) = check_program(&e.program) {
        out.extend(ds.into_iter().map(|d| match d.code() {
            Code::E106 | Code::E209 => d,
            _ => Diag::new(Code::E903, d.span(), d.to_string()),
        }));
    }
    out
}

fn diag(p: Problem) -> Diag {
    match p {
        Problem::Diag(d) => d,
        Problem::NotYet { msg, .. } => panic!("not supported yet: {msg}"),
    }
}

/// [`verdict`] for declarations that may have no `main`.
pub fn verdict_of_library(files: &[&str]) -> Vec<Diag> {
    let has_main = files.iter().any(|f| f.contains("def main("));
    let mut files = files.to_vec();
    if !has_main {
        files.push("def main() : Unit = ()");
    }
    verdict(&files)
}

/// The codes of [`verdict_of_library`], in order.
pub fn codes(files: &[&str]) -> Vec<&'static str> {
    let ds = verdict_of_library(files);
    ds.iter().map(|d| d.code().as_str()).collect()
}

/// `line:column` of the start of `d`, which is in the first file.
pub fn place(src: &str, d: &Diag) -> String {
    assert_eq!(d.span().file(), FIRST_FILE, "{d}");
    let before = &src[..d.span().start()];
    let line = before.matches('\n').count() + 1;
    let column = before.chars().rev().take_while(|&c| c != '\n').count() + 1;
    format!("{line}:{column}")
}
