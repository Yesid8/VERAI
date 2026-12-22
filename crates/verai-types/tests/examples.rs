//! The verdicts of Appendix E on names, types and effects, and the programs of the corpus.

mod common;

use common::{codes, example, programs, verdict_of_library};
use verai_syntax::{Code, Group};

/// The ten examples share one namespace. That of number `n` is replaced by `by`.
fn examples_with(n: usize, by: &str) -> Vec<String> {
    let one = |m| if m == n { by.to_string() } else { example(m) };
    (1..=10).map(one).collect()
}

#[test]
fn every_example_of_appendix_e_is_accepted() {
    let all = examples_with(0, "");
    let refs: Vec<&str> = all.iter().map(String::as_str).collect();
    let ds = verdict_of_library(&refs);
    assert!(ds.is_empty(), "{ds:#?}");
}

/// A variant whose code is about names, types or effects gives that code and no other.
#[test]
fn every_rejected_variant_gives_its_code() {
    let (mut checked, mut later) = (0, Vec::new());
    for (name, src) in programs("examples") {
        let Some(want) = src.lines().find_map(|l| l.strip_prefix("-- EXPECTED: ")) else {
            continue;
        };
        let n: usize = name[1..3].parse().expect("eNN");
        let all = examples_with(n, &src);
        let refs: Vec<&str> = all.iter().map(String::as_str).collect();
        let got = codes(&refs);
        let group = Code::lookup(want).expect("a code of F.5").group();
        if matches!(group, Group::NamesAndDeclarations | Group::TypesAndEffects) {
            assert!(got.contains(&want), "{name}: {got:?}");
            // The row of the first variant of E.10 also lacks the `ST` that `runCounter` performs.
            let other =
                |c: &&str| *c != want && (name.as_str(), *c) != ("e10-rejected-1.verai", "E-403");
            assert!(!got.iter().any(other), "{name}: {got:?}");
            checked += 1;
        } else {
            // The rules on usage and refinements are not checked yet. Nothing else is wrong, but for the
            // `new` of the fourth variant of E.3, which performs `ST` in a definition of row `<IO>`.
            let also: &[&str] = if name == "e03-rejected-4.verai" {
                &["E-403"]
            } else {
                &[]
            };
            assert_eq!(got, also, "{name}");
            later.push(want.to_string());
        }
    }
    assert_eq!(checked, 7);
    assert!(
        later
            .iter()
            .all(|c| c.starts_with("E-3") || c.starts_with("E-5")),
        "{later:?}"
    );
}

/// PT-1 on the corpus: what the elaborator accepts, the core checker accepts (H.4). The programs are
/// for the parser, and some use names that they do not declare.
#[test]
fn the_core_checker_accepts_every_program_of_the_corpus_that_elaborates() {
    let mut accepted = 0;
    for (name, src) in programs("corpus") {
        let got = codes(&[&src]);
        assert!(
            !got.contains(&"E-903"),
            "{name}: {:#?}",
            verdict_of_library(&[&src])
        );
        accepted += usize::from(got.is_empty());
    }
    assert!(accepted >= 75, "{accepted} programs are accepted");
}
