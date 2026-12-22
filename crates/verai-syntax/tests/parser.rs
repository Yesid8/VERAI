//! Unit tests of the parser: each production of A.2 to A.6, the errors E-103, E-104 and E-105, and
//! the extension points of H.3. Trees are compared through a compact printed form: `(op a b)` for
//! an operator, `(Kind child...)` otherwise.

use verai_syntax::ast::*;
use verai_syntax::{
    Code, Diag, FileId, Parser, SyntaxExt, Token, TokenKind, parse_fragment, parse_source,
    parse_source_with,
};

// ---- a compact printed form of the tree ------------------------------------------------------

fn mult(m: &MultAnn) -> &'static str {
    match m.mult {
        Mult::Zero => "0",
        Mult::One => "1",
        Mult::Many => "w",
    }
}

fn row(r: &Row) -> String {
    match &r.kind {
        RowKind::Var(v) => v.text.clone(),
        RowKind::Labels { labels, tail } => {
            let mut s: Vec<String> = labels.iter().map(|l| l.text.clone()).collect();
            if let Some(t) = tail {
                s.push(format!("| {}", t.text));
            }
            format!("<{}>", s.join(" "))
        }
    }
}

fn opt_row(r: &Option<Box<Row>>) -> String {
    r.as_ref()
        .map(|r| format!(" ! {}", row(r)))
        .unwrap_or_default()
}

fn join<T>(xs: &[T], f: impl Fn(&T) -> String) -> String {
    xs.iter().map(f).collect::<Vec<_>>().join(" ")
}

fn ty<X: Ext>(t: &Ty<X>) -> String {
    match &t.kind {
        TyKind::Fun {
            params,
            ret,
            row: r,
        } => {
            let ps = join(params, |p| {
                let name = p
                    .name
                    .as_ref()
                    .map(|n| format!("{}:", n.text))
                    .unwrap_or_default();
                let m = p.mult.as_ref().map(mult).unwrap_or("");
                format!("{name}{m}{}", ty(&p.ty))
            });
            format!("(Fun ({ps}) {}{})", ty(ret), opt_row(r))
        }
        TyKind::Arrow {
            arg,
            mult: m,
            ret,
            row: r,
        } => {
            format!("(-{}-> {} {}{})", mult(m), ty(arg), ty(ret), opt_row(r))
        }
        TyKind::Named { name, args } if args.is_empty() => name.text.clone(),
        TyKind::Named { name, args } => format!("({} {})", name.text, join(args, ty)),
        TyKind::Ref(t) => format!("(Ref {})", ty(t)),
        TyKind::Base(b) => format!("{b:?}"),
        TyKind::Var(v) => format!("'{}", v.text),
        TyKind::Cap(p) => format!("(Cap {})", p.text),
        TyKind::Hnd {
            effect,
            arg,
            ret,
            row: r,
        } => {
            format!("(Hnd {} {} {} {})", effect.text, ty(arg), ty(ret), row(r))
        }
        TyKind::Cont {
            mult: m,
            arg,
            ret,
            row: r,
        } => {
            format!("(Cont {} {} {} {})", mult(m), ty(arg), ty(ret), row(r))
        }
        TyKind::Paren(t) => format!("[{}]", ty(t)),
        TyKind::Tuple(ts) => format!("(Tuple {})", join(ts, ty)),
        TyKind::Refine { var, base, pred: p } => {
            format!("{{{}: {} | {}}}", var.text, ty(base), pred(p))
        }
        TyKind::Record(fs) => format!(
            "{{{}}}",
            join(fs, |f| format!("{}: {}", f.name.text, ty(&f.ty)))
        ),
        TyKind::Ext(n) => format!("(Ext {n:?})"),
    }
}

fn pat(p: &Pat) -> String {
    match &p.kind {
        PatKind::Var(v) => v.text.clone(),
        PatKind::Wildcard => "_".into(),
        PatKind::Int(s) => s.clone(),
        PatKind::Str(s) => format!("{s:?}"),
        PatKind::Bool(b) => b.to_string(),
        PatKind::Ctor { name, args } if args.is_empty() => name.text.clone(),
        PatKind::Ctor { name, args } => format!("({} {})", name.text, join(args, pat)),
        PatKind::Unit => "()".into(),
        PatKind::Tuple(ps) => format!("(Tuple {})", join(ps, pat)),
    }
}

