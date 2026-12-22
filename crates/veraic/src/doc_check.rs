//! `veraic doc-check` (D23, regression RV-16): the specification is the source, and the code
//! mirrors it.
//!
//! Three checks, on the Markdown files of a specification directory (docs/spec/verai-5.1/), which
//! together are one document:
//!
//! 1. **Mirrors.** Every table that a crate mirrors equals the document. At stage 0 these are
//!    Appendix A and F.5 (Annex I.2): the keywords and reserved type names of A.1 are `Keyword` and
//!    `ReservedTy` in the same order; the punctuation the productions of A.2 to A.6 write in quotes
//!    is exactly `Sym`, and every word they write in quotes is a keyword, a reserved type name or
//!    `_`; the rows of F.5 are `Code`, in order, with the same meaning and group. Since stage 1 also
//!    the names of the rules of B.3 and B.4, which are `RULES` of verai-eval, and the primitives that
//!    P.1 declares, which are its `PRIMITIVES`, both in order.
//! 2. **References.** Every reference in the document to a section, rule, theorem, test,
//!    regression or diagnostic code resolves to a definition in it, and every relative Markdown
//!    link names a file that exists. The forms are those of the README ("How to read
//!    cross-references"):
//!    - a section `X.n` (`4.2`, `A.6`, `H.8`): a heading `## X.n` or `### X.n`, or an item
//!      `- **D.n` of Appendix D; `Appendix X`, `Annex X` and `Part N`: a top-level heading;
//!    - `Theorem n.m`, `Definition n.m`, `Lemma X.n`: a statement in bold, `**Theorem n.m`;
//!    - a code `E-nnn` or `W-nnn`: a row of F.5;
//!    - a test or regression `PT-n`, `DT-n`, `FT-n`, `F-nn`, `RV-nn`: a row of a table (H.8, and
//!      for the findings RV-nn, Part 0);
//!    - a decision `Dn`: its bold entry in Part 0; an open problem `OP-n`: `OP-n:` in 6.2; a
//!      conjecture `C-n`: its bold statement in 1.4;
//!    - a rule `(Name)`: a line of a code block that starts with `(Name)` (Appendices B and C).
//!      Parentheses also hold ordinary words, so a parenthesised name is taken as a rule reference
//!      when it is a defined rule, when it has the shape of a rule name that ordinary words do not
//!      have (`S-Ref`, `let-push`), or when the word `rule` or `rules` comes just before it.
//!
//!    An identifier named in a sentence that says it is retired, withdrawn or not used (`E-303 and
//!    E-304 are not used`; `DT-1 of 5.0 ... is retired`; `5.0's "(S-Ref) via (R-Sub)" is
//!    withdrawn`) resolves too: the sentence is its definition. Numbers that name a version
//!    (`VERAI 4.1`, `5.0`) are not sections.
//! 3. **Soundness defects.** `SOUNDNESS.md`, at the root of the repository of the specification
//!    (I.4), has entries `## S-01`, `## S-02`, ... in order. Each has a line `- State: ` with `open`
//!    or `fixed`, and a line `- Regression: ` with a list of regressions that exist: rows of H.8, or
//!    `path::name` for a test function `name` of a file of the repository. Its references are checked
//!    as those of the document.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use verai_eval::{PRIMITIVES, RULES};
use verai_syntax::{Code, Keyword, ReservedTy, Sym};

/// Something the document and the code disagree on, or a reference that resolves to nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// The file, relative to the specification directory.
    pub file: String,
    /// The line, from 1.
    pub line: usize,
    pub msg: String,
}

struct File {
    name: String,
    path: PathBuf,
    text: String,
}

