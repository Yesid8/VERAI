//! The core checker on terms built by hand, which the elaborator does not make: what it accepts does
//! not depend on where a term comes from (H.4).

mod common;

use std::sync::Arc;
use verai_core::{
    Arm, Atom, CorePat, Id, Lit, Mult, OpClause, PTerm, Param, Pred, PrimOp, Program, Row, Term,
    TermKind, Type,
};
use verai_syntax::ast::{BaseTy, BinOp, UnOp};
use verai_syntax::{FileId, Span};
use verai_types::check_program;

const DECLS: &str = "
type Colour = Red | Green
effect Ask { ask : Unit -> Int }
multishot effect Many { flip : Unit -> Bool }
def id[a](x: a) : a = x
total def same[a](x: a) : a = x
def run[row r](g: (u: Unit) -> Int ! r) : Int ! r = g()
def plus(x: Int, y: Int) : Int = x + y
def main() : Unit = ()
";

/// The codes that the checker gives for a definition with the signature `sig` and the body `body`.
fn codes(sig: &str, body: Term) -> String {
    let src = format!("{DECLS}def f{sig} = ?body");
    let e = verai_elab::program("", &[&src]).unwrap_or_else(|ps| panic!("{sig}: {ps:?}"));
    let mut p = e.program;
    p.defs.last_mut().expect("f").body = Arc::new(body);
    match check_program(&p) {
        Ok(_) => String::new(),
        Err(ds) => {
            let ds: Vec<&str> = ds.iter().map(|d| d.code().as_str()).collect();
            ds.join(" ")
        }
    }
}

fn term(kind: TermKind) -> Term {
    Term::new(kind, Span::point(FileId(2), 0))
}

fn arc(kind: TermKind) -> Arc<Term> {
    Arc::new(term(kind))
}

fn var(x: &str) -> Atom {
    Atom::Var(Id::new(x))
}

fn global(x: &str) -> Atom {
    Atom::Global(Id::new(x))
}

fn int(n: i64) -> Atom {
    Atom::Lit(Lit::Int(n.into()))
}

const UNIT: Atom = Atom::Lit(Lit::Unit);
const INT: Type = Type::Base(BaseTy::Int);

fn at(a: Atom) -> TermKind {
    TermKind::Atom(a)
}

fn call(f: Atom, args: &[Atom]) -> TermKind {
    let args = args.to_vec();
    TermKind::App { f, args }
}

fn con(c: &str, args: &[Atom]) -> TermKind {
    let (ctor, args) = (Id::new(c), args.to_vec());
    TermKind::Con { ctor, args }
}

fn prim(op: PrimOp, args: &[Atom]) -> TermKind {
    TermKind::Prim {
        op,
        tys: Vec::new(),
        rows: Vec::new(),
        args: args.to_vec(),
    }
}

fn inst(def: &str, tys: &[Type], rows: &[Row]) -> TermKind {
    TermKind::Inst {
        def: Id::new(def),
        tys: tys.to_vec(),
        rows: rows.to_vec(),
    }
}

fn row(ls: &[&str]) -> Row {
    Row {
        labels: ls.iter().map(|l| Id::new(l)).collect(),
        tail: None,
    }
}

fn let_in(x: &str, ty: Option<Type>, rhs: TermKind, body: TermKind) -> TermKind {
    TermKind::Let {
        x: Id::new(x),
        m: Mult::Many,
        ty,
        rhs: arc(rhs),
        body: arc(body),
    }
}

fn do_ask() -> TermKind {
    TermKind::Do {
        effect: Id::new("Ask"),
        op: Id::new("ask"),
        arg: UNIT,
    }
}

fn match_on(scrut: Atom, arms: Vec<(CorePat, TermKind)>) -> TermKind {
    let arm = |(pat, body)| Arm {
        pat,
        body: arc(body),
    };
    TermKind::Match {
        scrut,
        arms: arms.into_iter().map(arm).collect(),
    }
}

fn pat(c: &str, xs: &[&str]) -> CorePat {
    CorePat::Con(Id::new(c), xs.iter().map(|x| Id::new(x)).collect())
}

fn param(x: &str, m: Mult, ty: Type) -> Param {
    Param {
        name: Some(Id::new(x)),
        m,
        ty,
    }
}

fn list(t: Type) -> Type {
    Type::Data(Id::new("List"), vec![t])
}

/// `handler Ask { return(x) => x ; ask(u, k) => .. }`, with a clause of that name for each of `ops`.
fn ask_handler(ops: &[&str], clause: TermKind) -> TermKind {
    let clause = arc(clause);
    let op = |o: &&str| OpClause {
        op: Id::new(o),
        x: Id::new("u"),
        k: Id::new("k"),
        body: clause.clone(),
    };
    TermKind::Handler {
        effect: Id::new("Ask"),
        ret: (Id::new("x"), arc(at(var("x")))),
        ops: ops.iter().map(op).collect(),
    }
}

