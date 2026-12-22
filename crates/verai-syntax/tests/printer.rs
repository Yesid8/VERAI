//! The pretty-printer (H.3) on the corpus of stage 0 (I.2, criteria 2 and RV-06): printing a parsed
//! program and parsing the result gives the same tree; the printed text has the tokens of the
//! source, in the same order; `format_source` keeps every comment between the same two tokens with
//! its text unchanged, and formatting twice gives the same text as formatting once.

mod common;

use common::{CorpusFile, corpus_files};
use std::fmt::Debug;
use verai_syntax::ast::*;
use verai_syntax::{
    Diag, FileId, MAX_NESTING, Parser, PrintExt, Printer, SyntaxExt, Token, TokenKind,
    format_source, format_source_with, lex, lex_with_keywords, parse_source, parse_source_with,
    print_program, print_program_with,
};

/// The `Debug` form of a tree with every span removed: two trees are the same tree when these are
/// equal.
fn shape<T: Debug>(tree: &T) -> String {
    let text = format!("{tree:?}");
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find("Span {") {
        out.push_str(&rest[..at]);
        let close = rest[at..].find('}').expect("a span ends");
        rest = &rest[at + close + 1..];
    }
    out.push_str(rest);
    out
}

/// The tokens of `src`, without positions.
fn token_kinds(src: &str) -> Vec<TokenKind> {
    lex(FileId(0), src)
        .tokens
        .into_iter()
        .map(|t: Token| t.kind)
        .collect()
}

fn parse(f: &CorpusFile, src: &str) -> Program {
    parse_source(FileId(0), src).unwrap_or_else(|d| panic!("{}: {}\n{src}", f.path, d[0]))
}

#[test]
fn the_corpus_holds_at_least_100_programs_none_a_copy_of_another() {
    let files = corpus_files();
    let programs: Vec<_> = files.iter().filter(|f| !f.variant).collect();
    assert!(
        programs.len() >= 100,
        "the corpus has {} programs (I.2 asks for at least 100)",
        programs.len()
    );
    assert!(
        programs
            .iter()
            .filter(|f| f.path.starts_with("testsuite/examples/"))
            .count()
            == 10,
        "every example of Appendix E is in the corpus"
    );
    // Two programs are copies when they have the same tokens once names and literals are erased.
    let mut seen = std::collections::HashMap::new();
    for f in &programs {
        let skeleton: Vec<String> = token_kinds(&f.src)
            .into_iter()
            .map(|k| match k {
                TokenKind::Ident(_) => "ident".into(),
                TokenKind::TyId(_) => "tyid".into(),
                TokenKind::Int(_) => "int".into(),
                TokenKind::Str(_) => "str".into(),
                k => k.to_string(),
            })
            .collect();
        if let Some(other) = seen.insert(skeleton, &f.path) {
            panic!("{} and {other} are the same program up to names", f.path);
        }
    }
}

#[test]
fn parse_print_parse_is_a_fixpoint_on_the_corpus() {
    for f in corpus_files() {
        let tree = parse(&f, &f.src);
        let printed = print_program(&tree);
        let again = parse(&f, &printed);
        assert_eq!(
            shape(&tree),
            shape(&again),
            "{}: printing and parsing again changed the tree\n{printed}",
            f.path
        );
        assert_eq!(
            token_kinds(&printed),
            token_kinds(&f.src),
            "{}: the printed text has other tokens\n{printed}",
            f.path
        );
        assert_eq!(print_program(&again), printed, "{}", f.path);
    }
}

/// The text of each comment of `src`, and the number of tokens before it.
fn comments(src: &str) -> Vec<(String, usize)> {
    let lexed = lex(FileId(0), src);
    lexed
        .comments
        .iter()
        .map(|c| {
            let before = lexed
                .tokens
                .iter()
                .filter(|t| !matches!(t.kind, TokenKind::Eof) && t.span.end() <= c.start())
                .count();
            (src[c.start()..c.end()].to_string(), before)
        })
        .collect()
}