/// Runs the three checks on the specification in `dir`. `Err` when it cannot be read.
pub fn check(dir: &Path) -> Result<Vec<Problem>, String> {
    let mut names: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("cannot read {}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .collect();
    names.sort();
    let mut files = Vec::new();
    for path in names {
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?
            .replace("\r\n", "\n");
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        files.push(File { name, path, text });
    }
    if files.is_empty() {
        return Err(format!("{} holds no Markdown file", dir.display()));
    }
    let mut problems = mirrors(&files);
    let defined = definitions(&files);
    problems.extend(references(&files, &defined));
    // The specification is in docs/spec/verai-5.1/ (H.1).
    let root = dir.join("../../..");
    let path = root.join(SOUNDNESS);
    let name = format!("../../../{SOUNDNESS}");
    match std::fs::read_to_string(&path) {
        Err(e) => problems.push(Problem {
            file: name,
            line: 0,
            msg: format!("cannot be read: {e}"),
        }),
        Ok(text) => {
            let text = text.replace("\r\n", "\n");
            let file = File { name, path, text };
            problems.extend(soundness(&file, &files, &root));
            problems.extend(references(std::slice::from_ref(&file), &defined));
        }
    }
    Ok(problems)
}

// ---- soundness defects --------------------------------------------------------------------------

/// The record of soundness defects (I.4), at the root of the repository.
const SOUNDNESS: &str = "SOUNDNESS.md";

/// What is wrong with the entries of the record.
fn soundness(record: &File, spec: &[File], root: &Path) -> Vec<Problem> {
    let h8 = section(spec, "H.8").map_or("", |s| s.2);
    let mut out = Vec::new();
    let mut entries = 0;
    let mut lines = record.text.lines().enumerate().peekable();
    while let Some((n, line)) = lines.next() {
        let Some(heading) = line.strip_prefix("## ") else {
            continue;
        };
        entries += 1;
        let id = format!("S-{entries:02}");
        let mut wrong = |line: usize, msg: String| out.push(problem(record, line + 1, msg));
        if heading.split_whitespace().next() != Some(id.as_str()) {
            wrong(
                n,
                format!("the entry after S-{:02} is not {id}", entries - 1),
            );
        }
        let (mut state, mut regression) = (None, None);
        while let Some((n, line)) = lines.next_if(|(_, l)| !l.starts_with("## ")) {
            if let Some(s) = line.strip_prefix("- State: ") {
                state = Some((n, s));
            } else if let Some(s) = line.strip_prefix("- Regression: ") {
                regression = Some((n, s));
            }
        }
        match state {
            None => wrong(n, format!("{id} has no state")),
            Some((n, s)) if !matches!(s.split_whitespace().next(), Some("open" | "fixed")) => {
                wrong(
                    n,
                    format!("the state of {id} is neither `open` nor `fixed`"),
                );
            }
            Some(_) => {}
        }
        let Some((n, list)) = regression else {
            wrong(n, format!("{id} names no regression"));
            continue;
        };
        for r in list.split(',').map(str::trim) {
            let exists = match r.split_once("::") {
                Some((path, name)) => has_test(&root.join(path), name),
                None => is_test(r) && h8.lines().any(|l| l.starts_with(&format!("| {r} |"))),
            };
            if !exists {
                wrong(n, format!("the regression `{r}` of {id} does not exist"));
            }
        }
    }
    if entries == 0 {
        out.push(problem(record, 1, "the record has no entry"));
    }
    out
}

/// Whether the Rust file at `path` has a test function `name`.
fn has_test(path: &Path, name: &str) -> bool {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut test = false;
    for line in text.lines().map(str::trim) {
        if test && line.starts_with(&format!("fn {name}(")) {
            return true;
        }
        // Other attributes and comments may stand between `#[test]` and the function.
        test = line == "#[test]" || (test && (line.starts_with('#') || line.starts_with("//")));
    }
    false
}

// ---- mirrors ------------------------------------------------------------------------------------

/// The file that holds the heading `## id `, its text, and the line of the heading.
fn section<'a>(files: &'a [File], id: &str) -> Option<(&'a File, usize, &'a str)> {
    let heading = format!("## {id} ");
    files.iter().find_map(|f| {
        let at = if f.text.starts_with(&heading) {
            0
        } else {
            f.text.find(&format!("\n{heading}"))? + 1
        };
        let rest = &f.text[at..];
        let end = rest[3..].find("\n## ").map_or(rest.len(), |i| i + 3);
        let end = end.min(rest[3..].find("\n# ").map_or(rest.len(), |i| i + 3));
        Some((f, f.text[..at].matches('\n').count() + 1, &rest[..end]))
    })
}

