//! `aurac doc-check`: the specification of AURA is the source, and the code mirrors it (H.0).
//!
//! On the Markdown files of a specification directory (docs/spec/aura-3.3/), it checks:
//!
//! 1. **Mirrors.** The reserved words of A.1 are [`aura_syntax::KEYWORDS`], in order; every word that a
//!    production of A.2 to A.6 writes in quotes is reserved in AURA or VERAI, or is a contextual keyword
//!    of A.1 or a name of [`CONTEXTUAL`]; the rows of Appendix D are [`UiCode`], in order and verbatim;
//!    and prelude/prelude.aura declares what B.1, B.2 and 4.5 do for the names of the kind "source".
//! 2. **References** (A-02). Every reference to a section, part, appendix, statement, decision, finding,
//!    test, regression, claim, assumption, milestone, entry of the register or diagnostic code resolves
//!    to a definition in the specification, and every relative link names a file. A reference written
//!    "VERAI 5.1 X" resolves in the specification of VERAI beside it.
//! 3. **The plan** (A-10, R-23). [`MILESTONES`] is I.2 in machine-readable form: the same milestones, in
//!    order, each with the regressions and tests that its *Exit* names. Their dependencies have no cycle,
//!    every criterion that is not a test is defined where the table says, and no criterion has a date, a
//!    count of weeks or a performance threshold.
//! 4. **The pilot** (R-19). DECISIONS.md holds its report.

use aura_syntax::ast::{AuraDecl, StyleName};
use aura_syntax::{KEYWORDS, UiCode, parse, print};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use verai_syntax::ast::DeclKind;
use verai_syntax::{Code, Ext, FileId, Keyword, Program, ReservedTy, parse_source, print_program};

/// What a run without problems has shown.
pub const CHECKED: &str = "the mirrors of Appendices A, B and D equal the specification, every reference in \
                           it resolves, and the plan of Annex I is consistent";

/// Something the specification and the code disagree on, or a reference that resolves to nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// The file.
    pub file: String,
    /// The line, from 1; 0 when no line is at fault.
    pub line: usize,
    /// What is wrong.
    pub msg: String,
}

/// A milestone of I.2.
#[derive(Clone, Copy, Debug)]
pub struct Milestone {
    /// Its name.
    pub id: &'static str,
    /// The milestones that finish before it starts.
    pub needs: &'static [&'static str],
    /// The tests and regressions that its exit criteria name.
    pub tests: &'static [&'static str],
    /// The other criteria: words of the text, with the section that defines what they name.
    pub artefacts: &'static [(&'static str, &'static str)],
}