fn resume() -> TermKind {
    TermKind::Resume {
        k: var("k"),
        arg: int(1),
    }
}

#[test]
fn names_and_arities() {
    let nil = || con("Nil", &[]);
    for (sig, body, want) in [
        ("(n: Int) : Int", at(var("n")), ""),
        ("(n: Int) : Int", at(var("m")), "E-201"),
        ("(n: Int) : Int", at(global("n")), "E-201"),
        ("(n: Int) : Int", call(global("nope"), &[int(1)]), "E-201"),
        (
            "(n: Int) : Int",
            prim(PrimOp::Named(Id::new("nope")), &[]),
            "E-201",
        ),
        ("() : List Int", con("Nope", &[]), "E-202"),
        ("() : List Int", con("Cons", &[int(1)]), "E-204"),
        // A name of the core hides no other, and an arm ends with its variables.
        (
            "(n: Int) : Int",
            let_in("n", None, at(int(1)), at(var("n"))),
            "E-203",
        ),
        (
            "(n: Int) : Int",
            let_in(
                "_",
                None,
                at(int(1)),
                let_in("_", None, at(int(2)), at(var("n"))),
            ),
            "",
        ),
        (
            "(xs: List Int) : Int",
            match_on(
                var("xs"),
                vec![
                    (pat("Cons", &["h", "t"]), at(var("h"))),
                    (pat("Nil", &[]), at(var("h"))),
                ],
            ),
            "E-201",
        ),
        // The checker guesses no type.
        ("() : Int", let_in("xs", None, nil(), at(int(1))), "E-205"),
        (
            "() : Int",
            let_in("xs", Some(list(INT)), nil(), at(int(1))),
            "",
        ),
        (
            "() : Int",
            let_in("xs", Some(list(Type::Var(Id::new("a")))), nil(), at(int(1))),
            "E-202",
        ),
        (
            "() : Colour",
            let_in("c", None, con("Red", &[]), at(var("c"))),
            "",
        ),
        (
            "() : Int",
            let_in(
                "y",
                None,
                let_in("z", None, at(int(1)), at(var("z"))),
                at(var("y")),
            ),
            "E-205",
        ),
        ("() : Int", at(global("id")), "E-406"),
        (
            "() : Int",
            let_in(
                "g",
                None,
                inst("id", &[INT], &[]),
                call(var("g"), &[int(1)]),
            ),
            "",
        ),
        (
            "() : Int",
            let_in("g", None, inst("id", &[], &[]), call(var("g"), &[int(1)])),
            "E-204",
        ),
        ("() : Int", TermKind::Hole(Id::new("h")), "E-106"),
    ] {
        assert_eq!(codes(sig, term(body.clone())), want, "f{sig} = {body:?}");
    }
}