fn problem(file: &File, line: usize, msg: impl Into<String>) -> Problem {
    Problem {
        file: file.name.clone(),
        line,
        msg: msg.into(),
    }
}

fn mirrors(files: &[File]) -> Vec<Problem> {
    let mut out = Vec::new();
    match section(files, "A.1") {
        None => out.push(Problem {
            file: String::new(),
            line: 0,
            msg: "no section A.1".into(),
        }),
        Some((file, line, a1)) => {
            let listed = |label: &str| -> Option<Vec<String>> {
                let l = a1.lines().find(|l| l.starts_with(label))?;
                Some(
                    l.split('`')
                        .nth(1)?
                        .split_whitespace()
                        .map(str::to_owned)
                        .collect(),
                )
            };
            let ours: Vec<String> = Keyword::ALL.iter().map(|k| k.as_str().to_owned()).collect();
            if listed("Keywords:") != Some(ours) {
                out.push(problem(
                    file,
                    line,
                    "the keywords of A.1 differ from `Keyword`",
                ));
            }
            let ours: Vec<String> = ReservedTy::ALL
                .iter()
                .map(|k| k.as_str().to_owned())
                .collect();
            if listed("Reserved type names:") != Some(ours) {
                out.push(problem(
                    file,
                    line,
                    "the reserved type names of A.1 differ from `ReservedTy`",
                ));
            }
        }
    }
    let mut grammar = String::new();
    let mut grammar_at = None;
    for id in ["A.2", "A.3", "A.4", "A.5", "A.6"] {
        if let Some((file, line, text)) = section(files, id) {
            grammar.push_str(text);
            grammar_at.get_or_insert((file, line));
        }
    }
    if let Some((file, line)) = grammar_at {
        let terminals = quoted_terminals(&grammar);
        let is_word = |t: &str| t.chars().any(|c| c.is_ascii_alphabetic() || c == '_');
        let punctuation: BTreeSet<String> =
            terminals.iter().filter(|t| !is_word(t)).cloned().collect();
        let ours: BTreeSet<String> = Sym::ALL.iter().map(|s| s.as_str().to_owned()).collect();
        for t in punctuation.difference(&ours) {
            out.push(problem(
                file,
                line,
                format!("`{t}` of A.2 to A.6 is not a `Sym`"),
            ));
        }
        for t in ours.difference(&punctuation) {
            out.push(problem(
                file,
                line,
                format!("`Sym` `{t}` is not a terminal of A.2 to A.6"),
            ));
        }
        for t in terminals.iter().filter(|t| is_word(t)) {
            if Keyword::lookup(t).is_none() && ReservedTy::lookup(t).is_none() && t != "_" {
                out.push(problem(
                    file,
                    line,
                    format!("`{t}` of A.2 to A.6 is neither a keyword nor a reserved type name"),
                ));
            }
        }
    }
    let named = |id: &str, name: fn(&str) -> Option<&str>| -> Vec<String> {
        let text = section(files, id).map_or("", |s| s.2);
        let mut out: Vec<String> = Vec::new();
        for n in code_lines(text).filter_map(name) {
            if !out.iter().any(|m| m == n) {
                out.push(n.to_owned());
            }
        }
        out
    };
    let mut rules = named("B.3", rule);
    for r in named("B.4", rule) {
        if !rules.contains(&r) {
            rules.push(r);
        }
    }
    for (id, doc, ours, what) in [
        (
            "B.3",
            rules,
            &RULES[..],
            "the rules of B.3 and B.4 differ from `RULES`",
        ),
        (
            "P.1",
            named("P.1", primitive),
            &PRIMITIVES[..],
            "the primitives of P.1 differ from `PRIMITIVES`",
        ),
    ] {
        if doc != ours {
            match section(files, id) {
                Some((file, line, _)) => out.push(problem(file, line, what)),
                None => out.push(Problem {
                    file: String::new(),
                    line: 0,
                    msg: format!("no section {id}"),
                }),
            }
        }
    }
    match section(files, "F.5") {
        None => out.push(Problem {
            file: String::new(),
            line: 0,
            msg: "no section F.5".into(),
        }),
        Some((file, line, f5)) => {
            let rows = f5_rows(f5);
            let doc: Vec<&str> = rows.iter().map(|r| r.1.as_str()).collect();
            let ours: Vec<&str> = Code::ALL.iter().map(|c| c.as_str()).collect();
            if doc != ours {
                out.push(problem(file, line, "the rows of F.5 differ from `Code`"));
            }
            for (group, code, meaning) in &rows {
                match Code::lookup(code) {
                    None => {}
                    Some(c) if c.meaning() != meaning => out.push(problem(
                        file,
                        line,
                        format!("the meaning of {code} differs from `Code`"),
                    )),
                    Some(c) if c.group().heading() != group => out.push(problem(
                        file,
                        line,
                        format!("the group of {code} differs from `Code`"),
                    )),
                    Some(_) => {}
                }
            }
        }
    }
    out
}

