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

/// Checks each program, in one line of `cases`, after `decls`.
fn check_after(decls: &str, cases: &[(&str, &str)]) {
    for (src, want) in cases {
        let want: Vec<&str> = want.split_whitespace().collect();
        check(&[(&format!("{decls}\n{src}"), &want)]);
    }
}

/// (Inst): the type that comes out is well-formed (C.1). Theorem 4.2 speaks of refinable types only, and
/// `a := (Int) -> Int` in `{y: a | true}` is not one.
#[test]
fn s14_the_type_of_an_instance_is_well_formed() {
    let decls = "type Box a = Box({y: a | true})
type Nest a = Nest(Box a)
type Free a = Free(a)
type Dep a = Dep((x: a) -> {n: Int | n = size(x)})
total def size[a](x: a) : Int = 1
total def length[a](xs: List a) : Int = match xs with | Nil => 0 | Cons(_, r) => 1 + length(r) end
def same[a](x: a) : {y: a | true} = x
def count[a](xs: List a) : {n: Int | n = length(xs)} = length(xs)
def inc(n: Int) : Int = n + 1";
    check_after(
        decls,
        &[
            ("def f() : Int = same(1)", ""),
            ("def f() : (Int) -> Int = same(inc)", "E-206"),
            ("def f() : Unit = let g = same(inc) in ()", "E-206"),
            ("def f() : Unit = let g = same[(Int) -> Int] in ()", "E-206"),
            ("def f(r: Ref Int) : Ref Int = same(r)", "E-206"),
            ("def f() : Int = count(Cons(1, Nil))", ""),
            ("def f() : Int = count(Cons(inc, Nil))", "E-501"),
            (
                "def f(xs: List ((Int) -> Int)) : {n: Int | n = length(xs)} = 0",
                "E-501",
            ),
            (
                "def f(g: (xs: List ((Int) -> Int)) -> {n: Int | n = length(xs)}) : Int = 0",
                "E-501",
            ),
            // What a datatype refines, its argument has to allow.
            ("def f(b: Box Int) : Int = 0", ""),
            ("def f(b: Box (Ref Int)) : Int = 0", "E-206"),
            ("def f(b: Nest (Ref Int)) : Int = 0", "E-206"),
            ("def f(b: Dep (Ref Int)) : Int = 0", "E-206"),
            ("def f(b: Free (Ref Int)) : Int = 0", ""),
            ("def f(b: Free (Box (Ref Int))) : Int = 0", "E-206"),
        ],
    );
}