#[test]
fn types_of_applications_and_matches() {
    let refined = |n: i64| Type::Refined {
        x: Id::new("v"),
        base: Arc::new(INT),
        pred: verai_core::Pred::Cmp(
            BinOp::Ge,
            verai_core::PTerm::Var(Id::new("v")),
            verai_core::PTerm::Lit(Lit::Int(n.into())),
        ),
    };
    let ref_of = |t: Type| Type::RefCell(Arc::new(t));
    let add = |a, b| prim(PrimOp::Bin(BinOp::Add), &[a, b]);
    let eq = |a, b| prim(PrimOp::Bin(BinOp::Eq), &[a, b]);
    let text = || Atom::Lit(Lit::Str("a".into()));
    for (sig, body, want) in [
        ("() : Int", call(global("plus"), &[int(1), int(2)]), ""),
        ("() : Int", call(global("plus"), &[int(1)]), "E-402"),
        ("() : Int", call(global("plus"), &[int(1), text()]), "E-401"),
        ("() : Str", call(global("plus"), &[int(1), int(2)]), "E-401"),
        ("(n: Int) : Int", call(var("n"), &[int(1)]), "E-402"),
        ("() : Int", add(int(1), text()), "E-401"),
        (
            "() : Int",
            prim(PrimOp::Bin(BinOp::Add), &[int(1)]),
            "E-402",
        ),
        // `&&` and `||` are not primitives of the core.
        (
            "(b: Bool) : Bool",
            prim(PrimOp::Bin(BinOp::And), &[var("b"), var("b")]),
            "E-402",
        ),
        ("(n: Nat) : Bool", eq(var("n"), int(1)), ""),
        ("() : Bool", eq(int(1), text()), "E-401"),
        ("() : Bool", eq(global("plus"), global("plus")), "E-408"),
        (
            "(n: Int) : Int",
            TermKind::If {
                c: var("n"),
                t: arc(at(int(1))),
                e: arc(at(int(2))),
            },
            "E-401",
        ),
        (
            "(c: Colour) : Int",
            match_on(var("c"), vec![(pat("Red", &[]), at(int(1)))]),
            "E-207",
        ),
        (
            "(c: Colour) : Int",
            match_on(
                var("c"),
                vec![(pat("Red", &[]), at(int(1))), (CorePat::Wild, at(int(2)))],
            ),
            "",
        ),
        (
            "(c: Colour) : Int",
            match_on(var("c"), vec![(pat("Nil", &[]), at(int(1)))]),
            "E-401",
        ),
        (
            "(n: Int) : Int",
            match_on(
                var("n"),
                vec![(CorePat::Lit(Lit::Int(1.into())), at(int(1)))],
            ),
            "E-207",
        ),
        ("(n: Int) : Int", match_on(var("n"), Vec::new()), "E-207"),
        (
            "(h: FileH) : Int",
            match_on(var("h"), vec![(pat("Red", &[]), at(int(1)))]),
            "E-401",
        ),
        (
            "(p: (Int, Str)) : Int",
            match_on(
                var("p"),
                vec![(CorePat::Pair(Id::new("a"), Id::new("b")), at(var("b")))],
            ),
            "E-401",
        ),
        // References are invariant, also where one is made.
        ("(n: Nat) : Ref Int ! <ST>", TermKind::New(var("n")), ""),
        ("(n: Nat) : Ref Nat ! <ST>", TermKind::New(var("n")), ""),
        (
            "(n: Nat) : Ref Nat ! <ST>",
            let_in("r", None, TermKind::New(var("n")), at(var("r"))),
            "E-401",
        ),
        (
            "(n: Nat) : Ref Int ! <ST>",
            let_in(
                "r",
                Some(ref_of(refined(0))),
                TermKind::New(var("n")),
                at(var("r")),
            ),
            "E-401",
        ),
        (
            "(r: Ref Int) : Unit ! <ST>",
            TermKind::Put(var("r"), text()),
            "E-401",
        ),
        ("(n: Int) : Int ! <ST>", TermKind::Get(var("n")), "E-401"),
        // A type that mentions a variable that is not in scope.
        (
            "() : Int",
            let_in(
                "y",
                Some(Type::Refined {
                    x: Id::new("v"),
                    base: Arc::new(INT),
                    pred: verai_core::Pred::Cmp(
                        BinOp::Eq,
                        verai_core::PTerm::Var(Id::new("v")),
                        verai_core::PTerm::Var(Id::new("z")),
                    ),
                }),
                at(int(1)),
                at(int(1)),
            ),
            "E-501",
        ),
    ] {
        assert_eq!(codes(sig, term(body.clone())), want, "f{sig} = {body:?}");
    }
}

#[test]
fn rows_and_handlers() {
    let thunk = |m: Mult, body: TermKind| TermKind::Fn {
        params: vec![param("u2", m, Type::UNIT)],
        body: arc(body),
    };
    let hnd = |ls: &[&str]| Type::Hnd {
        effect: Id::new("Ask"),
        arg: Arc::new(INT),
        ret: Arc::new(INT),
        row: row(ls),
    };
    let handled = |ls: &[&str], ops: &[&str], clause: TermKind| {
        let handle = TermKind::Handle {
            body: arc(do_ask()),
            handler: var("h"),
        };
        let_in("h", Some(hnd(ls)), ask_handler(ops, clause), handle)
    };
    let ask_again = || let_in("n", None, do_ask(), resume());
    for (sig, body, want) in [
        ("() : Int ! <Ask>", do_ask(), ""),
        ("() : Int", do_ask(), "E-403"),
        // What a function value performs is seen where it is called, and not where it is made.
        (
            "() : (u: Unit) -> Int ! <Ask>",
            thunk(Mult::Many, do_ask()),
            "",
        ),
        (
            "() : (u: Unit) -> Int",
            thunk(Mult::Many, do_ask()),
            "E-403",
        ),
        (
            "() : Int",
            let_in("g", None, thunk(Mult::Many, do_ask()), at(int(1))),
            "",
        ),
        (
            "() : Int",
            let_in(
                "g",
                None,
                thunk(Mult::Many, do_ask()),
                call(var("g"), &[UNIT]),
            ),
            "E-403",
        ),
        (
            "() : (u:1 Unit) -> Int",
            thunk(Mult::Many, at(int(1))),
            "E-401",
        ),
        ("() : (u: Unit) -> Int", thunk(Mult::One, at(int(1))), ""),
        // Handlers.
        ("() : Int", ask_handler(&["ask"], resume()), "E-205"),
        ("() : Int", handled(&[], &["ask"], resume()), ""),
        ("() : Int", handled(&[], &[], resume()), "E-405"),
        ("() : Int", handled(&[], &["ask", "ask"], resume()), "E-405"),
        ("() : Int", handled(&[], &["tell"], resume()), "E-405"),
        ("() : Int", handled(&[], &["ask"], ask_again()), "E-403"),
        (
            "() : Int",
            handled(&["Ask"], &["ask"], ask_again()),
            "E-403",
        ),
        (
            "() : Int ! <Ask>",
            handled(&["Ask"], &["ask"], ask_again()),
            "",
        ),
        (
            "(n: Int) : Int",
            TermKind::Handle {
                body: arc(at(int(1))),
                handler: var("n"),
            },
            "E-405",
        ),
        ("(k: Int) : Int", resume(), "E-409"),
        // Kinds.
        (
            "(g: (u: Unit) -> Int ! <Many>) : Int ! <Many>",
            let_in(
                "h",
                None,
                inst("run", &[], &[row(&["Many"])]),
                call(var("h"), &[var("g")]),
            ),
            "E-407",
        ),
        (
            "(g: (u: Unit) -> Int ! <Ask>) : Int ! <Ask>",
            let_in(
                "h",
                None,
                inst("run", &[], &[row(&["Ask"])]),
                call(var("h"), &[var("g")]),
            ),
            "",
        ),
        (
            "(g: (u: Unit) -> Int ! <Ask>) : Int ! <Ask>",
            let_in(
                "h",
                None,
                inst("run", &[], &[row(&[])]),
                call(var("h"), &[var("g")]),
            ),
            "E-401",
        ),
    ] {
        assert_eq!(codes(sig, term(body.clone())), want, "f{sig} = {body:?}");
    }
}

