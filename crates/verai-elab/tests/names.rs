//! The diagnostics that elaboration finds, and the shape of what it makes.

use std::path::PathBuf;
use verai_core::{Atom, TermKind, print};
use verai_elab::{PRELUDE, Problem, program};
use verai_syntax::ast::DeclKind;
use verai_syntax::{FileId, parse_source};

/// The codes of the problems of `src`, in order; `NOT YET` for what waits for a later stage.
fn codes(src: &str) -> Vec<String> {
    match program("", &[src]) {
        Ok(_) => Vec::new(),
        Err(ps) => ps
            .iter()
            .map(|p| match p {
                Problem::Diag(d) => d.code().to_string(),
                Problem::NotYet { .. } => "NOT YET".to_string(),
            })
            .collect(),
    }
}

fn message(src: &str) -> String {
    match &program("", &[src]).expect_err(src)[0] {
        Problem::Diag(d) => d.msg().to_string(),
        Problem::NotYet { msg, .. } => msg.clone(),
    }
}

/// The core of the last definition of `src`, without its signature.
fn body(src: &str) -> String {
    let p = program("", &[src]).unwrap_or_else(|ps| panic!("{src}: {ps:#?}"));
    print::term(&p.program.defs.last().expect("a definition").body)
}

#[test]
fn the_golden_tests_of_e201_and_e202_give_their_code_at_their_place() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testsuite/golden");
    for code in ["E-201", "E-202"] {
        let mut n = 0;
        for f in std::fs::read_dir(root.join(code)).expect(code) {
            let path = f.expect("an entry").path();
            let src = std::fs::read_to_string(&path)
                .expect("a golden test")
                .replace("\r\n", "\n");
            let at = src
                .lines()
                .find_map(|l| l.strip_prefix("-- AT: "))
                .unwrap_or_else(|| panic!("{}: no AT", path.display()));
            let problems = program("", &[&src]).expect_err("rejected");
            assert_eq!(problems.len(), 1, "{}: {problems:?}", path.display());
            let Problem::Diag(d) = &problems[0] else {
                panic!("{}", path.display())
            };
            let before = &src[..d.span().start()];
            let line = before.matches('\n').count() + 1;
            let column = before.chars().rev().take_while(|&c| c != '\n').count() + 1;
            assert_eq!(d.code().as_str(), code, "{}: {d}", path.display());
            assert_eq!(format!("{line}:{column}"), at, "{}", path.display());
            n += 1;
        }
        assert!(n >= 3, "{code} has {n} golden tests");
    }
}

#[test]
fn every_kind_of_name_that_is_not_declared() {
    for (src, code) in [
        ("def f() : Int = x", "E-201"),
        ("def f() : Unit = unfold g(1)", "E-201"),
        ("def f(k: Int) : Int = resume q(1)", "E-201"),
        ("def f(x: {v: Int | g(v) = 1}) : Int = 1", "E-201"),
        ("def f(x: {v: Int | v = y}) : Int = 1", "E-501"),
        ("def f(x: a) : Int = 1", "E-202"),
        ("def f(x: List b) : Int = 1", "E-202"),
        ("def f(g: (u: Unit) -> Int ! r) : Int = 1", "E-202"),
        ("def f() : Unit ! <IO | r> = ()", "E-202"),
        ("def f() : Int = do Nope.op 1", "E-202"),
        (
            "def f(x: Int) : Int = match x with | None(y) => 1 | _ => 2 end",
            "E-204",
        ),
        (
            "def f(x: Int) : Int = match x with | Nope(y) => 1 | _ => 2 end",
            "E-202",
        ),
        ("def f(h: Hnd(Nope, Int, Int, <>)) : Int = 1", "E-202"),
        ("def f() : Int = (fn(u: Unit) : Nope => 1)()", "E-202"),
        ("def f[a]() : Int = f[Nope]()", "E-202"),
        ("alias A = Nope", "E-202"),
    ] {
        assert_eq!(codes(src), [code], "{src}");
    }
}