fn pred(p: &Pred) -> String {
    match &p.kind {
        PredKind::Implies(a, b) => format!("(==> {} {})", pred(a), pred(b)),
        PredKind::Or(a, b) => format!("(|| {} {})", pred(a), pred(b)),
        PredKind::And(a, b) => format!("(&& {} {})", pred(a), pred(b)),
        PredKind::Not(a) => format!("(! {})", pred(a)),
        PredKind::Cmp { op, lhs, rhs } => {
            format!("({} {} {})", op.as_str(), pterm(lhs), pterm(rhs))
        }
        PredKind::Term(t) => pterm(t),
        PredKind::Forall { var, lo, hi, body } => {
            format!("(forall {} {lo} {hi} {})", var.text, pred(body))
        }
        PredKind::Paren(a) => format!("[{}]", pred(a)),
    }
}

fn pterm(t: &PTerm) -> String {
    match &t.kind {
        PTermKind::Binary { op, lhs, rhs } => {
            format!("({} {} {})", op.as_str(), pterm(lhs), pterm(rhs))
        }
        PTermKind::Neg(a) => format!("(neg {})", pterm(a)),
        PTermKind::Var(v) => v.text.clone(),
        PTermKind::Int(s) => s.clone(),
        PTermKind::Str(s) => format!("{s:?}"),
        PTermKind::Bool(b) => b.to_string(),
        PTermKind::Unit => "()".into(),
        PTermKind::Call { func, args } => format!("(call {} {})", func.text, join(args, pterm)),
        PTermKind::Ctor { name, args } if args.is_empty() => name.text.clone(),
        PTermKind::Ctor { name, args } => format!("({} {})", name.text, join(args, pterm)),
        PTermKind::Paren(a) => format!("[{}]", pterm(a)),
        PTermKind::Pair(a, b) => format!("(Pair {} {})", pterm(a), pterm(b)),
        PTermKind::If { cond, then, els } => {
            format!("(if {} {} {})", pred(cond), pterm(then), pterm(els))
        }
    }
}

fn expr<X: Ext>(e: &Expr<X>) -> String {
    match &e.kind {
        ExprKind::Let { lhs, rhs, body } => {
            let l = match lhs {
                LetLhs::Pair(a, b) => format!("({} {})", a.text, b.text),
                LetLhs::Bind {
                    binder,
                    mult: m,
                    ty: t,
                } => {
                    let b = match binder {
                        Binder::Name(n) => n.text.clone(),
                        Binder::Wildcard(_) => "_".into(),
                    };
                    let m = m
                        .as_ref()
                        .map(|m| format!(":{}", mult(m)))
                        .unwrap_or_default();
                    let t = t
                        .as_ref()
                        .map(|t| format!(":{}", ty(t)))
                        .unwrap_or_default();
                    format!("{b}{m}{t}")
                }
            };
            format!("(let {l} {} {})", expr(rhs), expr(body))
        }
        ExprKind::If { cond, then, els } => {
            format!("(if {} {} {})", expr(cond), expr(then), expr(els))
        }
        ExprKind::Match { scrut, arms } => format!(
            "(match {} {})",
            expr(scrut),
            join(arms, |a| format!("[{} {}]", pat(&a.pat), expr(&a.body)))
        ),
        ExprKind::Fn {
            params,
            ret,
            row: r,
            body,
        } => {
            let ps = join(params, |p| {
                format!(
                    "{}:{}{}",
                    p.name.text,
                    p.mult.as_ref().map(mult).unwrap_or(""),
                    ty(&p.ty)
                )
            });
            let ret = ret
                .as_ref()
                .map(|t| format!(" : {}", ty(t)))
                .unwrap_or_default();
            format!("(fn ({ps}){ret}{} {})", opt_row(r), expr(body))
        }
        ExprKind::Handle { body, handler } => format!("(handle {} {})", expr(body), expr(handler)),
        ExprKind::Seq(a, b) => format!("(; {} {})", expr(a), expr(b)),
        ExprKind::Binary { op, lhs, rhs } => {
            format!("({} {} {})", op.as_str(), expr(lhs), expr(rhs))
        }
        ExprKind::Unary {
            op: UnOp::Not,
            operand,
        } => format!("(! {})", expr(operand)),
        ExprKind::Unary {
            op: UnOp::Neg,
            operand,
        } => format!("(neg {})", expr(operand)),
        ExprKind::Call { callee, args } => format!("(call {} {})", expr(callee), join(args, expr)),
        ExprKind::TyApp { callee, tys, rows } => {
            format!(
                "(inst {} {} ; {})",
                expr(callee),
                join(tys, ty),
                join(rows, row)
            )
        }
        ExprKind::Field { record, field } => format!("(. {} {})", expr(record), field.text),
        ExprKind::Var(v) => v.text.clone(),
        ExprKind::Int(s) => s.clone(),
        ExprKind::Str(s) => format!("{s:?}"),
        ExprKind::Bool(b) => b.to_string(),
        ExprKind::Ctor { name, args } if args.is_empty() => name.text.clone(),
        ExprKind::Ctor { name, args } => format!("({} {})", name.text, join(args, expr)),
        ExprKind::Unit => "()".into(),
        ExprKind::Paren(a) => format!("[{}]", expr(a)),
        ExprKind::Tuple(es) => format!("(Tuple {})", join(es, expr)),
        ExprKind::Record(fs) => format!(
            "{{{}}}",
            join(fs, |f| format!("{} = {}", f.name.text, expr(&f.value)))
        ),
        ExprKind::Do { effect, op, arg } => {
            format!("(do {}.{} {})", effect.text, op.text, expr(arg))
        }
        ExprKind::Resume { k, arg } => format!("(resume {} {})", k.text, expr(arg)),
        ExprKind::New(a) => format!("(new {})", expr(a)),
        ExprKind::Get(a) => format!("(get {})", expr(a)),
        ExprKind::Put(a, b) => format!("(put {} {})", expr(a), expr(b)),
        ExprKind::Unfold { def, args } => format!("(unfold {} {})", def.text, join(args, pterm)),
        ExprKind::Handler {
            effect,
            ret_var,
            ret_body,
            clauses,
        } => format!(
            "(handler {} [return {} {}] {})",
            effect.text,
            ret_var.text,
            expr(ret_body),
            join(clauses, |c| format!(
                "[{} {} {} {}]",
                c.op.text,
                c.arg.text,
                c.k.text,
                expr(&c.body)
            ))
        ),
        ExprKind::Hole(h) => format!("?{}", h.text),
        ExprKind::Ext(n) => format!("(Ext {n:?})"),
    }
}

