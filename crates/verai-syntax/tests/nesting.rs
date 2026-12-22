//! The nesting limit of A.6 (DECISIONS.md D-007): a program whose nesting depth is at most
//! `MAX_NESTING` is accepted, a deeper one is E-107 (once for each declaration that is too deep),
//! and neither the parser nor the caller's drop of the tree exhausts the stack, whatever the input. Lists (arguments, components, arms, type
//! arguments, declarations) are not nesting and can be arbitrarily long.

mod common;

use common::{Case, Kind, parse_limited, spec_cases_and_deletions};
use verai_syntax::ast::Nesting;
use verai_syntax::{Code, FileId, MAX_NESTING, parse_fragment, parse_source};

/// A program in which a construct encloses itself `d` times, and how many phrases each step adds
/// to the nesting depth.
fn nested(kind: &str, d: usize) -> (String, usize) {
    let (open, mid, close, per_step) = match kind {
        "paren" => ("(", "x", ")", 1),
        "call" => ("g(", "x", ")", 1),
        "ctor" => ("Cons(1, ", "Nil", ")", 1),
        "let rhs" => ("let a = ", "1", " in a", 1),
        "if cond" => ("if ", "true", " then 1 else 2", 1),
        "match" => ("match ", "x", " with | _ => 1 end", 1),
        "record" => ("{a = ", "1", "}", 1),
        "handler" => ("handler E { | return(x) => ", "x", " }", 1),
        "type paren" => ("(", "Int", ")", 1),
        "type fun" => ("(Int) -> ", "Int", "", 1),
        // `List (...)`: the application and the parenthesised atom are two phrases.
        "type app" => ("List (", "Int", ")", 2),
        "refine" => ("{v: ", "Int", " | true}", 1),
        "pred" => ("(", "v > 0", ")", 1),
        "pterm" => ("(", "v", ")", 1),
        "pterm call" => ("f(", "v", ")", 1),
        "pattern" => ("Some(", "a", ")", 1),
        // Chains: each link encloses what came before it (A.6).
        "let chain" => ("let a = 1 in ", "a", "", 1),
        "seq" => ("g(); ", "1", "", 1),
        "else if" => ("if c then 1 else ", "1", "", 1),
        "fn chain" => ("fn(x: Int) => ", "1", "", 1),
        "do chain" => ("do E.op ", "()", "", 1),
        "not" => ("! ", "true", "", 1),
        "minus" => ("- ", "1", "", 1),
        "plus" => ("", "1", " + 1", 1),
        "calls" => ("", "g", "()", 1),
        "calls in do" => ("", "do E.op g", "()", 1),
        "calls of do" => ("", "do E.op ()", "()", 1),
        "implies" => ("v > 0 ==> ", "true", "", 1),
        "pterm sum" => ("", "v", " + 1", 1),
        _ => panic!("unknown kind {kind}"),
    };
    let inner = format!("{}{mid}{}", open.repeat(d), close.repeat(d));
    let src = match kind {
        "type paren" | "type fun" | "type app" | "refine" => {
            format!("def f(x: {inner}) : Int = 1")
        }
        "pred" | "implies" => format!("def f(x: {{v: Int | {inner}}}) : Int = 1"),
        "pterm" | "pterm call" | "pterm sum" => {
            format!("def f(x: {{v: Int | {inner} > 0}}) : Int = 1")
        }
        "pattern" => format!("def f() : Int = match x with | {inner} => 1 end"),
        _ => format!("def f() : Int = {inner}"),
    };
    (src, per_step)
}

const KINDS: [&str; 29] = [
    "paren",
    "call",
    "ctor",
    "let rhs",
    "if cond",
    "match",
    "record",
    "handler",
    "type paren",
    "type fun",
    "type app",
    "refine",
    "pred",
    "pterm",
    "pterm call",
    "pattern",
    "let chain",
    "seq",
    "else if",
    "fn chain",
    "do chain",
    "not",
    "minus",
    "plus",
    "calls",
    "calls in do",
    "calls of do",
    "implies",
    "pterm sum",
];

fn depth_of<T: Nesting>(p: &T) -> usize {
    (1..).find(|&d| p.deeper_than(d).is_none()).unwrap_or(0)
}