/// The milestones of I.2. A change there is a change here.
pub const MILESTONES: [Milestone; 8] = [
    Milestone {
        id: "S-M0",
        needs: &[],
        tests: &[
            "A-01", "A-02", "A-10", "R-17", "R-19", "R-23", "R-24", "R-34", "R-05", "R-12",
        ],
        artefacts: &[
            ("fixpoint on at least 60 programs", "H.1"),
            ("agree on that corpus", "H.1"),
            ("`aurac doc-check` green", "H.0"),
            ("`skills/aura/SKILL.md` written", "H.1"),
        ],
    },
    Milestone {
        id: "S-M1",
        needs: &["S-M0"],
        tests: &[
            "A-04", "A-05", "A-08", "R-03", "R-06", "R-11", "R-16", "R-32", "R-33", "R-37", "PT-A3",
        ],
        artefacts: &[("the soak harness running nightly", "H.3")],
    },
    Milestone {
        id: "S-M2",
        needs: &["S-M1"],
        tests: &[
            "A-06", "A-07", "R-01", "R-02", "R-07", "R-13", "R-21", "R-25", "R-28", "R-29", "R-30",
            "R-31", "R-39", "R-18", "R-27", "R-38", "R-41", "DT-A4", "PT-A6",
        ],
        artefacts: &[
            ("an attack round with the tool", "I.2"),
            ("golden contrast set green", "C.1"),
        ],
    },
    Milestone {
        id: "S-M3",
        needs: &["S-M2"],
        tests: &[
            "PT-A2", "A-09", "R-09", "R-10", "R-14", "R-20", "R-26", "R-27", "R-38", "R-41",
            "R-18", "PT-A5",
        ],
        artefacts: &[
            ("E.2, E.4, E.5, E.8, E.10 and E.11 build", "E.2"),
            ("the axe differential at zero", "C.8"),
        ],
    },
    Milestone {
        id: "E-M0",
        needs: &["S-M3"],
        tests: &["PT-A1", "DT-A3", "DT-A5", "R-15", "R-22", "R-34", "R-35"],
        artefacts: &[("E.6 gives its stated verdicts", "E.6")],
    },
    Milestone {
        id: "E-M1",
        needs: &["E-M0"],
        tests: &["A-09", "PT-A4", "R-05", "R-12", "R-36", "R-40"],
        artefacts: &[
            ("E.1..E.11 all build", "E.1"),
            ("PROTOCOL.md frozen and hash-pinned", "I.4"),
        ],
    },
    Milestone {
        id: "E-M2",
        needs: &["E-M1"],
        tests: &["DT-A2", "PT-A3", "A-03", "R-04", "R-08", "R-37", "R-42"],
        artefacts: &[("the measurement written up", "I.4")],
    },
    Milestone {
        id: "E-M3",
        needs: &["E-M2"],
        tests: &[],
        artefacts: &[
            ("every A- and R-regression green", "H.3"),
            ("a 48-hour soak clean", "H.3"),
            ("reproduces the UC-1 numbers from the lockfile", "I.4"),
        ],
    },
];

/// The words that productions of A.2 to A.6 write in quotes and that are plain names everywhere else,
/// besides the contextual keywords that A.1 lists.
pub const CONTEXTUAL: [&str; 21] = [
    "column",
    "flow",
    "overlay",
    "regular",
    "bold",
    "security",
    "a11y",
    "roots",
    "headings",
    "heading",
    "passthrough",
    "interactive",
    "in",
    "within",
    "presentational",
    "inherit",
    "hidden",
    "root",
    "needs",
    "item",
    "px",
];

struct File {
    name: String,
    path: PathBuf,
    text: String,
}

fn read_dir(dir: &Path) -> Result<Vec<File>, String> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("cannot read {}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .collect();
    paths.sort();
    if paths.is_empty() {
        return Err(format!("{} holds no Markdown file", dir.display()));
    }
    paths.into_iter().map(read).collect()
}

fn read(path: PathBuf) -> Result<File, String> {
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?
        .replace("\r\n", "\n");
    let name = path.to_string_lossy().replace('\\', "/");
    Ok(File { name, path, text })
}

/// Runs every check on the specification in `dir`. `Err` when something cannot be read.
pub fn check(dir: &Path) -> Result<Vec<Problem>, String> {
    let files = read_dir(dir)?;
    let core = read_dir(&dir.join("../verai-5.1"))?;
    // The specification is in docs/spec/aura-3.3/.
    let root = dir.join("../../..");
    let prelude = read(root.join("prelude/prelude.aura"))?;
    let decisions = read(root.join("DECISIONS.md"))?;
    let mut out = Vec::new();
    lexical(&files, &mut out);
    codes(&files, &mut out);
    names_of_the_prelude(&files, &prelude, &mut out);
    let defined = definitions(&files);
    references(&files, &defined, &definitions(&core), &mut out);
    plan(&files, &defined, &mut out);
    let report = decisions
        .text
        .lines()
        .any(|l| l.starts_with("## D-014 ") && l.contains("R-19"));
    if !report {
        out.push(problem(
            &decisions,
            0,
            "D-014, the report of the syntax pilot (R-19), is not there",
        ));
    }
    Ok(out)
}

fn problem(file: &File, line: usize, msg: impl Into<String>) -> Problem {
    Problem {
        file: file.name.clone(),
        line,
        msg: msg.into(),
    }
}

