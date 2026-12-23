//! The slow checker of `evidence/slow.rs` against Appendix E and against terms built by hand from the
//! rules of Appendix C.

#[path = "evidence/slow.rs"]
mod slow;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use verai_core::{
    Arm, Atom, CorePat, Id, Kappa, Lit, Mult, OpClause, PTerm, Param, PrimOp, Program, Row, Term,
    TermKind, Type,
};
use verai_syntax::ast::{BinOp, UnOp};
use verai_syntax::{FileId, Span};

// ---------------------------------------------------------------------------------------------
// Appendix E

fn example(name: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testsuite/examples");
    std::fs::read_to_string(root.join(name)).expect("an example")
}

/// The core of the ten examples, with `variant` in place of example `nn`; `None` if the elaborator
/// does not accept them.
fn examples(variant: Option<(usize, &str)>) -> Option<Program> {
    let mut files: Vec<String> = (1..=10)
        .map(|n| example(&format!("e{n:02}.verai")))
        .collect();
    if let Some((nn, name)) = variant {
        files[nn - 1] = example(name);
    }
    if !files.iter().any(|f| f.contains("def main(")) {
        files.push("def main() : Unit = ()".into());
    }
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    verai_elab::program("", &files).ok().map(|e| e.program)
}

#[test]
fn the_ten_examples_are_accepted() {
    let p = examples(None).expect("the examples elaborate");
    assert_eq!(slow::check(&p), Ok(()));
}