// ---- helpers ---------------------------------------------------------------------------------

fn e(src: &str) -> String {
    match parse_fragment(FileId(0), src, |p| p.parse_expr()) {
        Ok(x) => expr(&x),
        Err(d) => panic!("{src:?} does not parse: {}", d[0]),
    }
}

fn t(src: &str) -> String {
    match parse_fragment(FileId(0), src, |p| p.parse_type()) {
        Ok(x) => ty(&x),
        Err(d) => panic!("{src:?} does not parse: {}", d[0]),
    }
}

fn p(src: &str) -> String {
    match parse_fragment(FileId(0), src, |p| p.parse_pattern()) {
        Ok(x) => pat(&x),
        Err(d) => panic!("{src:?} does not parse: {}", d[0]),
    }
}

fn q(src: &str) -> String {
    match parse_fragment(FileId(0), src, |p| p.parse_pred()) {
        Ok(x) => pred(&x),
        Err(d) => panic!("{src:?} does not parse: {}", d[0]),
    }
}

fn program(src: &str) -> Program {
    parse_source(FileId(0), src).unwrap_or_else(|d| panic!("{src:?} does not parse: {}", d[0]))
}

/// The first diagnostic of a program that must not parse.
fn err(src: &str) -> Diag {
    match parse_source(FileId(0), src) {
        Ok(_) => panic!("{src:?} parses but must not"),
        Err(d) => d.into_iter().next().expect("at least one diagnostic"),
    }
}

fn expr_err(src: &str) -> Diag {
    match parse_fragment(FileId(0), src, |p| p.parse_expr()) {
        Ok(_) => panic!("{src:?} parses but must not"),
        Err(d) => d.into_iter().next().expect("at least one diagnostic"),
    }
}

fn text<'a>(src: &'a str, d: &Diag) -> &'a str {
    &src[d.span().start()..d.span().end()]
}

// ---- A.2 declarations ------------------------------------------------------------------------

#[test]
fn type_declarations() {
    let prog = program("type List a = Nil | Cons(a, List a)\naffine type FileH\ntype Unit2 = U");
    let DeclKind::Type(list) = &prog.decls[0].kind else {
        panic!()
    };
    assert!(!list.affine);
    assert_eq!(list.name.text, "List");
    assert_eq!(
        list.params
            .iter()
            .map(|n| n.text.as_str())
            .collect::<Vec<_>>(),
        ["a"]
    );
    let ctors = list.ctors.as_ref().expect("constructors");
    assert_eq!(ctors.len(), 2);
    assert_eq!(join(&ctors[1].fields, ty), "'a (List 'a)");
    let DeclKind::Type(file) = &prog.decls[1].kind else {
        panic!()
    };
    assert!(file.affine && file.ctors.is_none());
    let DeclKind::Type(u) = &prog.decls[2].kind else {
        panic!()
    };
    assert!(u.ctors.as_ref().is_some_and(|c| c[0].fields.is_empty()));
}