/// A function type inside another one may use its names again.
#[test]
fn a_function_type_may_repeat_a_name_of_the_one_around_it() {
    let src = "def f(x: Int, g: (x: Int) -> (x: Int) -> {v: Int | v > x}) : Int = g(1)(2)";
    assert!(codes(src).is_empty(), "{:?}", codes(src));
}

#[test]
fn duplicates_and_wrong_numbers_of_arguments() {
    for (src, code) in [
        ("def f() : Int = 1\ndef f() : Int = 2", "E-203"),
        ("def print(x: Int) : Int = x", "E-203"),
        ("type T = A | A", "E-203"),
        ("type List = X", "E-203"),
        ("alias Nat = Int", "E-203"),
        ("effect E { a : Unit -> Unit ; a : Unit -> Int }", "E-203"),
        ("effect IO { a : Unit -> Unit }", "E-203"),
        ("permission FS", "E-203"),
        ("def f(x: Int, x: Int) : Int = 1", "E-203"),
        ("def f(g: (x: Int, x: Int) -> Int) : Int = g(1, 2)", "E-203"),
        (
            "alias A = (x: Int, y: Int, x: {x: Int | x > y}) -> Int",
            "E-203",
        ),
        ("def f[a, a](x: a) : Int = 1", "E-203"),
        (
            "def f(p: (Int, Int)) : Int = match p with | (x, x) => x end",
            "E-203",
        ),
        ("def f(p: (Int, Int)) : Int = let (x, x) = p in x", "E-203"),
        ("def f(x: List) : Int = 1", "E-204"),
        ("def f(x: Option Int Int) : Int = 1", "E-204"),
        ("def f() : Option Int = Some(1, 2)", "E-204"),
        ("def f() : List Int = Cons", "E-204"),
        ("def f() : Int = f[Int]()", "E-204"),
        ("alias A = A", "E-202"),
        (
            "alias A = B\nalias B = (A, Int)\ndef f() : Int = 1",
            "E-202",
        ),
    ] {
        let got = codes(src);
        assert!(
            !got.is_empty() && got.iter().all(|c| c == code),
            "{src}: {got:?}"
        );
    }
}

#[test]
fn only_the_prelude_declares_primitives_and_abstract_types() {
    assert_eq!(codes("primitive p(x: Int) : Int"), ["E-103"]);
    assert_eq!(codes("type T"), ["E-103"]);
    let host = "affine type Token\nprimitive take() : Token ! <IO>";
    let p = program(host, &["def f() : Token ! <IO> = take()"]).expect("a host may");
    assert!(print::program(&p.program).contains("primitive take(_:w Unit) : Token ! <IO>"));
}

#[test]
fn a_handler_has_exactly_the_clauses_of_its_effect() {
    let e = "effect E { a : Unit -> Int ; b : Unit -> Int }\n";
    let h = |clauses: &str| {
        format!("{e}def f() : Int = handle 1 with handler E {{ | return(x) => x {clauses} }}")
    };
    let (a, b) = ("| a(u, k) => 1", "| b(u, k) => 2");
    assert!(codes(&h(&format!("{b}{a}"))).is_empty());
    for bad in [
        a.to_string(),
        format!("{a}{b}{a}"),
        format!("{a}{b} | c(u, k) => 3"),
    ] {
        assert_eq!(codes(&h(&bad)), ["E-405"], "{bad}");
    }
}

