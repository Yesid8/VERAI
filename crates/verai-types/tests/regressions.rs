//! The regressions of H.8 on types and effects: F-02, F-03, F-06 (the half about types), F-08, RV-12
//! and RV-17, and what D-022 decided.

mod common;

use common::{codes, example, verdict_of_library};

const NONE: [&str; 0] = [];

/// Checks each program against the codes expected of it.
fn check(cases: &[(&str, &[&str])]) {
    for (src, want) in cases {
        assert_eq!(
            codes(&[src]),
            *want,
            "{src}\n{:#?}",
            verdict_of_library(&[src])
        );
    }
}

/// F-02: quantification has rules.
#[test]
fn f02_polymorphic_definitions_are_checked_and_instantiated() {
    // E.8 uses the effects of E.2 and E.4, which use a definition of E.6.
    let files = [example(2), example(4), example(6), example(8)];
    let mut files: Vec<&str> = files.iter().map(String::as_str).collect();
    assert_eq!(codes(&files), NONE);
    for (def, want) in [
        ("def f() : (Int, Int) = twice(fn(u: Unit) => 1)", ""),
        (
            "def f() : (Int, Int) = twice[Int; <>](fn(u: Unit) => 1)",
            "",
        ),
        (
            "def f() : (Int, Int) = twice[Int](fn(u: Unit) => 1)",
            "E-204",
        ),
        (
            "def f() : (Int, Int) = twice[Int, Int; <>](fn(u: Unit) => 1)",
            "E-204",
        ),
        (
            "def f() : (Str, Str) = twice[Int; <>](fn(u: Unit) => 1)",
            "E-401",
        ),
        ("def g[a]() : Int = 1\ndef f() : Int = g()", "E-406"),
        // The body is checked once, for every type: nothing is known of a value of type `a`.
        ("def g[a](x: a) : Int = x", "E-401"),
        ("def g[a, b](x: a) : b = x", "E-401"),
        ("def g[a](x: a) : a = 1", "E-401"),
    ] {
        files.push(def);
        let got = codes(&files);
        files.pop();
        assert_eq!(got.join(" "), want, "{def}");
    }
}

/// F-03: a function that uses its argument at most `m` times may be used where `m' >= m` is offered.
#[test]
fn f03_function_subtyping_is_covariant_in_the_usage_order() {
    check(&[
        ("def f(g: (x:1 Int) -> Int) : (x: Int) -> Int = g", &[]),
        (
            "def f(g: (x: Int) -> Int) : (x:1 Int) -> Int = g",
            &["E-401"],
        ),
        ("def f(g: (x:0 Int) -> Int) : (x:1 Int) -> Int = g", &[]),
        // Contravariant in the parameters, covariant in the result and the row.
        (
            "def f(g: (x: Int) -> Nat) : (x: Nat) -> Int ! <IO> = g",
            &[],
        ),
        (
            "def f(g: (x: Int) -> Int ! <IO>) : (x: Int) -> Int = g",
            &["E-401"],
        ),
        // The same in the parameter of a parameter, where the direction turns.
        (
            "def f(g: (h: (x: Int) -> Int) -> Int) : (h: (x:1 Int) -> Int) -> Int = g",
            &[],
        ),
        (
            "def f(g: (h: (x:1 Int) -> Int) -> Int) : (h: (x: Int) -> Int) -> Int = g",
            &["E-401"],
        ),
    ]);
}

const ASK: &str = "effect Ask { ask : Unit -> Int }\n";