#[test]
fn alias_effect_and_permission_declarations() {
    let prog = program(
        "alias Point = { x: Int, y: Int }\n\
         multishot effect Choice { pick : List Int -> Int ; skip : Unit -> Unit }\n\
         effect Fetch { request : (Str, Int) -> Str }\n\
         permission FS",
    );
    let DeclKind::Alias(a) = &prog.decls[0].kind else {
        panic!()
    };
    assert_eq!(ty(&a.ty), "{x: Int y: Int}");
    let DeclKind::Effect(c) = &prog.decls[1].kind else {
        panic!()
    };
    assert!(c.multishot);
    assert_eq!(
        join(&c.ops, |o| format!(
            "{}:{}->{}",
            o.name.text,
            ty(&o.arg),
            ty(&o.ret)
        )),
        "pick:(List Int)->Int skip:Unit->Unit"
    );
    let DeclKind::Effect(f) = &prog.decls[2].kind else {
        panic!()
    };
    assert!(!f.multishot);
    // The argument of an operation is a `tyapp`: here a pair, not a parameter list.
    assert_eq!(ty(&f.ops[0].arg), "(Tuple Str Int)");
    assert!(matches!(&prog.decls[3].kind, DeclKind::Permission(n) if n.text == "FS"));
}

#[test]
fn primitive_and_definition_declarations() {
    let prog = program(
        "primitive absurd[a](u: {u: Unit | false}) : a\n\
         primitive closeFile(h: FileH) : Unit ! <IO>\n\
         total def fact(n: Nat) : Nat decreases n = n\n\
         def twiceM[a, row r, multishot row s](f: (u: Unit) -> a ! r, h:1 FileH, n:0 Int) : (a, a) ! s = (f(), f())\n\
         def unit() : Unit = ()",
    );
    let DeclKind::Primitive(absurd) = &prog.decls[0].kind else {
        panic!()
    };
    assert_eq!(absurd.tparams.len(), 1);
    assert!(absurd.row.is_none());
    let DeclKind::Primitive(close) = &prog.decls[1].kind else {
        panic!()
    };
    assert_eq!(close.row.as_ref().map(row).as_deref(), Some("<IO>"));
    let DeclKind::Def(fact) = &prog.decls[2].kind else {
        panic!()
    };
    assert!(fact.total);
    assert_eq!(fact.decreases.as_ref().map(pterm).as_deref(), Some("n"));
    let DeclKind::Def(tw) = &prog.decls[3].kind else {
        panic!()
    };
    assert_eq!(
        tw.tparams.iter().map(|t| t.kind).collect::<Vec<_>>(),
        [TParamKind::Type, TParamKind::Row, TParamKind::MultishotRow]
    );
    assert_eq!(
        join(&tw.params, |p| format!(
            "{}:{}{}",
            p.name.text,
            p.mult.as_ref().map(mult).unwrap_or(""),
            ty(&p.ty)
        )),
        "f:(Fun (u:Unit) 'a ! r) h:1FileH n:0Int"
    );
    assert_eq!(tw.row.as_ref().map(row).as_deref(), Some("s"));
    let DeclKind::Def(unit) = &prog.decls[4].kind else {
        panic!()
    };
    assert!(unit.params.is_empty() && unit.tparams.is_empty());
}

// ---- A.3 types and rows ----------------------------------------------------------------------

#[test]
fn function_types_and_the_unary_arrow() {
    assert_eq!(
        t("(x: Int, y:1 FileH) -> Int ! <IO>"),
        "(Fun (x:Int y:1FileH) Int ! <IO>)"
    );
    assert_eq!(t("(Int) -> (Bool) -> Str"), "(Fun (Int) (Fun (Bool) Str))");
    assert_eq!(t("Int -1-> Int ! <IO>"), "(-1-> Int Int ! <IO>)");
    assert_eq!(t("(Int, Int) -w-> Unit"), "(-w-> (Tuple Int Int) Unit)");
    assert_eq!(t("List Int -0-> Int"), "(-0-> (List Int) Int)");
}

#[test]
fn applications_atoms_and_rows() {
    assert_eq!(t("Either (List a) Int"), "(Either [(List 'a)] Int)");
    assert_eq!(t("Ref {v: Int | v > 0}"), "(Ref {v: Int | (> v 0)})");
    assert_eq!(t("Cap[FS]"), "(Cap FS)");
    assert_eq!(
        t("Hnd(Counter, Int, Int, <ST>)"),
        "(Hnd Counter Int Int <ST>)"
    );
    assert_eq!(
        t("Cont[w](Int, List Int, <>)"),
        "(Cont w Int (List Int) <>)"
    );
    assert_eq!(t("Cont[1](Int, Int, r)"), "(Cont 1 Int Int r)");
    assert_eq!(t("(Int, Bool, Str)"), "(Tuple Int Bool Str)");
    assert_eq!(t("{ x: Int, y: Bool }"), "{x: Int y: Bool}");
    assert_eq!(t("(a) -> a ! <IO, ST | r>"), "(Fun ('a) 'a ! <IO ST | r>)");
}