fn nowhere(msg: impl Into<String>) -> Problem {
    Problem {
        file: "the specification".to_string(),
        line: 0,
        msg: msg.into(),
    }
}

/// The section with the heading `## id `: its file, the line of the heading, and its text.
fn section<'a>(files: &'a [File], id: &str) -> Option<(&'a File, usize, &'a str)> {
    heading(files, &format!("## {id} "))
}

fn heading<'a>(files: &'a [File], start: &str) -> Option<(&'a File, usize, &'a str)> {
    files.iter().find_map(|f| {
        let at = if f.text.starts_with(start) {
            0
        } else {
            f.text.find(&format!("\n{start}"))? + 1
        };
        let rest = &f.text[at..];
        let end = ["\n## ", "\n# "]
            .iter()
            .filter_map(|h| rest[3..].find(h).map(|i| i + 3))
            .min()
            .unwrap_or(rest.len());
        Some((f, f.text[..at].matches('\n').count() + 1, &rest[..end]))
    })
}

/// The code blocks of a text.
fn blocks(text: &str) -> Vec<&str> {
    text.split("```\n").skip(1).step_by(2).collect()
}

// ---- mirrors ------------------------------------------------------------------------------------

fn lexical(files: &[File], out: &mut Vec<Problem>) {
    let Some((file, line, a1)) = section(files, "A.1") else {
        out.push(nowhere("no section A.1"));
        return;
    };
    let Some((words, rest)) = a1
        .split_once("Reserved words added to those of VERAI 5.1: ")
        .and_then(|(_, r)| r.split_once('.'))
    else {
        out.push(problem(file, line, "A.1 has no list of reserved words"));
        return;
    };
    let words: Vec<&str> = words.split(',').map(str::trim).collect();
    if words != KEYWORDS {
        out.push(problem(
            file,
            line,
            "the reserved words of A.1 differ from `KEYWORDS` of aura-syntax",
        ));
    }
    let contextual: BTreeSet<&str> = rest
        .split("are contextual keywords")
        .next()
        .unwrap_or_default()
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .collect();
    for id in ["A.2", "A.3", "A.4", "A.5", "A.6"] {
        let Some((file, line, text)) = section(files, id) else {
            out.push(nowhere(format!("no section {id}")));
            continue;
        };
        for t in terminals(text) {
            let word = t.starts_with(|c: char| c.is_ascii_alphabetic());
            let known = KEYWORDS.contains(&t)
                || Keyword::lookup(t).is_some()
                || ReservedTy::lookup(t).is_some()
                || contextual.contains(t)
                || CONTEXTUAL.contains(&t)
                || StyleName::ALL.iter().any(|n| n.as_str() == t);
            if word && !known {
                out.push(problem(
                    file,
                    line,
                    format!("`{t}` of {id} is neither a reserved word nor a contextual keyword"),
                ));
            }
        }
    }
}

/// What the productions of a section write in quotes.
fn terminals(text: &str) -> BTreeSet<&str> {
    blocks(text)
        .into_iter()
        .flat_map(str::lines)
        .map(|l| l.split(" -- ").next().unwrap_or(l))
        .flat_map(|l| l.split('\'').skip(1).step_by(2))
        .filter(|t| !t.is_empty() && !t.contains(' '))
        .collect()
}

fn codes(files: &[File], out: &mut Vec<Problem>) {
    let Some((file, line, text)) = heading(files, "# APPENDIX D: ") else {
        out.push(nowhere("no Appendix D"));
        return;
    };
    let mut ours = UiCode::ALL.iter();
    for (n, l) in text.lines().enumerate() {
        // A cell may hold an escaped bar, but no row of this table does.
        let cells: Vec<&str> = l.split('|').map(str::trim).collect();
        let row = cells.len() == 4 && (cells[1].starts_with("UI-") || cells[1] == "ICE-A1");
        if !row {
            continue;
        }
        let at = line + n;
        match ours.next() {
            Some(c) if c.as_str() != cells[1] => {
                out.push(problem(
                    file,
                    at,
                    format!(
                        "this row is {}, and `UiCode` has {} there",
                        cells[1],
                        c.as_str()
                    ),
                ));
                return;
            }
            Some(c) if c.meaning() != cells[2] => out.push(problem(
                file,
                at,
                format!("the meaning of {} differs from `UiCode`", c.as_str()),
            )),
            Some(_) => {}
            None => out.push(problem(file, at, format!("`UiCode` has no {}", cells[1]))),
        }
    }
    for c in ours {
        let msg = format!("Appendix D has no row for {}", c.as_str());
        out.push(problem(file, line, msg));
    }
}