/// Every terminal written in single quotes inside the code blocks of `text`.
fn quoted_terminals(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut in_block = false;
    for line in text.lines() {
        if line.starts_with("```") {
            in_block = !in_block;
            continue;
        }
        if in_block {
            for (i, piece) in line.split('\'').enumerate() {
                if i % 2 == 1 && !piece.is_empty() && !piece.contains(' ') {
                    out.insert(piece.to_owned());
                }
            }
        }
    }
    out
}

/// The name of a rule of Appendix B, from the line that defines it: `(Name) ...`.
fn rule(line: &str) -> Option<&str> {
    Some(line.strip_prefix('(')?.split_once(')')?.0)
}

/// The name in a `primitive` declaration of P.1.
fn primitive(line: &str) -> Option<&str> {
    line.strip_prefix("primitive ")?.split(['(', '[']).next()
}

/// The lines of the code blocks of `text`.
fn code_lines(text: &str) -> impl Iterator<Item = &str> {
    let mut in_block = false;
    text.lines().filter(move |l| {
        let fence = l.starts_with("```");
        in_block ^= fence;
        in_block && !fence
    })
}

/// (group heading, code, meaning) of every row of the tables of F.5.
fn f5_rows(f5: &str) -> Vec<(String, String, String)> {
    let mut group = String::new();
    let mut out = Vec::new();
    for line in f5.lines() {
        if let Some(h) = line.strip_prefix("**") {
            group = h
                .split("**")
                .next()
                .unwrap_or_default()
                .trim_end_matches('.')
                .to_string();
            continue;
        }
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        if cells.len() == 4 && cells[0].is_empty() && cells[3].is_empty() && is_code(cells[1]) {
            out.push((group.clone(), cells[1].to_string(), cells[2].to_string()));
        }
    }
    out
}

// ---- references ---------------------------------------------------------------------------------

/// The kinds of reference, with what an identifier of each kind looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Section,
    Appendix,
    Part,
    Statement,
    Code,
    Test,
    Decision,
    OpenProblem,
    Conjecture,
    Rule,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Section => "section",
            Kind::Appendix => "appendix",
            Kind::Part => "part",
            Kind::Statement => "statement",
            Kind::Code => "diagnostic code",
            Kind::Test => "test or regression",
            Kind::Decision => "decision",
            Kind::OpenProblem => "open problem",
            Kind::Conjecture => "conjecture",
            Kind::Rule => "rule",
        }
    }
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn is_code(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 5 && matches!(b[0], b'E' | b'W') && b[1] == b'-' && digits(&s[2..])
}

fn is_test(s: &str) -> bool {
    match s.split_once('-') {
        Some(("PT" | "DT" | "FT" | "RV", n)) => digits(n),
        Some(("F", n)) => n.len() == 2 && digits(n),
        _ => false,
    }
}