#[test]
fn the_limit_is_exact_for_parentheses() {
    // `((x))` is three phrases, each strictly inside the one before.
    let (two, _) = nested("paren", 2);
    assert_eq!(depth_of(&parse_source(FileId(0), &two).expect("parses")), 3);

    let (at_limit, _) = nested("paren", MAX_NESTING - 1);
    let p = parse_source(FileId(0), &at_limit).expect("MAX_NESTING levels parse");
    assert_eq!(depth_of(&p), MAX_NESTING);

    let (beyond, _) = nested("paren", MAX_NESTING);
    let diags = parse_source(FileId(0), &beyond).expect_err("one level more is rejected");
    assert_eq!(diags[0].code(), Code::E107);
    assert!(diags[0].msg().contains("nesting"), "{}", diags[0]);
}

#[test]
fn a_predicate_and_its_term_are_one_phrase() {
    // `{v: Int | v}`: the type, then `v`, which is both the predicate and its term.
    let p = parse_source(FileId(0), "def f(x: {v: Int | v}) : Int = 1").expect("parses");
    assert_eq!(depth_of(&p), 2);
}

#[test]
fn every_kind_of_nesting_is_accepted_within_the_limit() {
    for kind in KINDS {
        let (_, per_step) = nested(kind, 1);
        let (src, _) = nested(kind, (MAX_NESTING - 8) / per_step);
        match parse_source(FileId(0), &src) {
            Ok(p) => assert!(depth_of(&p) <= MAX_NESTING, "{kind}"),
            Err(diags) => panic!("{kind} within the limit does not parse: {}", diags[0]),
        }
    }
}

#[test]
fn every_kind_of_nesting_beyond_the_limit_is_e107_without_exhausting_the_stack() {
    for kind in KINDS {
        for d in [MAX_NESTING + 1, 2_000, 20_000] {
            let (src, _) = nested(kind, d);
            let diags = parse_source(FileId(0), &src).expect_err(kind);
            assert_eq!(diags[0].code(), Code::E107, "{kind} at {d}: {}", diags[0]);
            assert!(
                diags[0].msg().contains("nesting"),
                "{kind} at {d}: {}",
                diags[0]
            );
        }
    }
}

#[test]
fn a_tree_deeper_than_any_single_chain_is_rejected() {
    // Chains of 200 links inside 200 levels of parentheses: no chain and no recursion is beyond
    // the caps, but the depth of the whole tree is.
    let link = "(let a = 1 in ".to_string() + &"let a = 1 in ".repeat(199);
    let src = format!("def f() : Int = {}1{}", link.repeat(200), ")".repeat(200));
    let diags = parse_source(FileId(0), &src).expect_err("too deep");
    assert_eq!(diags[0].code(), Code::E107);
}

#[test]
fn lists_are_not_nesting() {
    let n = 10_000;
    let lists = [
        (
            "arguments",
            format!("def f() : Int = g({}1)", "1, ".repeat(n)),
        ),
        ("tuple", format!("def f() : Int = ({}1)", "1, ".repeat(n))),
        (
            "arms",
            format!("def f() : Int = match x with {}end", "| _ => 1 ".repeat(n)),
        ),
        (
            "type arguments",
            format!("def f(x: T{}) : Int = 1", " Int".repeat(n)),
        ),
        (
            "record",
            format!("def f() : Int = {{ {}a = 1 }}", "a = 1, ".repeat(n)),
        ),
        ("declarations", "def f() : Int = 1\n".repeat(n)),
    ];
    for (name, src) in lists {
        if let Err(diags) = parse_source(FileId(0), &src) {
            panic!("a list of {n} {name} does not parse: {}", diags[0]);
        }
    }
}

#[test]
fn the_examples_of_a6() {
    // A.6: "`((x))` has depth 3, and so does `let a = 1 in let b = 2 in x`".
    for body in ["((x))", "let a = 1 in let b = 2 in x"] {
        let p = parse_source(FileId(0), &format!("def f() : Int = {body}")).expect("parses");
        assert_eq!(depth_of(&p), 3, "{body}");
    }
}

#[test]
fn each_declaration_that_is_too_deep_gets_its_own_e107() {
    // Under the caps, so each tree is finished and then measured; the syntax error in between
    // gets its own code.
    let (deep, _) = nested("paren", MAX_NESTING + 10);
    let (fine, _) = nested("paren", 3);
    let src = format!("{deep}\n{fine}\ndef g() : Int = (1\n{deep}\n");
    let diags = parse_source(FileId(0), &src).expect_err("rejected");
    let codes: Vec<Code> = diags.iter().map(|d| d.code()).collect();
    assert_eq!(codes, [Code::E107, Code::E103, Code::E107]);
}

