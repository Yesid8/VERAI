//! The golden tests of the codes of F.5 on names, types, effects and the use of variables (H.8, I.2 stage 2): each program
//! gives its code, at its place, and no other diagnostic.

mod common;

use common::{place, programs, verdict_of_library};

/// The codes of the groups "Names and declarations", "Usage" and "Types and effects", and that of a
/// hole.
const CODES: [&str; 28] = [
    "E-106", "E-201", "E-202", "E-203", "E-204", "E-205", "E-206", "E-207", "W-208", "E-209",
    "E-210", "E-301", "E-302", "E-305", "E-306", "E-307", "E-308", "E-309", "W-310", "E-401",
    "E-402", "E-403", "E-404", "E-405", "E-406", "E-407", "E-408", "E-409",
];

#[test]
fn every_golden_test_gives_its_code_at_its_place() {
    let mut wrong = Vec::new();
    for code in CODES {
        let tests = programs(&format!("golden/{code}"));
        assert!(tests.len() >= 3, "{code} has {} golden tests", tests.len());
        for (name, src) in tests {
            let header = |key: &str| {
                let line = src.lines().find_map(|l| l.strip_prefix(key));
                line.unwrap_or_else(|| panic!("{code}/{name}: no `{key}`"))
            };
            assert_eq!(header("-- EXPECTED: "), code, "{code}/{name}");
            let got: Vec<String> = verdict_of_library(&[&src])
                .iter()
                .map(|d| format!("{} at {}: {}", d.code(), place(&src, d), d.msg()))
                .collect();
            let want = format!("{code} at {}: ", header("-- AT: "));
            if !matches!(&got[..], [d] if d.starts_with(&want)) {
                wrong.push(format!("{code}/{name}: {want} {got:#?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The list above has every code of the three groups.
#[test]
fn no_code_of_the_three_groups_is_missing() {
    use verai_syntax::{Code, Group};
    for c in Code::ALL {
        if matches!(
            c.group(),
            Group::NamesAndDeclarations | Group::Usage | Group::TypesAndEffects
        ) {
            assert!(CODES.contains(&c.as_str()), "{c}");
        }
    }
}
