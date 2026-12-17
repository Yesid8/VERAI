//! `Keyword`, `ReservedTy` and `Sym` mirror VERAI 5.1 Appendix A exactly: the two lists of A.1, and
//! the terminals that the productions of A.2 to A.6 write in quotes. The document is the source
//! (H.0, D23); if this test fails, the code is wrong, or the document changed and the mirror must
//! follow it. `veraic doc-check` makes the same comparison from the command line (RV-16, D-012);
//! this test keeps it in `cargo test` as well.

use std::collections::BTreeSet;
use std::path::PathBuf;
use verai_syntax::{Keyword, ReservedTy, Sym, TokenKind, lex};

fn appendix_a() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/spec/verai-5.1/04-grammar-and-prelude.md");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    let start = text.find("\n## A.1 ").expect("section A.1 not found");
    let end = text.find("\n## A.7 ").expect("section A.7 not found");
    text[start..end].replace("\r\n", "\n")
}

/// The words between backquotes on the line of A.1 that starts with `label`.
fn listed(label: &str) -> Vec<String> {
    let a = appendix_a();
    let line = a
        .lines()
        .find(|l| l.starts_with(label))
        .unwrap_or_else(|| panic!("no line of A.1 starts with {label:?}"));
    let quoted = line
        .split('`')
        .nth(1)
        .unwrap_or_else(|| panic!("no backquoted list after {label:?}"));
    quoted.split_whitespace().map(str::to_owned).collect()
}

/// Every terminal written in single quotes inside the grammar blocks of A.2 to A.6.
fn grammar_terminals() -> BTreeSet<String> {
    let a = appendix_a();
    let from = a.find("\n## A.2 ").expect("section A.2 not found");
    let mut out = BTreeSet::new();
    let mut in_block = false;
    for line in a[from..].lines() {
        if line.starts_with("```") {
            in_block = !in_block;
            continue;
        }
        if !in_block {
            continue;
        }
        // Terminals contain neither a quote nor a space, so the odd pieces of a split on the
        // quote are exactly the terminals.
        for (i, piece) in line.split('\'').enumerate() {
            if i % 2 == 1 {
                assert!(
                    !piece.is_empty() && !piece.contains(' '),
                    "unbalanced quotes in grammar line {line:?}"
                );
                out.insert(piece.to_owned());
            }
        }
    }
    out
}

#[test]
fn keywords_are_the_list_of_a1_in_order() {
    let ours: Vec<String> = Keyword::ALL.iter().map(|k| k.as_str().to_owned()).collect();
    assert_eq!(ours, listed("Keywords:"));
}

#[test]
fn reserved_type_names_are_the_list_of_a1_in_order() {
    let ours: Vec<String> = ReservedTy::ALL
        .iter()
        .map(|t| t.as_str().to_owned())
        .collect();
    assert_eq!(ours, listed("Reserved type names:"));
}

#[test]
fn symbols_are_exactly_the_punctuation_terminals_of_the_grammar() {
    let from_grammar: BTreeSet<String> = grammar_terminals()
        .into_iter()
        .filter(|t| !t.chars().any(|c| c.is_ascii_alphabetic() || c == '_'))
        .collect();
    let ours: BTreeSet<String> = Sym::ALL.iter().map(|s| s.as_str().to_owned()).collect();
    assert_eq!(ours, from_grammar);
}

#[test]
fn every_word_terminal_of_the_grammar_is_a_keyword_a_reserved_name_or_the_wildcard() {
    let mut seen_keywords = BTreeSet::new();
    let mut seen_reserved = BTreeSet::new();
    for t in grammar_terminals() {
        if !t.chars().any(|c| c.is_ascii_alphabetic() || c == '_') {
            continue;
        }
        if let Some(k) = Keyword::lookup(&t) {
            seen_keywords.insert(k);
        } else if let Some(r) = ReservedTy::lookup(&t) {
            seen_reserved.insert(r);
        } else {
            assert_eq!(
                t, "_",
                "terminal `{t}` of the grammar is not a keyword of A.1"
            );
        }
    }
    // Conversely, every reserved type name is used by a production, and so is every keyword
    // except `w`, which A.1 reserves for the nonterminal `mult`.
    let all_reserved: BTreeSet<ReservedTy> = ReservedTy::ALL.iter().copied().collect();
    assert_eq!(seen_reserved, all_reserved);
    let mut all_keywords: BTreeSet<Keyword> = Keyword::ALL.iter().copied().collect();
    all_keywords.remove(&Keyword::W);
    assert_eq!(seen_keywords, all_keywords);
}

#[test]
fn every_terminal_of_the_grammar_lexes_to_one_token() {
    for t in grammar_terminals() {
        let lexed = lex(verai_syntax::FileId(0), &t);
        assert!(lexed.diags.is_empty(), "terminal `{t}` does not lex");
        let kinds: Vec<&TokenKind> = lexed.tokens.iter().map(|tok| &tok.kind).collect();
        assert_eq!(kinds.len(), 2, "terminal `{t}` lexes to {kinds:?}");
    }
}
