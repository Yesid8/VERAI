//! Texts that the tests read from the specification, extracted exactly as
//! docs/spec/verai-5.1/tools/grammar_check.py extracts them, so that the parser and the recogniser
//! are checked on the same inputs.

#![allow(dead_code)]

use std::path::PathBuf;

/// What a text is parsed as: a whole program, or one expression.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Program,
    Expr,
}

impl Kind {
    /// The name the recogniser's variant list uses.
    pub fn recogniser_name(self) -> &'static str {
        match self {
            Kind::Program => "decl",
            Kind::Expr => "expr",
        }
    }
}

/// One text to parse, with a name for messages.
#[derive(Clone, Debug)]
pub struct Case {
    pub name: String,
    pub kind: Kind,
    pub src: String,
}

pub fn spec_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec/verai-5.1")
}

fn read(rel: &str) -> String {
    let path = spec_dir().join(rel);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
        .replace("\r\n", "\n")
}

/// The fenced blocks of Appendix E, as `re.findall(r"```\n(.*?)```", text, re.S)` finds them.
pub fn appendix_e_blocks() -> Vec<String> {
    let text = read("07-examples.md");
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(open) = text[pos..].find("```\n") {
        let body = pos + open + 4;
        let Some(close) = text[body..].find("```") else {
            break;
        };
        out.push(text[body..body + close].to_string());
        pos = body + close + 3;
    }
    out
}

/// The declarations of P.1, as the recogniser extracts them.
pub fn prelude_p1() -> String {
    let text = read("04-grammar-and-prelude.md");
    let marker = "## P.1 Prelude declarations\n\n```\n";
    let start = text.find(marker).expect("P.1 block not found") + marker.len();
    let len = text[start..].find("```").expect("P.1 block not closed");
    text[start..start + len].to_string()
}

/// The `variants` list of tools/grammar_check.py: `(kind, source)` tuples of Python string
/// literals, adjacent literals concatenated as Python does.
pub fn recogniser_variants() -> Vec<(Kind, String)> {
    let text = read("tools/grammar_check.py");
    let start = text.find("variants = [").expect("variants list not found");
    let end = start
        + text[start..]
            .find("\n    ]")
            .expect("variants list not closed");
    let body: Vec<char> = text[start + "variants = [".len()..end].chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < body.len() {
        if body[i] != '(' {
            i += 1;
            continue;
        }
        i += 1;
        let mut literals: Vec<String> = Vec::new();
        let mut comma_since_last = true;
        loop {
            while i < body.len() && body[i].is_whitespace() {
                i += 1;
            }
            if i >= body.len() || body[i] == ')' {
                i += 1;
                break;
            }
            if body[i] == ',' {
                comma_since_last = true;
                i += 1;
                continue;
            }
            assert_eq!(body[i], '"', "unexpected character in the variants list");
            let (s, next) = python_string(&body, i);
            i = next;
            // Adjacent literals with only whitespace between them are one string.
            match literals.last_mut() {
                Some(last) if !comma_since_last => last.push_str(&s),
                _ => literals.push(s),
            }
            comma_since_last = false;
        }
        assert_eq!(literals.len(), 2, "a variant is (kind, source)");
        let kind = match literals[0].as_str() {
            "decl" => Kind::Program,
            "expr" => Kind::Expr,
            other => panic!("unknown variant kind {other:?}"),
        };
        out.push((kind, literals[1].clone()));
    }
    out
}

/// Decodes the double-quoted Python literal starting at `body[i]`; returns it and the index after
/// its closing quote. Escapes as in Python: `\\`, `\"`, `\'`, `\n`, `\t`; others are kept.
fn python_string(body: &[char], mut i: usize) -> (String, usize) {
    let mut s = String::new();
    i += 1;
    while body[i] != '"' {
        if body[i] == '\\' {
            i += 1;
            match body[i] {
                '\\' => s.push('\\'),
                '"' => s.push('"'),
                '\'' => s.push('\''),
                'n' => s.push('\n'),
                't' => s.push('\t'),
                other => {
                    s.push('\\');
                    s.push(other);
                }
            }
        } else {
            s.push(body[i]);
        }
        i += 1;
    }
    (s, i + 1)
}

/// Every text the recogniser checks: each block of Appendix E, all of them as one program, P.1,
/// and the variants.
pub fn spec_cases() -> Vec<Case> {
    let blocks = appendix_e_blocks();
    let mut cases: Vec<Case> = blocks
        .iter()
        .enumerate()
        .map(|(n, b)| Case {
            name: format!("Appendix E block {n}"),
            kind: Kind::Program,
            src: b.clone(),
        })
        .collect();
    cases.push(Case {
        name: "Appendix E, all blocks as one program".into(),
        kind: Kind::Program,
        src: blocks.join("\n"),
    });
    cases.push(Case {
        name: "P.1".into(),
        kind: Kind::Program,
        src: prelude_p1(),
    });
    for (n, (kind, src)) in recogniser_variants().into_iter().enumerate() {
        cases.push(Case {
            name: format!("recogniser variant {n}"),
            kind,
            src,
        });
    }
    cases
}