/// The kind and the name of a declaration that VERAI has too.
fn name<X: Ext>(d: &DeclKind<X>) -> Option<String> {
    Some(match d {
        DeclKind::Type(t) => format!("type {}", t.name.text),
        DeclKind::Alias(a) => format!("alias {}", a.name.text),
        DeclKind::Effect(e) => format!("effect {}", e.name.text),
        DeclKind::Permission(n) => format!("permission {}", n.text),
        DeclKind::Primitive(p) => format!("primitive {}", p.name.text),
        DeclKind::Def(d) => format!("def {}", d.name.text),
        DeclKind::Ext(_) => return None,
    })
}

/// The declarations of a text of AURA, by kind and name, each printed.
fn declarations(text: &str) -> Result<BTreeMap<String, String>, String> {
    let program = parse(FileId(0), text).map_err(|e| e[0].to_string())?;
    let mut out = BTreeMap::new();
    for d in program.decls {
        let name = match &d.kind {
            DeclKind::Ext(AuraDecl::Fsm(f)) => Some(format!("fsm {}", f.name.text)),
            d => name(d),
        };
        let one = Program { decls: vec![d] };
        out.extend(name.map(|n| (n, print(&one))));
    }
    Ok(out)
}

/// The same of a text of VERAI, where the words that A.1 reserves are names.
fn core_declarations(text: &str) -> Result<BTreeMap<String, String>, String> {
    let program = parse_source(FileId(0), text).map_err(|e| e[0].to_string())?;
    let mut out = BTreeMap::new();
    for d in program.decls {
        let name = name(&d.kind);
        let one = Program { decls: vec![d] };
        out.extend(name.map(|n| (n, print_program(&one))));
    }
    Ok(out)
}

/// The names of the kind "source" of B.2 (D39), with the alias of B.4 and the machine of 4.5.
const SOURCE: [&str; 24] = [
    "effect Dom",
    "effect Clock",
    "effect Fetch",
    "effect Storage",
    "effect Navigate",
    "permission Consent",
    "type Politeness",
    "type Step",
    "alias Request",
    "alias Response",
    "type NodeRef",
    "type NonEmptyStr",
    "type Url",
    "type Money",
    "type SubToken",
    "type TrapToken",
    "type NavToken",
    "alias Percentage",
    "primitive showBool",
    "primitive showMoney",
    "primitive strContains",
    "primitive nesToStr",
    "primitive urlToStr",
    "fsm Resource",
];