#[test]
fn the_variants_have_the_stated_verdicts() {
    let mut wrong = vec![];
    let (mut same, mut out_of_scope, mut never_here) = (0, 0, vec![]);
    for nn in 1..=10 {
        for k in 1..=9 {
            let name = format!("e{nn:02}-rejected-{k}.verai");
            let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testsuite/examples");
            if !root.join(&name).exists() {
                continue;
            }
            let text = example(&name);
            let code = text
                .split("-- EXPECTED: ")
                .nth(1)
                .expect("an expected code");
            let code = code.split_whitespace().next().expect("an expected code");
            let Some(p) = examples(Some((nn, &name))) else {
                never_here.push(name);
                continue;
            };
            let got = slow::check(&p);
            let ok = if code.starts_with("E-5") {
                out_of_scope += 1;
                got.is_ok()
            } else {
                same += 1;
                got.as_ref().is_err_and(|r| r.code == code)
            };
            if !ok {
                wrong.push(format!("{name}: {code} expected, {got:?}"));
            }
        }
    }
    println!("{same} rejected as stated, {out_of_scope} accepted because their code is E-5xx");
    println!(
        "{} that the elaborator rejects: {never_here:?}",
        never_here.len()
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(same > 0 && out_of_scope > 0);
}

// ---------------------------------------------------------------------------------------------
// Terms by hand

const DECLS: &str = "
effect Tick { tick : Unit -> Unit }
multishot effect Choice { pick : Unit -> Int }
effect Give { give : FileH -> FileH }
affine type Box = Box(FileH, Int)
affine type Tok = Tok(Int)
type Pt = Pt(Int, Int)
type Cell a = Cell({y: a | true})
type Deep a = Deep(Option (Cell a))
type Dep a = Dep((x: a) -> {u: Unit | x = x})
type Free a = Free((x: a) -> {u: Unit | u = u})
type Loop a = End | Loop(Loop a, Option a)
type Turn a b = Stop({y: a | true}) | Turn(Turn b a)
total def refined[a](x: a, y: {y: a | true}) : Int = 1
total def same[a](x: a) : {u: Unit | x = x} = ()
total def tot(n: Int) : Int = n
def part(n: Int) : Int = n
total def erase(n:0 Int) : Int = 1
total def burn(b: Box) : Int = match b with | Box(h, n) => n end
total def lem[a](x: a) : Unit = ()
def notTotal[a](x: a) : Unit = ()
def two(h: FileH, k: FileH) : Unit ! <IO> = closeFile(h); closeFile(k)
def once(n:1 Int) : Int = n
def poly[a, row r](f: (u: Unit) -> a ! r) : a ! r = f()
def polyM[a, multishot row r](f: (u: Unit) -> a ! r) : a ! r = f()
def many(f: (n: Int) -> Int) : Int = f(1)
def single(f: (n:1 Int) -> Int) : Int = f(1)
def nat(n: Nat) : Int = n
";
/// What a host declares: an abstract type that is not affine, and primitives with parameters.
const HOST: &str = "
type Blob
primitive blob(n: Int) : Blob
primitive keep[a](x: a, y: {y: a | true}) : Int
primitive run[row r](f: (u: Unit) -> Int ! r) : Int ! r
";
const MAIN: &str = "def main() : Unit = ()";

/// The core of `DECLS` and `src`, made once for each `src`.
fn elab(src: &str) -> Program {
    static MADE: Mutex<BTreeMap<String, Program>> = Mutex::new(BTreeMap::new());
    if let Some(p) = MADE.lock().ok().and_then(|m| m.get(src).cloned()) {
        return p;
    }
    match verai_elab::program(HOST, &[DECLS, src]) {
        Ok(e) => {
            if let Ok(mut m) = MADE.lock() {
                m.insert(src.into(), e.program.clone());
            }
            e.program
        }
        Err(e) => panic!("{src}\n{e:?}"),
    }
}

/// The type written `s`; `a` and the row variables `r` and `m` are in scope in it.
fn ty(s: &str) -> Type {
    let p = elab(&format!(
        "def ty[a, row r, multishot row m](x: {s}) : Unit = ()\n{MAIN}"
    ));
    p.def("ty").expect("ty").params[0].ty.clone()
}

/// The program in which `t`, with the signature `sig`, has the body `body`.
fn program(sig: &str, body: Term) -> Program {
    // Any body will do for the elaborator, and one that calls itself has every type.
    let args = sig.split_once('(').expect("parameters").1;
    let mut depth = 0;
    let mut names = vec![];
    let mut word = String::new();
    for c in args.chars() {
        match c {
            ')' | '}' | ']' if depth == 0 => break,
            '(' | '{' | '[' => depth += 1,
            ')' | '}' | ']' => depth -= 1,
            ':' if depth == 0 => names.push(word.trim().to_string()),
            ',' if depth == 0 => word.clear(),
            c => word.push(c),
        }
        if c == ':' && depth == 0 {
            word.clear();
        }
    }
    let mut p = elab(&format!("def t{sig} = t({})\n{MAIN}", names.join(", ")));
    p.defs
        .iter_mut()
        .find(|d| d.id.as_str() == "t")
        .expect("t")
        .body = Arc::new(body);
    p
}

fn term(kind: TermKind) -> Term {
    Term::new(kind, Span::point(FileId(0), 0))
}

fn id(x: &str) -> Id {
    Id::new(x)
}

/// `()`, a number, `true`, `false`, `"text"`, `@g` for a definition, or a variable.
fn at(s: &str) -> Atom {
    match s {
        "()" => Atom::Lit(Lit::Unit),
        "true" | "false" => Atom::Lit(Lit::Bool(s == "true")),
        _ if s.starts_with('"') => Atom::Lit(Lit::Str(s.trim_matches('"').into())),
        _ if s.starts_with('@') => Atom::Global(id(&s[1..])),
        _ => s
            .parse::<i64>()
            .map_or_else(|_| Atom::Var(id(s)), |n| Atom::Lit(Lit::Int(n.into()))),
    }
}

fn ats(s: &[&str]) -> Vec<Atom> {
    s.iter().map(|s| at(s)).collect()
}

fn a(s: &str) -> Term {
    term(TermKind::Atom(at(s)))
}

fn app(f: &str, args: &[&str]) -> Term {
    term(TermKind::App {
        f: at(f),
        args: ats(args),
    })
}

fn prim(p: &str, args: &[&str]) -> Term {
    let op = PrimOp::Named(id(p));
    term(TermKind::Prim {
        op,
        tys: vec![],
        rows: vec![],
        args: ats(args),
    })
}

fn prim_at(p: &str, tys: &[&str], rows: &[Row], args: &[&str]) -> Term {
    let tys = tys.iter().map(|t| ty(t)).collect();
    let (op, rows) = (PrimOp::Named(id(p)), rows.to_vec());
    term(TermKind::Prim {
        op,
        tys,
        rows,
        args: ats(args),
    })
}

fn un(op: UnOp, x: &str) -> Term {
    let op = PrimOp::Un(op);
    term(TermKind::Prim {
        op,
        tys: vec![],
        rows: vec![],
        args: ats(&[x]),
    })
}

fn bin(op: BinOp, x: &str, y: &str) -> Term {
    term(TermKind::Prim {
        op: PrimOp::Bin(op),
        tys: vec![],
        rows: vec![],
        args: ats(&[x, y]),
    })
}

fn add(x: &str, y: &str) -> Term {
    bin(BinOp::Add, x, y)
}

fn close(h: &str) -> Term {
    prim("closeFile", &[h])
}

fn let_t(x: &str, m: Mult, t: Option<Type>, e1: Term, e2: Term) -> Term {
    term(TermKind::Let {
        x: id(x),
        m,
        ty: t,
        rhs: Arc::new(e1),
        body: Arc::new(e2),
    })
}

fn let_(x: &str, m: Mult, e1: Term, e2: Term) -> Term {
    let_t(x, m, None, e1, e2)
}

fn then(e1: Term, e2: Term) -> Term {
    let_("_", W, e1, e2)
}

fn if_(c: &str, t: Term, e: Term) -> Term {
    term(TermKind::If {
        c: at(c),
        t: Arc::new(t),
        e: Arc::new(e),
    })
}

fn fun(params: &[(&str, Mult, &str)], body: Term) -> Term {
    let param = |(x, m, t): &(&str, Mult, &str)| Param {
        name: Some(id(x)),
        m: *m,
        ty: ty(t),
    };
    term(TermKind::Fn {
        params: params.iter().map(param).collect(),
        body: Arc::new(body),
    })
}

fn con(c: &str, args: &[&str]) -> Term {
    term(TermKind::Con {
        ctor: id(c),
        args: ats(args),
    })
}

fn pair(x: &str, y: &str) -> Term {
    term(TermKind::Pair(at(x), at(y)))
}

fn match_(s: &str, arms: Vec<(CorePat, Term)>) -> Term {
    let arm = |(pat, body)| Arm {
        pat,
        body: Arc::new(body),
    };
    term(TermKind::Match {
        scrut: at(s),
        arms: arms.into_iter().map(arm).collect(),
    })
}

fn pc(c: &str, xs: &[&str]) -> CorePat {
    CorePat::Con(id(c), xs.iter().map(|x| id(x)).collect())
}

fn pp(x: &str, y: &str) -> CorePat {
    CorePat::Pair(id(x), id(y))
}

fn pl(s: &str) -> CorePat {
    match at(s) {
        Atom::Lit(l) => CorePat::Lit(l),
        _ => panic!("{s} is not a literal"),
    }
}

fn do_(e: &str, op: &str, arg: &str) -> Term {
    term(TermKind::Do {
        effect: id(e),
        op: id(op),
        arg: at(arg),
    })
}

fn pick() -> Term {
    do_("Choice", "pick", "()")
}

fn handler(e: &str, ret: (&str, Term), ops: Vec<(&str, &str, &str, Term)>) -> Term {
    let clause = |(op, x, k, body): (&str, &str, &str, Term)| OpClause {
        op: id(op),
        x: id(x),
        k: id(k),
        body: Arc::new(body),
    };
    let ret = (id(ret.0), Arc::new(ret.1));
    term(TermKind::Handler {
        effect: id(e),
        ret,
        ops: ops.into_iter().map(clause).collect(),
    })
}

fn handle(e: Term, h: &str) -> Term {
    term(TermKind::Handle {
        body: Arc::new(e),
        handler: at(h),
    })
}

fn resume(k: &str, v: &str) -> Term {
    term(TermKind::Resume {
        k: at(k),
        arg: at(v),
    })
}

fn new(x: &str) -> Term {
    term(TermKind::New(at(x)))
}

fn get(x: &str) -> Term {
    term(TermKind::Get(at(x)))
}

fn put(x: &str, y: &str) -> Term {
    term(TermKind::Put(at(x), at(y)))
}

fn inst(g: &str, tys: &[&str], rows: &[Row]) -> Term {
    let tys = tys.iter().map(|t| ty(t)).collect();
    term(TermKind::Inst {
        def: id(g),
        tys,
        rows: rows.to_vec(),
    })
}

fn row(labels: &[&str], tail: Option<&str>) -> Row {
    Row {
        labels: labels.iter().map(|l| id(l)).collect(),
        tail: tail.map(id),
    }
}

const O: Mult = Mult::Zero;
const I: Mult = Mult::One;
const W: Mult = Mult::Many;

const OK: &str = "";

/// Checks each case: the signature of `t`, its body, and the code, or [`OK`].
fn cases(rule: &str, all: Vec<(&str, Term, &str)>) {
    let mut wrong = vec![];
    for (i, (sig, body, code)) in all.into_iter().enumerate() {
        let p = program(sig, body);
        let got = slow::check(&p);
        if got.as_ref().map_or_else(|r| r.code, |()| OK) != code {
            let t = verai_core::print::def(p.def("t").expect("t"));
            wrong.push(format!("{rule} {i}: {code:?} expected, {got:?}\n{t}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn var_lit_global_inst_weaken() {
    let r = |ls: &[&str]| vec![row(ls, None)];
    let f = "(f: (u: Unit) -> Int ! <Tick>) : Int ! <Tick>";
    cases(
        "(Var)",
        vec![
            ("(x: Int) : Int", a("x"), OK),
            ("(x:1 Int) : Int", a("x"), OK),
            ("(x:0 Int) : Int", a("x"), "E-302"),
            ("(x: Int) : Int", a("y"), "E-201"),
            // (Weaken): an unused once-only variable.
            ("(h: FileH) : Int", a("1"), OK),
        ],
    );
    cases(
        "(Lit)",
        vec![
            ("(x: Int) : Bool", a("true"), OK),
            ("(x: Int) : Bool", a("1"), "E-401"),
        ],
    );
    cases(
        "(Global)",
        vec![
            ("(x: Int) : (n: Int) -> Int", a("@tot"), OK),
            ("(x: Int) : (n: Int) -> Int", a("@none"), "E-201"),
            (
                "(x: Int) : (f: (u: Unit) -> Int) -> Int",
                a("@poly"),
                "E-406",
            ),
        ],
    );
    let use_ = |g: Term| let_("g", W, g, app("g", &["f"]));
    cases(
        "(Inst)",
        vec![
            (f, use_(inst("poly", &["Int"], &r(&["Tick"]))), OK),
            (f, use_(inst("poly", &["Int"], &r(&[]))), "E-401"),
            (f, use_(inst("poly", &[], &r(&["Tick"]))), "E-204"),
            (f, use_(inst("poly", &["Int"], &r(&["Choice"]))), "E-407"),
            (f, use_(inst("poly", &["FileH"], &r(&["Tick"]))), "E-308"),
            (f, use_(inst("poly", &["Int"], &r(&["Nope"]))), "E-202"),
            (f, use_(inst("nope", &["Int"], &r(&["Tick"]))), "E-201"),
            (
                "(f: Unit -w-> Int ! <Choice>) : Int ! <Choice>",
                use_(inst("polyM", &["Int"], &r(&["Choice"]))),
                OK,
            ),
            // A multishot variable for a one-shot one.
            (
                "[multishot row r](f: Unit -w-> Int ! r) : Int ! r",
                use_(inst("poly", &["Int"], &[row(&[], Some("r"))])),
                "E-407",
            ),
            (
                "[row r](f: Unit -w-> Int ! r) : Int ! r",
                use_(inst("poly", &["Int"], &[row(&[], Some("r"))])),
                OK,
            ),
        ],
    );
}

#[test]
fn abs_con_pair() {
    let f = |b| fun(&[("u", W, "Unit")], b);
    let f2 = |b| fun(&[("v", W, "Unit")], b);
    let thunk = |r: &str| {
        Some(ty(&format!(
            "(u: Unit) -> Int{}{r}",
            if r.is_empty() { "" } else { " ! " }
        )))
    };
    let tick_if = |x| if_(x, then(do_("Tick", "tick", "()"), a("1")), a("2"));
    cases(
        "(Abs)",
        vec![
            ("(x: Int) : Unit -w-> Int", f(a("x")), OK),
            ("(x:1 Int) : Unit -w-> Int", f(a("x")), "E-307"),
            ("(x:0 Int) : Unit -w-> Int", f(a("x")), "E-302"),
            ("(h: FileH) : Unit -w-> Unit ! <IO>", f(close("h")), "E-307"),
            (
                "(x: Int) : (h: FileH) -> Unit ! <IO>",
                fun(&[("h", I, "FileH")], close("h")),
                OK,
            ),
            (
                "(x: Int) : (h: FileH) -> Unit ! <IO>",
                fun(&[("h", W, "FileH")], close("h")),
                "E-306",
            ),
            (
                "(x: Int) : (h: FileH) -> Unit ! <IO>",
                fun(&[("h", I, "FileH")], then(close("h"), close("h"))),
                "E-301",
            ),
            (
                "(x: Int) : (h: FileH) -> Unit",
                fun(&[("h", I, "FileH")], close("h")),
                "E-403",
            ),
            (
                "(x: Int) : (h: FileH, n: Int) -> Unit",
                fun(&[("h", I, "FileH")], a("()")),
                "E-401",
            ),
            ("(x: Int) : Int", f(a("x")), "E-401"),
            // The factor 0 of an erased argument hides the capture.
            ("(x:1 Int) : Unit -w-> Int", f(app("@erase", &["x"])), OK),
            // An erased let inside hides no capture of a resource: its own condition refuses it.
            (
                "(b: Box) : Unit -w-> Int",
                f(let_("y", O, app("@burn", &["b"]), a("1"))),
                "E-309",
            ),
            // That would hide a resource, so no parameter of a once-only type is erased.
            (
                "(x: Int) : (h: FileH) -> Int",
                fun(&[("h", O, "FileH")], a("1")),
                "E-306",
            ),
            (
                "(x: Int) : (p: (FileH, Int)) -> Int",
                fun(&[("p", O, "(FileH, Int)")], a("1")),
                "E-306",
            ),
            (
                "(x: Int) : Int",
                let_(
                    "g",
                    W,
                    fun(&[("k", O, "Cont[1](Int, Int, <>)")], a("1")),
                    a("x"),
                ),
                "E-306",
            ),
            (
                "(x: Int) : Int",
                let_(
                    "g",
                    W,
                    fun(&[("k", O, "Cont[w](Int, Int, <>)")], a("1")),
                    a("x"),
                ),
                OK,
            ),
            // The body may give a more precise type, and use its parameter less.
            (
                "(x: Int) : (n: Int) -> Nat",
                fun(&[("n", O, "Int")], a("x")),
                OK,
            ),
            // Where a function type is expected, s is its result type, and the body may be a term that
            // synthesises none.
            (
                "(x: Bool) : Int",
                let_t(
                    "g",
                    W,
                    thunk(""),
                    f(if_("x", a("1"), a("2"))),
                    app("g", &["()"]),
                ),
                OK,
            ),
            (
                "(x: Bool) : Int",
                let_t(
                    "g",
                    W,
                    thunk(""),
                    f(let_("y", W, add("1", "2"), add("y", "y"))),
                    app("g", &["()"]),
                ),
                OK,
            ),
            (
                "(x: Bool) : Int",
                let_t(
                    "g",
                    W,
                    thunk(""),
                    f(if_("x", a("1"), a("()"))),
                    app("g", &["()"]),
                ),
                "E-401",
            ),
            (
                "(x: Bool) : Int ! <Tick>",
                let_t("g", W, thunk("<Tick>"), f(tick_if("x")), app("g", &["()"])),
                OK,
            ),
            (
                "(x: Bool) : Int",
                let_t("g", W, thunk("<Tick>"), f(tick_if("x")), app("g", &["()"])),
                "E-403",
            ),
            (
                "(x: Bool) : Int",
                let_t("g", W, thunk(""), f(tick_if("x")), app("g", &["()"])),
                "E-403",
            ),
            // In synthesis position it must synthesise one.
            (
                "(x: Bool) : Int",
                let_("g", W, f(if_("x", a("1"), a("2"))), app("g", &["()"])),
                "E-205",
            ),
            (
                "(x: Bool) : Int",
                let_(
                    "g",
                    W,
                    f(let_("y", W, add("1", "2"), a("y"))),
                    app("g", &["()"]),
                ),
                "E-205",
            ),
            (
                "(x: Int) : Int",
                let_(
                    "g",
                    W,
                    f(match_("x", vec![(CorePat::Wild, a("1"))])),
                    app("g", &["()"]),
                ),
                "E-205",
            ),
            (
                "(x: Int) : Int",
                let_("g", W, f(con("Nil", &[])), a("x")),
                "E-205",
            ),
            (
                "(x: Int) : Int",
                let_("g", W, f(con("Some", &["x"])), a("x")),
                "E-205",
            ),
            (
                "(x: Int) : Int",
                let_("g", W, f(f2(if_("true", a("1"), a("2")))), a("x")),
                "E-205",
            ),
            (
                "(x: Int) : Int",
                let_("g", W, f(add("x", "1")), app("g", &["()"])),
                OK,
            ),
            (
                "(x: Int) : Pt",
                let_("g", W, f(con("Pt", &["x", "x"])), app("g", &["()"])),
                OK,
            ),
            (
                "(x: Int) : Int",
                let_(
                    "g",
                    W,
                    f(f2(a("x"))),
                    let_("k", W, app("g", &["()"]), app("k", &["()"])),
                ),
                OK,
            ),
            (
                "(x: Int) : Unit ! <Tick>",
                let_("g", W, f(do_("Tick", "tick", "()")), app("g", &["()"])),
                OK,
            ),
            (
                "(x: Int) : Unit",
                let_("g", W, f(do_("Tick", "tick", "()")), app("g", &["()"])),
                "E-403",
            ),
            // Not even calling it changes that.
            (
                "(x: Int) : Int",
                let_("g", W, f(do_("Tick", "tick", "()")), a("x")),
                OK,
            ),
        ],
    );
    cases(
        "(Con)",
        vec![
            ("(x: Int) : Pt", con("Pt", &["x", "x"]), OK),
            ("(x:1 Int) : Pt", con("Pt", &["x", "x"]), "E-301"),
            ("(x: Int) : Pt", con("Pt", &["x"]), "E-204"),
            ("(x: Int) : Pt", con("Pt", &["x", "()"]), "E-401"),
            ("(x: Int) : Pt", con("Nope", &["x"]), "E-202"),
            ("(h: FileH) : Box", con("Box", &["h", "1"]), OK),
            ("(x: Int) : List Int", con("Nil", &[]), OK),
            ("(x: Int) : List Int", con("Some", &["x"]), "E-401"),
            (
                "(x: Int) : Unit",
                let_("l", W, con("Nil", &[]), a("()")),
                "E-205",
            ),
            (
                "(x: Int) : Unit",
                let_t("l", W, Some(ty("List Int")), con("Nil", &[]), a("()")),
                OK,
            ),
            (
                "(x: Nat, l: List Int) : List Int",
                con("Cons", &["x", "l"]),
                OK,
            ),
        ],
    );
    cases(
        "(Pair)",
        vec![
            ("(h: FileH) : (FileH, Int)", pair("h", "1"), OK),
            ("(h: FileH) : (FileH, FileH)", pair("h", "h"), "E-301"),
            ("(h: FileH, k: FileH) : (FileH, FileH)", pair("h", "k"), OK),
            ("(h: FileH) : (FileH, FileH)", pair("h", "1"), "E-401"),
        ],
    );
}

#[test]
fn app_prim() {
    cases(
        "(App)",
        vec![
            ("(x: Int) : Int", app("@tot", &["x"]), OK),
            ("(x: Int) : Int", app("x", &["x"]), "E-402"),
            ("(x: Int) : Int", app("@tot", &["x", "x"]), "E-402"),
            ("(x: Int) : Int", app("@tot", &["()"]), "E-401"),
            // m_i * Gamma_i
            ("(x:1 Int) : Int", app("@tot", &["x"]), "E-301"),
            ("(x:1 Int) : Int", app("@once", &["x"]), OK),
            ("(x:0 Int) : Int", app("@once", &["x"]), "E-302"),
            ("(x:0 Int) : Int", app("@erase", &["x"]), OK),
            (
                "(h: FileH) : Unit ! <IO>",
                app("@two", &["h", "h"]),
                "E-301",
            ),
            (
                "(h: FileH, k: FileH) : Unit ! <IO>",
                app("@two", &["h", "k"]),
                OK,
            ),
            (
                "(x:1 Int) : Int",
                let_("n", W, app("@erase", &["x"]), a("x")),
                OK,
            ),
            (
                "(h: FileH, k: FileH) : Unit",
                app("@two", &["h", "k"]),
                "E-403",
            ),
            // The earlier arguments in the later types, seen in an invariant position.
            (
                "(n: Int, f: (k: Int, r: Ref {v: Int | v > k}) -> Int, r: Ref {v: Int | v > n}) : Int",
                app("f", &["n", "r"]),
                OK,
            ),
            (
                "(n: Int, f: (k: Int, r: Ref {v: Int | v > k}) -> Int, r: Ref {v: Int | v > n}) : Int",
                app("f", &["3", "r"]),
                "E-401",
            ),
            (
                "(n: Int, f: (k: Int) -> Ref {v: Int | v > k}) : Ref {v: Int | v > n}",
                app("f", &["n"]),
                OK,
            ),
            (
                "(n: Int, f: (k: Int) -> Ref {v: Int | v > k}) : Ref {v: Int | v > n}",
                app("f", &["1"]),
                "E-401",
            ),
        ],
    );
    cases(
        "(Prim)",
        vec![
            ("(x: Int) : Int", add("x", "x"), OK),
            ("(x: Nat) : Int", add("x", "1"), OK),
            ("(x: Int) : Int", add("x", "()"), "E-401"),
            // An operator uses each operand once, and a named primitive as its signature says.
            ("(x:1 Int) : Int", add("x", "1"), OK),
            ("(x:1 Int, y:1 Int) : Int", add("x", "y"), OK),
            ("(x:1 Int) : Int", add("x", "x"), "E-301"),
            ("(x:0 Int) : Int", add("x", "1"), "E-302"),
            ("(x:1 Int) : Bool", bin(BinOp::Eq, "1", "x"), OK),
            ("(x:1 Int) : Bool", bin(BinOp::Eq, "x", "x"), "E-301"),
            ("(x:1 Int) : Bool", bin(BinOp::Ne, "x", "x"), "E-301"),
            ("(x:1 Int) : Bool", bin(BinOp::Le, "x", "x"), "E-301"),
            ("(x:1 Str) : Str", bin(BinOp::Concat, "x", "\"a\""), OK),
            ("(x:1 Str) : Str", bin(BinOp::Concat, "x", "x"), "E-301"),
            ("(x:1 Int) : Int", un(UnOp::Neg, "x"), OK),
            ("(x:1 Bool) : Bool", un(UnOp::Not, "x"), OK),
            ("(x:1 Str) : Int", prim("strLen", &["x"]), "E-301"),
            // The premises of (Inst) for its type and row arguments.
            (
                "(x: Int) : Int",
                prim_at("keep", &["Int"], &[], &["x", "x"]),
                OK,
            ),
            (
                "(x: Int) : Int",
                prim_at("keep", &[], &[], &["x", "x"]),
                "E-204",
            ),
            (
                "(x: FileH) : Int",
                prim_at("keep", &["FileH"], &[], &["x", "x"]),
                "E-308",
            ),
            (
                "(x: Ref Int) : Int",
                prim_at("keep", &["Ref Int"], &[], &["x", "x"]),
                "E-206",
            ),
            (
                "(x: Blob) : Int",
                prim_at("keep", &["Blob"], &[], &["x", "x"]),
                "E-206",
            ),
            (
                "(f: Unit -w-> Int ! <Tick>) : Int ! <Tick>",
                prim_at("run", &[], &[row(&["Tick"], None)], &["f"]),
                OK,
            ),
            (
                "(f: Unit -w-> Int ! <Tick>) : Int",
                prim_at("run", &[], &[row(&["Tick"], None)], &["f"]),
                "E-403",
            ),
            (
                "(f: Unit -w-> Int ! <Choice>) : Int ! <Choice>",
                prim_at("run", &[], &[row(&["Choice"], None)], &["f"]),
                "E-407",
            ),
            // An abstract type has no equality (P.2).
            ("(x: Blob) : Bool", bin(BinOp::Eq, "x", "x"), "E-408"),
            ("(x: Option Blob) : Bool", bin(BinOp::Eq, "x", "x"), "E-408"),
            ("(x: (Int, Blob)) : Bool", bin(BinOp::Eq, "x", "x"), "E-408"),
            ("(x: Int) : Int", prim("nope", &["x"]), "E-201"),
            (
                "(x: Int) : Int",
                prim("strLen", &["\"a\"", "\"b\""]),
                "E-402",
            ),
            ("(x: Int) : Bool", bin(BinOp::Eq, "x", "3"), OK),
            ("(x: Nat) : Bool", bin(BinOp::Eq, "3", "x"), OK),
            ("(x: Int) : Bool", bin(BinOp::Eq, "x", "()"), "E-401"),
            ("(x: Option Int) : Bool", bin(BinOp::Eq, "x", "x"), OK),
            (
                "(x: Unit -w-> Int) : Bool",
                bin(BinOp::Eq, "x", "x"),
                "E-408",
            ),
            ("[a](x: a) : Bool", bin(BinOp::Eq, "x", "x"), "E-408"),
            (
                "(x: Option (Unit -w-> Int)) : Bool",
                bin(BinOp::Ne, "x", "x"),
                "E-408",
            ),
            ("(h: FileH) : Unit ! <IO>", close("h"), OK),
            ("(h: FileH) : Unit", close("h"), "E-403"),
        ],
    );
}

#[test]
fn let_and_the_gate() {
    let sig = "(h: FileH) : Unit ! <IO, Choice, Tick>";
    let sig2 = "(h: FileH, k: FileH) : Unit ! <IO, Choice, Tick>";
    let tick = || do_("Tick", "tick", "()");
    cases(
        "(Let)",
        vec![
            (
                "(x: Int) : Int",
                let_("y", W, add("x", "1"), add("x", "y")),
                OK,
            ),
            ("(x: Int) : Int", let_("y", I, add("x", "1"), a("y")), OK),
            (
                "(x: Int) : Int",
                let_("y", I, add("x", "1"), add("y", "y")),
                "E-301",
            ),
            ("(h: FileH) : FileH", let_("k", I, a("h"), a("k")), OK),
            ("(h: FileH) : FileH", let_("k", W, a("h"), a("k")), "E-306"),
            // e1 is evaluated once, whatever m is.
            ("(x:1 Int) : Int", let_("y", W, a("x"), add("y", "y")), OK),
            (sig, then(close("h"), close("h")), "E-301"),
            (sig, then(close("h"), a("()")), OK),
            // Both variables occur in both premises, and one split is right: x is erased in the first
            // and y in the second.
            (
                "(x:1 Int, y:1 Int) : Int",
                let_t(
                    "u",
                    W,
                    Some(ty("Int")),
                    then(app("@erase", &["x"]), a("y")),
                    then(app("@erase", &["y"]), a("x")),
                ),
                OK,
            ),
            (sig2, then(close("k"), close("h")), OK),
            (
                sig2,
                let_t(
                    "u",
                    W,
                    Some(Type::UNIT),
                    then(close("k"), close("h")),
                    close("h"),
                ),
                "E-301",
            ),
            // An annotation: e1 is checked against it.
            (
                "(x: Int) : Int",
                let_t("y", W, Some(ty("Nat")), a("x"), a("y")),
                OK,
            ),
            (
                "(x: Int) : Int",
                let_t("y", W, Some(ty("Unit")), a("x"), a("x")),
                "E-401",
            ),
            (
                "(x: Int) : Int",
                let_t("y", W, Some(ty("List Int")), con("Nil", &[]), a("x")),
                OK,
            ),
            (
                "(x: Int) : Int",
                let_("y", W, let_("z", W, a("x"), a("z")), a("y")),
                "E-205",
            ),
            (
                "(x: Int) : Bool",
                let_("y", W, bin(BinOp::Lt, "x", "1"), a("y")),
                OK,
            ),
            (
                "(h: FileH) : Unit ! <IO>",
                let_("k", I, prim("writeFile", &["h", "\"\""]), close("k")),
                OK,
            ),
            // No shadowing (C.1).
            (
                "(x: Int) : Bool",
                let_("x", W, bin(BinOp::Lt, "x", "1"), a("x")),
                "E-203",
            ),
            (
                "(h: FileH) : Unit ! <IO>",
                let_("h", I, prim("writeFile", &["h", "\"\""]), close("h")),
                "E-203",
            ),
        ],
    );
    cases(
        "(Let), m = 0",
        vec![
            (
                "(x: Int) : Int",
                let_("y", O, app("@tot", &["x"]), a("x")),
                OK,
            ),
            (
                "(x: Int) : Int",
                let_("y", O, app("@part", &["x"]), a("x")),
                "E-309",
            ),
            (
                "(x: Int) : Int",
                let_("y", O, app("@tot", &["x"]), a("y")),
                "E-302",
            ),
            ("(x: Int) : Int", let_("y", O, add("x", "1"), a("x")), OK),
            ("(x: Int) : Int", let_("y", O, a("3"), a("x")), OK),
            ("(x: Int) : Int", let_("y", O, pair("x", "x"), a("x")), OK),
            // 0 * Gamma1: a variable of multiplicity 0 may occur, and one of multiplicity 1 is not spent.
            (
                "(x:0 Int) : Int",
                let_("y", O, app("@tot", &["x"]), a("1")),
                OK,
            ),
            (
                "(x:1 Int) : Int",
                let_("y", O, app("@tot", &["x"]), a("x")),
                OK,
            ),
            // But no variable of a once-only type, whatever its multiplicity.
            (
                "(b: Box) : Int",
                let_("y", O, app("@burn", &["b"]), a("1")),
                "E-309",
            ),
            // m fits t1, which comes first.
            ("(h: FileH) : Int", let_("y", O, a("h"), a("1")), "E-306"),
            (
                "(h: FileH) : Int",
                let_("y", O, pair("h", "1"), a("1")),
                "E-306",
            ),
            (
                "(h: FileH) : Int",
                let_("y", O, con("Box", &["h", "1"]), a("1")),
                "E-306",
            ),
            (
                "(x: Int) : Int",
                let_("y", O, con("Tok", &["x"]), a("1")),
                "E-306",
            ),
            (
                "(k: Cont[1](Int, Int, <>)) : Int",
                let_("y", O, a("k"), a("1")),
                "E-306",
            ),
            (
                "(k: Cont[w](Int, Int, <>)) : Int",
                let_("y", O, a("k"), a("1")),
                OK,
            ),
            // The values.
            (
                "(x: Int) : Int",
                let_("y", O, con("Pt", &["x", "x"]), a("1")),
                OK,
            ),
            (
                "(x: Int) : Int",
                let_t(
                    "y",
                    O,
                    Some(ty("List Int")),
                    con("Cons", &["x", "l"]),
                    a("1"),
                ),
                "E-201",
            ),
            (
                "(x: Int) : Int",
                let_t("y", O, Some(ty("Option Int")), con("Some", &["x"]), a("1")),
                OK,
            ),
            ("(x: Int) : Int", let_("y", O, a("@part"), a("1")), OK),
            (
                "(x: Int) : Int",
                let_("y", O, inst("notTotal", &["Int"], &[]), a("1")),
                OK,
            ),
            (
                "(x: Int) : Int",
                let_t(
                    "y",
                    O,
                    Some(ty("Hnd(Tick, Int, Int, <>)")),
                    handler("Tick", ("r", a("r")), vec![("tick", "u", "k", a("x"))]),
                    a("1"),
                ),
                OK,
            ),
            (
                "(x: Int) : Int",
                let_t("y", O, Some(ty("Int")), if_("true", a("x"), a("2")), a("1")),
                OK,
            ),
            (
                "(x: Int) : Int",
                let_(
                    "y",
                    O,
                    term(TermKind::Unfold {
                        def: id("tot"),
                        args: vec![PTerm::Var(id("x"))],
                    }),
                    a("1"),
                ),
                OK,
            ),
            // A call through a variable: only of an instantiation, and bound directly to it.
            (
                "(x: Int) : Int",
                let_(
                    "f",
                    W,
                    inst("lem", &["Int"], &[]),
                    let_("y", O, app("f", &["x"]), a("x")),
                ),
                OK,
            ),
            (
                "(x: Int) : Int",
                let_t(
                    "f",
                    W,
                    Some(ty("(x: Int) -> Unit")),
                    inst("lem", &["Int"], &[]),
                    let_("y", O, app("f", &["x"]), a("x")),
                ),
                OK,
            ),
            (
                "(x:0 Int) : Int",
                let_(
                    "f",
                    O,
                    inst("lem", &["Int"], &[]),
                    let_("y", O, app("f", &["x"]), a("1")),
                ),
                OK,
            ),
            (
                "(x: Int) : Unit -w-> Int",
                let_(
                    "f",
                    W,
                    inst("lem", &["Int"], &[]),
                    fun(&[("u", W, "Unit")], let_("y", O, app("f", &["x"]), a("x"))),
                ),
                OK,
            ),
            (
                "(x: Int) : Int",
                let_(
                    "f",
                    W,
                    inst("notTotal", &["Int"], &[]),
                    let_("y", O, app("f", &["x"]), a("x")),
                ),
                "E-309",
            ),
            (
                "(x: Int) : Int",
                let_(
                    "f",
                    W,
                    inst("lem", &["Int"], &[]),
                    let_("g", W, a("f"), let_("y", O, app("g", &["x"]), a("x"))),
                ),
                "E-309",
            ),
            (
                "(x: Int) : Int",
                let_("f", W, a("@tot"), let_("y", O, app("f", &["x"]), a("x"))),
                "E-309",
            ),
            (
                "(x: Int, f: (x: Int) -> Unit) : Int",
                let_("y", O, app("f", &["x"]), a("x")),
                "E-309",
            ),
            // Another name for a definition.
            (
                "(x: Int) : Int",
                let_(
                    "f",
                    W,
                    inst("lem", &["Int"], &[]),
                    let_("g", W, a("@tot"), let_("y", O, app("g", &["x"]), a("x"))),
                ),
                "E-309",
            ),
            (
                "(x: Int) : Int",
                let_(
                    "f",
                    W,
                    inst("lem", &["Int"], &[]),
                    let_("f", W, a("@tot"), let_("y", O, app("f", &["x"]), a("x"))),
                ),
                "E-203",
            ),
            // The row is that of the call, which an annotation can make larger.
            (
                "(x: Int) : Int ! <Tick>",
                let_t(
                    "f",
                    W,
                    Some(ty("(x: Int) -> Unit ! <Tick>")),
                    inst("lem", &["Int"], &[]),
                    let_("y", O, app("f", &["x"]), a("x")),
                ),
                "E-309",
            ),
            // A once-only variable inside a function value.
            (
                "(h: FileH) : Int",
                let_("y", O, fun(&[("u", W, "Unit")], close("h")), a("1")),
                "E-309",
            ),
            (
                "(x: Int) : Int",
                let_("y", O, fun(&[("h", I, "FileH")], close("h")), a("1")),
                OK,
            ),
            ("(x: Int) : Int", let_("y", O, get("x"), a("1")), "E-401"),
        ],
    );
    cases(
        "the gate",
        vec![
            (sig, let_("n", W, pick(), close("h")), "E-305"),
            (sig, let_("n", W, pick(), a("()")), OK),
            (sig, then(tick(), close("h")), OK),
            // Before the operation.
            (sig, then(close("h"), then(pick(), a("()"))), OK),
            (
                sig,
                let_t("n", W, Some(ty("Int")), then(close("h"), pick()), a("()")),
                OK,
            ),
            // An ordinary variable of multiplicity 1 is not used after it either.
            (
                "(x:1 Int) : Int ! <Choice>",
                let_("n", W, pick(), a("x")),
                "E-305",
            ),
            (
                "(x: Int) : Int ! <Choice>",
                let_("n", W, pick(), a("x")),
                OK,
            ),
            // The binder of the let itself is outside the factor.
            (
                "(x: Int) : Int ! <Choice>",
                let_("n", I, pick(), a("n")),
                OK,
            ),
            // A call that may be multishot.
            (
                "[multishot row r](h: FileH, f: Unit -w-> Unit ! r) : Unit ! <IO | r>",
                then(app("f", &["()"]), close("h")),
                "E-305",
            ),
            (
                "[row r](h: FileH, f: Unit -w-> Unit ! r) : Unit ! <IO | r>",
                then(app("f", &["()"]), close("h")),
                OK,
            ),
            // One branch of the bound computation is enough.
            (
                "(h: FileH, b: Bool) : Unit ! <IO, Choice>",
                let_t(
                    "n",
                    W,
                    Some(ty("Int")),
                    if_("b", pick(), a("1")),
                    close("h"),
                ),
                "E-305",
            ),
        ],
    );
}

/// The list after (Let): what is erasable.
#[test]
fn erasable_computations() {
    let int = "(x: Int) : Int";
    let gone = |t: &str, e: Term| let_t("y", O, Some(ty(t)), e, a("1"));
    let lem = || inst("lem", &["Int"], &[]);
    cases(
        "erasable",
        vec![
            // Primitives, with row <>.
            (int, gone("Int", bin(BinOp::Div, "x", "2")), OK),
            ("(s: Str) : Int", gone("Int", prim("strLen", &["s"])), OK),
            (
                "(f: Unit -w-> Int) : Int",
                gone("Int", prim_at("run", &[], &[row(&[], None)], &["f"])),
                OK,
            ),
            (
                "(f: Unit -w-> Int ! <Tick>) : Int ! <Tick>",
                gone("Int", prim_at("run", &[], &[row(&["Tick"], None)], &["f"])),
                "E-309",
            ),
            (
                "(s: Str, c: Cap[Console]) : Int ! <IO>",
                gone("Unit", prim("print", &["s", "c"])),
                "E-309",
            ),
            ("(x:0 Int) : Int", gone("Int", add("x", "x")), OK),
            ("(h: FileH) : Int ! <IO>", gone("Unit", close("h")), "E-309"),
            // if, match and let, when all their parts are.
            (
                "(b: Bool, x: Int) : Int",
                gone("Int", if_("b", app("@tot", &["x"]), add("x", "1"))),
                OK,
            ),
            (
                "(b: Bool, x: Int) : Int",
                gone("Int", if_("b", a("x"), app("@part", &["x"]))),
                "E-309",
            ),
            (
                "(b: Bool, x: Int) : Int",
                gone("Int", if_("b", app("@part", &["x"]), a("x"))),
                "E-309",
            ),
            (
                int,
                gone(
                    "Int",
                    match_("x", vec![(pl("0"), a("1")), (CorePat::Wild, add("x", "1"))]),
                ),
                OK,
            ),
            (
                int,
                gone(
                    "Int",
                    match_(
                        "x",
                        vec![(pl("0"), a("1")), (CorePat::Wild, app("@part", &["x"]))],
                    ),
                ),
                "E-309",
            ),
            (
                int,
                gone("Int", let_("z", W, add("x", "1"), app("@tot", &["z"]))),
                OK,
            ),
            (
                int,
                gone("Int", let_("z", W, app("@part", &["x"]), a("z"))),
                "E-309",
            ),
            (
                int,
                gone("Int", let_("z", W, a("x"), app("@part", &["z"]))),
                "E-309",
            ),
            (
                int,
                gone("Int", let_("z", O, a("x"), add("z", "1"))),
                "E-302",
            ),
            // What is not in the list.
            ("(r: Ref Int) : Int ! <ST>", gone("Int", get("r")), "E-309"),
            (
                "(x: Int) : Int ! <ST>",
                gone("Int", then(new("x"), a("x"))),
                "E-309",
            ),
            (
                "(x: Int) : Int ! <Tick>",
                gone("Unit", do_("Tick", "tick", "()")),
                "E-309",
            ),
            (
                "(h: Hnd(Tick, Int, Int, <>)) : Int",
                gone("Int", handle(a("1"), "h")),
                "E-309",
            ),
            (
                "(k: Cont[w](Int, Int, <>)) : Int",
                gone("Int", resume("k", "1")),
                "E-309",
            ),
            // The row of the whole computation, an effect in one branch included.
            (
                "(b: Bool) : Int ! <Tick>",
                gone("Unit", if_("b", a("()"), do_("Tick", "tick", "()"))),
                "E-309",
            ),
            // A once-only variable of its own, and one from outside.
            (
                int,
                gone(
                    "Int",
                    let_(
                        "t",
                        I,
                        con("Tok", &["x"]),
                        match_("t", vec![(pc("Tok", &["n"]), a("n"))]),
                    ),
                ),
                OK,
            ),
            (
                int,
                gone("Int", let_("t", W, con("Tok", &["x"]), a("x"))),
                "E-306",
            ),
            (
                "(k: Tok) : Int",
                gone("Int", match_("k", vec![(pc("Tok", &["n"]), a("n"))])),
                "E-309",
            ),
            (
                "(b: Bool, k: Tok) : Int",
                gone("Int", if_("b", a("1"), let_("u", I, a("k"), a("2")))),
                "E-309",
            ),
            // The uses inside are counted against the binders inside.
            (
                int,
                gone("Int", let_("z", I, a("x"), add("z", "z"))),
                "E-301",
            ),
        ],
    );
    // A call through a variable bound to an instantiation, in the bound computation or outside.
    cases(
        "erasable, scopes",
        vec![
            (int, gone("Unit", let_("f", W, lem(), app("f", &["x"]))), OK),
            (
                int,
                gone(
                    "Unit",
                    let_("f", W, inst("notTotal", &["Int"], &[]), app("f", &["x"])),
                ),
                "E-309",
            ),
            (
                int,
                let_(
                    "f",
                    W,
                    lem(),
                    gone("Unit", let_("z", W, add("x", "1"), app("f", &["z"]))),
                ),
                OK,
            ),
            // Bound inside, to something else.
            (
                int,
                let_(
                    "f",
                    W,
                    lem(),
                    gone(
                        "Unit",
                        let_("g", W, inst("notTotal", &["Int"], &[]), app("g", &["x"])),
                    ),
                ),
                "E-309",
            ),
            (
                int,
                let_(
                    "f",
                    W,
                    lem(),
                    gone(
                        "Unit",
                        let_("f", W, inst("notTotal", &["Int"], &[]), app("f", &["x"])),
                    ),
                ),
                "E-203",
            ),
            (
                "(p: ((x: Int) -> Unit, Int)) : Int",
                let_(
                    "f",
                    W,
                    lem(),
                    gone("Unit", match_("p", vec![(pp("g", "n"), app("g", &["n"]))])),
                ),
                "E-309",
            ),
            (
                "(o: Option ((x: Int) -> Unit)) : Int",
                let_(
                    "f",
                    W,
                    lem(),
                    gone(
                        "Unit",
                        match_(
                            "o",
                            vec![
                                (pc("Some", &["g"]), app("g", &["1"])),
                                (CorePat::Wild, a("()")),
                            ],
                        ),
                    ),
                ),
                "E-309",
            ),
            // The other arm still sees the one outside.
            (
                "(o: Option Int) : Int",
                let_(
                    "f",
                    W,
                    lem(),
                    gone(
                        "Unit",
                        match_(
                            "o",
                            vec![
                                (pc("Some", &["n"]), app("f", &["n"])),
                                (CorePat::Wild, app("f", &["1"])),
                            ],
                        ),
                    ),
                ),
                OK,
            ),
            // Bound inside to an instantiation, where outside it is not.
            (
                "(f: (x: Int) -> Unit) : Int",
                gone("Unit", let_("g", W, lem(), app("g", &["1"]))),
                OK,
            ),
            // A binding in one part does not reach the others.
            (
                "(f: (x: Int) -> Unit) : Int",
                gone(
                    "Unit",
                    let_t(
                        "z",
                        W,
                        Some(Type::UNIT),
                        let_("g", W, lem(), app("g", &["1"])),
                        app("f", &["2"]),
                    ),
                ),
                "E-309",
            ),
            (
                "(f: (x: Int) -> Unit, b: Bool) : Int",
                gone(
                    "Unit",
                    if_("b", let_("g", W, lem(), app("g", &["1"])), app("f", &["2"])),
                ),
                "E-309",
            ),
            // The right-hand side is outside the scope of the variable.
            (
                "(f: (x: Int) -> Unit) : Int",
                gone("Unit", let_("g", W, app("f", &["1"]), a("()"))),
                "E-309",
            ),
        ],
    );
}

/// C.1 and 4.1: arguments that must be refinable, and abstract types.
#[test]
fn refinable_types() {
    let named = |t: &str, code| {
        let mut p = program("(x: Int) : Int", a("x"));
        let d = p.defs.iter_mut().find(|d| d.id.as_str() == "t").expect("t");
        d.params.push(Param {
            name: Some(id("z")),
            m: W,
            ty: raw(t),
        });
        let got = slow::check(&p);
        assert_eq!(
            got.as_ref().map_or_else(|r| r.code, |()| OK),
            code,
            "{t}: {got:?}"
        );
    };
    for t in [
        "Cell Int",
        "Cell (Int, Nat)",
        "Deep Int",
        "Dep Int",
        "Free (Ref Int)",
        "Loop (Ref Int)",
        "Loop (Loop Blob)",
        "Option Blob",
        "Turn Int Int",
    ] {
        named(t, OK);
    }
    for t in [
        "Cell (Ref Int)",
        "Cell Blob",
        "Cell (Option Blob)",
        "Cell (Int, Blob)",
        "Deep (Ref Int)",
        "Dep (Ref Int)",
        "Dep (Cap[FS])",
        "Option (Cell (Unit -w-> Int))",
        "Turn (Ref Int) Int",
        // Through the recursive use, with the parameters exchanged.
        "Turn Int (Ref Int)",
    ] {
        named(t, "E-206");
    }
    let r = "(r: Ref Int) : Int";
    let call = |g: Term, args: &[&str]| let_("g", W, g, app("g", args));
    let only = |g: Term| let_("g", W, g, a("1"));
    cases(
        "(Inst), the type that results",
        vec![
            (
                "(x: Int) : Int",
                call(inst("refined", &["Int"], &[]), &["x", "x"]),
                OK,
            ),
            (
                r,
                call(inst("refined", &["Ref Int"], &[]), &["r", "r"]),
                "E-206",
            ),
            (r, only(inst("refined", &["Blob"], &[])), "E-206"),
            ("(x: Int) : Int", only(inst("same", &["Int"], &[])), OK),
            (r, only(inst("same", &["Ref Int"], &[])), "E-501"),
            (r, only(inst("same", &["Option Blob"], &[])), "E-501"),
            (r, only(inst("lem", &["Ref Int"], &[])), OK),
            (r, only(inst("lem", &["Cell Int"], &[])), OK),
        ],
    );
    // (Con): the type that it makes is well-formed.
    let r = "(r: Ref Int, n: Int, b: Blob) : Int";
    let made = |t: &str, e: Term| let_t("c", W, Some(raw(t)), e, a("1"));
    let some = |x: &str| con("Some", &[x]);
    cases(
        "(Con), the type that results",
        vec![
            (r, made("Cell Int", con("Cell", &["n"])), OK),
            (r, made("Cell (Ref Int)", con("Cell", &["r"])), "E-206"),
            (r, made("Cell Blob", con("Cell", &["b"])), "E-206"),
            (r, made("Loop (Ref Int)", con("End", &[])), OK),
            (r, made("Turn (Ref Int) Int", con("Stop", &["r"])), "E-206"),
            // An argument that no value of this constructor has.
            (r, made("Turn Int (Ref Int)", con("Stop", &["n"])), "E-206"),
            (r, made("Option (Cell Blob)", con("None", &[])), "E-206"),
            (r, made("Option Blob", some("b")), OK),
        ],
    );
    // A type written in a term, and one that a predicate mentions.
    let blob = |p: verai_core::Pred| Type::Refined {
        x: id("v"),
        base: Arc::new(raw("Blob")),
        pred: p,
    };
    let yes = verai_core::Pred::Term(PTerm::Lit(Lit::Bool(true)));
    let about = |x: &str| {
        let t = PTerm::Var(id(x));
        let pred = verai_core::Pred::Cmp(BinOp::Eq, t.clone(), t);
        Type::Refined {
            x: id("v"),
            base: Arc::new(Type::UNIT),
            pred,
        }
    };
    cases(
        "abstract types",
        vec![
            (
                "(b: Blob) : Blob",
                let_t("c", W, Some(raw("Blob")), a("b"), a("c")),
                OK,
            ),
            (
                "(b: Blob) : Blob",
                let_t("c", W, Some(blob(yes)), a("b"), a("c")),
                "E-206",
            ),
            (
                "(b: Blob) : Unit",
                let_t("c", W, Some(about("b")), a("()"), a("c")),
                "E-501",
            ),
            (
                "(b: Int) : Unit",
                let_t("c", W, Some(about("b")), a("()"), a("c")),
                OK,
            ),
            (
                "(b: Blob) : Int",
                match_("b", vec![(CorePat::Wild, a("1"))]),
                OK,
            ),
            ("(b: Blob) : Int", match_("b", vec![]), "E-207"),
            (
                "(b: Blob) : Int",
                match_("b", vec![(pc("Pt", &["x", "y"]), a("1"))]),
                "E-401",
            ),
        ],
    );
}

/// The type written `s`, not well-formed perhaps: the elaborator sees only its parts.
fn raw(s: &str) -> Type {
    let s = s.trim();
    let mut parts = vec![String::new()];
    let mut depth = 0;
    for c in s.chars() {
        depth += i32::from("([{".contains(c)) - i32::from(")]}".contains(c));
        match c {
            ' ' if depth == 0 => parts.push(String::new()),
            c => parts.last_mut().expect("a part").push(c),
        }
    }
    let known = [
        "Cell", "Deep", "Dep", "Free", "Loop", "Turn", "Option", "Blob",
    ];
    if known.contains(&parts[0].as_str()) {
        let args = parts[1..].iter().map(|p| raw(p)).collect();
        return Type::Data(id(&parts[0]), args);
    }
    match s.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
        Some("Int, Blob") => Type::Pair(Arc::new(raw("Int")), Arc::new(raw("Blob"))),
        Some(inside) if known.iter().any(|k| inside.starts_with(k)) => raw(inside),
        _ => ty(s),
    }
}

#[test]
fn if_and_match() {
    use CorePat::Wild;
    let sig = "(b: Bool, h: FileH) : Unit ! <IO>";
    cases(
        "(If)",
        vec![
            // A maximum, not a sum.
            (sig, if_("b", close("h"), close("h")), OK),
            (sig, if_("b", close("h"), a("()")), OK),
            (
                sig,
                let_t(
                    "u",
                    W,
                    Some(Type::UNIT),
                    if_("b", close("h"), a("()")),
                    close("h"),
                ),
                "E-301",
            ),
            ("(b: Int) : Int", if_("b", a("1"), a("2")), "E-401"),
            ("(b:1 Bool) : Bool", if_("b", a("b"), a("true")), "E-301"),
            ("(b: Bool) : Int", if_("b", a("1"), a("()")), "E-401"),
        ],
    );
    let l = "(l: List Int) : Int";
    let bx = "(b: Box) : Unit ! <IO>";
    cases(
        "(Match)",
        vec![
            (
                l,
                match_(
                    "l",
                    vec![
                        (pc("Nil", &[]), a("0")),
                        (pc("Cons", &["x", "t"]), add("x", "x")),
                    ],
                ),
                OK,
            ),
            (
                l,
                match_("l", vec![(pc("Cons", &["x", "t"]), a("x"))]),
                "E-207",
            ),
            (
                l,
                match_("l", vec![(pc("Nil", &[]), a("0")), (Wild, a("1"))]),
                OK,
            ),
            (
                l,
                match_(
                    "l",
                    vec![(pc("Nil", &[]), a("0")), (pc("Cons", &["x"]), a("x"))],
                ),
                "E-204",
            ),
            (
                l,
                match_("l", vec![(pc("None", &[]), a("0")), (Wild, a("1"))]),
                "E-401",
            ),
            (
                l,
                match_("l", vec![(pc("Nope", &[]), a("0")), (Wild, a("1"))]),
                "E-202",
            ),
            (
                l,
                match_(
                    "l",
                    vec![(pc("Nil", &[]), a("0")), (pc("Cons", &["x", "x"]), a("x"))],
                ),
                "E-203",
            ),
            // The fields at their ceiling.
            (
                bx,
                match_("b", vec![(pc("Box", &["h", "n"]), close("h"))]),
                OK,
            ),
            (
                bx,
                match_(
                    "b",
                    vec![(pc("Box", &["h", "n"]), then(close("h"), close("h")))],
                ),
                "E-301",
            ),
            (
                bx,
                match_(
                    "b",
                    vec![(
                        pc("Box", &["h", "n"]),
                        then(close("h"), match_("b", vec![(Wild, a("()"))])),
                    )],
                ),
                "E-301",
            ),
            // An abstract type.
            ("(h: FileH) : Int", match_("h", vec![(Wild, a("1"))]), OK),
            ("(h: FileH) : Int", match_("h", vec![]), "E-207"),
            (
                "(f: Unit -w-> Int) : Int",
                match_("f", vec![(Wild, a("1"))]),
                "E-401",
            ),
            // `Option (Unit -> Int)`: the type of the field has its argument.
            (
                "(o: Option (Unit -w-> Int)) : Int",
                match_(
                    "o",
                    vec![
                        (pc("None", &[]), a("0")),
                        (pc("Some", &["f"]), app("f", &["()"])),
                    ],
                ),
                OK,
            ),
        ],
    );
    let p = "(p: (FileH, Int)) : Unit ! <IO>";
    cases(
        "(MatchPair)",
        vec![
            (p, match_("p", vec![(pp("h", "n"), close("h"))]), OK),
            (
                p,
                match_("p", vec![(pp("h", "n"), then(close("h"), close("h")))]),
                "E-301",
            ),
            (p, match_("p", vec![(pp("h", "h"), a("()"))]), "E-203"),
            (p, match_("p", vec![(Wild, a("()"))]), "E-401"),
            (
                "(p: (Int, Int)) : Int",
                match_("p", vec![(pp("x", "y"), add("x", "x"))]),
                OK,
            ),
        ],
    );
    let n = "(n: Int) : Int";
    cases(
        "(MatchLit)",
        vec![
            (n, match_("n", vec![(pl("1"), a("2")), (Wild, a("n"))]), OK),
            (n, match_("n", vec![(pl("1"), a("2"))]), "E-207"),
            (
                n,
                match_("n", vec![(Wild, a("2")), (pl("1"), a("2"))]),
                "E-207",
            ),
            (
                n,
                match_("n", vec![(pl("true"), a("2")), (Wild, a("n"))]),
                "E-401",
            ),
            (
                "(b: Bool) : Int",
                match_("b", vec![(pl("true"), a("2")), (pl("false"), a("1"))]),
                "E-207",
            ),
            (
                "(n: Int, h: FileH) : Unit ! <IO>",
                match_("n", vec![(pl("1"), close("h")), (Wild, close("h"))]),
                OK,
            ),
        ],
    );
}

#[test]
fn effects() {
    let ht = || Some(ty("Hnd(Tick, Int, Int, <>)"));
    let ret = || ("x", a("x"));
    let ok = || handler("Tick", ret(), vec![("tick", "u", "k", resume("k", "()"))]);
    let body = || then(do_("Tick", "tick", "()"), a("1"));
    let run = |h: Term| let_t("h", W, ht(), h, handle(body(), "h"));
    cases(
        "(Do)",
        vec![
            ("(x: Int) : Unit ! <Tick>", do_("Tick", "tick", "()"), OK),
            ("(x: Int) : Unit", do_("Tick", "tick", "()"), "E-403"),
            (
                "(x: Int) : Unit ! <Tick>",
                do_("Tick", "tick", "x"),
                "E-401",
            ),
            (
                "(x: Int) : Unit ! <Tick>",
                do_("Tick", "tock", "x"),
                "E-202",
            ),
            ("(h: FileH) : FileH ! <Give>", do_("Give", "give", "h"), OK),
            (
                "(h: FileH) : FileH ! <Give, Give>",
                let_("k", I, do_("Give", "give", "h"), do_("Give", "give", "h")),
                "E-301",
            ),
        ],
    );
    let int = "(n: Int) : Int";
    let clause = |b| handler("Tick", ret(), vec![("tick", "u", "k", b)]);
    cases(
        "(Handler)",
        vec![
            (int, run(ok()), OK),
            (int, run(handler("Tick", ret(), vec![])), "E-405"),
            (
                int,
                run(handler(
                    "Tick",
                    ret(),
                    vec![("tick", "u", "k", a("1")), ("tick", "u", "k", a("1"))],
                )),
                "E-405",
            ),
            (
                int,
                run(handler("Tick", ret(), vec![("tock", "u", "k", a("1"))])),
                "E-405",
            ),
            (
                int,
                run(handler("Choice", ret(), vec![("pick", "u", "k", a("1"))])),
                "E-405",
            ),
            (int, run(clause(a("7"))), OK),
            (int, run(clause(a("()"))), "E-401"),
            (
                int,
                run(clause(let_("y", W, resume("k", "()"), resume("k", "()")))),
                "E-301",
            ),
            (
                int,
                run(clause(then(do_("Tick", "tick", "()"), a("1")))),
                "E-403",
            ),
            ("(n:1 Int) : Int", run(clause(a("n"))), "E-307"),
            (
                "(n:1 Int) : Int",
                run(handler(
                    "Tick",
                    ("x", a("n")),
                    vec![("tick", "u", "k", a("1"))],
                )),
                "E-307",
            ),
            // A one-shot continuation is once-only: it cannot be closed over.
            (
                int,
                run(clause(let_(
                    "f",
                    W,
                    fun(&[("v", W, "Unit")], resume("k", "()")),
                    app("f", &["()"]),
                ))),
                "E-307",
            ),
            (int, let_("h", W, ok(), handle(body(), "h")), "E-205"),
        ],
    );
    // A multishot continuation has ceiling w.
    let ch = || Some(ty("Hnd(Choice, Int, Int, <>)"));
    let both = handler(
        "Choice",
        ret(),
        vec![(
            "pick",
            "u",
            "k",
            let_(
                "x",
                W,
                resume("k", "1"),
                let_("y", W, resume("k", "2"), add("x", "y")),
            ),
        )],
    );
    cases(
        "(Handler), multishot",
        vec![(int, let_t("h", W, ch(), both, handle(add_picks(), "h")), OK)],
    );
    let hnd = |r: &str| format!("(h: Hnd(Tick, Int, Bool, {r})) : Bool ! {r}");
    cases(
        "(Handle)",
        vec![
            (&hnd("<>"), handle(body(), "h"), OK),
            (&hnd("<ST>"), handle(body(), "h"), OK),
            (
                &hnd("<>"),
                handle(then(do_("Give", "give", "()"), a("1")), "h"),
                "E-401",
            ),
            (
                &hnd("<>"),
                handle(let_("n", W, pick(), a("n")), "h"),
                "E-403",
            ),
            // What e does besides E must be in the row of the handler type.
            (
                &hnd("<Choice>"),
                handle(let_("n", W, pick(), a("n")), "h"),
                OK,
            ),
            (&hnd("<>"), handle(a("true"), "h"), "E-401"),
            (
                "(h: Hnd(Tick, Int, Bool, <ST>)) : Bool",
                handle(body(), "h"),
                "E-403",
            ),
            ("(h: Int) : Bool", handle(body(), "h"), "E-405"),
            // Outside the handler the effect is gone, and the gate does not close.
            (
                "(h: Hnd(Choice, Int, Int, <>), f: FileH) : Unit ! <IO>",
                let_("n", W, handle(pick(), "h"), close("f")),
                OK,
            ),
            (
                "(h: Hnd(Tick, Int, Int, <Choice>), f: FileH) : Unit ! <IO, Choice>",
                let_("n", W, handle(body(), "h"), close("f")),
                "E-305",
            ),
            // The computation that is handled may use a once-only variable, once.
            (
                "(h: Hnd(Tick, Int, Int, <IO>), f: FileH) : Unit ! <IO>",
                let_("n", W, handle(then(close("f"), a("1")), "h"), a("()")),
                OK,
            ),
            (
                "(h: Hnd(Tick, Int, Int, <IO>), f: FileH) : Unit ! <IO>",
                let_("n", W, handle(then(close("f"), a("1")), "h"), close("f")),
                "E-301",
            ),
        ],
    );
    cases(
        "(Resume)",
        vec![
            (
                "(k: Cont[1](Int, Bool, <Tick>)) : Bool ! <Tick>",
                resume("k", "1"),
                OK,
            ),
            (
                "(k: Cont[1](Int, Bool, <Tick>)) : Bool",
                resume("k", "1"),
                "E-403",
            ),
            (
                "(k: Cont[1](Int, Bool, <>)) : Bool",
                resume("k", "()"),
                "E-401",
            ),
            ("(k: Int) : Bool", resume("k", "()"), "E-409"),
            (
                "(k: Cont[1](Int, Bool, <>)) : Bool",
                then(resume("k", "1"), resume("k", "1")),
                "E-301",
            ),
            (
                "(k: Cont[w](Int, Bool, <>)) : Bool",
                then(resume("k", "1"), resume("k", "1")),
                OK,
            ),
            // It is used after a multishot operation.
            (
                "(k: Cont[1](Int, Bool, <>)) : Bool ! <Choice>",
                let_("n", W, pick(), resume("k", "n")),
                "E-305",
            ),
        ],
    );
}

/// C.1: a name means one thing.
#[test]
fn names() {
    let int = "(x: Int) : Int";
    let hnd = || Some(ty("Hnd(Tick, Int, Int, <>)"));
    let run = |ret: &str, (u, k): (&str, &str)| {
        let done = if k == "_" { a("1") } else { resume(k, "()") };
        let h = handler("Tick", (ret, a("1")), vec![("tick", u, k, done)]);
        let_t("h", W, hnd(), h, handle(a("1"), "h"))
    };
    let some = |x: &str| {
        match_(
            "o",
            vec![(pc("Some", &[x]), a("1")), (CorePat::Wild, a("2"))],
        )
    };
    let o = "(x: Int, o: Option Int) : Int";
    let p = "(x: Int, p: (Int, Int)) : Int";
    let two = |x, y| fun(&[(x, W, "Int"), (y, W, "Int")], a("1"));
    cases(
        "a binder whose name is in Gamma",
        vec![
            (int, let_("x", W, a("1"), a("x")), "E-203"),
            (int, let_("x", O, a("1"), a("1")), "E-203"),
            // The variable outside may have multiplicity 0, or be used already.
            ("(x:0 Int) : Int", let_("x", W, a("1"), a("1")), "E-203"),
            ("(x:1 Int) : Int", let_("x", W, a("x"), a("1")), "E-203"),
            (
                int,
                let_("f", W, fun(&[("x", W, "Int")], a("x")), a("1")),
                "E-203",
            ),
            (int, let_("f", W, two("y", "y"), a("1")), "E-203"),
            (int, let_("f", W, two("y", "z"), a("1")), OK),
            (
                "(x: Int) : (y: Int) -> Int",
                fun(&[("x", W, "Int")], a("x")),
                "E-203",
            ),
            (o, some("y"), OK),
            (o, some("x"), "E-203"),
            (o, some("o"), "E-203"),
            (p, match_("p", vec![(pp("a", "x"), a("1"))]), "E-203"),
            (p, match_("p", vec![(pp("a", "a"), a("1"))]), "E-203"),
            (int, run("r", ("u", "k")), OK),
            (int, run("x", ("u", "k")), "E-203"),
            (int, run("r", ("x", "k")), "E-203"),
            (int, run("r", ("u", "x")), "E-203"),
            (int, run("r", ("u", "u")), "E-203"),
            // Out of the scope of the other, the name is free again.
            (
                int,
                let_("a", W, let_t("b", W, None, a("1"), a("b")), a("1")),
                "E-205",
            ),
            (
                int,
                let_t(
                    "a",
                    W,
                    Some(ty("Int")),
                    let_("b", W, a("1"), a("b")),
                    let_("b", W, a("2"), a("b")),
                ),
                OK,
            ),
            (
                "(c: Bool) : Int",
                if_(
                    "c",
                    let_("b", W, a("1"), a("b")),
                    let_("b", W, a("2"), a("b")),
                ),
                OK,
            ),
            (int, run("r", ("r", "k")), OK),
            // A type may bind a name of the context for itself.
            (
                int,
                let_t("y", W, Some(ty("{x: Int | x > 0}")), a("x"), a("y")),
                OK,
            ),
            (
                int,
                let_t(
                    "f",
                    W,
                    Some(ty("(x: Int) -> Int")),
                    a("@part"),
                    app("f", &["x"]),
                ),
                OK,
            ),
        ],
    );
    cases(
        "`_` is not a name",
        vec![
            (int, let_("_", W, a("1"), let_("_", W, a("2"), a("x"))), OK),
            (int, let_("_", W, a("1"), a("_")), "E-201"),
            (int, let_("f", W, two("_", "_"), app("f", &["x", "x"])), OK),
            (
                int,
                let_("f", W, fun(&[("_", W, "Int")], a("_")), a("1")),
                "E-201",
            ),
            (p, match_("p", vec![(pp("_", "_"), a("1"))]), OK),
            (o, let_("_", W, a("1"), some("_")), OK),
            (int, let_("_", W, a("1"), run("_", ("_", "_"))), OK),
        ],
    );

    // Types that the elaborator does not make.
    let var = |x: &str| PTerm::Var(id(x));
    let cmp = |op, l: PTerm, r: PTerm| verai_core::Pred::Cmp(op, l, r);
    let refined = |x: &str, pred| Type::Refined {
        x: id(x),
        base: Arc::new(ty("Int")),
        pred,
    };
    // {v: Int | v = x}
    let is = |x: &str| refined("v", cmp(BinOp::Eq, var("v"), var(x)));
    let param = |x: Option<&str>| Param {
        name: x.map(id),
        m: W,
        ty: ty("Int"),
    };
    let arrow = |xs: &[Option<&str>], ret: Type| Type::Fun {
        params: xs.iter().map(|x| param(*x)).collect(),
        ret: Arc::new(ret),
        row: Row::default(),
    };
    let lambda = |xs: &[Option<&str>], body: Term| {
        term(TermKind::Fn {
            params: xs.iter().map(|x| param(*x)).collect(),
            body: Arc::new(body),
        })
    };
    let with = |t: Type| let_t("f", O, Some(t.clone()), a("x"), a("1"));
    // Only whether the type is well-formed: a number is of no function type, which is E-401.
    let (fine, y) = ("E-401", Some("y"));
    cases(
        "the parameters of one function type",
        vec![
            (int, with(arrow(&[y, Some("z")], ty("Int"))), fine),
            (int, with(arrow(&[y, y], ty("Int"))), "E-203"),
            (
                int,
                with(arrow(&[Some("_"), Some("_"), None, None], ty("Int"))),
                fine,
            ),
            // Two function types, one in the result of the other.
            (int, with(arrow(&[y], arrow(&[y], ty("Int")))), fine),
            // Within another type.
            (
                int,
                with(Type::Data(id("Option"), vec![arrow(&[y, y], ty("Int"))])),
                "E-203",
            ),
        ],
    );
    let gt = |x: &str, y: &str| refined(x, cmp(BinOp::Gt, var(y), PTerm::Lit(Lit::Int(3.into()))));
    cases(
        "`_` in a predicate",
        vec![
            (int, let_t("y", W, Some(gt("v", "v")), a("x"), a("y")), OK),
            (int, let_t("y", W, Some(gt("_", "x")), a("x"), a("y")), OK),
            (
                int,
                let_t("y", W, Some(gt("_", "_")), a("x"), a("y")),
                "E-501",
            ),
            (
                int,
                let_t("y", W, Some(gt("v", "_")), a("x"), a("y")),
                "E-501",
            ),
            (
                int,
                let_(
                    "_",
                    W,
                    a("1"),
                    let_t("y", W, Some(gt("v", "_")), a("x"), a("y")),
                ),
                "E-501",
            ),
            (int, with(arrow(&[y], is("y"))), fine),
            (int, with(arrow(&[Some("_")], is("_"))), "E-501"),
            (int, with(arrow(&[None], is("_"))), "E-501"),
        ],
    );

    // `t(x: Int, z: Ref {v: Int | v = x}) : Int`, with another name `x` perhaps, and in it a function
    // `fn(..) => z` against a type `(y: Int) -> Ref {v: Int | v = ..}`.
    let cell = |x: &str| Type::RefCell(Arc::new(is(x)));
    let mut wrong = vec![];
    let mut check = |x: &str, code: &str, param_is: Option<&str>, (y, about): (&str, &str)| {
        let goal = arrow(&[Some(y)], cell(about));
        let body = let_t("f", W, Some(goal), lambda(&[param_is], a("z")), a("1"));
        let mut p = program(int, body);
        let d = p.defs.iter_mut().find(|d| d.id.as_str() == "t").expect("t");
        d.params[0].name = Some(id(x));
        d.params.push(Param {
            name: Some(id("z")),
            m: W,
            ty: cell(x),
        });
        let got = slow::check(&p);
        if got.as_ref().map_or_else(|r| r.code, |()| OK) != code {
            wrong.push(format!(
                "{param_is:?} for {y}, about {about}: {code:?} expected, {got:?}"
            ));
        }
    };
    for param_is in [Some("_"), None, Some("y"), Some("w")] {
        // About the variable outside.
        check("x", OK, param_is, ("y", "x"));
        // About the parameter, which may have the name of the variable outside.
        check("x", "E-401", param_is, ("y", "y"));
        check("x", "E-401", param_is, ("x", "x"));
    }
    check("x", "E-203", Some("x"), ("y", "x"));
    // A name like those that a checker makes for itself is a name like any other (S-20).
    for x in ["x~0", "_~0", "v~1", "x%1.0", "parameter 0", "parameter 1"] {
        for param_is in [Some("_"), None, Some("w")] {
            check(x, OK, param_is, ("y", x));
            check(x, "E-401", param_is, ("y", "y"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));

    // Declarations.
    let mut p = program(int, a("x"));
    let d = p
        .prims
        .iter_mut()
        .find(|d| d.id.as_str() == "blob")
        .expect("blob");
    d.params = vec![param(Some("n")), param(Some("n"))];
    assert_eq!(slow::check(&p).map_err(|r| r.code), Err("E-203"));
    let d = p
        .prims
        .iter_mut()
        .find(|d| d.id.as_str() == "blob")
        .expect("blob");
    d.params = vec![param(Some("_")), param(Some("_")), param(None)];
    assert_eq!(slow::check(&p), Ok(()));
    let mut p = program(int, a("x"));
    let d = p.defs.iter_mut().find(|d| d.id.as_str() == "t").expect("t");
    d.params.push(param(Some("x")));
    assert_eq!(slow::check(&p).map_err(|r| r.code), Err("E-203"));
    let mut p = program(int, a("1"));
    let d = p.defs.iter_mut().find(|d| d.id.as_str() == "t").expect("t");
    d.params = vec![param(Some("_")), param(Some("_")), param(None)];
    assert_eq!(slow::check(&p), Ok(()));
    let d = p.defs.iter_mut().find(|d| d.id.as_str() == "t").expect("t");
    d.ret = gt("v", "_");
    assert_eq!(slow::check(&p).map_err(|r| r.code), Err("E-501"));
}

/// C.1: the names that the checker makes, `_` everywhere, and types up to the names that they bind.
#[test]
fn names_of_the_checker() {
    let int = "(x: Int) : Int";
    let made = "x\u{1f}0";
    let var = |x: &str| PTerm::Var(id(x));
    let gt = |x: &str, y: &str| Type::Refined {
        x: id(x),
        base: Arc::new(ty("Int")),
        pred: verai_core::Pred::Cmp(BinOp::Gt, var("v"), var(y)),
    };
    let param = |x: &str, t: Type| Param {
        name: Some(id(x)),
        m: W,
        ty: t,
    };
    let arrow = |ps: Vec<Param>, ret: Type| Type::Fun {
        params: ps,
        ret: Arc::new(ret),
        row: Row::default(),
    };
    let arg = || ty("Int");
    let pair = |b: Type| Type::Pair(Arc::new(arg()), Arc::new(b));
    let with = |t: Type| let_t("f", O, Some(t), a("x"), a("1"));
    let handled = |r: &str, u: &str, k: &str| {
        let h = handler("Tick", (r, a("1")), vec![("tick", u, k, a("1"))]);
        let t = Some(ty("Hnd(Tick, Int, Int, <>)"));
        let_t("h", W, t, h, handle(a("1"), "h"))
    };
    let p = "(x: Int, p: (Int, Int)) : Int";
    let o = "(x: Int, o: Option Int) : Int";
    let some = |x: &str, e| match_("o", vec![(pc("Some", &[x]), e), (CorePat::Wild, a("2"))]);
    let lem = |t: Type| {
        term(TermKind::Inst {
            def: id("lem"),
            tys: vec![t],
            rows: vec![],
        })
    };
    let none = |t: Type| arrow(vec![param(made, arg())], t);
    cases(
        "a name that the checker makes",
        vec![
            (int, let_(made, W, a("1"), a("x")), "E-203"),
            (int, let_(made, W, a("1"), a(made)), "E-203"),
            (
                int,
                let_("f", W, fun(&[(made, W, "Int")], a("1")), a("1")),
                "E-203",
            ),
            (o, some(made, a("1")), "E-203"),
            (p, match_("p", vec![(pp(made, "_"), a("1"))]), "E-203"),
            (p, match_("p", vec![(pp("_", made), a("1"))]), "E-203"),
            (int, handled("r", "u", "k"), OK),
            (int, handled(made, "u", "k"), "E-203"),
            (int, handled("r", made, "k"), "E-203"),
            (int, handled("r", "u", made), "E-203"),
            // The variables that types bind, too.
            (int, with(none(arg())), "E-203"),
            (int, with(gt(made, "x")), "E-203"),
            (
                int,
                with(pair(Type::RefCell(Arc::new(gt(made, "x"))))),
                "E-203",
            ),
            (int, let_("f", W, lem(none(arg())), a("1")), "E-203"),
            // One that nothing binds is not in scope, as any other.
            (int, a(made), "E-201"),
            (int, with(gt("v", made)), "E-501"),
        ],
    );
    let code = |p: &Program| slow::check(p).map_err(|r| r.code);
    let with_param = |x: &str, t: Type| {
        let mut p = program(int, a("1"));
        let d = p.defs.iter_mut().find(|d| d.id.as_str() == "t").expect("t");
        d.params.push(param(x, t));
        p
    };
    let prim_with = |ps: Vec<Param>| {
        let mut p = program(int, a("1"));
        let d = p.prims.iter_mut().find(|d| d.id.as_str() == "blob");
        d.expect("blob").params = ps;
        p
    };
    let field = |t: Type| {
        let mut p = program(int, a("1"));
        let d = p
            .datas
            .iter_mut()
            .find(|d| d.id.as_str() == "Pt")
            .expect("Pt");
        d.ctors.as_mut().expect("Pt")[0].fields[0] = t;
        p
    };
    let operation = |t: Type| {
        let mut p = program(int, a("1"));
        p.effects[0].ops[0].arg = t;
        p
    };
    assert_eq!(code(&with_param("y", arg())), Ok(()));
    assert_eq!(code(&with_param(made, arg())), Err("E-203"));
    assert_eq!(code(&prim_with(vec![param(made, arg())])), Err("E-203"));
    assert_eq!(code(&field(none(arg()))), Err("E-203"));
    assert_eq!(code(&operation(none(arg()))), Err("E-203"));

    // `(_: Int, w: {v: Int | v > _}) -> Int`, and the same in every place that has a type.
    let two = |x: &str| {
        let ps = vec![param(x, arg()), param("w", gt("v", x))];
        arrow(ps, arg())
    };
    let nested = |t: Type| arrow(vec![param("_", arg())], arrow(vec![param("w", t)], arg()));
    let unfold = |x: &str| {
        term(TermKind::Unfold {
            def: id("tot"),
            args: vec![var(x)],
        })
    };
    let typed = |t: Type| let_t("y", W, Some(t), a("x"), a("1"));
    let lambda = |ps: Vec<Param>| {
        term(TermKind::Fn {
            params: ps,
            body: Arc::new(a("1")),
        })
    };
    let (yes, no) = (|| gt("v", "x"), || gt("v", "_"));
    cases(
        "`_` in a type",
        vec![
            // Well-formed, but a number is not of this type.
            (int, with(two("y")), "E-401"),
            (int, with(two("_")), "E-501"),
            (int, with(nested(yes())), "E-401"),
            (int, with(nested(no())), "E-501"),
            (int, with(pair(two("_"))), "E-501"),
            (int, with(Type::Data(id("List"), vec![no()])), "E-501"),
            (int, let_("f", W, lem(two("y")), a("1")), OK),
            (int, let_("f", W, lem(two("_")), a("1")), "E-501"),
            (int, let_("_", W, a("1"), typed(no())), "E-501"),
            (int, let_("_", W, a("1"), typed(yes())), OK),
            (p, match_("p", vec![(pp("_", "_"), typed(no()))]), "E-501"),
            (o, some("_", typed(no())), "E-501"),
            (
                int,
                let_(
                    "f",
                    W,
                    lambda(vec![param("_", arg()), param("w", no())]),
                    a("1"),
                ),
                "E-501",
            ),
            (
                int,
                let_(
                    "f",
                    W,
                    lambda(vec![param("_", arg()), param("w", yes())]),
                    a("1"),
                ),
                OK,
            ),
            (
                "(x: Int) : Unit",
                let_("_", W, a("1"), unfold("_")),
                "E-501",
            ),
            ("(x: Int) : Unit", let_("_", W, a("1"), unfold("x")), OK),
        ],
    );
    let refers = |x: &str| vec![param(x, arg()), param("w", gt("v", x))];
    assert_eq!(code(&with_param("y", two("y"))), Ok(()));
    assert_eq!(code(&with_param("y", two("_"))), Err("E-501"));
    assert_eq!(code(&with_param("_", no())), Err("E-501"));
    assert_eq!(code(&prim_with(refers("y"))), Ok(()));
    assert_eq!(code(&prim_with(refers("_"))), Err("E-501"));
    assert_eq!(code(&field(two("y"))), Ok(()));
    assert_eq!(code(&field(two("_"))), Err("E-501"));
    assert_eq!(code(&operation(two("y"))), Ok(()));
    assert_eq!(code(&operation(two("_"))), Err("E-501"));

    // `_` bound twice in a `let` or a pattern: two variables, of two types.
    cases(
        "`_` twice",
        vec![
            (int, let_("_", W, a("()"), let_("_", I, a("1"), a("x"))), OK),
            (
                "(h: FileH, k: FileH, p: (FileH, Int)) : Unit ! <IO>",
                let_(
                    "_",
                    I,
                    a("h"),
                    match_("p", vec![(pp("_", "_"), close("k"))]),
                ),
                OK,
            ),
        ],
    );
}

/// C.1 and C.6: a type may bind a name of the context, and its name does not matter.
#[test]
fn types_up_to_bound_names() {
    let to = |t: &str| let_t("g", W, Some(ty_in(t)), a("z"), a("1"));
    let case = |from: &str, goal: &str, code| {
        // x is a variable of the context, and z is one of type `from`.
        let mut p = program("(x: Int) : Int", to(goal));
        let d = p.defs.iter_mut().find(|d| d.id.as_str() == "t").expect("t");
        d.params.push(Param {
            name: Some(id("z")),
            m: W,
            ty: ty_in(from),
        });
        let got = slow::check(&p);
        assert_eq!(
            got.as_ref().map_or_else(|r| r.code, |()| OK),
            code,
            "{from} <: {goal}: {got:?}"
        );
    };
    for (from, goal, code) in [
        // The x of the types is their own, except where the parameter has another name.
        (
            "(y: Int) -> Ref {v: Int | v = y}",
            "(x: Int) -> Ref {v: Int | v = x}",
            OK,
        ),
        (
            "(x: Int) -> Ref {v: Int | v = x}",
            "(y: Int) -> Ref {v: Int | v = y}",
            OK,
        ),
        (
            "(y: Int) -> Ref {v: Int | v = x}",
            "(c: Int) -> Ref {v: Int | v = x}",
            OK,
        ),
        (
            "(y: Int) -> Ref {v: Int | v = x}",
            "(x: Int) -> Ref {v: Int | v = x}",
            "E-401",
        ),
        (
            "(x: Int) -> Ref {v: Int | v = x}",
            "(y: Int) -> Ref {v: Int | v = x}",
            "E-401",
        ),
        (
            "Int -w-> Ref {v: Int | v = x}",
            "(y: Int) -> Ref {v: Int | v = x}",
            OK,
        ),
        (
            "Int -w-> Ref {v: Int | v = x}",
            "(x: Int) -> Ref {v: Int | v = x}",
            "E-401",
        ),
        // Two parameters, with the names exchanged.
        (
            "(a: Int, b: Int) -> Ref {v: Int | v = a}",
            "(b: Int, a: Int) -> Ref {v: Int | v = b}",
            OK,
        ),
        (
            "(a: Int, b: Int) -> Ref {v: Int | v = a}",
            "(b: Int, a: Int) -> Ref {v: Int | v = a}",
            "E-401",
        ),
        ("(a: Int, b: Int) -> Int", "Int -w-> Int", "E-401"),
        // A later parameter that is about an earlier one, or about the variable outside.
        (
            "(y: Int, r: Ref {v: Int | v = y}) -> Int",
            "(x: Int, r: Ref {v: Int | v = x}) -> Int",
            OK,
        ),
        (
            "(y: Int, r: Ref {v: Int | v = x}) -> Int",
            "(x: Int, r: Ref {v: Int | v = x}) -> Int",
            "E-401",
        ),
        // In an invariant position.
        (
            "Ref ((y: Int) -> {v: Int | v = y})",
            "Ref ((x: Int) -> {u: Int | u = x})",
            OK,
        ),
        (
            "Ref ((y: Int) -> {v: Int | v = x})",
            "Ref ((x: Int) -> {v: Int | v = x})",
            "E-401",
        ),
        ("Ref {x: Int | x > 0}", "Ref {v: Int | v > 0}", OK),
        ("Ref {x: Int | x > 0}", "Ref {v: Int | x > 0}", "E-401"),
        // A function type inside another that binds the same name.
        (
            "(y: Int) -> ((x: Int) -> Ref {v: Int | v = x})",
            "(x: Int) -> ((x: Int) -> Ref {v: Int | v = x})",
            OK,
        ),
        (
            "(y: Int) -> ((c: Int) -> Ref {v: Int | v = y})",
            "(x: Int) -> ((x: Int) -> Ref {v: Int | v = x})",
            "E-401",
        ),
    ] {
        case(from, goal, code);
    }
    // f(x) with f : (a: Int) -> ((x: Int) -> Ref {v: Int | v = a}): the binder x does not capture x.
    let sig = "(x: Int, f: (a: Int) -> ((x: Int) -> Ref {v: Int | v = a})) : Int";
    let calls = |t: &str| let_t("g", W, Some(ty_in(t)), app("f", &["x"]), a("1"));
    cases(
        "a substitution under a binder",
        vec![
            (sig, calls("(y: Int) -> Ref {v: Int | v = x}"), OK),
            (sig, calls("(y: Int) -> Ref {v: Int | v = y}"), "E-401"),
            (sig, calls("(x: Int) -> Ref {v: Int | v = x}"), "E-401"),
        ],
    );
}

/// The type written `s`, in which the variable `x : Int` of the context may occur. The source cannot
/// use that name again for the variable of a refinement (E-210).
fn ty_in(s: &str) -> Type {
    if s.contains("{x:") {
        return ty(s);
    }
    let p = elab(&format!("def ty(x: Int, y0: {s}) : Unit = ()\n{MAIN}"));
    p.def("ty").expect("ty").params[1].ty.clone()
}

/// Native effects (C.1): those in the row of a primitive itself. There is no type of a handler for
/// one, wherever it is written.
#[test]
fn native_effects() {
    let int = "(x: Int) : Int";
    let hnd = |e: &str| ty(&format!("Hnd({e}, Int, Int, <>)"));
    let tick = |t: Type| {
        let clauses = vec![("tick", "u", "k", resume("k", "()"))];
        let h = handler("Tick", ("z", a("z")), clauses);
        let body = then(do_("Tick", "tick", "()"), a("1"));
        let_t("h", W, Some(t), h, handle(body, "h"))
    };
    let handled = || program(int, tick(hnd("Tick")));
    let with_param = |t: Type| {
        let mut p = program(int, a("x"));
        let d = p.defs.iter_mut().find(|d| d.id.as_str() == "t").expect("t");
        d.params.push(Param {
            name: Some(id("z")),
            m: W,
            ty: t,
        });
        p
    };
    fn blob(p: &mut Program) -> &mut verai_core::PrimDecl {
        let d = p.prims.iter_mut().find(|d| d.id.as_str() == "blob");
        d.expect("blob")
    }
    // The primitive `blob` performs Tick by itself.
    let native = |mut p: Program| {
        blob(&mut p).row = row(&["Tick"], None);
        p
    };
    let mut wrong = vec![];
    let mut case = |what: &str, code: &str, p: Program| {
        let got = slow::check(&p);
        if got.as_ref().map_or_else(|r| r.code, |()| OK) != code {
            wrong.push(format!("{what}: {code:?} expected, {got:?}"));
        }
    };
    case("a handler", OK, handled());
    case("a handler for a native effect", "E-405", native(handled()));
    let annotated = || let_t("h", W, Some(hnd("Tick")), a("x"), a("x"));
    case("in a let", "E-405", native(program(int, annotated())));
    let argument = || {
        let_(
            "g",
            W,
            inst("lem", &["Hnd(Tick, Int, Int, <>)"], &[]),
            a("x"),
        )
    };
    case("a type argument", OK, program(int, argument()));
    case(
        "a type argument, native",
        "E-405",
        native(program(int, argument())),
    );

    // The type alone, in a signature.
    case("the type", OK, with_param(hnd("Tick")));
    case("the type, native", "E-405", native(with_param(hnd("Tick"))));
    case("of another effect", OK, native(with_param(hnd("Choice"))));
    for t in [
        "Option (Hnd(Tick, Int, Int, <>))",
        "(Int, Hnd(Tick, Int, Int, <>))",
        "Hnd(Tick, Int, Int, <>) -w-> Int",
        "Unit -w-> Hnd(Tick, Int, Int, <>)",
        "Ref (Hnd(Tick, Int, Int, <>))",
        "Hnd(Choice, Int, Hnd(Tick, Int, Int, <>), <>)",
        "Cont[w](Int, Hnd(Tick, Int, Int, <>), <>)",
    ] {
        case(t, OK, with_param(ty(t)));
        case(t, "E-405", native(with_param(ty(t))));
    }
    // The label in the row of the type is not a handler for it.
    let inner = || ty("Hnd(Choice, Int, Int, <Tick>)");
    case("a native label in the row", OK, native(with_param(inner())));

    // In the other declarations, those of the host included.
    let mut p = native(program(int, a("x")));
    p.effects
        .iter_mut()
        .find(|e| e.label.as_str() == "Choice")
        .expect("Choice")
        .ops[0]
        .arg = hnd("Tick");
    case("an operation", "E-405", p);
    let mut p = native(program(int, a("x")));
    let d = p
        .datas
        .iter_mut()
        .find(|d| d.id.as_str() == "Pt")
        .expect("Pt");
    d.ctors.as_mut().expect("Pt")[0].fields[0] = hnd("Tick");
    case("a field", "E-405", p);
    let mut p = native(program(int, a("x")));
    blob(&mut p).params[0].ty = hnd("Tick");
    case("a parameter of the primitive", "E-405", p);
    let mut p = native(program(int, a("x")));
    blob(&mut p).ret = hnd("Tick");
    case("the result of the primitive", "E-405", p);

    // Only the row of the primitive itself makes an effect native.
    let ticks = || ty("Unit -w-> Int ! <Tick>");
    let mut p = handled();
    blob(&mut p).params[0].ty = ticks();
    case("in the row of a parameter", OK, p);
    let mut p = handled();
    blob(&mut p).ret = ticks();
    case("in the row of the result", OK, p);
    let mut p = handled();
    p.defs
        .iter_mut()
        .find(|d| d.id.as_str() == "part")
        .expect("part")
        .row = row(&["Tick"], None);
    case("in the row of a definition", OK, p);
    let mut p = handled();
    p.effects.iter_mut().for_each(|e| e.host = true);
    case("an effect of the host that no primitive has", OK, p);
    // `run[<Tick>]`: a row variable of a primitive names no effect.
    let sig = "(f: Unit -w-> Int ! <Tick>) : Int";
    let clauses = vec![("tick", "u", "k", resume("k", "()"))];
    let run = |body| {
        let h = handler("Tick", ("z", a("z")), clauses.clone());
        let_t("h", W, Some(hnd("Tick")), h, handle(body, "h"))
    };
    let call = || prim_at("run", &[], &[row(&["Tick"], None)], &["f"]);
    case(
        "an instance of a row variable",
        OK,
        program(sig, run(call())),
    );
    let mut p = program(sig, run(call()));
    let d = p.prims.iter_mut().find(|d| d.id.as_str() == "run");
    d.expect("run").row.labels.push(id("Tick"));
    case("a label beside a row variable", "E-405", p);

    // Its operations can still be performed, and the label is in the row.
    let done = || do_("Tick", "tick", "()");
    case(
        "do",
        OK,
        native(program("(x: Int) : Unit ! <Tick>", done())),
    );
    case(
        "do, out of the row",
        "E-403",
        native(program("(x: Int) : Unit", done())),
    );
    let own = || prim("blob", &["x"]);
    case(
        "the primitive",
        OK,
        native(program("(x: Int) : Blob ! <Tick>", own())),
    );
    case(
        "the primitive, out of the row",
        "E-403",
        native(program("(x: Int) : Blob", own())),
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn add_picks() -> Term {
    let_("x", W, pick(), let_("y", W, pick(), add("x", "y")))
}

#[test]
fn references_and_holes() {
    cases(
        "(New)",
        vec![
            ("(x: Int) : Ref Int ! <ST>", new("x"), OK),
            ("(x: Int) : Ref Int", new("x"), "E-403"),
            (
                "(h: FileH) : Unit ! <ST>",
                let_("r", W, new("h"), a("()")),
                "E-308",
            ),
            // Where a type is expected, a refinement is forgotten or kept, as it says.
            ("(x: Nat) : Ref Int ! <ST>", new("x"), OK),
            ("(x: Nat) : Ref Nat ! <ST>", new("x"), OK),
            // Where none is, the content has no refinement around it, whatever is known of the atom.
            (
                "(x: Nat) : Ref Nat ! <ST>",
                let_("r", W, new("x"), a("r")),
                "E-401",
            ),
            (
                "(x: Nat) : Ref Nat ! <ST>",
                let_t("r", W, Some(ty("Ref Nat")), new("x"), a("r")),
                OK,
            ),
            (
                "(x: {v: {u: Int | u > 0} | v > 1}) : Ref Int ! <ST>",
                let_("r", W, new("x"), a("r")),
                OK,
            ),
            (
                "(x: {v: {u: Int | u > 0} | v > 1}) : Ref {u: Int | u > 0} ! <ST>",
                let_("r", W, new("x"), a("r")),
                "E-401",
            ),
            (
                "(x: Nat) : Unit ! <ST>",
                let_("r", W, new("x"), put("r", "-5")),
                OK,
            ),
            // Those inside stay.
            (
                "(p: {q: (Nat, Int) | q = q}) : Ref (Nat, Int) ! <ST>",
                let_("r", W, new("p"), a("r")),
                OK,
            ),
            (
                "(l: List Nat) : Ref (List Nat) ! <ST>",
                let_("r", W, new("l"), a("r")),
                OK,
            ),
            (
                "(l: List Nat) : Ref (List Int) ! <ST>",
                let_("r", W, new("l"), a("r")),
                "E-401",
            ),
            (
                "(x: Nat) : Unit -w-> Ref Int ! <ST>",
                let_("f", W, fun(&[("u", W, "Unit")], new("x")), a("f")),
                OK,
            ),
            (
                "(x: Nat) : Unit -w-> Ref Nat ! <ST>",
                let_("f", W, fun(&[("u", W, "Unit")], new("x")), a("f")),
                "E-401",
            ),
            (
                "(x: Nat) : Unit -w-> Ref Nat ! <ST>",
                fun(&[("u", W, "Unit")], new("x")),
                OK,
            ),
            (
                "(x: Nat) : Ref Int ! <ST>",
                let_("r", W, new("x"), a("r")),
                OK,
            ),
            // Where a type is expected, the content is checked against it, and an Int may be a Nat.
            ("(x: Int) : Ref Nat ! <ST>", new("x"), OK),
            ("(x: Int) : Ref Nat ! <ST>", new("5"), OK),
            ("(x: Int) : Ref Nat", new("5"), "E-403"),
            (
                "(x: Int) : Int ! <ST>",
                let_t("r", W, Some(ty("Ref Nat")), new("x"), get("r")),
                OK,
            ),
            ("(p: (Nat, Nat)) : Ref (Int, Int) ! <ST>", new("p"), OK),
            (
                "(f: (n:1 Int) -> Int) : Ref ((n: Int) -> Int) ! <ST>",
                new("f"),
                OK,
            ),
            (
                "(f: (n: Int) -> Int) : Ref ((n:1 Int) -> Int) ! <ST>",
                new("f"),
                "E-401",
            ),
            ("(x: Int) : Ref Unit ! <ST>", new("x"), "E-401"),
            ("(x: Int) : Int ! <ST>", new("x"), "E-401"),
            ("(r: Ref Int) : Ref (Ref Nat) ! <ST>", new("r"), "E-401"),
            (
                "(x: Int) : Bool ! <ST>",
                let_t(
                    "r",
                    W,
                    Some(Type::RefCell(Arc::new(ty("FileH")))),
                    new("x"),
                    a("true"),
                ),
                "E-308",
            ),
            // Without one, the content type is synthesised, and an Int is not a Nat there.
            (
                "(x: Int) : Ref Nat ! <ST>",
                let_("r", W, new("x"), a("r")),
                "E-401",
            ),
            (
                "(p: (Nat, Nat)) : Ref (Int, Int) ! <ST>",
                let_("r", W, new("p"), a("r")),
                "E-401",
            ),
            // (Exact) matters only where a type is expected.
            ("(x: Int) : Ref {v: Int | v = x} ! <ST>", new("x"), OK),
            (
                "(x: Int) : Ref {v: Int | v = x + 1} ! <ST>",
                let_("y", W, add("x", "1"), let_("r", W, new("y"), a("r"))),
                "E-401",
            ),
            (
                "(x: Int) : Ref {v: Int | v = x + 1} ! <ST>",
                let_("y", W, add("x", "1"), new("y")),
                OK,
            ),
            (
                "(x: Int) : Ref {v: Int | v = x + 2} ! <ST>",
                let_("y", W, add("x", "1"), let_("r", W, new("y"), a("r"))),
                "E-401",
            ),
        ],
    );
    cases(
        "(Get), (Put)",
        vec![
            ("(r: Ref Int) : Int ! <ST>", get("r"), OK),
            ("(r: Int) : Int ! <ST>", get("r"), "E-401"),
            ("(r: Ref Int) : Unit ! <ST>", put("r", "1"), OK),
            ("(r: Ref Nat) : Unit ! <ST>", put("r", "1"), OK),
            ("(r: Ref Int) : Unit ! <ST>", put("r", "()"), "E-401"),
            ("(r: Int) : Unit ! <ST>", put("r", "1"), "E-401"),
            ("(r: Ref Int) : Unit", put("r", "1"), "E-403"),
        ],
    );
    let unfold = |g: &str, q: &str| {
        term(TermKind::Unfold {
            def: id(g),
            args: vec![PTerm::Var(id(q))],
        })
    };
    cases(
        "(Unfold), (Hole)",
        vec![
            ("(x: Int) : Unit", unfold("tot", "x"), OK),
            ("(x:0 Int) : Unit", unfold("tot", "x"), OK),
            ("(x: Int) : Unit", unfold("nope", "x"), "E-201"),
            ("(x: Int) : Unit", term(TermKind::Hole(id("h"))), "E-106"),
        ],
    );
}

#[test]
fn subtyping_and_invariance() {
    let pass = |from: &str, to: &str, code| {
        let sig = format!("(x: {from}) : {to}");
        cases("C.6", vec![(sig.as_str(), a("x"), code)]);
    };
    for (from, to) in [
        ("Nat", "Int"),
        ("Int", "Nat"),
        ("(Nat, Int)", "(Int, Nat)"),
        // F-03
        ("(n:1 Int) -> Int", "(n: Int) -> Int"),
        ("(n: Int) -> Int", "(n: Int) -> Int ! <Tick>"),
        ("(n: Int) -> Nat", "(m: Nat) -> Int"),
        (
            "(n: Int, r: Ref {v: Int | v > n}) -> Int",
            "(m: Int, r: Ref {w1: Int | w1 > m}) -> Int",
        ),
        ("Ref {v: Int | true}", "Ref Int"),
        ("Ref {v: Int | v > 0}", "Ref {u: Int | u > 0}"),
        ("Unit -w-> Int ! <Tick, ST>", "Unit -w-> Int ! <ST, Tick>"),
        (
            "Cont[w](Int, Int, <Tick, ST>)",
            "Cont[w](Int, Int, <ST, Tick>)",
        ),
    ] {
        pass(from, to, OK);
    }
    for (from, to) in [
        ("(n: Int) -> Int", "(n:1 Int) -> Int"),
        ("(n: Int) -> Int ! <Tick>", "(n: Int) -> Int"),
        ("(n: Int) -> Int", "(n: Unit) -> Int"),
        ("(n: Int) -> Int ! <Tick, Tick>", "(n: Int) -> Int ! <Tick>"),
        // RV-17, and the example of C.6
        ("Ref {v: Int | v > 0}", "Ref {v: Int | v >= 0}"),
        ("Ref {v: Int | v > 0}", "Ref {v: Int | v >= 1}"),
        ("Ref Nat", "Ref Int"),
        ("Ref Int", "Ref Nat"),
        ("List Nat", "List Int"),
        ("Option (List Nat)", "Option (List Int)"),
        ("Ref ((n:1 Int) -> Int)", "Ref ((n: Int) -> Int)"),
        ("Cont[w](Int, Int, <>)", "Cont[1](Int, Int, <>)"),
        ("Cont[1](Int, Int, <>)", "Cont[1](Int, Int, <Tick>)"),
        ("Hnd(Tick, Int, Int, <>)", "Hnd(Tick, Int, Int, <ST>)"),
        ("Hnd(Tick, Nat, Int, <>)", "Hnd(Tick, Int, Int, <>)"),
        ("Hnd(Tick, Int, Int, <>)", "Hnd(Give, Int, Int, <>)"),
        ("Cap[FS]", "Cap[Console]"),
    ] {
        pass(from, to, "E-401");
    }
    cases(
        "(S-Fun) at an argument",
        vec![
            ("(f: (n:1 Int) -> Int) : Int", app("@many", &["f"]), OK),
            (
                "(f: (n: Int) -> Int) : Int",
                app("@single", &["f"]),
                "E-401",
            ),
            ("(n: Int) : Int", app("@nat", &["n"]), OK),
        ],
    );
}

/// The parameter of the primitive `closeFile`.
fn close_file(p: &mut Program) -> &mut Param {
    let d = p.prims.iter_mut().find(|d| d.id.as_str() == "closeFile");
    &mut d.expect("closeFile").params[0]
}

#[test]
fn declarations_and_main() {
    let mut wrong = vec![];
    let mut case = |what: &str, code: &str, change: &dyn Fn(&mut Program)| {
        let mut p = program("(x: Int) : Int", a("x"));
        change(&mut p);
        let got = slow::check(&p);
        if got.as_ref().map_or_else(|r| r.code, |()| OK) != code {
            wrong.push(format!("{what}: {code:?} expected, {got:?}"));
        }
    };
    let t = |p: &mut Program, f: &dyn Fn(&mut verai_core::Def), name: &str| {
        f(p.defs
            .iter_mut()
            .find(|d| d.id.as_str() == name)
            .expect("a definition"));
    };
    let file = || Type::Data(id("FileH"), vec![]);
    let of = |d: &str, s: Type| Type::Data(id(d), vec![s]);
    case("as it is", OK, &|_| {});
    case("a parameter above its ceiling", "E-306", &|p| {
        t(
            p,
            &|d| {
                d.params.push(Param {
                    name: Some(id("h")),
                    m: W,
                    ty: file(),
                })
            },
            "t",
        );
    });
    case("a primitive above the ceiling", "E-306", &|p| {
        close_file(p).m = W
    });
    case("a parameter of a function type", "E-306", &|p| {
        let params = vec![Param {
            name: None,
            m: W,
            ty: file(),
        }];
        let f = Type::Fun {
            params,
            ret: Arc::new(Type::UNIT),
            row: Row::default(),
        };
        t(p, &|d| d.params[0].ty = f.clone(), "t");
    });
    // m fits t: 0 only at a type of ceiling w.
    case("an erased file", "E-306", &|p| {
        t(p, &|d| (d.params[0].m, d.params[0].ty) = (O, file()), "t");
    });
    case("a file used once", OK, &|p| {
        t(
            p,
            &|d| (d.params[0].m, d.params[0].ty, d.body) = (I, file(), Arc::new(a("1"))),
            "t",
        );
    });
    case("an erased number", OK, &|p| {
        t(p, &|d| (d.params[0].m, d.body) = (O, Arc::new(a("1"))), "t");
    });
    case("an erased type variable", OK, &|p| {
        t(
            p,
            &|d| {
                d.ty_params = vec![id("a")];
                (d.params[0].m, d.params[0].ty) = (O, Type::Var(id("a")));
                d.body = Arc::new(a("1"));
            },
            "t",
        );
    });
    case("an erased file of a primitive", "E-306", &|p| {
        close_file(p).m = O
    });
    case("an erased file in a function type", "E-306", &|p| {
        let f = Type::Fun {
            params: vec![Param {
                name: None,
                m: O,
                ty: file(),
            }],
            ret: Arc::new(Type::UNIT),
            row: Row::default(),
        };
        t(p, &|d| d.params[0].ty = f.clone(), "t");
    });
    case("a list of files", "E-308", &|p| {
        t(p, &|d| d.params[0].ty = of("List", file()), "t")
    });
    case("a reference to a file", "E-308", &|p| {
        t(
            p,
            &|d| d.params[0].ty = Type::RefCell(Arc::new(file())),
            "t",
        );
    });
    case("a list of one-shot continuations", "E-308", &|p| {
        let unit = || Arc::new(Type::UNIT);
        let k = Type::Cont {
            kappa: Kappa::One,
            arg: unit(),
            ret: unit(),
            row: Row::default(),
        };
        t(p, &|d| d.params[0].ty = of("List", k.clone()), "t");
    });
    case("too many arguments", "E-204", &|p| {
        t(
            p,
            &|d| d.params[0].ty = Type::Data(id("List"), vec![Type::UNIT; 2]),
            "t",
        );
    });
    case("an unknown type", "E-202", &|p| {
        t(p, &|d| d.params[0].ty = of("Nope", file()), "t")
    });
    case("a type variable", "E-202", &|p| {
        t(p, &|d| d.params[0].ty = Type::Var(id("a")), "t")
    });
    case("an unknown label", "E-202", &|p| {
        t(p, &|d| d.row = row(&["Nope"], None), "t")
    });
    case("a row variable", "E-202", &|p| {
        t(p, &|d| d.row = row(&[], Some("r")), "t")
    });
    case("a refined file", "E-206", &|p| {
        let pred = verai_core::Pred::Term(PTerm::Lit(Lit::Bool(true)));
        let r = Type::Refined {
            x: id("v"),
            base: Arc::new(file()),
            pred,
        };
        t(p, &|d| d.params[0].ty = r.clone(), "t");
    });
    case("two parameters a", "E-203", &|p| {
        t(
            p,
            &|d| {
                (d.ty_params, d.row_params) =
                    (vec![id("a")], vec![(id("a"), verai_core::RowKind::OneShot)])
            },
            "t",
        );
    });
    case("a once-only field", "E-308", &|p| {
        p.datas
            .iter_mut()
            .find(|d| d.id.as_str() == "Box")
            .unwrap()
            .affine = false;
    });
    case("an operation that is not monomorphic", "E-202", &|p| {
        p.effects[0].ops[0].arg = Type::Var(id("a"));
    });
    case("two definitions t", "E-203", &|p| {
        p.defs.push(p.def("t").unwrap().clone())
    });
    // Names are unique per kind: definitions and primitives are one, and each other declaration one.
    case("a definition and a primitive", "E-203", &|p| {
        p.prims
            .iter_mut()
            .find(|d| d.id.as_str() == "blob")
            .unwrap()
            .id = id("part");
    });
    case("two primitives", "E-203", &|p| {
        p.prims.push(p.prims[0].clone())
    });
    case("a primitive main", "E-203", &|p| {
        p.prims
            .iter_mut()
            .find(|d| d.id.as_str() == "blob")
            .unwrap()
            .id = id("main");
    });
    case("two types", "E-203", &|p| {
        p.datas.push(verai_core::DataDecl {
            id: id("Pt"),
            ..p.datas
                .iter()
                .find(|d| d.id.as_str() == "Blob")
                .unwrap()
                .clone()
        })
    });
    case("two constructors", "E-203", &|p| {
        let d = p.datas.iter_mut().find(|d| d.id.as_str() == "Pt").unwrap();
        d.ctors.as_mut().unwrap()[0].id = id("Some");
    });
    case("two effects", "E-203", &|p| {
        p.effects.push(p.effects[0].clone())
    });
    case("two operations of an effect", "E-203", &|p| {
        let o = p.effects[0].ops[0].clone();
        p.effects[0].ops.push(o);
    });
    case("two permissions", "E-203", &|p| {
        p.permissions.push(id("FS"))
    });
    case("operations of two effects", OK, &|p| {
        let o = p.effects[0].ops[0].id.clone();
        p.effects[1].ops[0].id = o;
    });
    case(
        "a type, a constructor, an effect and a permission",
        OK,
        &|p| {
            p.permissions.push(id("Pt"));
            let e = verai_core::EffectDecl {
                label: id("Pt"),
                ..p.effects[0].clone()
            };
            p.effects.push(e);
        },
    );
    case("no main", "E-209", &|p| {
        p.defs.retain(|d| d.id.as_str() != "main")
    });
    let cap = |c: &str| Param {
        name: Some(id(&c.to_lowercase())),
        m: W,
        ty: Type::Cap(id(c)),
    };
    case("capabilities", OK, &|p| {
        t(p, &|d| d.params = vec![cap("FS"), cap("Console")], "main")
    });
    let again = Param {
        name: Some(id("again")),
        ..cap("FS")
    };
    case("the same twice", "E-209", &|p| {
        t(p, &|d| d.params = vec![cap("FS"), again.clone()], "main")
    });
    case("an empty parameter list", "E-209", &|p| {
        t(p, &|d| d.params.clear(), "main")
    });
    case("a unit and a capability", "E-209", &|p| {
        t(p, &|d| d.params.push(cap("FS")), "main")
    });
    for l in ["IO", "ST"] {
        for host in [false, true] {
            case(
                "an effect with the name of a primitive label",
                "E-203",
                &|p| {
                    (p.effects[0].label, p.effects[0].host) = (id(l), host);
                },
            );
        }
    }
    case("a unit with a name", "E-209", &|p| {
        t(p, &|d| d.params[0].name = Some(id("u")), "main")
    });
    case("a unit without a name", OK, &|p| {
        t(p, &|d| d.params[0].name = None, "main")
    });
    case("a number", "E-209", &|p| {
        t(p, &|d| d.params[0].ty = ty("Int"), "main")
    });
    case("main ! <IO, ST>", OK, &|p| {
        t(p, &|d| d.row = row(&["ST", "IO"], None), "main")
    });
    case("main ! <Tick>", "E-209", &|p| {
        t(p, &|d| d.row = row(&["Tick"], None), "main")
    });
    case("main ! <Tick>, by the host", OK, &|p| {
        p.effects[0].host = true;
        t(p, &|d| d.row = row(&["Tick"], None), "main");
    });
    case("a result", "E-209", &|p| {
        t(
            p,
            &|d| (d.ret, d.body) = (ty("Int"), Arc::new(a("1"))),
            "main",
        );
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The search is over splits, and there are 2^k of them for k variables in both premises of a `let`.
#[test]
fn the_search_ends_soon() {
    let sig = "(h:1 Int, i:1 Int, j:1 Int) : Int";
    let step = |v: &str, e: Term| then(app("@erase", &[v]), e);
    // Every variable occurs in every bound computation, erased, and is used at the end.
    let chain = |n: usize, last: Term| (0..n).fold(last, |e, _| step("h", step("i", step("j", e))));
    let last = || then(a("h"), then(a("i"), then(a("j"), a("1"))));
    for (n, limit) in [(4, 2_000), (100, 30_000)] {
        let p = program(sig, chain(n, last()));
        let q = program(sig, chain(n, then(a("h"), last())));
        let start = Instant::now();
        assert_eq!(slow::check(&p), Ok(()));
        assert_eq!(slow::check(&q).map_err(|r| r.code), Err("E-301"));
        let ms = start.elapsed().as_millis();
        println!("{} lets, accepted and rejected: {ms} ms", 3 * n + 3);
        assert!(ms < limit, "{ms} ms for {n} rounds");
    }
}