/// F-06, the half about types: labels can be repeated, and a handler removes the first.
#[test]
fn f06_a_handler_removes_one_of_two_equal_labels() {
    let h = "handler Ask { | return(x) => x | ask(u, k) => resume k(1) }";
    let twice = format!(
        "{ASK}def two(f: (u: Unit) -> Int ! <Ask, Ask>) : Int =
           handle (handle f() with {h}) with {h}"
    );
    let once =
        format!("{ASK}def one(f: (u: Unit) -> Int ! <Ask, Ask>) : Int = handle f() with {h}");
    let row = format!(
        "{ASK}def g[row r](f: (u: Unit) -> Int ! <Ask, Ask | r>) : Int ! <Ask | r> = handle f() with {h}
         def use(f: (u: Unit) -> Int ! <Ask, IO, Ask>) : Int ! <IO, Ask> = g(f)
         def few(f: (u: Unit) -> Int ! <Ask, Ask>, r: Ref ((u: Unit) -> Int ! <Ask>)) : Unit ! <ST> =
           put(r, f)"
    );
    check(&[(&twice, &[]), (&once, &["E-403"]), (&row, &["E-401"])]);
    let nested = std::fs::read_to_string(common::testsuite("audit/f06-nested-handlers.verai"));
    assert_eq!(codes(&[&nested.expect("F-06")]), NONE);
}

/// F-08: no expression makes a capability.
#[test]
fn f08_a_capability_cannot_be_made() {
    check(&[
        ("def f() : Cap[FS] = FS", &["E-202"]),
        ("def f() : Cap[FS] = Cap(FS)", &["E-103"]),
        ("def f() : Cap[FS] = ()", &["E-401"]),
        ("def f() : Cap[FS] = cap", &["E-201"]),
        ("def f() : Unit ! <IO> = print(\"x\")", &["E-402"]),
        ("def f() : Unit ! <IO> = print(\"x\", ())", &["E-401"]),
        // A capability for something else.
        (
            "def f(c: Cap[FS]) : Unit ! <IO> = print(\"x\", c)",
            &["E-401"],
        ),
        // It is not a value of any other type either.
        ("def f(c: Cap[FS]) : Str = c", &["E-401"]),
    ]);
}