fn names_of_the_prelude(files: &[File], prelude: &File, out: &mut Vec<Problem>) {
    let ours = match declarations(&prelude.text) {
        Ok(d) => d,
        Err(e) => {
            out.push(problem(prelude, 0, format!("does not parse: {e}")));
            return;
        }
    };
    let row_h =
        "<SigRead, SigWrite, FsmRead, FsmSend, Dom, Clock, Fetch, Storage, Navigate, Telemetry>";
    let mut spec = BTreeMap::new();
    for id in ["B.1", "B.2", "4.5"] {
        let Some((file, line, text)) = section(files, id) else {
            out.push(nowhere(format!("no section {id}")));
            continue;
        };
        for b in blocks(text) {
            // B.1: "in the prelude text it is written out".
            let text = b.replace("! H", &format!("! {row_h}"));
            let found = if id == "4.5" {
                declarations(&text)
            } else {
                core_declarations(&text)
            };
            match found {
                Ok(d) => spec.extend(d),
                Err(e) => out.push(problem(file, line, format!("a block does not parse: {e}"))),
            }
        }
    }
    if let Some((_, _, b4)) = section(files, "B.4")
        && let Some(alias) = b4.split('`').find(|s| s.starts_with("alias Percentage"))
        && let Ok(d) = declarations(&alias.replace("\\|", "|"))
    {
        spec.extend(d);
    }
    for name in SOURCE {
        match (spec.get(name), ours.get(name)) {
            (None, _) => out.push(nowhere(format!(
                "B.1, B.2, B.4 and 4.5 do not declare `{name}`"
            ))),
            (_, None) => out.push(problem(prelude, 0, format!("`{name}` is missing"))),
            (Some(a), Some(b)) if a != b => {
                let msg = format!("`{name}` is declared otherwise in the specification");
                out.push(problem(prelude, 0, msg));
            }
            _ => {}
        }
    }
    for name in ours.keys().filter(|n| !SOURCE.contains(&n.as_str())) {
        let msg = format!("`{name}` is not a name that source may use (B.2)");
        out.push(problem(prelude, 0, msg));
    }
}

// ---- references ---------------------------------------------------------------------------------

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// `X.n`: a section. A number with two decimals is a ratio and not one.
fn is_section(s: &str) -> bool {
    s.split_once('.').is_some_and(|(x, n)| {
        let letter = x.len() == 1 && "ABCDEFGHI".contains(x);
        let number = x.len() == 1 && digits(x) && n.len() == 1;
        (letter || number) && digits(n) && n.len() <= 2 && !n.starts_with('0')
    })
}

/// True if `s` has the form of an identifier that the specification defines.
fn is_reference(s: &str) -> bool {
    if is_section(s) || s == "ICE-A1" {
        return true;
    }
    if s.strip_prefix(['D', 'U']).is_some_and(digits) {
        return true;
    }
    let Some((prefix, rest)) = s.split_once('-') else {
        return false;
    };
    match prefix {
        "UI" | "E" | "W" if rest.len() == 3 => digits(rest),
        "R" | "H" => rest.len() == 2 && digits(rest),
        "A" => rest.len() <= 2 && digits(rest),
        "PT" | "DT" => rest.strip_prefix('A').is_some_and(digits),
        "S" | "E" => rest.strip_prefix('M').is_some_and(digits),
        _ => false,
    }
}

const STATEMENTS: [&str; 4] = ["Theorem", "Lemma", "Proposition", "Definition"];

/// The runs of letters, digits, `.` and `-` of a line, each with the words before it.
fn words(line: &str) -> Vec<&str> {
    line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '\''))
        .flat_map(|w| w.split(".."))
        .map(|w| w.trim_matches(['.', '-', '\'']))
        .filter(|w| !w.is_empty())
        .collect()
}

/// The document that a reference points into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Document {
    /// The specification of AURA.
    Here,
    /// The specification of VERAI.
    Core,
    /// An earlier version of AURA, which is not checked.
    Old,
}

/// The references of a line, each with its document.
fn line_references(line: &str) -> Vec<(String, Document)> {
    let mut out = Vec::new();
    for part in line.split([')', ';', ':']).flat_map(|p| p.split(". ")) {
        phrase_references(part, &mut out);
    }
    out
}