#[test]
fn fmt_keeps_every_comment_in_place_and_formatting_twice_changes_nothing() {
    let mut with_comments = 0;
    for f in corpus_files() {
        let once =
            format_source(FileId(0), &f.src).unwrap_or_else(|d| panic!("{}: {}", f.path, d[0]));
        assert_eq!(
            comments(&once),
            comments(&f.src),
            "{}: a comment changed, moved or was lost\n{once}",
            f.path
        );
        assert_eq!(token_kinds(&once), token_kinds(&f.src), "{}", f.path);
        assert_eq!(
            shape(&parse(&f, &once)),
            shape(&parse(&f, &f.src)),
            "{}",
            f.path
        );
        let twice = format_source(FileId(0), &once).expect("the formatted text parses");
        assert_eq!(twice, once, "{}: formatting again changed the text", f.path);
        with_comments += usize::from(!comments(&f.src).is_empty());
    }
    assert!(
        with_comments >= 20,
        "only {with_comments} files have comments"
    );
}

#[test]
fn the_deepest_programs_print_and_format() {
    let d = MAX_NESTING - 1;
    let deep = [
        format!("def f() : Int = {}x{}", "(".repeat(d), ")".repeat(d)),
        format!("def f() : Int = {}x", "let a = 1 in ".repeat(d)),
        format!("def f() : Int = {}x", "- ".repeat(d)),
        format!("def f() : Int = x{}", " + 1".repeat(d)),
        format!("def f(x: {}Int{}) : Int = 1", "(".repeat(d), ")".repeat(d)),
        format!(
            "def f(x: {{v: Int | {}v{} > 0}}) : Int = 1",
            "(".repeat(d - 2),
            ")".repeat(d - 2)
        ),
        format!(
            "def f() : Int = match x with | {}a{} => 1 end",
            "Some(".repeat(d - 1),
            ")".repeat(d - 1)
        ),
        format!(
            "def f() : Int = {}0{}",
            "match x with | _ => ".repeat(d / 2),
            " end".repeat(d / 2)
        ),
    ];
    for src in deep {
        let once = format_source(FileId(0), &src).unwrap_or_else(|d| panic!("{}", d[0]));
        assert_eq!(token_kinds(&once), token_kinds(&src));
        assert_eq!(format_source(FileId(0), &once).expect("parses"), once);
    }
}

#[test]
fn a_string_is_printed_with_the_escapes_it_needs() {
    let src = "def s() : Str = \"q\\\" b\\\\ n\\n t\\t \\u{1} \\u{3bb} \\u{41}\"";
    let tree = parse_source(FileId(0), src).expect("parses");
    let printed = print_program(&tree);
    assert_eq!(
        printed,
        "def s() : Str = \"q\\\" b\\\\ n\\n t\\t \\u{1} \u{3bb} A\"\n"
    );
    assert_eq!(
        shape(&parse_source(FileId(0), &printed).expect("parses")),
        shape(&tree)
    );
}

#[test]
fn two_minus_signs_never_become_a_comment() {
    for src in [
        "def f(x: Int) : Int = - -x",
        "def f(x: Int) : Int = x - -x",
        "def f(x: {v: Int | - -v > 0}) : Int = 1",
    ] {
        let printed = print_program(&parse_source(FileId(0), src).expect("parses"));
        assert!(!printed.contains("--"), "{printed}");
        assert_eq!(token_kinds(&printed), token_kinds(src));
    }
}

/// The argument of `do` (A.4) is printed with the suffixes that it holds, and those of the result of
/// the operation stay outside it.
#[test]
fn the_argument_of_do_prints_as_it_was_read() {
    for e in [
        "do E.op f(4)",
        "do E.op x.a",
        "do E.op (r).body",
        "do E.op f[Int; <>](1).a",
        "(do E.op f)(4)",
        "do E.op ((r).body)",
        "do E.a do E.b f(4)",
    ] {
        let tree = parse_source(FileId(0), &format!("def f() : Int = {e}")).expect("parses");
        let printed = print_program(&tree);
        assert_eq!(printed, format!("def f() : Int = {e}\n"));
        let again = parse_source(FileId(0), &printed).expect("parses");
        assert_eq!(shape(&again), shape(&tree));
    }
}

