//! Appendix E: every example and every REJECTED, WARNING, NOTE and ACCEPTED line, each a test of its
//! own (H.3). `testsuite/aura/examples/README.md` says how the files are named.
//!
//! What is asked of a file depends on which passes exist. A code that comes with a later milestone is
//! listed in [`LATER`], and until then the test asserts the rest of the verdict: that nothing which
//! exists rejects the program for another reason. A milestone removes its codes from the list; none is
//! ever added.

mod common;

use aura_syntax::Severity;
use common::{all, codes, header, list, read, with_its_files};
use std::collections::BTreeMap;

/// The codes of Appendix E that no pass reports yet, with the milestone of Annex I that brings them.
const LATER: [(&str, &str); 45] = [
    ("UI-103", "S-M1"),
    ("UI-402", "S-M1"),
    ("UI-403", "S-M1"),
    ("UI-404", "S-M1"),
    ("UI-405", "S-M1"),
    ("UI-407", "S-M1"),
    ("UI-408", "S-M1"),
    ("UI-601", "S-M1"),
    ("UI-602", "S-M1"),
    ("UI-604", "S-M1"),
    ("UI-605", "S-M1"),
    ("UI-608", "S-M1"),
    ("UI-609", "S-M1"),
    ("UI-611", "S-M1"),
    ("UI-612", "S-M1"),
    ("UI-615", "S-M1"),
    ("UI-617", "S-M1"),
    ("UI-191", "S-M2"),
    ("UI-702", "S-M2"),
    ("UI-703", "S-M2"),
    ("UI-706", "S-M2"),
    ("UI-709", "S-M2"),
    ("UI-711", "S-M2"),
    ("UI-712", "S-M2"),
    ("UI-713", "S-M2"),
    ("UI-716", "S-M2"),
    ("UI-717", "S-M2"),
    ("UI-718", "S-M2"),
    ("UI-719", "S-M2"),
    ("UI-721", "S-M2"),
    ("UI-725", "S-M2"),
    ("UI-727", "S-M2"),
    ("UI-729", "S-M2"),
    ("UI-731", "S-M2"),
    ("UI-301", "E-M0"),
    ("UI-302", "E-M0"),
    ("UI-304", "E-M0"),
    ("UI-306", "E-M0"),
    ("UI-802", "E-M1"),
    ("UI-804", "E-M1"),
    ("UI-901", "E-M1"),
    ("UI-902", "E-M1"),
    ("UI-904", "E-M1"),
    ("UI-905", "E-M1"),
    ("UI-906", "E-M1"),
];

/// The examples that need the toolchain of Stage E (H.1.1): at Stage S they are rejected with UI-190,
/// and with nothing else.
const STAGE_E: [&str; 4] = ["e01", "e03", "e06", "e09"];

/// Variants that have a second error, as they are written: a first value for a signal of type SubToken can
/// only come from an operation, and the clause that is removed held a node that a reaction names.
const ALSO: [(&str, &str); 2] = [("e06-rejected-2", "E-403"), ("e08-rejected-2", "E-201")];

#[test]
fn every_variant_of_appendix_e_has_its_code() {
    let mut failed = Vec::new();
    let mut waiting: BTreeMap<&str, usize> = BTreeMap::new();
    let files = list("testsuite/aura/examples", "aura");
    for path in files.iter().filter(|p| p.contains('-')) {
        let text = read(path);
        let program = with_its_files(path);
        let diags = aurac::check(&program);
        let found = codes(&diags);
        let expected = header(&text, "EXPECTED");
        if let Some(code) = expected
            && !found.contains(&code)
        {
            match LATER.iter().find(|(c, _)| *c == code) {
                Some((_, milestone)) => *waiting.entry(milestone).or_default() += 1,
                None => failed.push(format!("{path}: no {code}\n{}", all(&program, &diags))),
            }
        }
        // Nothing else rejects it, but the gate of the S-profile.
        let name = path.rsplit('/').next().unwrap_or(path);
        let stage_e = STAGE_E.contains(&&name[..3]);
        let other = diags.iter().any(|d| {
            let code = d.code().as_str();
            d.severity() == Severity::Error
                && Some(code) != expected
                && !(stage_e && code == "UI-190")
                && !ALSO.iter().any(|(f, c)| name.starts_with(f) && *c == code)
        });
        if other {
            failed.push(format!("{path}: another error\n{}", all(&program, &diags)));
        }
    }
    println!("variants that wait for a later milestone: {waiting:?}");
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
}

#[test]
fn every_example_of_appendix_e_has_its_verdict() {
    let theme = common::source("testsuite/aura/examples/e00.aura");
    for n in 0..=11 {
        let name = format!("e{n:02}");
        let mut program = vec![common::source(&format!(
            "testsuite/aura/examples/{name}.aura"
        ))];
        if n > 0 {
            program.insert(0, theme.clone());
        }
        let diags = aurac::check(&program);
        let errors: Vec<_> = diags.iter().filter(|d| d.is_error()).cloned().collect();
        let expected: &[&str] = if STAGE_E.contains(&name.as_str()) {
            &["UI-190"]
        } else {
            // E.7 is rejected by the dependency graph of its signals (UI-402), which is S-M1.
            &[]
        };
        assert_eq!(
            codes(&errors),
            expected,
            "{name}\n{}",
            all(&program, &diags)
        );
    }
}

#[test]
fn the_files_are_the_text_of_the_specification() {
    let spec = read("docs/spec/aura-3.3/07-examples.md");
    let blocks: Vec<&str> = spec.split("```\n").skip(1).step_by(2).collect();
    assert_eq!(blocks.len(), 12);
    for (n, block) in blocks.iter().enumerate() {
        let file = read(&format!("testsuite/aura/examples/e{n:02}.aura"));
        assert_eq!(file.trim_end(), block.trim_end(), "E.{n}");
    }
}

/// The first attempts of the syntax pilot (Stage P) are in no way changed. All ten parse. Six use only
/// constructs of the S-profile and have no error of names, types or effects. What the others have was
/// foreseen by D-014, or is the gate of the S-profile.
#[test]
fn the_components_of_the_pilot_have_the_verdicts_on_record() {
    let theme = common::source("testsuite/aura/examples/e00.aura");
    let record: [(&str, &[&str]); 10] = [
        ("01", &[]),
        ("02", &["UI-190"]),
        ("03", &[]),
        ("04", &[]),
        ("05", &[]),
        ("06", &["UI-190"]),
        // A Str where NonEmptyStr is asked, and handlers that read a signal under the row <sig.write>.
        ("07", &["E-401", "E-403"]),
        ("08", &["UI-190"]),
        ("09", &[]),
        ("10", &["UI-190"]),
    ];
    for (n, expected) in record {
        let mut program = vec![common::source(&format!("pilot/{n}.aura"))];
        assert!(aurac::program(&program).is_ok(), "pilot/{n}.aura parses");
        // 08 has themes of its own.
        if n != "08" {
            program.insert(0, theme.clone());
        }
        let diags = aurac::check(&program);
        assert_eq!(codes(&diags), expected, "{n}\n{}", all(&program, &diags));
    }
}
