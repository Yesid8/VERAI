//! The programs that the tests of aura-syntax read: the blocks of Appendix E, the pilot, and every
//! `.aura` file of the test suite.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use verai_syntax::{FileId, lex_with_keywords};

/// A program, with a name for messages.
#[derive(Clone, Debug)]
pub struct Text {
    pub name: String,
    pub src: String,
}

pub fn repo_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn read(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
        .replace("\r\n", "\n")
}

/// The fenced blocks of Appendix E, as the recogniser finds them.
pub fn appendix_e() -> Vec<Text> {
    let text = read(&repo_dir().join("docs/spec/aura-3.3/07-examples.md"));
    text.split("```\n")
        .skip(1)
        .step_by(2)
        .enumerate()
        .map(|(n, b)| Text {
            name: format!("E.{n}"),
            src: b.to_string(),
        })
        .collect()
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let path = e.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|x| x == "aura") {
            out.push(path);
        }
    }
}

/// Every `.aura` file under `dir`, a directory of the repository, in order.
pub fn files(dir: &str) -> Vec<Text> {
    let root = repo_dir();
    let mut paths = Vec::new();
    collect(&root.join(dir), &mut paths);
    paths.sort();
    paths
        .into_iter()
        .map(|p| Text {
            name: p
                .strip_prefix(&root)
                .unwrap_or(&p)
                .to_string_lossy()
                .replace('\\', "/"),
            src: read(&p),
        })
        .collect()
}

/// The texts got from `text`, a program that parses, by deleting one token. To keep them short, each
/// holds only the declaration that the token is in and the one after it, where an error can end.
pub fn deletions(text: &Text) -> Vec<Text> {
    let program = aura_syntax::parse(FileId(0), &text.src)
        .unwrap_or_else(|d| panic!("{} does not parse: {}", text.name, d[0]));
    let lexed = lex_with_keywords(FileId(0), &text.src, aura_syntax::KEYWORDS);
    let decls = &program.decls;
    let mut out = Vec::new();
    for (i, d) in decls.iter().enumerate() {
        let (start, own_end) = (d.span.start(), d.span.end());
        let end = decls.get(i + 1).map_or(own_end, |n| n.span.end());
        for t in &lexed.tokens {
            let (a, b) = (t.span.start(), t.span.end());
            if a >= start && b <= own_end && a < b {
                out.push(Text {
                    name: format!("{} without `{}` at {a}", text.name, &text.src[a..b]),
                    src: format!("{} {}", &text.src[start..a], &text.src[b..end]),
                });
            }
        }
    }
    out
}