/// RV-12: the row of a handler goes with it.
#[test]
fn rv12_a_handler_in_a_variable_keeps_its_row() {
    let h = "Hnd(Ask, Int, Int, <IO>)";
    let program = |row: &str| {
        format!(
            "{ASK}def f(h: {h}) : Int{row} = handle do Ask.ask () with h
             def g(c: Cap[Console]) : Int{row} =
               let h: {h} = handler Ask {{
                 | return(x) => x | ask(u, k) => print(\"asked\", c); resume k(1) }} in
               handle do Ask.ask () with h"
        )
    };
    check(&[
        (&program(" ! <IO>"), &[]),
        (&program(""), &["E-403", "E-403"]),
    ]);
}

/// RV-17, and the approved text of C.6: in an invariant position the refinements are the same up to
/// the bound name, aliases are expanded, and `t` is `{v: t | true}`.
#[test]
fn rv17_refinements_in_invariant_positions_are_equal() {
    let f = |from: &str, to: &str| format!("def f(r: {from}) : {to} = r");
    for (from, to, ok) in [
        ("Ref {v: Int | v > 0}", "Ref {v: Int | v >= 0}", false),
        ("Ref {v: Int | v >= 0}", "Ref {u: Int | u >= 0}", true),
        ("Ref {v: Int | v >= 0}", "Ref Nat", true),
        ("Ref Int", "Ref {v: Int | true}", true),
        ("Ref {v: Int | true}", "Ref Int", true),
        ("Ref Int", "Ref Nat", false),
        ("Ref Nat", "Ref Int", false),
        ("List {v: Int | v > 0}", "List Int", false),
        ("List Nat", "List {k: Int | k >= 0}", true),
        ("Option (Int, Nat)", "Option (Int, Int)", false),
        ("Cont[w](Nat, Int, <>)", "Cont[w](Int, Int, <>)", false),
        (
            "Cont[w](Int, Int, <IO, ST>)",
            "Cont[w](Int, Int, <ST, IO>)",
            true,
        ),
        ("Cont[w](Int, Int, <>)", "Cont[w](Int, Int, <IO>)", false),
        // Not in an invariant position: an obligation of stage 3, or none.
        ("Nat", "Int", true),
        ("(Nat, Int)", "(Int, Int)", true),
        ("Int", "Nat", true),
    ] {
        let want: &[&str] = if ok { &[] } else { &["E-401"] };
        check(&[(&f(from, to), want)]);
    }
    let handler = format!(
        "{ASK}{}",
        f("Hnd(Ask, Nat, Int, <>)", "Hnd(Ask, Int, Int, <>)")
    );
    check(&[(&handler, &["E-401"])]);
}

/// The first precision of the approval: an inferred argument is the base type of what it is found
/// from, unless the type expected says otherwise.
#[test]
fn an_inferred_instantiation_does_not_take_the_refinement_of_the_argument() {
    check(&[
        (
            "def f(n: Nat) : List Int = let xs = Cons(n, Nil) in Cons(-1, xs)",
            &[],
        ),
        ("def f(n: Nat) : List Nat = Cons(n, Nil)", &[]),
        (
            "def f(n: Nat) : List Nat = let xs = Cons(n, Nil) in xs",
            &["E-401"],
        ),
        (
            "def f(n: Nat) : Unit ! <ST> = let r = new(n) in put(r, -1)",
            &[],
        ),
        ("def f(n: Nat) : Ref Nat ! <ST> = new(n)", &[]),
        (
            "def id[a](x: a) : a = x\ndef f(n: Nat, xs: List Int) : List Int = Cons(id(n), xs)",
            &[],
        ),
        // What is in an invariant position of an argument is its own.
        (
            "def head[a](xs: List a, d: a) : a = match xs with | Nil => d | Cons(h, _) => h end
             def f(xs: List Nat) : Nat = head(xs, 0)",
            &[],
        ),
    ]);
}

/// The second precision of the approval: only variables in scope count, as they are written.
#[test]
fn e210_is_about_the_variables_in_scope_and_not_about_definitions_or_aliases() {
    check(&[
        // The name of the variable itself.
        ("def f(d: {d: Int | d != 0}) : Int = d", &[]),
        (
            "def f(x: Int) : Int = let x: {x: Int | x > 0} = 1 in x",
            &[],
        ),
        (
            "def f(x: Int) : Int = (fn(x: {x: Int | x > 0}) : Int => x)(1)",
            &[],
        ),
        // A definition, a primitive.
        (
            "def size() : Int = 1\ndef f() : {size: Int | size > 0} = 1",
            &[],
        ),
        ("def f() : {print: Int | print > 0} = 1", &[]),
        // `Nat` is `{n: Int | n >= 0}`.
        ("def f(n: Int, i: Nat) : Nat = i", &[]),
        // A variable that is not in scope any more, or not yet.
        (
            "def f(x: {v: Int | v > 0}, y: {v: Int | v > x}) : Int = x",
            &[],
        ),
        ("def f(p: ({p: Int | p > 0}, Int)) : Int = 1", &[]),
        // The names of the parameters of a function type are in scope in its result.
        ("def f(g: (n: Int) -> {r: Int | r > n}) : Int = g(1)", &[]),
        (
            "def f(g: (n: Int) -> {n: Int | n > 0}) : Int = g(1)",
            &["E-210"],
        ),
        (
            "def f(x: {v: Int | forall v in [0, 3). v != 5}) : Int = x",
            &["E-210"],
        ),
        (
            "def f(x: {x: Int | forall x in [0, 3). x != 5}) : Int = x",
            &["E-210"],
        ),
    ]);
}

/// A.3: a record type is no other type, not even the pair type that it denotes. While it was that one,
/// equality was not transitive, and the verdict on a list depended on the order of its elements.
#[test]
fn a_record_type_is_neither_another_record_type_nor_a_pair_type() {
    let types = ["(Int, Int)", "{x: Int, y: Int}", "{a: Int, b: Int}"];
    let params = "c: Bool, q: (Int, Int), r: {x: Int, y: Int}, s: {a: Int, b: Int}";
    let values = ["q", "r", "s"];
    let literals = ["(1, 2)", "{x = 1, y = 2}", "{a = 1, b = 2}"];
    for [i, j, k] in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let list =
            |of: [&str; 3]| format!("Cons({}, Cons({}, Cons({}, Nil)))", of[i], of[j], of[k]);
        let mut all: Vec<String> = types
            .iter()
            .map(|t| format!("def f({params}) : List {t} = {}", list(values)))
            .collect();
        for of in [values, literals] {
            all.push(format!(
                "def f({params}) : Unit = let xs = {} in ()",
                list(of)
            ));
            let branches = format!("if c then {} else {}", of[i], of[j]);
            all.push(format!("def f({params}) : Unit = let v = {branches} in ()"));
        }
        for src in &all {
            // Each element that does not fit is reported.
            let got = codes(&[src]);
            let ok = !got.is_empty() && got.iter().all(|c| *c == "E-401");
            assert!(ok, "{src}: {got:?}");
        }
    }
    let decls = "alias R = {x: Int, y: Int}\nalias T = {x: Int, y: Int, z: Int}\n\
                 def fst[a, b](p: (a, b)) : a = let (x, _y) = p in x\n";
    for (src, want) in [
        ("def f(r: R) : (Int, Int) = r", "E-401"),
        ("def f(q: (Int, Int)) : R = q", "E-401"),
        ("def f() : R = (1, 2)", "E-401"),
        ("def f() : (Int, Int) = {x = 1, y = 2}", "E-401"),
        ("def f(r: R) : Int = fst(r)", "E-401"),
        ("def f(r: Ref R) : Ref (Int, Int) = r", "E-401"),
        ("def f(r: R, q: (Int, Int)) : Bool = r = q", "E-401"),
        ("def f(r: R, q: (Int, Int)) : Bool = q = r", "E-401"),
        (
            "def f(g: (r: R) -> Int) : (q: (Int, Int)) -> Int = g",
            "E-401",
        ),
        ("def f(r: {x: Int}) : Int = r", "E-401"),
        // A pair pattern takes a record apart.
        ("def f(r: R) : Int = let (a, b) = r in a + b", ""),
        (
            "def f(t: T) : Int = match t with | (a, b, c) => a + b + c end",
            "",
        ),
        ("def f(t: T) : Int = let (_a, r) = t in r.y + r.z", ""),
        ("def f(t: T) : (Int, Int) = let (_a, r) = t in r", "E-401"),
        ("def f(r: R) : R = r", ""),
        ("def f(r: R, s: R) : List R = Cons(r, Cons(s, Nil))", ""),
        ("def f(r: R) : Bool = r = {x = 1, y = 2}", ""),
    ] {
        let want: &[&str] = if want.is_empty() { &[] } else { &[want] };
        check(&[(&format!("{decls}{src}"), want)]);
    }
}

/// The verdict on a program is always the same one (found by the audit AT-1, round 1). The elaborator knew
/// the lets whose type was found later by the address of a term. The body of an arm that nothing reaches is
/// dropped, and another term could take its address, and with it a multiplicity that was not its own.
#[test]
fn the_verdict_does_not_depend_on_where_terms_are_in_memory() {
    let dead: String = (0..3)
        .map(|i| format!("let a{i} = Nil in let b{i} = Cons(1, a{i}) in "))
        .collect();
    let program = |last: &str| {
        format!(
            "affine type T = N | A(Int)
             def main(c: Cap[Console]) : Unit ! <IO> =
               (match 0 with | _ => () | 1 => {dead} () end);
               {last}"
        )
    };
    let twice = program("let x:1 = 5 in print(intToStr(x), c); print(intToStr(x), c)");
    let once = program("let t = N in let u = N in let v = N in print(\"x\", c)");
    for _ in 0..300 {
        check(&[
            (&twice, &["E-301"]),
            (&once, &["W-208", "W-310", "W-310", "W-310"]),
        ]);
    }
}
