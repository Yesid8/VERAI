//! The regressions of H.3 that S-M0 closes: A-01, A-02, A-10, R-17, R-19, R-23, R-24, R-34 and the parts
//! of R-05 and R-12 that concern the grammar. A-08 is here too, since the parser decides it. A-02, A-10,
//! R-19 and R-23 are in `doc_check.rs`, and the agreement with the recogniser that R-24 asks for is in
//! crates/aura-syntax/tests/oracle_agreement.rs.
//!
//! A regression may only be strengthened. Its programs are in `testsuite/aura/audit/` and
//! `testsuite/aura/review/`; each line where the code is expected ends with `-- HERE`.

mod common;

use common::{all, header, list, read, source};

/// Checks the programs of a directory whose names begin with `prefix`, and gives their number.
fn regression(dir: &str, prefix: &str) -> usize {
    let mut n = 0;
    for path in list(&format!("testsuite/aura/{dir}"), "aura") {
        if !path
            .rsplit('/')
            .next()
            .is_some_and(|f| f.starts_with(prefix))
        {
            continue;
        }
        n += 1;
        let program = [source(&path)];
        let text = &program[0].text;
        let code = header(text, "EXPECTED").unwrap_or_else(|| panic!("{path}: no EXPECTED"));
        let line = 1 + text
            .lines()
            .position(|l| l.ends_with("-- HERE"))
            .unwrap_or_else(|| panic!("{path}: no HERE"));
        let diags = aurac::check(&program);
        let found = diags.iter().any(|d| {
            let at = text[..d.span().start()].matches('\n').count() + 1;
            d.is_error() && d.code().as_str() == code && at == line
        });
        assert!(
            found,
            "{path}: no {code} on line {line}\n{}",
            all(&program, &diags)
        );
    }
    n
}

#[test]
fn a01_a_multishot_handler_declaration_is_a_syntax_error() {
    assert_eq!(regression("audit", "a-01"), 1);
}

#[test]
fn a08_a_timed_bound_is_a_literal() {
    assert_eq!(regression("audit", "a-08"), 2);
}

/// The part of R-05 about the grammar: every example of Appendix E parses. That each has its verdict is
/// `examples.rs`, and that the mirrored tables are equal is `doc_check.rs`.
#[test]
fn r05_every_example_parses() {
    let spec = read("docs/spec/aura-3.3/07-examples.md");
    let mut n = 0;
    for (i, block) in spec.split("```\n").skip(1).step_by(2).enumerate() {
        let file = aurac::Source {
            path: format!("E.{i}"),
            text: block.to_string(),
        };
        let errors = aurac::program(std::slice::from_ref(&file)).err();
        assert!(
            errors.is_none(),
            "{}",
            all(&[file], &errors.unwrap_or_default())
        );
        n += 1;
    }
    assert_eq!(n, 12);
}

/// The part of R-12 about the grammar.
#[test]
fn r12_a_degradation_clause_has_a_policy() {
    assert_eq!(regression("review", "r-12"), 1);
}

/// aura-syntax reaches expressions, types and patterns only through the extension points of verai-syntax:
/// it builds no node of VERAI's tree, and calls the parsers of each of its three grammars.
#[test]
fn r17_no_production_of_verai_is_copied() {
    let parser = read("crates/aura-syntax/src/parser.rs");
    for (n, line) in parser.lines().enumerate() {
        for kind in ["ExprKind", "TyKind", "PredKind", "PTermKind", "DeclKind"] {
            if let Some((_, built)) = line.split_once(&format!("kind: {kind}::")) {
                assert!(built.starts_with("Ext"), "parser.rs:{}: {line}", n + 1);
            }
        }
        // The patterns of AURA are those of states.
        assert!(
            !line.contains("ast::PatKind"),
            "parser.rs:{}: {line}",
            n + 1
        );
    }
    for entry in [
        "Parser::new",
        "p.parse_expr(",
        "p.parse_type(",
        "p.parse_pattern(",
        "p.parse_decl(",
    ] {
        assert!(parser.contains(entry), "the parser does not call {entry}");
    }
    let manifest = read("crates/aura-syntax/Cargo.toml");
    let dependencies: Vec<&str> = manifest
        .split("[dependencies]")
        .nth(1)
        .unwrap_or_default()
        .lines()
        .filter(|l| l.contains('='))
        .collect();
    assert!(
        dependencies.len() == 1 && dependencies[0].starts_with("verai-syntax "),
        "aura-syntax depends on {dependencies:?}"
    );
}

