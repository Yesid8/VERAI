//! The acceptance test of S0-A (#3), and the first half of RV-06: every block of Appendix E, all of
//! them as one program, and the prelude declarations of P.1 parse as programs, read directly from
//! the specification. So do the variants that docs/spec/verai-5.1/tools/grammar_check.py checks.
//!
//! An example that does not parse is never edited to make this test pass (CLAUDE.md): it is either
//! a bug of the parser or a specification defect.

mod common;

use common::{Kind, appendix_e_blocks, prelude_p1, recogniser_variants};
use verai_syntax::ast::DeclKind;
use verai_syntax::{Diag, FileId, Program, parse_fragment, parse_source};

fn show(src: &str, diags: &[Diag]) -> String {
    let mut out = String::new();
    for d in diags {
        let s = d.span();
        let line = src[..s.start().min(src.len())].matches('\n').count() + 1;
        let text = src.get(s.start()..s.end()).unwrap_or("");
        out.push_str(&format!("  line {line}: {d} at {text:?}\n"));
        for n in d.notes() {
            out.push_str(&format!("    note: {}\n", n.msg));
        }
    }
    out
}

fn program(name: &str, src: &str) -> Program {
    parse_source(FileId(0), src)
        .unwrap_or_else(|diags| panic!("{name} does not parse:\n{}", show(src, &diags)))
}

/// The declarations of E.1 to E.10, in order.
const APPENDIX_E_DECLS: [&str; 28] = [
    "safeDiv",
    "use",
    "max", // E.1
    "Counter",
    "prog",
    "runCounter", // E.2
    "good",
    "copyFile", // E.3
    "Choice",
    "fine",
    "resumeAll",
    "allSums", // E.4
    "withFile",
    "size", // E.5
    "len",
    "append",
    "lenAppend",
    "concatLen", // E.6
    "sorted",
    "pair2", // E.7
    "twice",
    "twiceM",
    "readTwice",
    "logged", // E.8
    "replicate",
    "nth",
    "above", // E.9
    "main",  // E.10
];

fn decl_names(p: &Program) -> Vec<String> {
    p.decls
        .iter()
        .map(|d| match &d.kind {
            DeclKind::Def(d) => d.name.text.clone(),
            DeclKind::Effect(e) => e.name.text.clone(),
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn every_block_of_appendix_e_parses_as_a_program() {
    let blocks = appendix_e_blocks();
    // The recogniser finds 20 fenced blocks: the ten examples and their commentary.
    assert_eq!(blocks.len(), 20, "the extraction of Appendix E changed");
    let mut names = Vec::new();
    for (n, block) in blocks.iter().enumerate() {
        names.extend(decl_names(&program(
            &format!("Appendix E block {n}"),
            block,
        )));
    }
    assert_eq!(
        names, APPENDIX_E_DECLS,
        "a declaration of Appendix E was lost or gained"
    );
}

#[test]
fn appendix_e_parses_as_one_program() {
    // "All examples share one namespace and may be concatenated into one program."
    let src = appendix_e_blocks().join("\n");
    let p = program("Appendix E as one program", &src);
    assert_eq!(decl_names(&p), APPENDIX_E_DECLS);
}

#[test]
fn the_prelude_declarations_of_p1_parse() {
    let src = prelude_p1();
    let p = program("P.1", &src);
    let kinds: Vec<&str> = p
        .decls
        .iter()
        .map(|d| match &d.kind {
            DeclKind::Type(t) if t.affine => "affine type",
            DeclKind::Type(_) => "type",
            DeclKind::Alias(_) => "alias",
            DeclKind::Permission(_) => "permission",
            DeclKind::Primitive(_) => "primitive",
            _ => "other",
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "type",
            "type",
            "type",
            "alias",
            "affine type",
            "permission",
            "permission",
            "permission",
            "primitive",
            "primitive",
            "primitive",
            "primitive",
            "primitive",
            "primitive",
            "primitive",
            "primitive",
            "primitive",
            "primitive",
            "primitive"
        ]
    );
}

#[test]
fn the_variants_of_the_recogniser_parse() {
    let variants = recogniser_variants();
    assert_eq!(
        variants.len(),
        26,
        "the variant list of tools/grammar_check.py changed"
    );
    for (n, (kind, src)) in variants.iter().enumerate() {
        let r = match kind {
            Kind::Program => parse_source(FileId(0), src).map(|_| ()),
            Kind::Expr => parse_fragment(FileId(0), src, |p| p.parse_expr()).map(|_| ()),
        };
        if let Err(diags) = r {
            panic!(
                "variant {n} ({kind:?}) does not parse: {src}\n{}",
                show(src, &diags)
            );
        }
    }
}