#[test]
fn type_errors() {
    // A.3: "mult is 1 or w" in a continuation type.
    let d = expr_err("absurd[Cont[0](Int, Int, <>)](())");
    assert_eq!(d.code(), Code::E103);
    // A named parameter list must be followed by `->`.
    let d = err("def f(x: (y: Int)) : Int = 1");
    assert_eq!(d.code(), Code::E103);
    // `Ref` is not an atom.
    assert_eq!(err("def f(x: List Ref Int) : Int = 1").code(), Code::E103);
}

// ---- A.4 expressions -------------------------------------------------------------------------

#[test]
fn operator_precedence_and_associativity() {
    assert_eq!(e("a || b && c"), "(|| a (&& b c))");
    assert_eq!(e("a && b || c"), "(|| (&& a b) c)");
    assert_eq!(e("a + b * c"), "(+ a (* b c))");
    assert_eq!(e("a - b - c"), "(- (- a b) c)");
    assert_eq!(e("a ++ b ++ c"), "(++ (++ a b) c)");
    assert_eq!(e("a % b / c"), "(/ (% a b) c)");
    assert_eq!(e("a + b < c * d && e"), "(&& (< (+ a b) (* c d)) e)");
    assert_eq!(e("a = b || c != d"), "(|| (= a b) (!= c d))");
    assert_eq!(e("- - a * ! b"), "(* (neg (neg a)) (! b))");
}

#[test]
fn comparisons_do_not_associate() {
    assert_eq!(expr_err("a < b < c").code(), Code::E103);
    assert_eq!(expr_err("a && b = c = d").code(), Code::E103);
}

#[test]
fn postfix_suffixes() {
    assert_eq!(e("f(x, y)"), "(call f x y)");
    assert_eq!(e("f()"), "(call f )");
    assert_eq!(e("absurd[Int](())"), "(call (inst absurd Int ; ) ())");
    assert_eq!(e("twice[FileH; <>](f)"), "(call (inst twice FileH ; <>) f)");
    assert_eq!(e("g[; r, <IO>]"), "(inst g  ; r <IO>)");
    assert_eq!(e("p.x.y"), "(. (. p x) y)");
    assert_eq!(e("f(a)(b).c"), "(. (call (call f a) b) c)");
}

#[test]
fn let_forms() {
    assert_eq!(e("let x = 1 in x"), "(let x 1 x)");
    assert_eq!(e("let x:0 = e in x"), "(let x:0 e x)");
    assert_eq!(e("let h:w = e in h"), "(let h:w e h)");
    assert_eq!(e("let l: List Int = Nil in l"), "(let l:(List Int) Nil l)");
    assert_eq!(e("let x:1 FileH = e in x"), "(let x:1:FileH e x)");
    assert_eq!(
        e("let _ = do Counter.tick () in e"),
        "(let _ (do Counter.tick ()) e)"
    );
    assert_eq!(
        e("let (s, h2) = readFile(h) in s"),
        "(let (s h2) (call readFile h) s)"
    );
    // After `:`, at least one of mult and ty.
    assert_eq!(expr_err("let x: = 1 in x").code(), Code::E103);
}

#[test]
fn expressions_that_extend_to_the_right() {
    assert_eq!(e("let a = 1 in a; b"), "(let a 1 (; a b))");
    assert_eq!(e("a; b; c"), "(; a (; b c))");
    assert_eq!(e("if c then a else b; d"), "(if c a (; b d))");
    assert_eq!(e("if c then a; b else d"), "(if c (; a b) d)");
    assert_eq!(
        e("fn(x: Int) : Int ! <IO> => x + 1"),
        "(fn (x:Int) : Int ! <IO> (+ x 1))"
    );
    assert_eq!(e("fn(u: Unit) => u"), "(fn (u:Unit) u)");
    assert_eq!(e("handle prog() with h"), "(handle (call prog ) h)");
    assert_eq!(
        e("match xs with | Nil => 0 | Cons(h, t) => match t with | _ => 1 end end"),
        "(match xs [Nil 0] [(Cons h t) (match t [_ 1])])"
    );
}

/// A.4: an identifier takes the calls, fields and type arguments after it into the argument of `do`;
/// after any other argument they belong to the result of the operation (D-020).
#[test]
fn the_argument_of_do() {
    for (src, want) in [
        ("do E.op f(4)", "(do E.op (call f 4))"),
        ("do E.op x.a", "(do E.op (. x a))"),
        ("do E.op (r).body", "(. (do E.op [r]) body)"),
        ("do E.op f", "(do E.op f)"),
        (
            "do E.op f[Int](1).a(2)",
            "(do E.op (call (. (call (inst f Int ; ) 1) a) 2))",
        ),
        ("do E.op ()(4)", "(call (do E.op ()) 4)"),
        ("do E.op Some(1).a", "(. (do E.op (Some 1)) a)"),
        ("do E.op get(c)(4)", "(call (do E.op (get c)) 4)"),
        ("(do E.op f)(4)", "(call [(do E.op f)] 4)"),
        ("do E.op ((r).body)", "(do E.op [(. [r] body)])"),
        // The inner `do` takes the suffix, and the operators end both.
        (
            "do E.a do E.b f(4) + 1",
            "(+ (do E.a (do E.b (call f 4))) 1)",
        ),
        ("- do E.op x.a * 2", "(* (neg (do E.op (. x a))) 2)"),
    ] {
        assert_eq!(e(src), want, "{src}");
    }
}