#[test]
fn records_are_right_nested_pairs_in_the_order_of_their_type() {
    for (src, core) in [
        ("def f(p: {a: Int}) : Int = p.a", "p"),
        ("def f() : {a: Int} = {a = 1}", "1"),
        (
            "def f() : {a: Int, b: Str} = {b = \"x\", a = 1}",
            "(1, \"x\")",
        ),
        (
            "def f(p: {a: Int, b: Str, c: Bool}) : Str = p.b",
            "match p with {\n  (_, $1) =>\n    match $1 with {\n      ($2, _) => $2\n    }\n}",
        ),
        (
            "def f(p: {a: Int, b: Str, c: Bool}) : Bool = p.c",
            "match p with {\n  (_, $1) =>\n    match $1 with {\n      (_, $2) => $2\n    }\n}",
        ),
        // Without an expected type, the order is that of the expression.
        (
            "def f() : Int = {b = \"x\", a = 1}.a",
            "let $1:w = (\"x\", 1) in\nmatch $1 with {\n  (_, $2) => $2\n}",
        ),
    ] {
        assert_eq!(body(src), core, "{src}");
    }
    for (src, code) in [
        ("def f() : {a: Int} = {a = x}", "E-201"),
        ("def f(p: {a: Int}) : Int = p.b", "E-204"),
        ("def f() : {a: Int, b: Int} = {a = 1}", "E-204"),
        ("def f() : {a: Int} = {a = 1, b = 2}", "E-204"),
        ("def f() : {a: Int, b: Int} = {a = 1, a = 2}", "E-204"),
        ("def f(p: {a: Int, a: Str}) : Int = 1", "E-204"),
        ("def f(p: (Int, Int)) : Int = p.a", "E-401"),
        ("def f() : {a: Int} = {a = \"x\"}", "E-401"),
        // The names of the fields are part of the type.
        ("def f(p: {a: Int, b: Int}) : {c: Int, d: Int} = p", "E-401"),
    ] {
        let got = codes(src);
        assert!(
            !got.is_empty() && got.iter().all(|c| c == code),
            "{src}: {got:?}"
        );
    }
}

#[test]
fn a_match_says_which_case_is_missing() {
    let m = |arms: &str| {
        message(&format!(
            "def f(x: Int) : Int = match (x, Nil, true) with {arms} end"
        ))
    };
    for (arms, case) in [
        ("| (_, Nil, _) => 1", "(_, Cons(_, _), _)"),
        (
            "| (_, Nil, _) => 1 | (_, Cons(_, Nil), _) => 2",
            "(_, Cons(_, Cons(_, _)), _)",
        ),
        ("| (_, _, true) => 1", "(_, _, false)"),
    ] {
        // `(a, b, c)` is `(a, (b, c))`.
        let case = case.replacen(", ", ", (", 1) + ")";
        let got = m(arms);
        assert!(
            got.contains(&format!("`{case}`")),
            "{arms}: {got}, not {case}"
        );
    }
    assert!(m("| (1, _, _) => 1").contains("`(_, _)`"));
    assert_eq!(
        codes("def f(x: Int) : Int = match x with | 1 => 1 end"),
        ["E-207"]
    );
    assert_eq!(
        codes("def f(x: Int) : Int = match x with | 1 => 1 | \"a\" => 2 | _ => 3 end"),
        ["E-401"]
    );
    assert_eq!(
        codes("def f(x: Int) : Int = match x with | None => 1 | Nil => 2 | _ => 3 end"),
        ["E-401", "E-401"]
    );
}

#[test]
fn an_arm_that_no_value_reaches_is_a_warning() {
    for (arms, unreachable) in [
        ("| _ => 1 | Nil => 2", 1),
        ("| Nil => 1 | Cons(_, _) => 2 | _ => 3", 1),
        ("| Cons(1, _) => 1 | Cons(1, Nil) => 2 | _ => 3", 1),
        ("| Cons(1, _) => 1 | Cons(_, Nil) => 2 | _ => 3", 0),
    ] {
        let src = format!("def f(xs: List Int) : Int = match xs with {arms} end");
        let p = program("", &[&src]).unwrap_or_else(|ps| panic!("{src}: {ps:?}"));
        assert_eq!(p.warnings.len(), unreachable, "{src}: {:?}", p.warnings);
        assert!(p.warnings.iter().all(|w| w.code().as_str() == "W-208"));
    }
}