/// The depth of a correct text, measured on its finished tree.
fn depth_of_case(case: &Case) -> Option<usize> {
    match case.kind {
        Kind::Program => parse_source(FileId(0), &case.src)
            .ok()
            .map(|p| depth_of(&p)),
        Kind::Expr => parse_fragment(FileId(0), &case.src, |p| p.parse_expr())
            .ok()
            .map(|e| depth_of(&e)),
    }
}

#[test]
fn the_check_while_parsing_agrees_with_the_depth_of_the_finished_tree() {
    // On a text without syntax errors, every prefix can be completed by the rest of the text, so
    // the depth is exceeded at some token exactly when the depth of the whole text is beyond the
    // limit. The depth of the finished tree is measured by `Nesting`, which does not share code
    // with the check the parser makes as it reads.
    let mut cases = spec_cases_and_deletions();
    for kind in KINDS {
        for d in 1..6 {
            let (src, _) = nested(kind, d);
            cases.push(Case {
                name: format!("{kind} x {d}"),
                kind: Kind::Program,
                src,
            });
        }
    }
    let mut checked = 0;
    for case in &cases {
        let Some(depth) = depth_of_case(case) else {
            continue;
        };
        for limit in 1..=depth + 1 {
            match parse_limited(case, limit) {
                Ok(()) => assert!(
                    depth <= limit,
                    "{}: depth {depth} accepted at limit {limit}
{}",
                    case.name,
                    case.src
                ),
                Err(d) => {
                    assert_eq!(
                        d.code(),
                        Code::E107,
                        "{} at limit {limit}: {d}
{}",
                        case.name,
                        case.src
                    );
                    assert!(
                        depth > limit,
                        "{}: depth {depth} rejected at limit {limit}: {d}
{}",
                        case.name,
                        case.src
                    );
                }
            }
            checked += 1;
        }
    }
    assert!(checked > 1000, "only {checked} checks");
}

/// The text of the token at which `src`, parsed as a program at `limit`, is rejected, with the
/// code; `None` if it is accepted.
fn fault(src: &str, limit: usize) -> Option<(Code, String)> {
    let case = Case {
        name: src.to_string(),
        kind: Kind::Program,
        src: src.to_string(),
    };
    parse_limited(&case, limit).err().map(|d| {
        let span = d.span();
        (d.code(), src[span.start()..span.end()].to_string())
    })
}

#[test]
fn the_first_fault_wins_at_the_exact_token() {
    // Each position follows from A.6: the depth is exceeded at the first token after which every
    // declaration that begins with the tokens read so far is deeper than the limit.
    let e107 = |t: &str| Some((Code::E107, t.to_string()));
    let body = |b: &str| format!("def f() : Int = {b}");
    // `(((` can still become `((()))`, of depth 3; after a fourth `(` every completion holds four
    // phrases, one inside the other.
    assert_eq!(fault(&body("(((("), 3), e107("("));
    assert_eq!(fault(&body("((()))"), 3), None);
    // `(((x` cannot be closed with fewer than four levels: E-107 at `x`.
    assert_eq!(fault(&body("(((x)))"), 3), e107("x"));
    // `Cons(Cons` can be `Cons(Cons)`, of depth 2; the second `(` needs an argument inside it.
    assert_eq!(fault(&body("Cons(Cons(1))"), 2), e107("("));
    assert_eq!(fault(&body("Cons(Cons)"), 2), None);
    // `a + b + c` has depth 3; the third `+` encloses it and adds a level.
    assert_eq!(fault(&body("a + b + c + d"), 3), e107("+"));
    // A `let` holds its parts: the second `let` makes three levels.
    assert_eq!(fault(&body("let a = 1 in let b = 2 in x"), 2), e107("let"));
    // The depth is exceeded before the syntax error, so E-107 is the fault.
    assert_eq!(fault(&body("((((x + + )"), 3), e107("("));
    // The syntax error comes first.
    assert_eq!(fault(&body("(((+ (((("), 3).map(|f| f.0), Some(Code::E103));
    // A `.` after an expression commits to a field, which encloses the expression.
    assert_eq!(fault(&body("x.1"), 1), e107("."));
    assert_eq!(fault(&body("x.1"), 2).map(|f| f.0), Some(Code::E103));
    // A `-` after a type commits to the unary arrow, which encloses the type.
    assert_eq!(fault("def f(x: Int - x) : Int = 1", 1), e107("-"));
    assert_eq!(
        fault("def f(x: Int - x) : Int = 1", 2),
        Some((Code::E103, "x".to_string()))
    );
}
