//! `aurac doc-check` on the specification as it is, and on copies with one thing wrong: a check that
//! cannot fail checks nothing. Regressions A-02, A-10, R-19 and R-23 (H.3).

mod common;

use aurac::doc_check::check;
use common::{read, repo};
use std::path::{Path, PathBuf};

#[test]
fn the_specification_and_the_code_agree() {
    let problems = check(&repo("docs/spec/aura-3.3")).expect("the specification can be read");
    let text: Vec<String> = problems
        .iter()
        .map(|p| format!("{}:{}: {}", p.file, p.line, p.msg))
        .collect();
    assert!(problems.is_empty(), "{}", text.join("\n"));
}

/// A copy of what doc-check reads, removed when the test ends.
struct Copy(PathBuf);

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn copy(name: &str) -> Copy {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("doc-check-{name}"));
    let _ = std::fs::remove_dir_all(&root);
    let files = |dir: &str| -> Vec<String> {
        std::fs::read_dir(repo(dir))
            .expect("the directory")
            .map(|e| {
                format!(
                    "{dir}/{}",
                    e.expect("an entry").file_name().to_string_lossy()
                )
            })
            .filter(|p| p.ends_with(".md"))
            .collect()
    };
    let mut all = files("docs/spec/aura-3.3");
    all.extend(files("docs/spec/verai-5.1"));
    all.extend(["prelude/prelude.aura".into(), "DECISIONS.md".into()]);
    for path in all {
        let to = root.join(&path);
        std::fs::create_dir_all(to.parent().expect("a directory")).expect("a directory");
        std::fs::write(to, read(&path)).expect("a copy");
    }
    Copy(root)
}

#[test]
fn each_thing_that_is_wrong_is_found() {
    const A: &str = "docs/spec/aura-3.3/05-grammar-and-elaboration.md";
    const D: &str = "docs/spec/aura-3.3/06-a11y-tables-and-diagnostics.md";
    const I: &str = "docs/spec/aura-3.3/09-plan-and-gates.md";
    // The file, the text to change, the new text, and words of the problem.
    let changes = [
        // Mirrors.
        (
            A,
            "extern, degradation, fallback,",
            "extern, fallback,",
            "reserved words",
        ),
        (A, "'theme' tyid", "'themes' tyid", "`themes` of A.2"),
        (
            D,
            "| UI-104 | Event handler",
            "| UI-104 | An event handler",
            "meaning of UI-104",
        ),
        (D, "| UI-105 |", "| UI-107 |", "this row is UI-107"),
        (
            A,
            "strContains(s: Str, t: Str)",
            "strContains(s: Str)",
            "primitive strContains",
        ),
        (
            "prelude/prelude.aura",
            "Polite | Assertive",
            "Assertive | Polite",
            "type Politeness",
        ),
        (
            "prelude/prelude.aura",
            "type Url\n",
            "type Url\ntype Signal a\n",
            "type Signal",
        ),
        // A-02.
        (
            I,
            "## I.6 Governance",
            "## I.6 Governance (R-77)",
            "R-77 is not defined",
        ),
        (I, "(I.6)", "(I.9)", "I.9 is not defined"),
        (
            I,
            "(VERAI 5.1 I.7)",
            "(VERAI 5.1 I.17)",
            "I.17 is not defined in VERAI's",
        ),
        (
            D,
            "# APPENDIX D:",
            "See Theorem 9.9 and UI-999.\n\n# APPENDIX D:",
            "UI-999",
        ),
        // A-10.
        (I, "- **S-M3: ", "- **S-M4: ", "the milestones of I.2"),
        (
            I,
            "*Exit:* A-04, A-05,",
            "*Exit:* A-04,",
            "disagree on A-05",
        ),
        (
            I,
            "the soak harness running nightly",
            "the soak harness",
            "no longer says",
        ),
        // R-23.
        (
            I,
            "*Exit:* A-04, A-05,",
            "*Exit:* within 6 weeks, A-04, A-05,",
            "count of weeks",
        ),
        // R-19.
        ("DECISIONS.md", "## D-014 ", "## D-914 ", "D-014"),
    ];
    let dir = copy("changes");
    let mut missed = Vec::new();
    for (file, from, to, words) in changes {
        let text = read(file);
        if !text.contains(from) {
            missed.push(format!("{file} does not contain {from:?}"));
            continue;
        }
        let path = dir.0.join(file);
        std::fs::write(&path, text.replacen(from, to, 1)).expect("the change");
        let problems = check(&dir.0.join("docs/spec/aura-3.3")).expect("the copy can be read");
        if !problems.iter().any(|p| p.msg.contains(words)) {
            missed.push(format!("{from:?} -> {to:?} gives {problems:?}"));
        }
        std::fs::write(&path, text).expect("the text back");
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}