/// The count of uses (C.9) does not trust the multiplicities that a term comes with.
#[test]
fn uses_and_multiplicities() {
    let file = || Type::Data(Id::new("FileH"), Vec::new());
    let bind = |x: &str, m: Mult, rhs: TermKind, body: TermKind| TermKind::Let {
        x: Id::new(x),
        m,
        ty: None,
        rhs: arc(rhs),
        body: arc(body),
    };
    let close = |x: &str| prim(PrimOp::Named(Id::new("closeFile")), &[var(x)]);
    let then = |a: TermKind, b: TermKind| let_in("_", Some(Type::UNIT), a, b);
    let flip = || TermKind::Do {
        effect: Id::new("Many"),
        op: Id::new("flip"),
        arg: UNIT,
    };
    let when = |c: &str, t: TermKind, e: TermKind| TermKind::If {
        c: var(c),
        t: arc(t),
        e: arc(e),
    };
    let thunk = |body: TermKind| TermKind::Fn {
        params: vec![param("u", Mult::Many, Type::UNIT)],
        body: arc(body),
    };
    let one = || at(int(1));
    let unit = || at(UNIT);
    let io = "(h: FileH) : Unit ! <IO>";
    for (sig, body, want) in [
        (io, close("h"), ""),
        (io, then(close("h"), close("h")), "E-301"),
        // The two arms of a branch are alternatives. What comes after is not.
        (
            "(h: FileH, b: Bool) : Unit ! <IO>",
            when("b", close("h"), close("h")),
            "",
        ),
        (
            "(h: FileH, b: Bool) : Unit ! <IO>",
            then(when("b", close("h"), unit()), close("h")),
            "E-301",
        ),
        // Another name for the file is a use of it, and is bound at 1 or not at all.
        (io, bind("g", Mult::One, at(var("h")), close("g")), ""),
        (io, bind("g", Mult::Many, at(var("h")), close("g")), "E-306"),
        (
            io,
            bind("g", Mult::One, at(var("h")), then(close("g"), close("h"))),
            "E-301",
        ),
        ("(n:0 Int) : Int", at(var("n")), "E-302"),
        // Multiplicity 0.
        (
            "(n: Int) : Int",
            bind("z", Mult::Zero, at(var("n")), at(var("z"))),
            "E-302",
        ),
        (
            "(n: Int) : Int",
            bind("z", Mult::Zero, at(var("n")), one()),
            "",
        ),
        (
            "(n: Int) : Int",
            bind(
                "z",
                Mult::Zero,
                call(global("plus"), &[var("n"), int(1)]),
                one(),
            ),
            "E-309",
        ),
        (
            "(h: FileH) : Int",
            bind("z", Mult::Zero, at(var("h")), one()),
            "E-306 E-309",
        ),
        // The gate: a value of multiplicity 1 is not used after an operation that may return twice.
        (
            "(h: FileH) : Unit ! <IO, Many>",
            bind("b", Mult::Many, flip(), close("h")),
            "E-305",
        ),
        (
            "(h: FileH) : Unit ! <IO, Many>",
            then(close("h"), bind("b", Mult::Many, flip(), unit())),
            "",
        ),
        (
            "(x:1 Int) : Int ! <Many>",
            bind("b", Mult::Many, flip(), at(var("x"))),
            "E-305",
        ),
        // An operator uses each operand once (P.3).
        (
            "(x:1 Int) : Int",
            prim(PrimOp::Un(UnOp::Neg), &[var("x")]),
            "",
        ),
        (
            "(x:1 Int) : Int",
            prim(PrimOp::Bin(BinOp::Add), &[var("x"), int(1)]),
            "",
        ),
        (
            "(x:1 Int) : Int",
            prim(PrimOp::Bin(BinOp::Add), &[var("x"), var("x")]),
            "E-301",
        ),
        (
            "(x:1 Int) : Bool",
            prim(PrimOp::Bin(BinOp::Eq), &[var("x"), int(1)]),
            "",
        ),
        (
            "(x:1 Int) : Bool",
            prim(PrimOp::Bin(BinOp::Eq), &[var("x"), var("x")]),
            "E-301",
        ),
        // Capture.
        (
            "(h: FileH) : (u: Unit) -> Unit ! <IO>",
            thunk(close("h")),
            "E-307",
        ),
        ("(x:1 Int) : (u: Unit) -> Int", thunk(at(var("x"))), "E-307"),
        (
            "(h: FileH) : (u: Unit) -> Unit ! <IO>",
            bind("f", Mult::Many, thunk(close("h")), at(var("f"))),
            "E-307",
        ),
        // A function value that takes a file and declares that it may use it many times.
        (
            "() : Int",
            let_in(
                "f",
                None,
                TermKind::Fn {
                    params: vec![param("g", Mult::Many, file())],
                    body: arc(one()),
                },
                one(),
            ),
            "E-306",
        ),
        (
            "(h: FileH) : Int",
            let_in(
                "l",
                Some(list(file())),
                con("Cons", &[var("h"), var("h")]),
                one(),
            ),
            "E-308",
        ),
    ] {
        assert_eq!(codes(sig, term(body.clone())), want, "f{sig} = {body:?}");
    }
}