/// `X.n` with X a part number or an appendix letter and n from 1.
fn is_section(s: &str) -> bool {
    match s.split_once('.') {
        Some((x, n)) => {
            let x_ok =
                x.len() == 1 && (x.as_bytes()[0].is_ascii_digit() || "ABCDEFGHIP".contains(x));
            x_ok && digits(n) && n != "0" && !n.starts_with('0')
        }
        None => false,
    }
}

fn classify(id: &str) -> Option<Kind> {
    if is_code(id) {
        Some(Kind::Code)
    } else if is_test(id) {
        Some(Kind::Test)
    } else if id.strip_prefix("OP-").is_some_and(digits) {
        Some(Kind::OpenProblem)
    } else if id.strip_prefix("C-").is_some_and(digits) {
        Some(Kind::Conjecture)
    } else if id.strip_prefix('D').is_some_and(digits) {
        Some(Kind::Decision)
    } else if is_section(id) {
        Some(Kind::Section)
    } else {
        None
    }
}

/// The runs of letters, digits, `.` and `-` of a line, each with the word before it; `..` splits a
/// run (`D1..D25`), and a final `.` or `-` is not part of it.
fn words(line: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut prev = String::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, prev: &mut String, out: &mut Vec<(String, String)>| {
        for part in cur.split("..") {
            let part = part
                .trim_end_matches(['.', '-'])
                .trim_start_matches(['.', '-']);
            if !part.is_empty() {
                out.push((prev.clone(), part.to_string()));
                *prev = part.to_string();
            }
        }
        cur.clear();
    };
    for c in line.chars() {
        if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
            cur.push(c);
        } else {
            flush(&mut cur, &mut prev, &mut out);
            if c == '\'' {
                // `5.0's` is one word.
                prev.push('\'');
            }
        }
    }
    flush(&mut cur, &mut prev, &mut out);
    out
}

const STATEMENT_WORDS: [&str; 6] = [
    "Theorem",
    "Theorems",
    "Definition",
    "Definitions",
    "Lemma",
    "Lemmas",
];

/// The references of one line: (kind, identifier). A statement is named as `Theorem 3.1`.
fn line_references(line: &str) -> Vec<(Kind, String)> {
    let mut out = Vec::new();
    // After `Theorems`, the numbers that follow (`3.4, 3.5`, `3.1 and 3.2`) name statements too.
    let mut statement: Option<String> = None;
    for (prev, w) in words(line) {
        if STATEMENT_WORDS.contains(&prev.as_str()) {
            statement = Some(prev.trim_end_matches('s').to_string());
        }
        if let Some(singular) = &statement {
            let numbered =
                w.contains('.') && w.chars().next().is_some_and(|c| c.is_ascii_alphanumeric());
            if numbered {
                // `Theorems 3.1-3.3` names two statements.
                for part in w.split('-').filter(|p| p.contains('.')) {
                    out.push((Kind::Statement, format!("{singular} {part}")));
                }
                continue;
            }
            if !matches!(w.as_str(), "and" | "or") {
                statement = None;
            }
        }
        if matches!(
            prev.as_str(),
            "Appendix" | "Annex" | "Appendices" | "Annexes"
        ) && w.len() == 1
            && w.chars().all(|c| c.is_ascii_uppercase())
        {
            out.push((Kind::Appendix, w));
            continue;
        }
        if matches!(prev.as_str(), "Part" | "Parts") {
            for part in w.split('-') {
                if !part.is_empty() && part.chars().all(|c| "0IVX".contains(c)) {
                    out.push((Kind::Part, part.to_string()));
                }
            }
            continue;
        }
        // A version is not a section: `VERAI 4.1`, `AURA 3.2`.
        if matches!(prev.as_str(), "VERAI" | "AURA") {
            continue;
        }
        if let Some(kind) = classify(&w) {
            out.push((kind, w));
        }
    }
    out.extend(rule_references(line).into_iter().map(|r| (Kind::Rule, r)));
    out
}

