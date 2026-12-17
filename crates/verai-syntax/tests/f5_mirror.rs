//! `Code` mirrors the table of VERAI 5.1 Appendix F.5 exactly: same rows, same order, same groups,
//! same text. The document is the source (H.0, D23); if this test fails, the code is wrong, or the
//! document changed and the mirror must follow it. `veraic doc-check` makes the same comparison
//! from the command line (RV-16, D-012); this test keeps it in `cargo test` as well.

use std::path::PathBuf;
use verai_syntax::{Code, Group};

fn spec_f5() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/spec/verai-5.1/08-protocol-and-diagnostics.md");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    let start = text.find("\n## F.5 ").expect("section F.5 not found");
    let rest = &text[start + 1..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |i| i + 3);
    rest[..end].to_string()
}

/// (group heading, code, meaning) for every row of the tables of F.5, in document order.
fn rows() -> Vec<(String, String, String)> {
    let mut group = String::new();
    let mut out = Vec::new();
    for line in spec_f5().lines().map(|l| l.trim_end_matches('\r')) {
        if let Some(h) = line.strip_prefix("**") {
            let h = h.split("**").next().unwrap_or_default();
            group = h.trim_end_matches('.').to_string();
            continue;
        }
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        // A data row looks like `| E-101 | Unexpected character |`.
        if cells.len() == 4 && cells[0].is_empty() && cells[3].is_empty() {
            let code = cells[1];
            let b = code.as_bytes();
            if b.len() == 5 && matches!(b[0], b'E' | b'W') && b[1] == b'-' {
                out.push((group.clone(), code.to_string(), cells[2].to_string()));
            }
        }
    }
    out
}

#[test]
fn every_row_of_f5_is_a_code_in_order() {
    let doc = rows();
    let doc_codes: Vec<&str> = doc.iter().map(|r| r.1.as_str()).collect();
    let mirror: Vec<&str> = Code::ALL.iter().map(|c| c.as_str()).collect();
    assert_eq!(mirror, doc_codes, "Code::ALL differs from the rows of F.5");
}

#[test]
fn meanings_and_groups_match_f5() {
    for (group, code, meaning) in rows() {
        let c = Code::lookup(&code).unwrap_or_else(|| panic!("{code} of F.5 has no Code"));
        assert_eq!(c.meaning(), meaning, "meaning of {code}");
        assert_eq!(c.group().heading(), group, "group of {code}");
    }
}

#[test]
fn f5_has_seven_groups_in_the_mirror_order() {
    let mut headings: Vec<String> = Vec::new();
    for (g, _, _) in rows() {
        if headings.last() != Some(&g) {
            headings.push(g);
        }
    }
    let expected: Vec<&str> = [
        Group::LexicalAndSyntactic,
        Group::NamesAndDeclarations,
        Group::Usage,
        Group::TypesAndEffects,
        Group::RefinementsAndTotality,
        Group::Protocol,
        Group::Runtime,
    ]
    .iter()
    .map(|g| g.heading())
    .collect();
    assert_eq!(headings, expected);
}