/// `main` has a parameter, `_: Unit` if it asks for nothing (C.8). The machine gives one argument at least.
#[test]
fn a_main_without_parameters_is_e209() {
    let mut p = verai_elab::program("", &["def main() : Unit = ()"])
        .expect("it elaborates")
        .program;
    assert!(check_program(&p).is_ok());
    p.defs.last_mut().expect("main").params.clear();
    let ds = check_program(&p).expect_err("it is not accepted");
    let ds: Vec<&str> = ds.iter().map(|d| d.code().as_str()).collect();
    assert_eq!(ds, ["E-209"]);
}

/// S-13: the constructors of an abstract type are not known, so only a wildcard covers them (C.3), and
/// what is inside an erased `let` is looked at as a whole (C.3).
#[test]
fn s13_a_match_on_an_abstract_type_needs_a_wildcard() {
    let program = |arms: Vec<(CorePat, TermKind)>| {
        let src = "def f(k: Key) : Int = ?body\ndef main() : Unit = ()";
        let mut p = verai_elab::program("type Key", &[src])
            .expect("it elaborates")
            .program;
        let f = p.defs.iter_mut().find(|d| d.id.as_str() == "f");
        f.expect("f").body = arc(match_on(var("k"), arms));
        check_program(&p).map(|_| ()).map_err(|ds| ds[0].code())
    };
    assert_eq!(program(vec![(CorePat::Wild, at(int(1)))]), Ok(()));
    assert_eq!(program(vec![]), Err(verai_syntax::Code::E207));
}

/// S-10: neither a definition nor a primitive can say that it uses a once-only parameter many times,
/// nor that it does not use it at all (D-025).
#[test]
fn s10_a_parameter_has_at_most_the_ceiling_of_its_type() {
    for m in [Mult::Many, Mult::Zero] {
        the_parameter_does_not_fit(m);
    }
}

fn the_parameter_does_not_fit(m: Mult) {
    let src = "def f(h: FileH) : Unit ! <IO> = closeFile(h)\ndef main() : Unit = ()";
    let mut p = verai_elab::program("", &[src])
        .expect("it elaborates")
        .program;
    assert!(check_program(&p).is_ok());
    let codes = |p: &verai_core::Program| -> Vec<&str> {
        let ds = check_program(p).expect_err("it is not accepted");
        ds.iter().map(|d| d.code().as_str()).collect()
    };
    let mut q = p.clone();
    let f = q.defs.iter_mut().find(|d| d.id.as_str() == "f").expect("f");
    f.params[0].m = m;
    // At 0 the body, which closes the file, is an error too.
    let want: &[&str] = if m == Mult::Zero {
        &["E-306", "E-302"]
    } else {
        &["E-306"]
    };
    assert_eq!(codes(&q), want);
    // Without `f`, whose call of it would be another error.
    p.defs.retain(|d| d.id.as_str() != "f");
    let close = p.prims.iter_mut().find(|q| q.id.as_str() == "closeFile");
    close.expect("closeFile").params[0].m = m;
    assert_eq!(codes(&p), ["E-306"]);
    // The same for a primitive that a host declares (H.5).
    let host = format!("primitive peek(h:{m} FileH) : Int ! <IO>");
    let Err(ps) = verai_elab::check(&host, &[src]) else {
        panic!("{host} is accepted")
    };
    let text = format!("{ps:?}");
    assert!(ps.len() == 1 && text.contains("E306"), "{text}");
}