/// (Let) with multiplicity 0 (C.3): what is computed ends and performs nothing, and what the elaborator
/// takes out of it to name it is erased with it (A.7, step 3).
#[test]
fn s15_an_erased_let_takes_only_what_ends_and_performs_nothing() {
    let decls = "effect Ask { ask : Unit -> Int }
total def lem(n: Int) : Unit = ()
total def holds(b: Bool) : Unit = ()
total def g(n: Int) : Int = n
total def id[a](x: a) : a = x
def maybe(n: Int) : Int = maybe(n)";
    check_after(
        decls,
        &[
            ("def f(n: Int) : Unit = let _:0 = lem(n - 1) in ()", ""),
            ("def f(n: Int) : Unit = let _:0 = lem(g(n)) in ()", ""),
            ("def f(n: Int) : Unit = let _:0 = lem(id(id(n))) in ()", ""),
            (
                "def f(a: Bool, b: Bool) : Unit = let _:0 = holds(a && b) in ()",
                "",
            ),
            (
                "def f(n: Int) : Unit = let _:0 = lem((intToStr(n) ++ \"a\" = \"b\"; n)) in ()",
                "",
            ),
            ("def f(n: Int) : Unit = let _:0 = unfold g(n) in ()", ""),
            (
                "def f(n: Int) : Unit = let _:0 = (n, fn(x: Int) => maybe(x)) in ()",
                "",
            ),
            (
                "def f(n: Int) : Unit =
                   let _:0 = if n > 0 then (let m = g(n) in lem(m + 1)) else lem(0) in ()",
                "",
            ),
            (
                "def f(p: (Int, Int)) : Unit = let _:0 = match p with | (0, y) => id(y) | (x, _) => x end in ()",
                "",
            ),
            (
                "def f(c: Cap[Console]) : Unit ! <IO> = let _:0 = print(\"x\", c) in ()",
                "E-309",
            ),
            (
                "def f(c: Cap[Console]) : Unit ! <IO> = let _:0 = lem((print(\"x\", c); 1)) in ()",
                "E-309",
            ),
            (
                "def f(b: Bool, c: Cap[Console]) : Unit ! <IO> =
                   let _:0 = if b then print(\"x\", c) else () in ()",
                "E-309",
            ),
            (
                "def f() : Unit ! <Ask> = let _:0 = lem(do Ask.ask ()) in ()",
                "E-309",
            ),
            ("def f() : Unit ! <ST> = let _:0 = new(1) in ()", "E-309"),
            ("def f(n: Int) : Unit = let _:0 = maybe(n) in ()", "E-309"),
            (
                "def f(n: Int) : Unit = let _:0 = lem(maybe(n)) in ()",
                "E-309",
            ),
            (
                "def f(n: Int) : Unit = let _:0 = if n > 0 then maybe(n) else 1 in ()",
                "E-309",
            ),
            (
                "def f(n: Int, h: (Int) -> Int) : Unit = let _:0 = lem(h(n)) in ()",
                "E-309",
            ),
            // It is erased whatever is written inside, so nothing that remains can use it.
            ("def f(n: Int) : Int = let x:0 = g(n - 1) in x", "E-302"),
        ],
    );
}

/// A pair with a once-only part that an earlier arm took apart is built again for a later one (A.7, step 5;
/// found by the audit AT-1, round 1).
#[test]
fn an_arm_can_take_a_once_only_pair_that_the_match_took_apart() {
    let decls = "affine type T = A(Int) | B
affine type W = W((T, Int)) | V
alias R = {t: T, n: Int}
effect Ask { ask : Unit -> Int }
def t(x: T) : Int = match x with | A(n) => n | B => 0 end
def p(x: (T, Int)) : Int = let (y, n) = x in t(y) + n
def q(x: (Int, (T, Int))) : Int = let (n, y) = x in p(y) + n
def r(x: R) : Int = let (y, n) = x in t(y) + n
def ww(x: W) : Int = match x with | W(y) => p(y) | V => 0 end";
    check_after(
        decls,
        &[
            ("def f(v: (T, Int)) : Int = match v with | (x, 1) => t(x) | y => p(y) end", ""),
            ("def f(v: R) : Int = match v with | (x, 1) => t(x) | y => r(y) end", ""),
            (
                "def f(v: (Int, (T, Int))) : Int =
                   match v with | (1, (x, 2)) => t(x) | (3, y) => p(y) | z => q(z) end",
                "",
            ),
            ("def f(v: W) : Int = match v with | W((x, 1)) => t(x) | W(y) => p(y) | V => 0 end", ""),
            ("def f(v: W) : Int = match v with | W((x, 1)) => t(x) | y => ww(y) end", ""),
            (
                "def f(v: (T, Int)) : Int = match v with | (A(1), 1) => 0 | (x, 2) => t(x) | y => p(y) end",
                "",
            ),
            (
                "def f(b: Bool) : Int =
                   handle do Ask.ask () with handler Ask {
                   | return(x) => x
                   | ask(u, k) => match (k, 1) with | (j, 2) => resume j(1) | y => let (j, n) = y in resume j(n) end }",
                "",
            ),
            // It is still used once.
            ("def f(v: (T, Int)) : Int = match v with | (x, 1) => t(x) | y => p(y) + p(y) end", "E-301"),
        ],
    );
}

/// An operator uses each operand once (P.3).
#[test]
fn an_operator_uses_each_operand_once() {
    check(&[
        ("def f(x:1 Int, y:1 Int) : Bool = x + 1 < -y", &[]),
        ("def f(x:1 Str) : Bool = x ++ \"a\" = \"b\"", &[]),
        ("def f(x:1 Bool) : Bool = !x", &[]),
        ("def f(x:1 Int) : Int = x + x", &["E-301"]),
        ("def f(x:1 Int) : Bool = x = x", &["E-301"]),
        // A primitive with a name has the parameters of its signature.
        ("def f(x:1 Int) : Str = intToStr(x)", &["E-301"]),
    ]);
}

/// `IO` and `ST` are not names for an effect, not even in the prelude of a host (C.1). With a handler of a
/// declared `IO`, a program that prints would have the row `<>`.
#[test]
fn s12_a_primitive_label_is_not_the_name_of_an_effect() {
    for label in ["IO", "ST"] {
        let decl = format!("effect {label} {{ op : Unit -> Int }}");
        check(&[(&decl, &["E-203"])]);
        assert_eq!(codes_with(&decl, "def main() : Unit = ()"), ["E-203"]);
    }
}

/// The codes of a program whose host has this prelude.
fn codes_with(host: &str, src: &str) -> Vec<&'static str> {
    match verai_elab::check(host, &[src]) {
        Ok(a) => a.warnings.iter().map(|d| d.code().as_str()).collect(),
        Err(ps) => ps
            .iter()
            .map(|p| match p {
                verai_elab::Problem::Diag(d) => d.code().as_str(),
                verai_elab::Problem::NotYet { msg, .. } => panic!("not supported yet: {msg}"),
            })
            .collect(),
    }
}