#[test]
fn primaries() {
    assert_eq!(e("Cons(1, Nil)"), "(Cons 1 Nil)");
    assert_eq!(e("()"), "()");
    assert_eq!(e("(a)"), "[a]");
    assert_eq!(e("(a, b, c)"), "(Tuple a b c)");
    assert_eq!(e("{ x = 1, y = p.x + 2 }"), "{x = 1 y = (+ (. p x) 2)}");
    assert_eq!(
        e("do Choice.pick Cons(1, Nil)"),
        "(do Choice.pick (Cons 1 Nil))"
    );
    assert_eq!(e("do Fetch.request (r)"), "(do Fetch.request [r])");
    assert_eq!(e("resume k(get(c))"), "(resume k (get c))");
    assert_eq!(e("put(c, new(0))"), "(put c (new 0))");
    assert_eq!(
        e("unfold len(append(xs, ys))"),
        "(unfold len (call append xs ys))"
    );
    assert_eq!(e("(?a, ?b)"), "(Tuple ?a ?b)");
    assert_eq!(e("\"a\\tb\" ++ \"\\u{41}\""), "(++ \"a\\tb\" \"A\")");
    assert_eq!(
        e("handler Counter { | return(x) => x | tick(u, k) => resume k(()) }"),
        "(handler Counter [return x x] [tick u k (resume k ())])"
    );
}

#[test]
fn primary_errors() {
    // A constructor's argument list is not empty, and neither is a `fn`'s parameter list.
    assert_eq!(expr_err("Nil()").code(), Code::E103);
    assert_eq!(expr_err("fn() => 1").code(), Code::E103);
    // A handler starts with its return clause: `return` was expected, an identifier was found.
    assert_eq!(expr_err("handler E { | op(x, k) => 1 }").code(), Code::E103);
    // `match ... end` is not an operand of `;`.
    assert_eq!(expr_err("match x with | _ => 1 end; y").code(), Code::E103);
}

// ---- A.5 patterns ----------------------------------------------------------------------------

#[test]
fn patterns() {
    assert_eq!(p("x"), "x");
    assert_eq!(p("_"), "_");
    assert_eq!(p("42"), "42");
    assert_eq!(p("\"s\""), "\"s\"");
    assert_eq!(p("true"), "true");
    assert_eq!(p("Nil"), "Nil");
    assert_eq!(p("Cons(h, Cons(_, t))"), "(Cons h (Cons _ t))");
    assert_eq!(p("()"), "()");
    assert_eq!(p("(x, (y, z), v)"), "(Tuple x (Tuple y z) v)");
    // There is no parenthesised pattern, and no negative literal.
    assert!(parse_fragment(FileId(0), "(x)", |p| p.parse_pattern()).is_err());
    assert!(parse_fragment(FileId(0), "-1", |p| p.parse_pattern()).is_err());
}

// ---- A.6 predicates --------------------------------------------------------------------------

#[test]
fn predicate_connectives() {
    assert_eq!(q("a ==> b ==> c"), "(==> a (==> b c))");
    assert_eq!(q("a || b && c ==> d"), "(==> (|| a (&& b c)) d)");
    assert_eq!(q("!a && !!b"), "(&& (! a) (! (! b)))");
    assert_eq!(q("x >= 0"), "(>= x 0)");
    assert_eq!(q("sorted(l)"), "(call sorted l)");
    assert_eq!(
        q("forall i in [0, 3). i >= 0 ==> len(xs) >= 0"),
        "(forall i 0 3 (==> (>= i 0) (>= (call len xs) 0)))"
    );
}

#[test]
fn parentheses_in_predicates() {
    // A term in parentheses goes on as a term; a predicate in parentheses is one.
    assert_eq!(q("(x + 1) * 2 > y"), "(> (* [(+ x 1)] 2) y)");
    assert_eq!(q("(x > 0) && y"), "(&& [(> x 0)] y)");
    assert_eq!(q("((x))"), "[[x]]");
    assert_eq!(q("(a, b) = p"), "(= (Pair a b) p)");
    assert_eq!(q("() = u"), "(= () u)");
    assert_eq!(
        q("(forall i in [0, 1). p(i))"),
        "[(forall i 0 1 (call p i))]"
    );
    // A parenthesised predicate is not followed by a comparison, nor a pair by a third component.
    assert!(parse_fragment(FileId(0), "(x > 0) = y", |p| p.parse_pred()).is_err());
    assert!(parse_fragment(FileId(0), "(a, b, c) = p", |p| p.parse_pred()).is_err());
}