/// Names of rules as written in parentheses: `(Let)`, `(let-push)`, `(S-Ref)`.
fn rule_shaped(name: &str) -> bool {
    let b = name.as_bytes();
    let first_ok = b.first().is_some_and(|c| c.is_ascii_alphabetic());
    first_ok
        && name
            .split('-')
            .all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_alphanumeric()))
}

/// The parenthesised names of `line` that are references to rules, by the reading of the module
/// documentation; `defined` decides the first case later, so every parenthesised name that may be
/// a rule is returned with a flag saying whether it must be one.
fn parenthesised(line: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0;
    while let Some(open) = line[i..].find('(') {
        let start = i + open;
        i = start + 1;
        // `f(x)` is a call, not a parenthesised name.
        if start > 0 && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_') {
            continue;
        }
        let Some(len) = line[start + 1..].find(')') else {
            break;
        };
        let name = &line[start + 1..start + 1 + len];
        // A single letter is an appendix or a variable, never a rule: `typing rules (C)`.
        if name.len() < 2 || !rule_shaped(name) || classify(name).is_some() {
            continue;
        }
        let distinctive = name.contains('-')
            && (name
                .split('-')
                .next()
                .is_some_and(|p| p.len() <= 2 && p.bytes().all(|c| c.is_ascii_uppercase()))
                || name.bytes().all(|c| c.is_ascii_lowercase() || c == b'-'));
        let before: Vec<&str> = line[..start].split_whitespace().collect();
        let after_rule_word = before
            .last()
            .is_some_and(|w| matches!(w.trim_end_matches(':'), "rule" | "rules"));
        out.push((name.to_string(), distinctive || after_rule_word));
    }
    out
}

fn rule_references(line: &str) -> Vec<String> {
    parenthesised(line).into_iter().map(|(n, _)| n).collect()
}

/// Everything the document defines, by kind.
#[derive(Default)]
struct Defined {
    ids: BTreeSet<(Kind, String)>,
    /// Identifiers that a sentence of the document says are retired, withdrawn or not used.
    retired: BTreeSet<String>,
}

fn definitions(files: &[File]) -> Defined {
    let mut d = Defined::default();
    for f in files {
        let mut in_block = false;
        for line in f.text.lines() {
            if line.starts_with("```") {
                in_block = !in_block;
                continue;
            }
            if in_block {
                // A rule: `(Name)` at the start of a line of a code block.
                if let Some(rest) = line.strip_prefix('(')
                    && let Some(end) = rest.find(')')
                    && rule_shaped(&rest[..end])
                {
                    d.ids.insert((Kind::Rule, rest[..end].to_string()));
                }
                continue;
            }
            let heading = line.trim_start_matches('#');
            if line.starts_with("## ") || line.starts_with("### ") {
                if let Some(id) = heading.split_whitespace().next()
                    && is_section(id)
                {
                    d.ids.insert((Kind::Section, id.to_string()));
                }
            } else if line.starts_with("# ") {
                let mut w = heading.split_whitespace();
                match (w.next(), w.next()) {
                    (Some("APPENDIX" | "ANNEX"), Some(x)) => {
                        d.ids
                            .insert((Kind::Appendix, x.trim_end_matches(':').to_string()));
                    }
                    (Some("PART"), Some(x)) => {
                        d.ids
                            .insert((Kind::Part, x.trim_end_matches(':').to_string()));
                    }
                    _ => {}
                }
            }
            // `- **D.2 Preservation`: an item of Appendix D.
            if let Some(rest) = line.strip_prefix("- **")
                && let Some(id) = rest.split_whitespace().next()
                && is_section(id)
            {
                d.ids.insert((Kind::Section, id.to_string()));
            }
            // A statement or an entry in bold: `**Theorem 3.1 (`, `**D13 (`, `**C-1 (`.
            for piece in line.split("**").skip(1).step_by(2) {
                let mut w = piece.split_whitespace();
                let first = w.next().unwrap_or_default();
                if STATEMENT_WORDS.contains(&first) {
                    if let Some(n) = w.next() {
                        let n = n.trim_end_matches(['.', ':', ')']);
                        d.ids.insert((Kind::Statement, format!("{first} {n}")));
                    }
                } else {
                    let id = first.trim_end_matches(['.', ':']);
                    if matches!(classify(id), Some(Kind::Decision | Kind::Conjecture)) {
                        d.ids
                            .insert((classify(id).unwrap_or(Kind::Decision), id.to_string()));
                    }
                }
            }
            // A row of a table: `| E-101 |`, `| PT-1 |`, `| RV-01 |`.
            if let Some(cell) = line.strip_prefix('|').and_then(|r| r.split('|').next()) {
                let cell = cell.trim();
                if let Some(kind @ (Kind::Code | Kind::Test)) = classify(cell) {
                    d.ids.insert((kind, cell.to_string()));
                }
            }
            // An open problem: `OP-1: ...`.
            for (_, w) in words(line) {
                if classify(&w) == Some(Kind::OpenProblem) && line.contains(&format!("{w}:")) {
                    d.ids.insert((Kind::OpenProblem, w));
                }
            }
            // A sentence that retires identifiers.
            for sentence in line.split(". ") {
                if ["retired", "withdrawn", "not used"]
                    .iter()
                    .any(|w| sentence.contains(w))
                {
                    for (_, id) in line_references(sentence) {
                        d.retired.insert(id);
                    }
                }
            }
        }
    }
    d
}

