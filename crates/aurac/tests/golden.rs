//! The golden tests of `testsuite/aura/golden/` (H.3). Each directory has the name of a code and holds
//! programs that have it; the header of a program says what it is about, and every line on which the
//! code is reported ends with `-- HERE`. `-- ALSO: CODE, CODE` names what else is said of the program. All
//! are written by hand, before the program is run.

mod common;

use aura_syntax::{Code, UiCode};
use common::{all, header, list, source};
use std::collections::{BTreeMap, BTreeSet};

/// The codes of Appendix D that the passes of today report. Each has at least three golden tests (H.3).
const REPORTED: [UiCode; 38] = [
    UiCode::Ui102,
    UiCode::Ui103,
    UiCode::Ui104,
    UiCode::Ui105,
    UiCode::Ui106,
    UiCode::Ui190,
    UiCode::Ui305,
    UiCode::Ui402,
    UiCode::Ui403,
    UiCode::Ui404,
    UiCode::Ui405,
    UiCode::Ui406,
    UiCode::Ui407,
    UiCode::Ui408,
    UiCode::Ui601,
    UiCode::Ui602,
    UiCode::Ui603,
    UiCode::Ui604,
    UiCode::Ui605,
    UiCode::Ui606,
    UiCode::Ui607,
    UiCode::Ui608,
    UiCode::Ui609,
    UiCode::Ui610,
    UiCode::Ui611,
    UiCode::Ui612,
    UiCode::Ui613,
    UiCode::Ui614,
    UiCode::Ui615,
    UiCode::Ui616,
    UiCode::Ui617,
    UiCode::Ui701,
    UiCode::Ui706,
    UiCode::Ui718,
    UiCode::Ui720,
    UiCode::Ui723,
    UiCode::Ui724,
    UiCode::Ui726,
];

#[test]
fn every_golden_test_has_its_code_on_its_lines_and_no_other() {
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    let mut failed = Vec::new();
    for path in list("testsuite/aura/golden", "aura") {
        let program = [source(&path)];
        let text = &program[0].text;
        let code = header(text, "EXPECTED").unwrap_or_else(|| panic!("{path}: no EXPECTED"));
        assert!(Code::lookup(code).is_some(), "{path}: {code} is no code");
        assert_eq!(
            path.split('/').nth(3),
            Some(code),
            "{path}: another directory"
        );
        *count.entry(code.to_string()).or_default() += 1;
        let expected: BTreeSet<usize> = (1..)
            .zip(text.lines())
            .filter(|(_, l)| l.ends_with("-- HERE"))
            .map(|(n, _)| n)
            .collect();
        let diags = aurac::check(&program);
        let found: BTreeSet<usize> = diags
            .iter()
            .filter(|d| d.code().as_str() == code)
            .map(|d| text[..d.span().start()].matches('\n').count() + 1)
            .collect();
        let also: BTreeSet<&str> = header(text, "ALSO")
            .into_iter()
            .flat_map(|h| h.split(", "))
            .collect();
        let other: BTreeSet<&str> = diags
            .iter()
            .map(|d| d.code().as_str())
            .filter(|c| *c != code)
            .collect();
        if other != also || found != expected {
            failed.push(format!(
                "{path}: {code} on lines {found:?}, expected {expected:?}\n{}",
                all(&program, &diags)
            ));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
    for c in REPORTED {
        let n = count.get(c.as_str()).copied().unwrap_or_default();
        assert!(
            n >= 3,
            "{} has {n} golden tests, and needs three (H.3)",
            c.as_str()
        );
    }
}