#[test]
fn predicate_terms() {
    assert_eq!(
        q("a - b - c = -d * e % f"),
        "(= (- (- a b) c) (% (* (neg d) e) f))"
    );
    assert_eq!(
        q("len(append(xs, ys)) = len(xs) + len(ys)"),
        "(= (call len (call append xs ys)) (+ (call len xs) (call len ys)))"
    );
    assert_eq!(q("xs = Cons(h, t)"), "(= xs (Cons h t))");
    assert_eq!(q("s = \"x\""), "(= s \"x\")");
    assert_eq!(
        q("(if x <= y then a else b) = c"),
        "(= [(if (<= x y) a b)] c)"
    );
    // `forall` bounds are integer literals.
    assert!(parse_fragment(FileId(0), "forall i in [0, n). p(i)", |p| p.parse_pred()).is_err());
}

// ---- E-103, E-104, E-105 ---------------------------------------------------------------------

#[test]
fn e103_names_what_was_expected() {
    let src = "def f() : Int = 1 +";
    let d = err(src);
    assert_eq!(d.code(), Code::E103);
    assert_eq!(d.msg(), "expected an expression, found end of input");
    let src = "def f(x Int) : Int = x";
    let d = err(src);
    assert_eq!(
        (d.code(), d.msg()),
        (Code::E103, "expected `:`, found reserved type name `Int`")
    );
    assert_eq!(text(src, &d), "Int");
    assert_eq!(err("1 + 1").code(), Code::E103);
    assert_eq!(err("type T = A |").code(), Code::E103);
}

#[test]
fn e104_unbalanced_delimiters() {
    let src = "def f() : Int = g(1, (2";
    let d = err(src);
    assert_eq!((d.code(), d.msg()), (Code::E104, "unclosed `(`"));
    assert_eq!(
        &src[d.span().start()..],
        "(2",
        "points at the innermost unclosed bracket"
    );
    let src = "def f() : Int = g(1]";
    let d = err(src);
    assert_eq!(d.code(), Code::E104);
    assert_eq!(text(src, &d), "]");
    let src = "def f() : Int = 1)";
    let d = err(src);
    assert_eq!((d.code(), d.msg()), (Code::E104, "unmatched `)`"));
    // Balanced brackets with something missing inside are E-103.
    assert_eq!(err("def f() : Int = g(1, )").code(), Code::E103);
    // `[0, 3)` in a `forall` is an interval, not unbalanced brackets.
    program("def f(x: {v: Int | forall i in [0, 3). i >= 0}) : Int = 1");
}

#[test]
fn e104_match_without_end() {
    for src in [
        "def f() : Int = match x with | _ => 1",
        "def f() : Int = match x with | _ => 1\ndef g() : Int = 2",
        "def f() : Int = (match x with | A => 1 | B => 2)",
    ] {
        let d = err(src);
        assert_eq!(
            (d.code(), d.msg()),
            (Code::E104, "`match` without `end`"),
            "{src}"
        );
        assert_eq!(text(src, &d), "match");
    }
}

#[test]
fn e105_keyword_or_reserved_type_name_as_identifier() {
    for (src, word) in [
        ("def f() : Int = let match = 1 in 1", "match"),
        ("def type() : Int = 1", "type"),
        ("def Int() : Int = 1", "Int"),
        ("type Bool = T", "Bool"),
        ("effect E { end : Unit -> Unit }", "end"),
        ("def f() : Int = fn(in: Int) => 1", "in"),
        ("def f() : Int = p.with", "with"),
        ("def f() : Int = do E.return ()", "return"),
        ("def f[w]() : Int = 1", "w"),
    ] {
        let d = err(src);
        assert_eq!(d.code(), Code::E105, "{src}: {d}");
        assert_eq!(text(src, &d), word, "{src}");
    }
    // A hole named by a keyword is E-105 from the lexer.
    assert_eq!(err("def f() : Int = ?let").code(), Code::E105);
}

#[test]
fn every_failing_declaration_is_reported() {
    let diags = parse_source(
        FileId(0),
        "def f() : Int = )\ndef g() : Int = 1\ndef h(x) : Int = 1",
    )
    .expect_err("two declarations fail");
    assert_eq!(
        diags.iter().map(|d| d.code()).collect::<Vec<_>>(),
        [Code::E104, Code::E103]
    );
    // The error can be at the keyword that starts the next declaration; that declaration is
    // still read, and its own error reported.
    let diags = parse_source(FileId(0), "def f() : Int = (1\ndef g() : Int = 1 +")
        .expect_err("two declarations fail");
    assert_eq!(
        diags.iter().map(|d| d.code()).collect::<Vec<_>>(),
        [Code::E103, Code::E103]
    );
}