/// S-11: a variable bound to an instance of a total definition says nothing about another variable with the
/// same name, in another scope.
#[test]
fn s11_a_name_bound_again_is_not_total() {
    let bind = |x: &str, m, rhs, body| TermKind::Let {
        x: Id::new(x),
        m,
        ty: None,
        rhs: arc(rhs),
        body: arc(body),
    };
    let unit = || at(Atom::Lit(Lit::Unit));
    let erased = |f: &str| bind("z", Mult::Zero, call(var(f), &[int(1)]), unit());
    let program = |second: &str| TermKind::If {
        c: var("c"),
        t: arc(bind(
            "g",
            Mult::Many,
            inst("same", &[INT], &[]),
            erased("g"),
        )),
        e: arc(bind(
            second,
            Mult::Many,
            inst("id", &[INT], &[]),
            erased(second),
        )),
    };
    for second in ["h", "g"] {
        let found = codes("(c: Bool) : Unit", term(program(second)));
        assert_eq!(found, "E-309", "{second}");
    }
}

/// S-20, with the two programs of the audit: a function value whose parameters are `_`, or have no name,
/// where a function type with names is expected. Each parameter is a variable of its own (C.1).
#[test]
fn s20_parameters_without_a_name_are_not_mixed_up() {
    fn def<'p>(p: &'p mut Program, d: &str) -> &'p mut verai_core::Def {
        p.defs.iter_mut().find(|e| e.id.as_str() == d).expect(d)
    }
    fn function(t: &mut Arc<Term>) -> &mut [Param] {
        match &mut Arc::make_mut(t).kind {
            TermKind::Fn { params, .. } => params,
            _ => panic!("a function"),
        }
    }
    // `Ref {v: Int | v > x}`
    let above = |x: &str| {
        let (v, x) = (PTerm::Var(Id::new("v")), PTerm::Var(Id::new(x)));
        Type::RefCell(Arc::new(Type::Refined {
            x: Id::new("v"),
            base: Arc::new(INT),
            pred: Pred::Cmp(BinOp::Gt, v, x),
        }))
    };
    let verdict = |p: &Program| match check_program(p) {
        Ok(_) => String::new(),
        Err(ds) => ds.iter().map(|d| d.to_string()).collect(),
    };
    let wild = Some(Id::wildcard());

    // The handler that `mk` gives takes a reference above `y` and says that it gives one above `z`.
    let src = "effect Ask { ask : Unit -> Int }
        def mk(u: Unit) : (y: Int, z: Int) -> Hnd(Ask, Ref {v: Int | v > y}, Ref {v: Int | v > y}, <>) =
          fn(a: Int, b: Int) => handler Ask { | return(x) => x | ask(q, k) => resume k(0) }
        def main() : Unit = ()";
    let base = verai_elab::program("", &[src]).expect("a program").program;
    for names in [None, Some([None, None]), Some([wild.clone(), wild.clone()])] {
        let mut p = base.clone();
        let d = def(&mut p, "mk");
        if let Some(names) = &names {
            for (q, name) in function(&mut d.body).iter_mut().zip(names) {
                q.name = name.clone();
            }
        }
        assert_eq!(verdict(&p), "", "{names:?}");
        let Type::Fun { params, ret, .. } = &mut def(&mut p, "mk").ret else {
            panic!("a function type")
        };
        let z = params[1].name.clone().expect("z");
        let Type::Hnd { ret, .. } = Arc::make_mut(ret) else {
            panic!("a handler")
        };
        *ret = Arc::new(above(z.as_str()));
        let found = verdict(&p);
        assert!(found.contains("E-401"), "{names:?}: {found}");
        // The new names are not shown.
        assert!(!found.contains("_ "), "{found}");
    }

    // The function that `cast` gives says that its result is above its own argument, and gives a
    // reference above the first argument of `cast`. Then the same inside another function.
    for deep in [false, true] {
        let (ty, body) = match deep {
            false => ("", ""),
            true => ("(j: Int) -> ", "fn(b: Int) => "),
        };
        let src = format!(
            "def cast(y: Int, r: Ref {{v: Int | v > y}}) : {ty}(z: Int) -> Ref {{v: Int | v > y}} =
               {body}fn(a: Int) => r
             def main() : Unit = ()"
        );
        let base = verai_elab::program("", &[&src]).expect("a program").program;
        for name in [None, wild.clone(), Some(Id::new("a"))] {
            for of in ["y", "z", "j"] {
                if of == "j" && !deep {
                    continue;
                }
                let mut p = base.clone();
                let d = def(&mut p, "cast");
                let y = d.params[0].name.clone().expect("y");
                let (mut t, mut body) = (&mut d.ret, &mut d.body);
                let mut inner = String::new();
                if deep {
                    let Type::Fun { params, ret, .. } = t else {
                        panic!("a function type")
                    };
                    inner = params[0].name.clone().expect("j").to_string();
                    t = Arc::make_mut(ret);
                    let kind = &mut Arc::make_mut(body).kind;
                    let TermKind::Fn { params, body: b } = kind else {
                        panic!("a function")
                    };
                    params[0].name = name.clone().map(|_| Id::wildcard());
                    body = b;
                }
                function(body)[0].name = name.clone();
                let Type::Fun { params, ret, .. } = t else {
                    panic!("a function type")
                };
                // The type names its parameter as `cast` does its own, which has another meaning.
                params[0].name = Some(if of == "z" { y } else { Id::new("z") });
                let bad = match of {
                    "z" => None,
                    "j" => Some(inner),
                    _ => Some("z".to_string()),
                };
                if let Some(x) = bad {
                    *ret = Arc::new(above(&x));
                }
                let found = verdict(&p);
                assert!(found.contains("E-401"), "{name:?}, {of}, {deep}: {found}");
            }
        }
    }
}

