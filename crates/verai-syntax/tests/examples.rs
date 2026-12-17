//! The examples of Appendix E and the prelude of P.1, extracted into the repository (H.1, task
//! S0-07): testsuite/examples/eNN.verai is the text of the blocks of E.N, prelude/prelude.verai
//! the block of P.1, both unedited; each `-- REJECTED:` line of Appendix E has exactly one file
//! testsuite/examples/eNN-rejected-K.verai that quotes it and names its code (H.8); and every one
//! of these files parses.

mod common;

use common::{corpus_files, prelude_p1, repo_dir, spec_dir};
use verai_syntax::{FileId, parse_source};

/// A section of Appendix E.
struct Section {
    n: usize,
    /// The text of its blocks.
    blocks: Vec<String>,
    /// Its REJECTED entries: the first line, and the first code in it or in its continuation lines.
    rejected: Vec<(String, String)>,
}

fn sections() -> Vec<Section> {
    let text = std::fs::read_to_string(spec_dir().join("07-examples.md"))
        .expect("07-examples.md")
        .replace("\r\n", "\n");
    let mut out = Vec::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find("\n## E.") {
        rest = &rest[at + 6..];
        let n: usize = rest[..rest.find(' ').expect("a heading")]
            .parse()
            .expect("a section number");
        let end = rest.find("\n## E.").unwrap_or(rest.len());
        let section = &rest[..end];
        let mut blocks = Vec::new();
        let mut pos = 0;
        while let Some(open) = section[pos..].find("```\n") {
            let body = pos + open + 4;
            let close = section[body..].find("```").expect("a closing fence");
            blocks.push(section[body..body + close].to_string());
            pos = body + close + 3;
        }
        let mut rejected = Vec::new();
        let lines: Vec<&str> = blocks.iter().flat_map(|b| b.lines()).collect();
        for (i, line) in lines.iter().enumerate() {
            if !line.starts_with("-- REJECTED:") {
                continue;
            }
            let mut entry = line.to_string();
            for more in &lines[i + 1..] {
                if !more.starts_with("--  ") {
                    break;
                }
                entry.push('\n');
                entry.push_str(more);
            }
            let code_at = entry.find("E-").expect("a REJECTED entry names a code");
            rejected.push((
                line.trim_end().to_string(),
                entry[code_at..code_at + 5].to_string(),
            ));
        }
        out.push(Section {
            n,
            blocks,
            rejected,
        });
    }
    out
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo_dir().join(rel))
        .unwrap_or_else(|e| panic!("cannot read {rel}: {e}"))
        .replace("\r\n", "\n")
}

#[test]
fn every_example_is_extracted_unedited() {
    let sections = sections();
    assert_eq!(
        sections.iter().map(|s| s.n).collect::<Vec<_>>(),
        (1..=10).collect::<Vec<_>>()
    );
    for Section { n, blocks, .. } in &sections {
        let path = format!("testsuite/examples/e{n:02}.verai");
        assert_eq!(
            read(&path),
            blocks.join("\n"),
            "{path} differs from the blocks of E.{n}: examples are never edited"
        );
    }
}

#[test]
fn the_prelude_is_extracted_unedited() {
    assert_eq!(read("prelude/prelude.verai"), prelude_p1());
}

#[test]
fn every_rejected_variant_has_its_own_test_with_its_code() {
    let files = corpus_files();
    let variants: Vec<_> = files.iter().filter(|f| f.variant).collect();
    let mut expected = 0;
    for Section { n, rejected, .. } in sections() {
        for (k, (line, code)) in rejected.iter().enumerate() {
            expected += 1;
            let path = format!("testsuite/examples/e{n:02}-rejected-{}.verai", k + 1);
            let file = variants
                .iter()
                .find(|f| f.path == path)
                .unwrap_or_else(|| panic!("no file {path} for E.{n}: {line}"));
            let header: Vec<&str> = file.src.lines().take(4).collect();
            assert_eq!(header[2], line, "{path} quotes another line");
            assert_eq!(header[3], format!("-- EXPECTED: {code}"), "{path}");
        }
    }
    assert_eq!(
        variants.len(),
        expected,
        "a variant file for no REJECTED line"
    );
}

#[test]
fn every_example_variant_and_the_prelude_parse() {
    for f in corpus_files() {
        if f.path.starts_with("testsuite/corpus") {
            continue;
        }
        if let Err(diags) = parse_source(FileId(0), &f.src) {
            panic!("{} does not parse: {}", f.path, diags[0]);
        }
    }
}
