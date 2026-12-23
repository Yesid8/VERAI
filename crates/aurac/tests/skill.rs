//! skills/aura/SKILL.md (S-M0): every program in it parses, every code it names exists, and each program
//! has the verdict that its block is marked with. The blocks are
//!
//! - ` ```aura theme `: the themes that every other block is checked with;
//! - ` ```aura accepted `: no diagnostic at all;
//! - ` ```aura rejected CODE `: rejected, with that code.

mod common;

use aura_syntax::{Code, Severity};
use aurac::Source;
use common::{all, codes, read};

/// Codes of rejected blocks whose pass comes with a later milestone. Until then the block is only parsed.
const LATER: [&str; 1] = ["UI-602"];

#[test]
fn every_program_of_the_skill_has_the_verdict_that_it_says() {
    let text = read("skills/aura/SKILL.md");
    let mut blocks = Vec::new();
    for b in text.split("\n```aura ").skip(1) {
        let (mark, rest) = b.split_once('\n').expect("a block has a line of its own");
        let program = rest.split("\n```").next().unwrap_or(rest);
        blocks.push((mark, program));
    }
    assert!(blocks.len() >= 6, "the skill has {} programs", blocks.len());
    let source = |text: &str| Source {
        path: "SKILL.md".into(),
        text: format!("{text}\n"),
    };
    let theme = blocks
        .iter()
        .find(|(m, _)| *m == "theme")
        .map(|(_, t)| source(t))
        .expect("a block with the themes");
    for (mark, program) in &blocks {
        let program = if *mark == "theme" {
            vec![theme.clone()]
        } else {
            vec![theme.clone(), source(program)]
        };
        let errors = aurac::program(&program).err().unwrap_or_default();
        assert!(errors.is_empty(), "{mark}\n{}", all(&program, &errors));
        let diags = aurac::check(&program);
        match mark.split_once(' ') {
            Some(("rejected", code)) if LATER.contains(&code) => {
                assert!(diags.is_empty(), "{mark}\n{}", all(&program, &diags));
            }
            Some(("rejected", code)) => {
                assert_eq!(codes(&diags), [code], "{}", all(&program, &diags));
                assert_eq!(diags[0].severity(), Severity::Error);
            }
            _ => assert!(diags.is_empty(), "{mark}\n{}", all(&program, &diags)),
        }
    }
}

#[test]
fn every_code_that_the_skill_names_exists() {
    let text = read("skills/aura/SKILL.md");
    let mut named = 0;
    for w in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
        let is_code = ["UI-", "E-", "W-", "ICE-"]
            .iter()
            .filter_map(|p| w.strip_prefix(p))
            .any(|n| n.starts_with(|c: char| c.is_ascii_digit()));
        if is_code {
            assert!(
                Code::lookup(w).is_some(),
                "SKILL.md names {w}, which no table has"
            );
            named += 1;
        }
    }
    assert!(named > 10);
}
