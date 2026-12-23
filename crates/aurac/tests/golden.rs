//! The golden tests of `testsuite/aura/golden/` (H.3). Each directory has the name of a code and holds
//! programs that have it; the header of a program says what it is about, and every line on which the
//! code is reported ends with `-- HERE`. Both are written by hand, before the program is run.

mod common;

use aura_syntax::{Code, UiCode};
use common::{all, header, list, source};
use std::collections::{BTreeMap, BTreeSet};

/// The codes of Appendix D that the passes of today report. Each has at least three golden tests (H.3).
const REPORTED: [UiCode; 14] = [
    UiCode::Ui102,
    UiCode::Ui104,
    UiCode::Ui106,
    UiCode::Ui190,
    UiCode::Ui305,
    UiCode::Ui603,
    UiCode::Ui604,
    UiCode::Ui606,
    UiCode::Ui701,
    UiCode::Ui706,
    UiCode::Ui718,
    UiCode::Ui720,
    UiCode::Ui723,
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
        let other = diags.iter().any(|d| d.code().as_str() != code);
        if other || found != expected {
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