#[test]
fn nested_patterns_become_nested_matches_and_keep_the_first_arm_that_matches() {
    assert_eq!(
        body(
            "def f(xs: List Int) : Int = match xs with | Cons(1, t) => 1 | Cons(h, Nil) => h | ys => 0 end"
        ),
        "match xs with {\n  Cons(h, t) =>\n    match h with {\n      1 => 1\n      _ =>\n        match t with {\n          Nil => h\n          _ =>\n            let ys:w = xs in\n            0\n        }\n    }\n  _ =>\n    let ys:w = xs in\n    0\n}"
    );
    assert_eq!(
        body("def f(p: (Bool, Unit)) : Int = match p with | (true, ()) => 1 | (b, u) => 2 end"),
        "match p with {\n  (b, u) => if b then 1 else 2\n}"
    );
}

#[test]
fn every_binder_has_a_name_of_its_own() {
    assert_eq!(
        body("def f(x: Int) : Int = let x = x + 1 in let x = x * 2 in (fn(x: Int) => x)(x)"),
        "let x$2:w = x + 1 in\nlet x$3:w = x$2 * 2 in\nlet $1:w (x$4:w Int) -> Int ! <> = fn(x$4:w Int) => x$4 in\n$1(x$3)"
    );
    // A variable with the name of a definition hides it in the source, and not in the core.
    assert_eq!(body("def g() : Int = 1\ndef f(g: Int) : Int = g"), "g$2");
}

#[test]
fn sugar() {
    for (src, core) in [
        (
            "def f(a: Bool, b: Bool) : Bool = a && b",
            "if a then b else false",
        ),
        (
            "def f(a: Bool, b: Bool) : Bool = !a || b",
            "let $1:w = !(a) in\nif $1 then true else b",
        ),
        (
            "def f(x: Int) : (Int, Int, Int) = (x, -x, 3)",
            "let $1:w = -(x) in\nlet $2:w = ($1, 3) in\n(x, $2)",
        ),
        ("def f() : Int = f()", "f(())"),
        ("def f(x: Int) : Int = x; 2", "let _:w = x in\n2"),
        (
            "def f(p: (Int, Int)) : Int = let (a, b) = p in b",
            "match p with {\n  (a, b) => b\n}",
        ),
        ("def f() : Unit = absurd[Unit](())", "absurd[Unit](())"),
        (
            "def f() : Int = let g = strLen in g(\"a\")",
            "let g:w (s:w Str) -> {n: Int | n >= 0} ! <> = fn(s:w Str) => strLen(s) in\ng(\"a\")",
        ),
        (
            "def f(x: Int, y: FileH) : Int = let h:1 = x in let k: FileH = y in x",
            "let h:1 = x in\nlet k:1 FileH = y in\nx",
        ),
    ] {
        assert_eq!(body(src), core, "{src}");
    }
}

#[test]
fn a_bounded_quantifier_is_the_conjunction_of_its_instances() {
    let ty = |q: &str| {
        let src = format!("def f(x: {{v: Int | {q}}}) : Int = 1");
        program("", &[&src]).map(|p| print::program(&p.program))
    };
    assert!(
        ty("forall i in [1, 4). v > i")
            .expect("fine")
            .contains("v > 1 && (v > 2 && v > 3)")
    );
    assert!(
        ty("forall i in [3, 3). v > i")
            .expect("fine")
            .contains("{v: Int | true}")
    );
    assert!(ty("forall i in [0, 256). v > i").is_ok());
    for bad in [
        "forall i in [0, 257). v > i",
        "forall i in [0, 99999999999999999999999). v > i",
        "forall i in [0, 256). forall j in [0, 256). forall k in [0, 2). v > i",
    ] {
        let src = format!("def f(x: {{v: Int | {bad}}}) : Int = 1");
        assert_eq!(codes(&src), ["E-506"], "{bad}");
    }
}