fn phrase_references(phrase: &str, out: &mut Vec<(String, Document)>) {
    let words = words(phrase);
    // "VERAI 5.1 H.3 and H.4": the references that follow the name of the document are to it, up to a
    // word that is no part of such a list.
    let mut core = Document::Here;
    let mut i = 0;
    while let Some(&w) = words.get(i) {
        i += 1;
        let base = w.trim_end_matches("'s");
        if base == "VERAI" || base == "AURA" {
            // Its version is not a section.
            let version = words.get(i).copied().filter(|v| is_version(v));
            i += usize::from(version.is_some());
            core = match (base, version) {
                ("VERAI", _) => Document::Core,
                (_, Some(v)) if v != "3.3" => Document::Old,
                _ => Document::Here,
            };
            continue;
        }
        let singular = w.trim_end_matches('s');
        if STATEMENTS.contains(&singular) {
            while let Some(n) = words.get(i).filter(|n| n.contains('.') || **n == "and") {
                if *n != "and" {
                    out.push((format!("{singular} {n}"), core));
                }
                i += 1;
            }
            continue;
        }
        if matches!(w, "Part" | "Parts" | "Appendix" | "Appendices" | "Annex") {
            let kind = if w.starts_with('P') {
                "Part"
            } else {
                "Appendix"
            };
            while let Some(n) = words.get(i) {
                let parts: Vec<&str> = n.split('-').collect();
                let ok = |p: &&str| {
                    if kind == "Part" {
                        !p.is_empty() && p.chars().all(|c| "0IVX".contains(c))
                    } else {
                        p.len() == 1 && p.chars().all(|c| c.is_ascii_uppercase())
                    }
                };
                if !parts.iter().all(ok) {
                    break;
                }
                out.extend(parts.iter().map(|p| (format!("{kind} {p}"), core)));
                i += 1;
                if matches!(words.get(i), Some(&"and" | &"to")) {
                    i += 1;
                }
            }
            continue;
        }
        // A range of sections, `5.2-5.8`.
        let (a, b) = w.split_once('-').unwrap_or((w, ""));
        if is_section(a) && is_section(b) {
            out.extend([(a.to_string(), core), (b.to_string(), core)]);
        } else if is_reference(w) {
            out.push((w.to_string(), core));
        } else if !matches!(
            w,
            "and" | "or" | "section" | "sections" | "rule" | "to" | "point"
        ) {
            core = Document::Here;
        }
    }
}

fn is_version(s: &str) -> bool {
    s.split('.').all(digits)
}

fn definitions(files: &[File]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for l in files.iter().flat_map(|f| f.text.lines()) {
        let title = l.trim_start_matches('#').trim_start();
        if l.starts_with('#') {
            let mut w = title.split_whitespace();
            let (first, second) = (w.next().unwrap_or_default(), w.next().unwrap_or_default());
            let second = second.trim_end_matches(':');
            match first {
                "PART" => out.insert(format!("Part {second}")),
                "APPENDIX" | "ANNEX" => out.insert(format!("Appendix {second}")),
                id => out.insert(id.trim_end_matches(['.', ':']).to_string()),
            };
        }
        // `**D30 (`, `**U2 (`, `**A-1.**`, `**S-M0: `, `**Theorem 2.4 (`, `**D.2 Preservation`.
        for bold in l.split("**").skip(1).step_by(2) {
            let mut w = bold.split_whitespace();
            let first = w
                .next()
                .unwrap_or_default()
                .trim_end_matches(['.', ':', ',']);
            if STATEMENTS.contains(&first) {
                let n = w.next().unwrap_or_default();
                out.insert(format!("{first} {}", n.trim_end_matches(['.', ':', ')'])));
            } else {
                out.insert(first.to_string());
            }
        }
        // A row of a table: `| R-01 | ..`.
        if let Some(cell) = l.strip_prefix('|').and_then(|r| r.split('|').next()) {
            out.insert(cell.trim().to_string());
        }
    }
    // A code that VERAI's table has.
    out.extend(Code::ALL.iter().map(|c| c.as_str().to_string()));
    out
}

fn references(
    files: &[File],
    defined: &BTreeSet<String>,
    core: &BTreeSet<String>,
    out: &mut Vec<Problem>,
) {
    for f in files {
        let mut block = false;
        for (n, l) in f.text.lines().enumerate() {
            block ^= l.starts_with("```");
            let mut seen = BTreeSet::new();
            for (id, document) in line_references(l) {
                let (resolved, whose) = match document {
                    Document::Here => (defined.contains(&id), "the"),
                    Document::Core => (core.contains(&id), "VERAI's"),
                    Document::Old => continue,
                };
                if !resolved && seen.insert(id.clone()) {
                    let msg = format!("{id} is not defined in {whose} specification");
                    out.push(problem(f, n + 1, msg));
                }
            }
            if !block {
                links(f, n + 1, l, out);
            }
        }
    }
}