/// Nothing is known of the values of an abstract type: it has no `=`, and neither it nor a type that
/// contains it is refined (P.2, 4.1).
#[test]
fn s13_an_abstract_type_has_neither_equality_nor_refinements() {
    let host = "type Key\nprimitive key(n: Int) : Key ! <>\nprimitive show[a](x: a) : Str ! <>";
    for (src, want) in [
        ("def f(k: Key) : (Key, Str) = (k, show(k))", ""),
        ("def f(k: Key, l: Key) : Bool = k = l", "E-408"),
        ("def f(k: Key, l: Key) : Bool = (k, 1) = (l, 1)", "E-408"),
        ("def f(k: List Key) : Bool = k = Nil", "E-408"),
        ("def f(k: {k: Key | true}) : Int = 1", "E-206"),
        ("def f(k: {k: (Int, Key) | true}) : Int = 1", "E-206"),
        ("def f(k: {k: List Key | true}) : Int = 1", "E-206"),
        // (Prim) asks of the arguments of a primitive what (Inst) asks of those of a definition.
        ("def f(h: FileH) : Str = show(h)", "E-308"),
    ] {
        let src = format!("{src}\ndef main() : Unit = ()");
        let want: Vec<&str> = want.split_whitespace().collect();
        assert_eq!(codes_with(host, &src), want, "{src}");
    }
}

/// A short program can ask for a type of any size. It is told so, and the memory of the computer is not
/// used up (found by the audit AT-1, round 1, and by an external review).
#[test]
fn an_inferred_type_that_is_too_large_is_reported() {
    let ids = format!(
        "def id[a](x: a) : a = x\ndef main() : Unit = let x = id{}(3) in ()",
        "(id)".repeat(40)
    );
    let mut pairs = "def main() : Unit = let x0 = (1, 1) in ".to_string();
    for i in 0..60 {
        pairs += &format!("let x{} = (x{i}, x{i}) in ", i + 1);
    }
    pairs += "()";
    for src in [ids, pairs] {
        let Err(ps) = verai_elab::check("", &[&src]) else {
            panic!("it is accepted")
        };
        assert!(
            matches!(&ps[..], [verai_elab::Problem::NotYet { msg, .. }] if msg.contains("too large")),
            "{ps:?}"
        );
    }
    // Large, and not too large.
    let some = format!(
        "def id[a](x: a) : a = x\ndef main() : Unit = let x = id{}(3) in ()",
        "(id)".repeat(8)
    );
    check(&[(&some, &[])]);
}