/// The references of `files` that `defined` does not resolve.
fn references(files: &[File], defined: &Defined) -> Vec<Problem> {
    let mut out = Vec::new();
    for f in files {
        let mut in_block = false;
        for (n, line) in f.text.lines().enumerate() {
            if line.starts_with("```") {
                in_block = !in_block;
                continue;
            }
            let mut seen = BTreeSet::new();
            for (kind, id) in line_references(line) {
                if kind == Kind::Rule {
                    continue;
                }
                if !defined.ids.contains(&(kind, id.clone()))
                    && !defined.retired.contains(&id)
                    && seen.insert((kind, id.clone()))
                {
                    out.push(problem(
                        f,
                        n + 1,
                        format!("{} {id} is not defined in the specification", kind.name()),
                    ));
                }
            }
            // The rule defined on this line is not a reference to itself.
            let skip_first = in_block && line.starts_with('(');
            for (k, (name, must_be_rule)) in parenthesised(line).into_iter().enumerate() {
                if skip_first && k == 0 {
                    continue;
                }
                let resolved = defined.ids.contains(&(Kind::Rule, name.clone()))
                    || defined.retired.contains(&name);
                if must_be_rule && !resolved && seen.insert((Kind::Rule, name.clone())) {
                    out.push(problem(
                        f,
                        n + 1,
                        format!("rule ({name}) is not defined in the specification"),
                    ));
                }
            }
            if !in_block {
                out.extend(broken_links(f, n + 1, line));
            }
        }
    }
    out
}

/// The relative Markdown links of `line` whose file does not exist.
fn broken_links(f: &File, line_no: usize, line: &str) -> Vec<Problem> {
    let mut out = Vec::new();
    // Code between backquotes, such as `Cont[kappa](tb, t', eps)`, holds no link.
    let prose: String = line
        .split('`')
        .enumerate()
        .filter(|(i, _)| i % 2 == 0)
        .map(|(_, p)| p)
        .collect::<Vec<_>>()
        .join(" ");
    let mut rest = prose.as_str();
    while let Some(at) = rest.find("](") {
        let after = &rest[at + 2..];
        let Some(end) = after.find(')') else { break };
        let target = &after[..end];
        rest = &after[end..];
        if target.contains("://") || target.starts_with('#') || target.starts_with("mailto:") {
            continue;
        }
        let file = target.split('#').next().unwrap_or_default();
        let base = f.path.parent().unwrap_or(Path::new("."));
        if !file.is_empty() && !base.join(file).exists() {
            out.push(problem(
                f,
                line_no,
                format!("the link to {target} names no file"),
            ));
        }
    }
    out
}