#[test]
fn r24_fields_are_separated_by_commas_and_no_name_is_a_keyword() {
    assert_eq!(regression("review", "r-24"), 6);
}

/// R-34: the hand-written elaborations are checked by a step of CI, and their prelude declares the names and
/// the signatures of B.1 and B.2. A program cannot declare a `primitive` nor use an abstract type, so there
/// a primitive is a definition with the same signature, and an abstract type has some constructor.
#[test]
fn r34_the_prelude_of_the_elaborations_is_the_one_of_appendix_b() {
    let ci = read(".github/workflows/ci.yml");
    assert!(ci.contains("tools/elaboration/check.sh"));
    let row =
        "! <SigRead, SigWrite, FsmRead, FsmSend, Dom, Clock, Fetch, Storage, Navigate, Telemetry>";
    let spec = read("docs/spec/aura-3.3/05-grammar-and-elaboration.md");
    let mut stated = Vec::new();
    for id in ["B.1", "B.2"] {
        let from = spec.find(&format!("\n## {id} ")).expect("the section");
        let block = spec[from..].split("```\n").nth(1).expect("a block");
        stated.extend(signatures(&block.replace("! H", row)));
    }
    let ours = signatures(&read("docs/spec/aura-3.3/tools/elaboration/prelude.verai"));
    assert!(stated.len() > 40, "only {} declarations", stated.len());
    for (name, form) in &stated {
        let Some((_, other)) = ours.iter().find(|(n, _)| n == name) else {
            panic!("the prelude of the elaborations does not declare {name}");
        };
        // An abstract type agrees with a type of the same kind and parameters.
        let agrees =
            other == form || (!form.contains('=') && other.starts_with(&format!("{form} =")));
        assert!(agrees, "Appendix B:\n{form}\nthe elaborations:\n{other}");
    }
}

/// The name of each declaration, and what it promises: for a primitive or a definition, its parameters'
/// types, its result and its row; for the others, the whole declaration.
fn signatures(text: &str) -> Vec<(String, String)> {
    use verai_syntax::ast::DeclKind;
    let file = verai_syntax::FileId(0);
    let program = verai_syntax::parse_source(file, text).unwrap_or_else(|e| panic!("{:?}", e[0]));
    let mut out = Vec::new();
    for mut d in program.decls {
        let name = match &mut d.kind {
            DeclKind::Type(t) => t.name.text.clone(),
            DeclKind::Alias(a) => a.name.text.clone(),
            DeclKind::Effect(e) => e.name.text.clone(),
            DeclKind::Permission(n) => n.text.clone(),
            DeclKind::Primitive(p) => {
                for (i, q) in p.params.iter_mut().enumerate() {
                    q.name.text = format!("x{i}");
                }
                p.name.text.clone()
            }
            DeclKind::Def(f) => {
                for (i, q) in f.params.iter_mut().enumerate() {
                    q.name.text = format!("x{i}");
                }
                f.name.text.clone()
            }
            DeclKind::Ext(never) => match *never {},
        };
        let printed = verai_syntax::print_program(&verai_syntax::Program { decls: vec![d] });
        let one_line = printed.split_whitespace().collect::<Vec<_>>().join(" ");
        let form = match one_line.strip_prefix("primitive ") {
            Some(rest) => rest.to_string(),
            None => match one_line.split_once("def ") {
                Some((before, rest)) if before.is_empty() || before == "total " => rest
                    .split_once(" = ")
                    .map_or(rest, |(sig, _)| sig)
                    .to_string(),
                _ => one_line,
            },
        };
        out.push((name, form));
    }
    out
}