/// C.1: a name means one thing. The elaborator renames, and the core says E-203 or E-501.
#[test]
fn s21_a_binder_does_not_hide_a_variable() {
    let above = |x: &str| {
        let (v, x) = (PTerm::Var(Id::new("v")), PTerm::Var(Id::new(x)));
        Type::Refined {
            x: Id::new("v"),
            base: Arc::new(INT),
            pred: Pred::Cmp(BinOp::Eq, v, x),
        }
    };
    let add = |x: &str| prim(PrimOp::Bin(BinOp::Add), &[var(x), int(1)]);
    // `def f(x: Int) : {v: Int | v = x} = let x = x + 1 in x` gives 2 for 1.
    let sig = "(x: Int) : {v: Int | v = x}";
    let hides = let_in("x", None, add("x"), at(var("x")));
    assert_eq!(codes(sig, term(hides)), "E-203");
    let other = let_in("y", None, add("x"), at(var("y")));
    assert_eq!(codes(sig, term(other)), "");
    // The parameters of a function type, and a predicate about `_`.
    let binds = |ty: Type| {
        let id = TermKind::Fn {
            params: vec![param("n", Mult::Many, ty)],
            body: arc(at(UNIT)),
        };
        codes("(x: Int) : Unit", term(let_in("g", None, id, at(UNIT))))
    };
    let fun = |a: &str, b: &str| Type::Fun {
        params: vec![param(a, Mult::Many, INT), param(b, Mult::Many, INT)],
        ret: Arc::new(INT),
        row: Row::default(),
    };
    assert_eq!(binds(fun("a", "b")), "");
    assert_eq!(binds(fun("_", "_")), "");
    assert_eq!(binds(fun("a", "a")), "E-203");
    assert_eq!(binds(above("x")), "");
    assert_eq!(binds(above("_")), "E-501");
}

/// A definition of `base` with other parameters, result and body.
fn redefine(p: &mut Program, d: &str, params: Vec<Param>, ret: Type, body: Arc<Term>) {
    let d = p.defs.iter_mut().find(|e| e.id.as_str() == d).expect(d);
    (d.params, d.ret, d.body) = (params, ret, body);
}

