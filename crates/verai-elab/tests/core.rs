//! The prelude and every example of Appendix E reach the core, and their printed core equals the
//! golden files of testsuite/golden/core/ (issue S1-A). `UPDATE_GOLDEN=1` writes them again; the
//! difference is then read by a person before it is committed.

use std::path::PathBuf;
use verai_core::{Program, print};
use verai_elab::{Problem, program};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel))
        .unwrap_or_else(|e| panic!("cannot read {rel}: {e}"))
        .replace("\r\n", "\n")
}

fn example(n: usize) -> String {
    read(&format!("testsuite/examples/e{n:02}.verai"))
}

fn elaborate(files: &[&str]) -> Program {
    let e = program("", files).unwrap_or_else(|ps| panic!("{ps:#?}"));
    assert!(e.warnings.is_empty(), "{:?}", e.warnings);
    e.program
}

/// `p` without the declarations that `prefix` already has.
fn after(p: &Program, prefix: &Program) -> Program {
    Program {
        datas: p.datas[prefix.datas.len()..].to_vec(),
        effects: p.effects[prefix.effects.len()..].to_vec(),
        permissions: p.permissions[prefix.permissions.len()..].to_vec(),
        prims: p.prims[prefix.prims.len()..].to_vec(),
        defs: p.defs[prefix.defs.len()..].to_vec(),
    }
}

fn golden(name: &str, got: &str) {
    let rel = format!("testsuite/golden/core/{name}.core");
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(root().join(&rel), got).expect("cannot write a golden file");
    }
    assert_eq!(read(&rel), got, "the core of {name} is not that of {rel}");
}

#[test]
fn the_prelude_reaches_the_core() {
    golden("prelude", &print::program(&elaborate(&[])));
}

#[test]
fn every_example_of_appendix_e_reaches_the_core() {
    // All examples share one namespace (Appendix E), so each is elaborated after those before it,
    // with the ones it needs from later ones.
    let all: Vec<String> = (1..=10).map(example).collect();
    let refs: Vec<&str> = all.iter().map(String::as_str).collect();
    let whole = elaborate(&refs);
    let mut defs = 0;
    for (i, src) in refs.iter().enumerate() {
        // The declarations of one example are those of its file, in order, within the whole.
        let names: Vec<String> = src
            .lines()
            .filter(|l| !l.starts_with("--"))
            .filter_map(|l| {
                let l = l.strip_prefix("total ").unwrap_or(l);
                let l = l.strip_prefix("def ")?;
                Some(l.split(['(', '[']).next()?.to_string())
            })
            .collect();
        let mut out = String::new();
        for n in &names {
            let d = whole.def(n).unwrap_or_else(|| panic!("no core for {n}"));
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&print::def(d));
        }
        defs += names.len();
        golden(&format!("e{:02}", i + 1), &out);
    }
    let prelude = elaborate(&[]);
    assert_eq!(
        after(&whole, &prelude).defs.len(),
        defs,
        "an example lost a definition"
    );
}

#[test]
fn the_rejected_variants_that_need_no_types_give_their_code() {
    // The variants whose code is found by resolution or by the compilation of patterns. The rest
    // wait for the checker.
    for (n, k, code) in [
        (2, 2, "E-405"),
        (9, 4, "E-207"),
        (10, 2, "E-201"),
        (10, 3, "E-203"),
    ] {
        let rel = format!("testsuite/examples/e{n:02}-rejected-{k}.verai");
        let variant = read(&rel);
        assert!(
            variant.contains(&format!("-- EXPECTED: {code}")),
            "{rel} expects another code"
        );
        let files: Vec<String> = (1..=10)
            .map(|m| if m == n { variant.clone() } else { example(m) })
            .collect();
        let refs: Vec<&str> = files.iter().map(String::as_str).collect();
        let problems = program("", &refs).expect_err(&rel);
        for p in &problems {
            let Problem::Diag(d) = p else {
                panic!("{rel}: {p:?}")
            };
            assert_eq!(d.code().as_str(), code, "{rel}: {d}");
        }
    }
}