/// A handler whose row waits for the type parameters of the function that takes it, when one of its clauses
/// has settled that row by giving `k` to a function. The core checker rejected what the elaborator made of
/// these programs (E-903). Found by the audit AT-1, round 2.
#[test]
fn a_clause_that_settles_the_row_of_its_handler_is_not_overruled() {
    let wth = "effect E { op : Unit -> Int }\n\
        def wth[row r](h: Hnd(E, Int, Int, r)) : Int ! r = handle do E.op(()) with h\n";
    let main = |clause: &str| {
        format!(
            "def main(c: Cap[Console]) : Unit ! <IO> =\n  \
             let n = wth(handler E {{ | return(x) => x | op(x, k) => {clause} }}) in print(intToStr(n), c)"
        )
    };
    let once = "def once(k: Cont[1](Int, Int, <IO>)) : Unit = ()\n";
    let any = "def any[row r](k: Cont[1](Int, Int, r)) : Int ! r = resume k(2)\n";
    let pure = "def pure(k: Cont[1](Int, Int, <>)) : Int = resume k(2)\n";
    let program = |f: &str, clause: &str| format!("{wth}{f}{}", main(clause));
    check(&[
        (&program(once, "once(k); 3"), &NONE),
        (&program(once, "once(k); print(\"p\", c); 3"), &NONE),
        (&program(any, "print(\"p\", c); any(k)"), &NONE),
        (&program(pure, "pure(k)"), &NONE),
        // The clause prints, and `k` goes to a function that asks for a handler that does not.
        (&program(pure, "print(\"p\", c); pure(k)"), &["E-403"]),
    ]);
}