/// S-26: no variable of a program has a name that the checker makes. With the two programs of the
/// audit, for each of these names, and a name that is only a name.
#[test]
fn s26_the_names_that_the_checker_makes_are_its_own() {
    let above = |y: &str| {
        let (v, y) = (PTerm::Var(Id::new("v")), PTerm::Var(Id::new(y)));
        Type::RefCell(Arc::new(Type::Refined {
            x: Id::new("v"),
            base: Arc::new(INT),
            pred: Pred::Cmp(BinOp::Gt, v, y),
        }))
    };
    // `(x: Int) -> Ref {v: Int | v > y}`
    let fun = |x: Option<&str>, y: &str| Type::Fun {
        params: vec![Param {
            name: x.map(Id::new),
            m: Mult::Many,
            ty: INT,
        }],
        ret: Arc::new(above(y)),
        row: Row::default(),
    };
    let list = |t: Type| Type::Data(Id::new("List"), vec![t]);
    let base = verai_elab::program("", &["def f(a: Int) : Unit = ()\ndef main() : Unit = ()"]);
    let base = base.expect("a program").program;
    let verdict = |params: Vec<Param>, ret: Type, body: Atom| {
        let mut p = base.clone();
        redefine(&mut p, "f", params, ret, arc(at(body)));
        check_program(&p).map_or_else(|ds| ds[0].code().to_string(), |_| String::new())
    };
    for (free, want) in [
        ("parameter 1", "E-203"),
        ("parameter 2", "E-203"),
        ("$", "E-203"),
        ("_ 1", "E-203"),
        ("other", "E-401"),
    ] {
        for x in [None, Some("y")] {
            // What gives something above its own argument, where something above `free` is expected.
            let (is, wanted) = (fun(Some("y"), "y"), fun(x, free));
            for wrap in [false, true] {
                let (is, wanted) = match wrap {
                    true => (list(is.clone()), list(wanted.clone())),
                    false => (is.clone(), wanted.clone()),
                };
                let params = vec![param(free, Mult::Many, INT), param("g", Mult::Many, is)];
                let found = verdict(params, wanted, var("g"));
                assert_eq!(found, want, "{free}, {x:?}, {wrap}");
            }
        }
        // As the name of a variable that nothing mentions, too.
        let found = verdict(vec![param(free, Mult::Many, INT)], INT, var(free));
        assert_eq!(found, if want == "E-203" { want } else { "" }, "{free}");
    }
}

/// S-27: two programs that are not the same have different digests (F-09), also where they print alike.
#[test]
fn s27_a_digest_tells_a_variable_from_a_definition() {
    let src = "def g(x: Int) : Int = x\ndef f(x: Void) : Int = 0\ndef main() : Unit = ()";
    let base = verai_elab::program("type Void", &[src]).expect("a program");
    let base = base.program;
    // `let g = 7 in g + 1`, about the variable and about the definition.
    let with = |g: Atom| {
        let mut p = base.clone();
        let sum = prim(PrimOp::Bin(BinOp::Add), &[g, int(1)]);
        let params = vec![param("x", Mult::Many, Type::Data(Id::new("Void"), vec![]))];
        let body = arc(let_in("g", None, at(int(7)), sum));
        redefine(&mut p, "f", params, INT, body);
        p
    };
    let (a, b) = (with(var("g")), with(Atom::Global(Id::new("g"))));
    assert!(check_program(&a).is_ok() && check_program(&b).is_err());
    assert_ne!(a.digest(), b.digest());
    // An abstract type, and a datatype without constructors.
    let mut c = a.clone();
    let void = c.datas.iter_mut().find(|d| d.id.as_str() == "Void");
    void.expect("Void").ctors = Some(Vec::new());
    assert_ne!(a.digest(), c.digest());
    assert_eq!(a.digest(), a.clone().digest());
}

/// S-33: S-26 came back for a name that a type binds, which is never in the context. A parameter called `$` was
/// taken for one without a name, so `r`, above 100, was 6.
#[test]
fn s33_a_parameter_without_a_name_is_no_name_at_all() {
    let above = |y: Atom| {
        let v = PTerm::Var(Id::new("v"));
        let y = match y {
            Atom::Var(y) => PTerm::Var(y),
            _ => PTerm::Lit(Lit::Int(100.into())),
        };
        Type::Refined {
            x: Id::new("v"),
            base: Arc::new(INT),
            pred: Pred::Cmp(BinOp::Gt, v, y),
        }
    };
    let fun = |a: Option<&str>, b: Option<&str>, y: &str| Type::Fun {
        params: [a, b]
            .map(|x| Param {
                name: x.map(Id::new),
                m: Mult::Many,
                ty: INT,
            })
            .to_vec(),
        ret: Arc::new(above(var(y))),
        row: Row::default(),
    };
    let cell = |t: Type| Type::RefCell(Arc::new(t));
    let base = verai_elab::program("", &["def f(a: Int) : Unit = ()\ndef main() : Unit = ()"]);
    let base = base.expect("a program").program;
    for x in ["$", "b", "_ 1", "parameter 1", "parameter 2"] {
        // A cell with a function that gives something above its second argument, where one that gives
        // something above its first is expected.
        let is = fun(Some("a"), Some(x), x);
        for other in [None, Some("_"), Some("c")] {
            let wanted = fun(Some(x), other, x);
            assert!(!is.same(&wanted) && !wanted.same(&is), "{x}, {other:?}");
            let right = fun(other, Some("d"), "d");
            assert!(is.same(&right) && right.same(&is), "{x}, {other:?}");
            for (wanted, want) in [(wanted, "E-401"), (right, "")] {
                let mut p = base.clone();
                let params = vec![param("r", Mult::Many, cell(is.clone()))];
                redefine(&mut p, "f", params, cell(wanted), arc(at(var("r"))));
                let found =
                    check_program(&p).map_or_else(|ds| ds[0].code().to_string(), |_| "".into());
                assert_eq!(found, want, "{x}, {other:?}");
            }
        }
    }
}