#[test]
fn long_and_growing_programs_do_not_bring_the_elaborator_down() {
    // Lists are not nesting (A.6), so these are as long as anyone writes them.
    let n = 20_000;
    let args = "g(1), ".repeat(n) + "1";
    let src = format!(
        "def g(x: Int) : Int = x\ndef f(t: ({}Int)) : Int = f(({args}))\n\
         def h({}z: Int) : Int = h({args})",
        "Int, ".repeat(n),
        (0..n).map(|i| format!("x{i}: Int, ")).collect::<String>()
    );
    let p = program("", &[&src]).expect("elaborates").program;
    assert!(print::program(&p).len() > n);
    // Each alias doubles the one before it.
    let mut src = "alias A0 = Int\n".to_string();
    for i in 1..60 {
        src += &format!("alias A{i} = (A{}, A{})\n", i - 1, i - 1);
    }
    assert!(codes(&src).contains(&"NOT YET".to_string()));
    let twice = format!(
        "alias D a = (a, a)\ndef f(x: {}Int{}) : Int = 1",
        "D (".repeat(60),
        ")".repeat(60)
    );
    assert_eq!(codes(&twice), ["NOT YET"]);
}

#[test]
fn every_program_of_the_corpus_elaborates_or_says_why_not() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testsuite/corpus");
    let (mut done, mut all) = (0, 0);
    for f in std::fs::read_dir(dir).expect("the corpus") {
        let path = f.expect("an entry").path();
        if path.extension().is_some_and(|x| x == "verai") {
            all += 1;
            let src = std::fs::read_to_string(&path).expect("a program");
            done += usize::from(program("", &[&src]).is_ok());
        }
    }
    assert!(all >= 100 && done > 40, "{done} of {all}");
}

#[test]
fn the_prelude_declares_every_named_primitive_of_appendix_p() {
    // P.3 names a primitive as `name(x)` or `name[a](u)`; P.4 has it alone in the first column.
    let spec = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/spec/verai-5.1/04-grammar-and-prelude.md");
    let text = std::fs::read_to_string(spec).expect("Appendix P");
    let part = |a: &str, b: &str| text[text.find(a).expect(a)..text.find(b).expect(b)].to_string();
    let rows = part("## P.3 ", "## P.4 ") + &part("## P.4 ", "## P.5 ");
    let mut names: Vec<String> = rows
        .lines()
        .filter_map(|l| {
            let cell = l.strip_prefix("| `")?.split('`').next()?;
            let name = cell.split(['(', '[']).next()?;
            let first = name.chars().next()?;
            (first.is_ascii_lowercase() && !name.contains(' ')).then(|| name.to_string())
        })
        .collect();
    let mut declared: Vec<String> = parse_source(FileId(0), PRELUDE)
        .expect("the prelude parses")
        .decls
        .iter()
        .filter_map(|d| match &d.kind {
            DeclKind::Primitive(p) => Some(p.name.text.clone()),
            _ => None,
        })
        .collect();
    names.sort();
    declared.sort();
    assert_eq!(names, declared);
}

#[test]
fn the_digest_sees_every_change_and_no_position() {
    let d = |src: &str| program("", &[src]).expect(src).program.digest();
    let base = d("def f(x: Int) : Int = x + 1");
    assert_eq!(base, d("-- a comment\ndef f(x: Int) : Int =\n  x + 1"));
    for other in [
        "def f(x: Int) : Int = x + 2",
        "def f(x: Int) : Int = x - 1",
        "def f(x:1 Int) : Int = x + 1",
        "def f(x: Int) : Int ! <IO> = x + 1",
        "def f(x: Int) : Int = 1 + x",
    ] {
        assert_ne!(base, d(other), "{other}");
    }
    let p = program("", &["def f() : Int = f()"]).expect("fine").program;
    assert!(matches!(
        &p.defs[0].body.kind,
        TermKind::App {
            f: Atom::Global(_),
            ..
        }
    ));
}