#[test]
fn the_layout_of_a_definition() {
    let src = "def f(x: Int) : Int = let a = x in match a with | 0 => 1 | _ => if a > 1 then 2 else 3 end";
    let tree = parse_source(FileId(0), src).expect("parses");
    assert_eq!(
        print_program(&tree),
        "def f(x: Int) : Int =\n  let a = x in\n  match a with\n  | 0 => 1\n  | _ => if a > 1 then 2 else 3\n  end\n"
    );
}

#[test]
fn comments_at_the_end_of_a_line_and_on_lines_of_their_own() {
    let src = "-- head\n\ndef f(x: Int, -- trailing\n  y: Int) : Int =\n  -- own line\n  x + y -- end\n\n-- tail\n";
    let once = format_source(FileId(0), src).expect("parses");
    assert_eq!(
        once,
        "-- head\n\ndef f(x: Int, -- trailing\n  y: Int) : Int =\n  -- own line\n  x + y -- end\n\n-- tail\n"
    );
}

// ---- a client's nodes (H.3) ---------------------------------------------------------------------

/// A client with one keyword, `widget`: a declaration `widget Name`, an expression
/// `widget(expr)` that holds a VERAI expression, and a type atom `widget`.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Wid {}

#[derive(Clone, Debug, PartialEq, Eq)]
enum WidNode {
    Decl(String),
    Expr(Box<Expr<Wid>>),
    Ty,
}

impl Ext for Wid {
    type Decl = WidNode;
    type Expr = WidNode;
    type Ty = WidNode;
}

struct WidSyntax;

impl SyntaxExt for WidSyntax {
    type Ext = Wid;

    fn keywords(&self) -> &[&str] {
        &["widget"]
    }

    fn parse_decl(&self, p: &mut Parser<'_, Self>) -> Option<Result<WidNode, Diag>> {
        p.bump();
        Some(p.expect_tyid().map(|n| WidNode::Decl(n.text)))
    }

    fn parse_primary(&self, p: &mut Parser<'_, Self>) -> Option<Result<WidNode, Diag>> {
        if !p.peek_nth(1).kind.is_sym(verai_syntax::Sym::LParen) {
            return None;
        }
        p.bump();
        Some((|| {
            p.expect_open(verai_syntax::Sym::LParen)?;
            let inner = p.parse_expr()?;
            p.expect_close(verai_syntax::Sym::RParen)?;
            Ok(WidNode::Expr(Box::new(inner)))
        })())
    }

    fn parse_ty_atom(&self, p: &mut Parser<'_, Self>) -> Option<Result<WidNode, Diag>> {
        p.bump();
        Some(Ok(WidNode::Ty))
    }
}

impl PrintExt for WidSyntax {
    fn print_decl(&self, d: &WidNode, p: &mut Printer<'_, Self>) {
        if let WidNode::Decl(name) = d {
            p.token("widget");
            p.space();
            p.token(name);
        }
    }

    fn print_expr(&self, e: &WidNode, p: &mut Printer<'_, Self>) {
        if let WidNode::Expr(inner) = e {
            p.token("widget");
            p.token("(");
            p.expr(inner);
            p.token(")");
        }
    }

    fn print_ty(&self, _: &WidNode, p: &mut Printer<'_, Self>) {
        p.token("widget");
    }
}

#[test]
fn a_client_prints_its_own_nodes_through_the_hook() {
    let src = "widget Button -- a client declaration\n\
               def f(x: List widget) : widget = widget(x + widget(1))";
    let tree = parse_source_with(FileId(0), src, &WidSyntax).unwrap_or_else(|d| panic!("{}", d[0]));
    let printed = print_program_with(&tree, &WidSyntax);
    assert_eq!(
        printed,
        "widget Button\n\ndef f(x: List widget) : widget = widget(x + widget(1))\n"
    );
    let again = parse_source_with(FileId(0), &printed, &WidSyntax).expect("parses");
    assert_eq!(shape(&again), shape(&tree));
    let formatted = format_source_with(FileId(0), src, &WidSyntax).expect("parses");
    assert!(
        formatted.starts_with("widget Button -- a client declaration\n"),
        "{formatted}"
    );
    let kinds = |s: &str| -> Vec<TokenKind> {
        lex_with_keywords(FileId(0), s, &["widget"])
            .tokens
            .into_iter()
            .map(|t| t.kind)
            .collect()
    };
    assert_eq!(kinds(&formatted), kinds(src));
}
