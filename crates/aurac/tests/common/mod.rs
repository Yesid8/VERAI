//! What the tests of aurac share: the programs of the test suite, with the header of each.

#![allow(dead_code)]

use aura_syntax::Diag;
use aurac::Source;
use std::path::{Path, PathBuf};

pub fn repo(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

/// The text of a file of the repository.
pub fn read(path: &str) -> String {
    std::fs::read_to_string(repo(path))
        .unwrap_or_else(|e| panic!("cannot read {path}: {e}"))
        .replace("\r\n", "\n")
}

pub fn source(path: &str) -> Source {
    Source {
        path: path.to_string(),
        text: read(path),
    }
}

/// The files with this extension under a directory of the repository, in order, as paths from its root.
pub fn list(dir: &str, extension: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_string()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(repo(&d)).unwrap_or_else(|e| panic!("cannot read {d}: {e}")) {
            let e = e.expect("an entry");
            let path = format!("{d}/{}", e.file_name().to_string_lossy());
            if e.path().is_dir() {
                todo.push(path);
            } else if path.ends_with(&format!(".{extension}")) {
                out.push(path);
            }
        }
    }
    out.sort();
    assert!(!out.is_empty(), "no .{extension} file in {dir}");
    out
}

/// The value of the header line `-- KEY: value`, among the comments at the start of a file.
pub fn header<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let prefix = format!("-- {key}: ");
    text.lines()
        .take_while(|l| l.starts_with("--"))
        .find_map(|l| l.strip_prefix(&prefix))
        .map(str::trim)
}

/// A test program: the file, and before it the file of its directory that `-- WITH:` names.
pub fn with_its_files(path: &str) -> Vec<Source> {
    let file = source(path);
    let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
    let with = header(&file.text, "WITH").map(|w| source(&format!("{dir}/{w}")));
    with.into_iter().chain([file]).collect()
}

/// The codes of some diagnostics, each once.
pub fn codes(diags: &[Diag]) -> Vec<&'static str> {
    let mut out: Vec<&str> = diags.iter().map(|d| d.code().as_str()).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The diagnostics as text, for the message of a failed test.
pub fn all(files: &[Source], diags: &[Diag]) -> String {
    let lines: Vec<String> = diags.iter().map(|d| aurac::render(files, d)).collect();
    lines.join("\n")
}