#[test]
fn a_stream_without_its_end_token_is_not_a_panic() {
    let tokens: Vec<Token> = Vec::new();
    assert!(
        Parser::new(&tokens, &verai_syntax::Plain)
            .parse_expr()
            .is_err()
    );
    let lexed = verai_syntax::lex(FileId(0), "f(x");
    let cut = &lexed.tokens[..lexed.tokens.len() - 1];
    assert!(!matches!(cut.last().map(|t| &t.kind), Some(TokenKind::Eof)));
    let d = Parser::new(cut, &verai_syntax::Plain)
        .parse_expr()
        .expect_err("incomplete");
    assert_eq!(d.code(), Code::E104);
}

#[test]
fn spans_cover_their_phrases() {
    let src = "def f() : Int = g(a + b) * 2";
    let prog = program(src);
    let DeclKind::Def(f) = &prog.decls[0].kind else {
        panic!()
    };
    assert_eq!(&src[f.body.span.start()..f.body.span.end()], "g(a + b) * 2");
    let ExprKind::Binary { lhs, .. } = &f.body.kind else {
        panic!()
    };
    assert_eq!(&src[lhs.span.start()..lhs.span.end()], "g(a + b)");
    assert_eq!(
        &src[prog.decls[0].span.start()..prog.decls[0].span.end()],
        src
    );
}

// ---- H.3 extension points ------------------------------------------------------------------

/// A client with one keyword, `widget`, usable as a declaration (`widget Name`), as an expression
/// (`widget(expr)`) and as a type atom (`widget`).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Mini {}

#[derive(Clone, Debug, PartialEq, Eq)]
enum MiniNode {
    Decl(String),
    Expr(String),
    Ty,
}

impl Ext for Mini {
    type Decl = MiniNode;
    type Expr = MiniNode;
    type Ty = MiniNode;
}

struct MiniSyntax;

impl SyntaxExt for MiniSyntax {
    type Ext = Mini;

    fn keywords(&self) -> &[&str] {
        &["widget"]
    }

    fn parse_decl(&self, p: &mut Parser<'_, Self>) -> Option<Result<MiniNode, Diag>> {
        p.bump();
        Some(p.expect_tyid().map(|n| MiniNode::Decl(n.text)))
    }

    fn parse_primary(&self, p: &mut Parser<'_, Self>) -> Option<Result<MiniNode, Diag>> {
        if !p.peek_nth(1).kind.is_sym(verai_syntax::Sym::LParen) {
            return None;
        }
        p.bump();
        Some((|| {
            p.expect_open(verai_syntax::Sym::LParen)?;
            let inner = p.parse_expr()?;
            p.expect_close(verai_syntax::Sym::RParen)?;
            Ok(MiniNode::Expr(expr(&inner)))
        })())
    }

    fn parse_ty_atom(&self, p: &mut Parser<'_, Self>) -> Option<Result<MiniNode, Diag>> {
        p.bump();
        Some(Ok(MiniNode::Ty))
    }
}

#[test]
fn the_hooks_of_a_client_front_end() {
    let src = "widget Button\ndef f(x: List widget) : widget = widget(x + 1)";
    let prog =
        parse_source_with(FileId(0), src, &MiniSyntax).unwrap_or_else(|d| panic!("{}", d[0]));
    assert!(matches!(&prog.decls[0].kind, DeclKind::Ext(MiniNode::Decl(n)) if n == "Button"));
    let DeclKind::Def(f) = &prog.decls[1].kind else {
        panic!()
    };
    assert_eq!(ty(&f.params[0].ty), "(List (Ext Ty))");
    assert_eq!(ty(&f.ret), "(Ext Ty)");
    assert_eq!(expr(&f.body), "(Ext Expr(\"(+ x 1)\"))");
    assert_eq!(
        &src[f.body.span.start()..f.body.span.end()],
        "widget(x + 1)"
    );
}

#[test]
fn a_hook_that_declines_leaves_an_error_and_a_client_keyword_is_not_an_identifier() {
    // `widget` not followed by `(`: the expression hook declines.
    let d =
        parse_source_with(FileId(0), "def f() : Int = widget", &MiniSyntax).expect_err("declined");
    assert_eq!(d[0].code(), Code::E103);
    let d =
        parse_source_with(FileId(0), "def widget() : Int = 1", &MiniSyntax).expect_err("keyword");
    assert_eq!(d[0].code(), Code::E105);
}