/// The relative links of a line whose file does not exist.
fn links(f: &File, line: usize, text: &str, out: &mut Vec<Problem>) {
    let prose: String = text.split('`').step_by(2).collect::<Vec<_>>().join(" ");
    for after in prose.split("](").skip(1) {
        let target = after.split(')').next().unwrap_or_default();
        let file = target.split('#').next().unwrap_or_default();
        let base = f.path.parent().unwrap_or(Path::new("."));
        // `decode[t](e)` is no link.
        if file.contains(['.', '/']) && !target.contains(':') && !base.join(file).exists() {
            let msg = format!("the link to {target} names no file");
            out.push(problem(f, line, msg));
        }
    }
}

// ---- the plan -----------------------------------------------------------------------------------

fn plan(files: &[File], defined: &BTreeSet<String>, out: &mut Vec<Problem>) {
    let Some((file, line, i2)) = section(files, "I.2") else {
        out.push(nowhere("no section I.2"));
        return;
    };
    let items: Vec<(usize, &str, &str)> = i2
        .lines()
        .enumerate()
        .filter_map(|(n, l)| {
            let (id, text) = l.strip_prefix("- **")?.split_once(": ")?;
            is_reference(id).then_some((line + n, id, text))
        })
        .collect();
    let ids: Vec<&str> = items.iter().map(|(_, id, _)| *id).collect();
    let ours: Vec<&str> = MILESTONES.iter().map(|m| m.id).collect();
    if ids != ours {
        let msg = format!("the milestones of I.2 are {ids:?}, and `MILESTONES` has {ours:?}");
        out.push(problem(file, line, msg));
        return;
    }
    out.extend(
        cycle(&MILESTONES)
            .map(|id| problem(file, line, format!("the milestone {id} depends on itself"))),
    );
    for (m, (at, id, text)) in MILESTONES.iter().zip(items) {
        let Some((_, exit)) = text.split_once("*Exit:* ") else {
            out.push(problem(file, at, format!("{id} has no exit criteria")));
            continue;
        };
        let named = tests(exit);
        let ours: BTreeSet<String> = m.tests.iter().map(ToString::to_string).collect();
        for t in named.symmetric_difference(&ours) {
            let msg = format!("the exit of {id} and `MILESTONES` disagree on {t}");
            out.push(problem(file, at, msg));
        }
        for t in &named {
            if !defined.contains(t) {
                out.push(problem(
                    file,
                    at,
                    format!("{t}, in the exit of {id}, is not defined"),
                ));
            }
        }
        for (words, whence) in m.artefacts {
            if !exit.contains(words) {
                let msg = format!("the exit of {id} no longer says \"{words}\"");
                out.push(problem(file, at, msg));
            }
            if !defined.contains(*whence) {
                let msg = format!("{whence}, which defines \"{words}\", does not exist");
                out.push(problem(file, at, msg));
            }
        }
        if let Some(t) = calendar(exit) {
            let msg = format!("the exit of {id} has a date, a count of weeks or a threshold: {t}");
            out.push(problem(file, at, msg));
        }
    }
}

/// A milestone that depends on itself.
pub fn cycle(milestones: &[Milestone]) -> Option<&'static str> {
    let mut done: BTreeSet<&str> = BTreeSet::new();
    loop {
        let before = done.len();
        for m in milestones {
            if m.needs.iter().all(|n| done.contains(n)) {
                done.insert(m.id);
            }
        }
        if done.len() == before {
            return milestones
                .iter()
                .map(|m| m.id)
                .find(|id| !done.contains(id));
        }
    }
}