/// A clause that resumes its `k` inside another `handle` performs together the row of its own handler, not
/// known yet, and the other effects. A label was counted twice: E-403, or E-903 from the core checker. Found
/// by the audit AT-1, round 2.
#[test]
fn a_handler_inside_a_clause_counts_the_effects_of_the_clause_once() {
    let effects = "effect Ask { ask : Int -> Int }\neffect Cnt { tick : Unit -> Unit }\n\
        multishot effect Amb { flip : Unit -> Bool }\n";
    let prints = format!(
        "{effects}def f(c: Cap[Console]) : Int ! ROW =
          handle do Ask.ask 1 with handler Ask {{
            | return(x) => x
            | ask(n, k) => handle resume k(n) with handler Cnt {{
                | return(y) => print(\"a\", c); y
                | tick(u, j) => resume j(())
              }}
          }}"
    );
    let flips = format!(
        "{effects}def f() : Int ! <Amb> =
          handle (handle 0 with handler Amb {{
            | return(y) => 1
            | flip(y, kk) => (handle 0 with handler Ask {{
                | return(x) => resume kk(true)
                | ask(a, j) => let z = do Amb.flip () in resume kk(true)
              }})
          }}) with handler Amb {{ | return(f) => 0 | flip(x, k) => 0 }}"
    );
    check(&[
        (&prints.replace("ROW", "<IO>"), &NONE),
        (&prints.replace("ROW", "<>"), &["E-403"]),
        (&flips, &NONE),
    ]);
}

/// The same when a function value in the clause resumes `k`, and when one expression resumes the `k` of two
/// clauses, one inside the other: the row of the inner handler contains that of the outer one. The first
/// was E-903 or E-403, and the second lost one of the two rows. Found by the audit AT-1, round 3.
#[test]
fn a_function_or_two_continuations_in_a_clause_count_its_effects_once() {
    let effects = "multishot effect M { m : Int -> Int }\neffect E { e : Int -> Int }\n";
    let function = "def main(c: Cap[Console]) : Unit ! ROW =
          let run = fn(n: Int) => handle do M.m (n) with handler M {
            | return(x) => x
            | m(x, k) => let g = fn(u: Int) => (print(\"try\", c); resume k(u)) in g(1) + g(2)
          } in print(intToStr(run(1)), c)";
    let two = |body: &str| {
        format!(
            "def main(c: Cap[Console]) : Unit ! ROW =
              handle do M.m (1) with handler M {{ | return(x) => print(\"r\", c)
                | m(x, k) => handle do M.m (1) with handler M {{ | return(y) => ()
                  | m(y, j) => {body} }} }}"
        )
    };
    let bodies = [
        "handle 1 with handler E { | return(z) => (resume j(1); resume k(1)) | e(a, b) => () }",
        "handle (resume j(1); resume k(1)) with handler M { | return(z) => () | m(z, i) => () }",
        "let g = fn(u: Int) => (resume j(u); resume k(u)) in g(1)",
        "(resume k(1); resume j(1))",
    ];
    let mut programs = vec![format!("{effects}{function}")];
    programs.extend(bodies.iter().map(|b| format!("{effects}{}", two(b))));
    for p in &programs {
        check(&[
            (&p.replace("ROW", "<IO>"), &NONE),
            (&p.replace("ROW", "<ST, IO>"), &NONE),
        ]);
        let found = codes(&[&p.replace("ROW", "<>")]);
        assert!(found.contains(&"E-403"), "{p}: {found:?}");
    }
}

/// What an embedding such as AURA declares (its Appendix B): effects that its primitives perform by
/// themselves, effects that only the functions given to a primitive perform, and one that is in no
/// primitive.
const REACTIVE: &str = "
type Signal a
affine type SubToken
affine type Held = HNone | HSub(SubToken)
effect SigRead { track : Int -> Unit ; alloc : Unit -> Int }
effect SigWrite { mark : Int -> Unit }
effect Dom { focus : Str -> Unit }
effect Fetch { request : Str -> Str ; subscribe : (Str, (Str -w-> Unit ! <SigWrite, Dom, Fetch>)) -> SubToken ;
               unsubscribe : SubToken -> Unit }
primitive sigNew[a](init: a) : Signal a ! <SigRead>
primitive sigRead[a](s: Signal a) : a ! <SigRead>
primitive sigWrite[a](s: Signal a, v: a) : Unit ! <SigWrite>
primitive compLifecycle(onMount: Unit -w-> Held ! <SigRead, SigWrite, Dom, Fetch>,
                        onUnmount: Held -1-> Unit ! <SigRead, SigWrite, Dom, Fetch>) : Unit ! <SigRead>
primitive later(n: Int) : (u: Unit) -> Unit ! <Dom>
primitive during[row r](f: (u: Unit) -> Unit ! r) : Unit ! r
";

/// S-16: a primitive performs its effects without a `do`, so a handler for one of them would take it out
/// of the row and intercept nothing (C.1).
#[test]
fn s16_an_effect_that_a_primitive_performs_has_no_handler() {
    let hides = "handler SigWrite { | return(x) => x | mark(n, k) => resume k(()) }";
    let fetch = "handler Fetch { | return(x) => x | request(q, k) => resume k(\"answer\")
        | subscribe(s, k) => \"\" | unsubscribe(t, k) => \"\" }";
    let dom = "handler Dom { | return(x) => x | focus(s, k) => resume k(()) }";
    for (src, want) in [
        (
            format!("def quiet(s: Signal Int) : Unit = handle sigWrite(s, 42) with {hides}"),
            "E-405",
        ),
        // Nor is there a name for the type of one, wherever it is.
        (
            "def f(h: Hnd(SigWrite, Int, Int, <>)) : Unit = ()".into(),
            "E-405",
        ),
        ("alias H = Hnd(SigRead, Int, Int, <>)".into(), "E-405"),
        ("type Box = Box(Hnd(SigRead, Int, Int, <>))".into(), "E-405"),
        // The operations of a native effect are for the host.
        (
            "def f() : Unit ! <SigWrite> = do SigWrite.mark 1".into(),
            "",
        ),
        (
            "def f(s: Signal Int) : Unit ! <SigWrite> = sigWrite(s, 1)".into(),
            "",
        ),
        // `compLifecycle` and `later` mention Fetch and Dom in the types of functions only. The handler
        // is accepted, and the warning is about the token that it drops.
        (
            format!("def f(q: Str) : Str = handle do Fetch.request q with {fetch}"),
            "W-310",
        ),
        (
            format!("def f() : Unit = handle (do Dom.focus \"a\"; later(1)(())) with {dom}"),
            "",
        ),
        // A row variable names no effect.
        (
            format!("def f() : Unit = handle during(fn(u: Unit) => do Dom.focus \"a\") with {dom}"),
            "",
        ),
    ] {
        let src = format!("{src}\ndef main() : Unit = ()");
        let want: Vec<&str> = want.split_whitespace().collect();
        assert_eq!(codes_with(REACTIVE, &src), want, "{src}");
    }
    // The same for what the host declares.
    let host = format!("{REACTIVE}primitive give(h: Hnd(SigWrite, Int, Int, <>)) : Unit");
    assert_eq!(codes_with(&host, "def main() : Unit = ()"), ["E-405"]);
}

/// The same with the whole prelude of AURA, as its Appendix B.1 and B.2 have it: `compLifecycle` and
/// `fsmOnEnter` take functions with all ten effects, and only four are native.
#[test]
fn s16_with_the_prelude_of_aura() {
    let specs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec");
    let aura = std::fs::read_dir(&specs)
        .expect("docs/spec")
        .map(|e| e.expect("an entry").path())
        .find(|p| {
            // A version that was archived may leave a directory with what Python cached there.
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("aura-"))
                && p.join("05-grammar-and-elaboration.md").is_file()
        })
        .expect("the specification of AURA");
    let text = std::fs::read_to_string(aura.join("05-grammar-and-elaboration.md"));
    let text = text.expect("Appendix B").replace("\r\n", "\n");
    let (_, b) = text.split_once("\n# APPENDIX B").expect("Appendix B");
    let blocks: Vec<&str> = b.split("\n```\n").skip(1).step_by(2).take(2).collect();
    let labels: Vec<&str> = blocks[0]
        .lines()
        .filter_map(|l| l.strip_prefix("effect ")?.split_whitespace().next())
        .collect();
    assert_eq!(labels.len(), 10);
    let host = blocks
        .join("\n")
        .replace("! H", &format!("! <{}>", labels.join(", ")));
    for (label, want) in [
        ("SigRead", "E-405"),
        ("SigWrite", "E-405"),
        ("FsmRead", "E-405"),
        ("FsmSend", "E-405"),
        ("Dom", ""),
        ("Clock", ""),
        ("Fetch", ""),
        ("Storage", ""),
        ("Navigate", ""),
        ("Telemetry", ""),
    ] {
        let src =
            format!("def f(h: Hnd({label}, Int, Int, <>)) : Unit = ()\ndef main() : Unit = ()");
        let want: Vec<&str> = want.split_whitespace().collect();
        assert_eq!(codes_with(&host, &src), want, "{label}");
    }
    let src = "
def answered(q: Request) : Response =
  handle do Fetch.request q with handler Fetch {
    | return(x) => x
    | request(r, k) => resume k({status = 200, body = \"\"})
    | subscribe(s, k) => {status = 500, body = \"\"}
    | unsubscribe(t, k) => {status = 500, body = \"\"}
  }
def main() : Unit = ()";
    assert_eq!(codes_with(&host, src), ["W-310"]);
}

/// S-22: what an alias stands for binds a name that one of its arguments mentions. The verdict does not
/// depend on the name that the alias uses.
#[test]
fn s22_an_alias_does_not_capture_what_its_arguments_mention() {
    for n in ["n", "m"] {
        let cases = [
            // The program of the audit: `pick(5)(7)` gave a reference to 7.
            (
                format!("alias P a = ({n}: Int) -> a ! <ST>"),
                "def make(z: Int) : Ref {v: Int | v = z} ! <ST> = new(z)
                 def pick(n: Int) : P (Ref {v: Int | v = n}) = make",
                &["E-401"] as &[&str],
            ),
            (
                format!("alias P a = ({n}: Int) -> a ! <ST>"),
                "def same(n: Int, r: Ref {v: Int | v = n}) : P (Ref {v: Int | v = n}) = fn(z: Int) => r",
                &[],
            ),
            // In a later parameter, and through another alias.
            (
                format!("alias K a = ({n}: Int, r: Ref a) -> Int"),
                "def f(n: Int, g: (z: Int, r: Ref {v: Int | v = z}) -> Int) : K {v: Int | v = n} = g",
                &["E-401"],
            ),
            (
                format!("alias I a = ({n}: Int) -> a\nalias O b = (k: Int) -> I b"),
                "def f(n: Int, g: (k: Int) -> (z: Int) -> Ref {v: Int | v = z}) : O (Ref {v: Int | v = n}) = g",
                &["E-401"],
            ),
            (
                format!("alias I a = (k: Int) -> a\nalias O b = ({n}: Int) -> I b"),
                "def f(n: Int, g: (z: Int) -> (k: Int) -> Ref {v: Int | v = z}) : O (Ref {v: Int | v = n}) = g",
                &["E-401"],
            ),
        ];
        for (alias, defs, want) in &cases {
            let src = format!("{alias}\n{defs}");
            check(&[(&src, want)]);
        }
    }
}

/// S-32: S-22 came back where a type binds the name around the alias, and not a term. Each program is
/// written with an alias whose binder has one name after another, and with what the alias stands for in
/// its place, with a name that nothing else has: the verdict is always that one.
#[test]
fn s32_the_verdict_does_not_depend_on_the_names_inside_an_alias() {
    // `X` is the binder and `A` the parameter of the alias.
    let bodies = [
        "(X: Int) -> A ! <ST>",
        "(k: Int, X: Int) -> A ! <ST>",
        "(X: Int, e: A) -> Unit",
        "(X: Int) -> (Int) -> A",
        "(k: Int) -> (X: Int) -> A",
        "(X: {X: Int | X > 0}) -> A",
        "({X: Int | X > 0}) -> A",
    ];
    // `P[T]` is the alias at T, and `Q[T]` the same with a binder that can be told from all others.
    let refs = "Ref {v: Int | v = n}";
    let places = [
        "def f(n: Int, g: G) : P[R] = g",
        "def f(g: (n: Int) -> G) : (n: Int) -> P[R] = g",
        "def f(g: (k: Int) -> G) : (n: Int) -> P[R] = g",
        "def f(g: (n: Int) -> P[R]) : (m: Int) -> P[Ref {v: Int | v = m}] = g",
        "def f(g: (n: Int) -> G) : Int = let h: (n: Int) -> P[R] = g in 1",
        "type Box = Box((n: Int) -> P[R])\ndef f(g: (n: Int) -> G) : Box = Box(g)",
        "effect E { op : Int -> (n: Int) -> P[R] }
         def f(g: (n: Int) -> G) : Int = handle let h = do E.op 1 in 1 with handler E {
           | return(x) => x | op(a, k) => resume k(g) }",
        "def f(g: (n: Int) -> (z: Int) -> G) : (n: Int) -> (z: Int) -> P[Ref {v: Int | v = n + z}] = g",
        "def f(g: (n: Int) -> P[G]) : (n: Int) -> P[P[R]] = g",
        "def f(n: Int, g: (n: Int) -> G) : (n: Int) -> P[R] = g",
    ];
    // What `g` gives: the right type, one about the binder of the alias, and one about another number.
    let given = |body: &str, about: &str| {
        let r = format!("Ref {{v: Int | v = {about}}}");
        body.replace('X', "q").replace('A', &r)
    };
    let expand = |place: &str, with: &dyn Fn(&str) -> String| {
        // From the innermost one out.
        let mut s = place.replace("[R]", &format!("[{refs}]"));
        while let Some(i) = s.rfind("P[") {
            let end = i + s[i..].find(']').expect("closed");
            s = format!("{}{}{}", &s[..i], with(&s[i + 2..end]), &s[end + 1..]);
        }
        s
    };
    let mut counts = [0, 0];
    for body in bodies {
        for place in places {
            for about in ["n", "q", "0"] {
                let place = place.replace('G', &given(body, about));
                let plain = expand(&place, &|t| {
                    format!("({})", body.replace('X', "q").replace('A', t))
                });
                let want = codes(&[&plain]);
                counts[usize::from(want.is_empty())] += 1;
                for x in ["q", "n", "m", "v", "z", "g", "f"] {
                    // `v` is the binder of the refinement in the argument, and `k` that of the alias.
                    let alias = format!("alias P a = {}", body.replace('X', x).replace('A', "a"));
                    let used = expand(&place, &|t| format!("P ({t})"));
                    let src = format!("{alias}\n{used}");
                    assert_eq!(codes(&[&src]), want, "{src}\n\n{plain}");
                }
            }
        }
    }
    assert!(counts[0] >= 60 && counts[1] >= 40, "{counts:?}");
}

/// S-23: the parameters of two function types that are compared are new names, though a variable in
/// scope has the name of one.
#[test]
fn s23_a_parameter_of_a_function_type_is_not_the_variable_of_that_name() {
    check(&[
        (
            "def f(x: Int, g: (x: Int) -> Ref {v: Int | v = x}) : Int =
               let h: (y: Int) -> Ref {v: Int | v = x} = g in 1",
            &["E-401"],
        ),
        (
            "def f(x: Int, g: (x: Int) -> Ref {v: Int | v = x}) : Int =
               let h: (y: Int) -> Ref {v: Int | v = y} = g in 1",
            &[],
        ),
    ]);
}

/// S-24: a constructor gives a well-formed type, or it is an error.
#[test]
fn s24_a_constructor_does_not_give_a_type_that_is_not_well_formed() {
    let data = "type Box a = Box({y: a | true})\n";
    let bad = format!("{data}def f(r: Ref Int) : Unit = let b = Box(r) in ()");
    let good = format!("{data}def f(r: Int) : Unit = let b = Box(r) in ()");
    check(&[(&bad, &["E-206"]), (&good, &[])]);
}

/// Found by round 4 of the audit: a `match` on the field of a record with one field was E-401, or E-903.
#[test]
fn a_match_on_the_field_of_a_record_with_one_field_has_the_type_of_the_field() {
    check(&[
        (
            "def f(r: {p: (Int, Int)}) : Int = match r.p with | (a, b) => a + b end",
            &[],
        ),
        (
            "affine type U a = U(a) | O
             affine type V a b = V(a, U b) | Z
             def g(z: V Int Str) : Str = match z with | V(_, U(s)) => s | _ => \"z\" end
             def f(r: {p: V Int Str}) : Str =
               match r.p with | V(1, _) => \"one\" | V(_, U(\"a\")) => \"a\" | x => g(x) end",
            &[],
        ),
        (
            "def f(r: {a: {b: {c: Int, d: Int}}}) : Int = match r.a.b with | (x, y) => x - y end
             def g(r: {a: {b: Int, c: Int}}) : Int = let (x, y) = r.a in x - y
             def h(r: {a: {b: Int}}) : Int = match r.a with | x => x.b end",
            &[],
        ),
        (
            "affine type U a = U(a)
             def f(r: {p: U Int}) : (U Int, U Int) = (r.p, r.p)",
            &["E-301"],
        ),
    ]);
}