/// The tests and regressions that an exit names, with `R-28 to R-31` written out.
fn tests(exit: &str) -> BTreeSet<String> {
    let is_test =
        |w: &&str| is_reference(w) && ["A-", "R-", "PT-", "DT-"].iter().any(|p| w.starts_with(p));
    let words = words(exit);
    let mut out: BTreeSet<String> = words
        .iter()
        .filter(|w| is_test(w))
        .map(ToString::to_string)
        .collect();
    for w in words.windows(3) {
        if let [a, "to", b] = w
            && is_test(a)
            && is_test(b)
            && let (Some((p, a)), Some((_, b))) = (a.split_once('-'), b.split_once('-'))
            && let (Ok(a), Ok(b)) = (a.parse::<u32>(), b.parse::<u32>())
        {
            out.extend((a..=b).map(|n| format!("{p}-{n:02}")));
        }
    }
    out
}

/// A word of a calendar or a measure of speed (R-23).
fn calendar(exit: &str) -> Option<&str> {
    const WORDS: [&str; 24] = [
        "week",
        "weeks",
        "month",
        "months",
        "quarter",
        "deadline",
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
        "ms",
        "milliseconds",
        "seconds",
        "minutes",
        "faster",
        "latency",
    ];
    words(exit).into_iter().find(|w| {
        let lower = w.to_ascii_lowercase();
        let year = w.len() == 4 && digits(w) && w.starts_with("20");
        let date = w.len() == 10 && w.starts_with("20") && w.matches('-').count() == 2;
        let measure = w.strip_suffix("ms").is_some_and(digits);
        WORDS.contains(&lower.as_str()) || year || date || measure
    })
}

#[cfg(test)]
mod tests_of_the_reader {
    use super::*;

    fn found(line: &str) -> Vec<String> {
        line_references(line)
            .into_iter()
            .filter(|(_, d)| *d != Document::Old)
            .map(|(id, d)| {
                if d == Document::Core {
                    format!("VERAI {id}")
                } else {
                    id
                }
            })
            .collect()
    }

    #[test]
    fn a_reference_is_read_with_the_document_it_points_into() {
        assert_eq!(
            found("see 4.2 and VERAI 5.1 H.4 (A.6)"),
            ["4.2", "VERAI H.4", "VERAI A.6"]
        );
        assert_eq!(
            found("Theorems 3.3 and 4.4, UI-601..617"),
            ["Theorem 3.3", "Theorem 4.4", "UI-601"]
        );
        assert_eq!(found("(VERAI 5.1 I.7), E-M0"), ["VERAI I.7", "E-M0"]);
        assert_eq!(found("Part XXIV of AURA 2.1 Part XXIV"), ["Part XXIV"]);
        assert_eq!(
            found("Parts II-VIII, AURA 3.2 said R-28 to R-31"),
            ["Part II", "Part VIII", "R-28", "R-31"]
        );
        assert_eq!(found("passes at 4.51 and 14.03"), Vec::<String>::new());
    }

    #[test]
    fn a_cycle_among_milestones_is_found() {
        let m = |id, needs| Milestone {
            id,
            needs,
            tests: &[],
            artefacts: &[],
        };
        assert_eq!(cycle(&MILESTONES), None);
        assert_eq!(
            cycle(&[m("a", &["b"]), m("b", &["a"]), m("c", &[])]),
            Some("a")
        );
    }

    #[test]
    fn a_criterion_with_a_date_or_a_threshold_is_found() {
        assert_eq!(calendar("R-37 green in 16 weeks"), Some("weeks"));
        assert_eq!(calendar("a check takes 200ms"), Some("200ms"));
        assert_eq!(calendar("done by 2027"), Some("2027"));
        assert_eq!(calendar("a 48-hour soak clean; at least 60 programs"), None);
    }

    #[test]
    fn a_range_of_regressions_is_written_out() {
        let all: Vec<String> = tests("A-06, R-28 to R-30 green").into_iter().collect();
        assert_eq!(all, ["A-06", "R-28", "R-29", "R-30"]);
    }
}
