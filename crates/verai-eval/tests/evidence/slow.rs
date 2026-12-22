//! A second type checker for the core, written from Appendix C alone (DT-2 of H.8).
//!
//! It is the declarative reading of C.1 to C.8. A context comes with its multiplicities, and a rule
//! whose conclusion is `Gamma1 + Gamma2` is applied by looking for the split: [`Slow::split`] tries
//! the ways to give each multiplicity-1 variable to one premise or to another. No usage is counted.
//! Mode NoRefinements (P.5): no obligation is generated, `total` is believed, and a predicate is
//! looked at only for the names in it.
//!
//! What the rules leave to be guessed is found like this:
//! - the type of a `let` with an annotation is the annotation, against which the bound computation is
//!   checked (C.9);
//! - the row of a judgement `e <= t` is the least one, which every other one contains;
//! - the result type of a function value is the one expected or, in synthesis position, the one that
//!   its body synthesises;
//! - the type arguments of a constructor come from the expected type (A.7, step 7).
//!
//! Which code a program with several faults gets is not said by the rules. Here: that of the first
//! premise that fails, reading a rule from left to right; and if some split runs into a fault that no
//! split can repair, that one.

#![allow(dead_code)]

use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use verai_core::{
    Arm, Atom, CorePat, CtorDecl, DataDecl, Def, EffectDecl, Id, Kappa, Lit, Mult, OpClause, PTerm,
    Param, Pred, PrimDecl, PrimOp, Program, Row, RowKind, Term, TermKind, Type,
};
use verai_syntax::ast::{BaseTy, BinOp, UnOp};

/// Why a program is not accepted: the code (F.5) of the first premise that fails, and which one it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reject {
    pub code: &'static str,
    pub why: String,
}

type R<T> = Result<T, Reject>;

fn no<T>(code: &'static str, why: impl Into<String>) -> R<T> {
    let why = why.into();
    Err(Reject { code, why })
}

/// Checks a program (C.8). It is accepted when every declaration is well-formed, every definition
/// satisfies (Def), and (Main) holds.
pub fn check(p: &Program) -> Result<(), Reject> {
    let deep = p.defs.iter().any(|d| depth(&d.body) > 40);
    if !deep {
        return Slow::new(p).program();
    }
    std::thread::scope(|s| {
        let run = || Slow::new(p).program();
        match std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn_scoped(s, run)
        {
            Ok(h) => h
                .join()
                .unwrap_or_else(|_| no("E-903", "the slow checker panicked")),
            Err(e) => no("E-903", format!("no thread for the slow checker: {e}")),
        }
    })
}

// ---------------------------------------------------------------------------------------------
// Contexts (C.1)

/// Why a variable cannot be used, for the choice of the code (C.9).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Why {
    /// It was declared with multiplicity 0.
    Zero,
    /// It was given to another premise, or its premise has the factor w of a parameter.
    Spent,
    /// The factor c = w of (Let).
    Gate,
    /// The factor w of (Abs) or (Handler).
    Captured,
}

/// `name : m ty`. The names in a context are distinct, and none is `_` (C.1).
#[derive(Clone)]
struct Bind {
    name: Id,
    m: Mult,
    why: Why,
    ty: Rc<Type>,
    /// Bound by a `let` directly to an instantiation of this definition.
    inst: Option<Id>,
}

type Gamma = Vec<Bind>;

/// The largest `Gamma'` with `m * Gamma' <= g`. By (Weaken) no other needs to be tried.
fn unscale(m: Mult, g: &Gamma, why: Why) -> Gamma {
    let mut g = g.clone();
    match m {
        Mult::One => {}
        // 0 * Gamma' = 0Gamma for every Gamma'.
        Mult::Zero => g.iter_mut().for_each(|b| b.m = Mult::Many),
        Mult::Many => take(&mut g, why, |_| true),
    }
    g
}

/// An abstract type has none, and nothing is known of its values (4.1, P.2).
fn has_ctors(d: &DataDecl) -> bool {
    d.ctors.as_ref().is_some_and(|c| !c.is_empty())
}

/// Lowers to 0 the variables of multiplicity 1 that `which` selects.
fn take(g: &mut Gamma, why: Why, which: impl Fn(&Id) -> bool) {
    for b in g.iter_mut().filter(|b| b.m == Mult::One) {
        if which(&b.name) {
            b.m = Mult::Zero;
            b.why = why;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Rows (B.5)

/// The least row of a judgement: for each label, as often as some part needs it. More than one
/// variable at the end means that no row contains it.
#[derive(Clone, Default, Debug)]
struct Eff {
    labels: Vec<Id>,
    tails: Vec<Id>,
}

fn count(ls: &[Id], l: &Id) -> usize {
    ls.iter().filter(|m| *m == l).count()
}

impl Eff {
    fn of(r: &Row) -> Eff {
        Eff {
            labels: r.labels.clone(),
            tails: r.tail.iter().cloned().collect(),
        }
    }

    fn one(l: &str) -> Eff {
        Eff {
            labels: vec![Id::new(l)],
            tails: vec![],
        }
    }

    /// The least row that contains both.
    fn or(mut self, o: &Eff) -> Eff {
        for l in &o.labels {
            while count(&self.labels, l) < count(&o.labels, l) {
                self.labels.push(l.clone());
            }
        }
        for r in &o.tails {
            if !self.tails.contains(r) {
                self.tails.push(r.clone());
            }
        }
        self
    }

    /// `eps1 <= eps2`
    fn within(&self, r: &Row) -> bool {
        self.labels
            .iter()
            .all(|l| count(&self.labels, l) <= count(&r.labels, l))
            && self.tails.iter().all(|t| Some(t) == r.tail.as_ref())
    }

    fn row(&self) -> R<Row> {
        if self.tails.len() > 1 {
            return no("E-403", "no row contains two different row variables");
        }
        Ok(Row {
            labels: self.labels.clone(),
            tail: self.tails.first().cloned(),
        })
    }
}

fn same_row(a: &Row, b: &Row) -> bool {
    Eff::of(a).within(b) && Eff::of(b).within(a)
}

// ---------------------------------------------------------------------------------------------
// Names in types and substitution

fn pt_mentions(t: &PTerm, x: &Id) -> bool {
    match t {
        PTerm::Var(y) => x == y,
        PTerm::Lit(_) => false,
        PTerm::Bin(_, a, b) | PTerm::Pair(a, b) => pt_mentions(a, x) || pt_mentions(b, x),
        PTerm::Neg(a) => pt_mentions(a, x),
        PTerm::Con(_, ts) | PTerm::Call(_, ts) => ts.iter().any(|t| pt_mentions(t, x)),
        PTerm::If(c, a, b) => pred_mentions(c, x) || pt_mentions(a, x) || pt_mentions(b, x),
    }
}

fn pred_mentions(p: &Pred, x: &Id) -> bool {
    match p {
        Pred::Cmp(_, a, b) => pt_mentions(a, x) || pt_mentions(b, x),
        Pred::Term(t) => pt_mentions(t, x),
        Pred::Not(a) => pred_mentions(a, x),
        Pred::And(a, b) | Pred::Or(a, b) | Pred::Implies(a, b) => {
            pred_mentions(a, x) || pred_mentions(b, x)
        }
    }
}

/// `x` is free in a predicate of `t`.
fn ty_mentions(t: &Type, x: &Id) -> bool {
    match t {
        Type::Base(_) | Type::Var(_) | Type::Cap(_) => false,
        Type::Fun { params, ret, .. } => {
            for p in params {
                if ty_mentions(&p.ty, x) {
                    return true;
                }
                if p.name.as_ref() == Some(x) {
                    return false;
                }
            }
            ty_mentions(ret, x)
        }
        Type::Pair(a, b) => ty_mentions(a, x) || ty_mentions(b, x),
        Type::Data(_, ts) => ts.iter().any(|t| ty_mentions(t, x)),
        Type::Refined { x: y, base, pred } => {
            ty_mentions(base, x) || (x != y && pred_mentions(pred, x))
        }
        Type::RefCell(t) => ty_mentions(t, x),
        Type::Hnd { arg, ret, .. } | Type::Cont { arg, ret, .. } => {
            ty_mentions(arg, x) || ty_mentions(ret, x)
        }
    }
}

/// The character in the names that this checker makes. No variable of a program has it: see [`own`].
const MADE: char = '\u{1f}';

/// The name of a parameter, unless it is `_`, which is not one.
fn named(p: &Param) -> Option<&Id> {
    p.name.as_ref().filter(|x| !x.is_wildcard())
}

/// A name that nothing else has.
fn fresh(x: &str) -> Id {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    Id::new(&format!(
        "{x}{MADE}{}",
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

/// A simultaneous substitution `[at/x, s/a, eps/r]`.
#[derive(Clone, Default)]
struct Subst {
    vars: Vec<(Id, PTerm)>,
    tys: Vec<(Id, Type)>,
    rows: Vec<(Id, Row)>,
}

fn find<'a, T>(v: &'a [(Id, T)], x: &Id) -> Option<&'a T> {
    v.iter().rev().find(|(y, _)| x == y).map(|(_, t)| t)
}

impl Subst {
    fn var(x: &Id, y: &Id) -> Subst {
        Subst {
            vars: vec![(x.clone(), PTerm::Var(y.clone()))],
            ..Subst::default()
        }
    }

    fn is_empty(&self) -> bool {
        self.vars.is_empty() && self.tys.is_empty() && self.rows.is_empty()
    }

    /// The substitution under a binder `x`, which gets another name if it would capture something.
    fn under(&self, x: &Id) -> (Subst, Id) {
        let mut s = self.clone();
        s.vars.retain(|(y, _)| y != x);
        let hit = s.vars.iter().any(|(_, t)| pt_mentions(t, x))
            || s.tys.iter().any(|(_, t)| ty_mentions(t, x));
        if !hit {
            return (s, x.clone());
        }
        let y = fresh(x.as_str());
        s.vars.push((x.clone(), PTerm::Var(y.clone())));
        (s, y)
    }

    fn row(&self, r: &Row) -> Row {
        match r.tail.as_ref().and_then(|t| find(&self.rows, t)) {
            None => r.clone(),
            Some(e) => {
                let labels = r.labels.iter().chain(&e.labels).cloned().collect();
                Row {
                    labels,
                    tail: e.tail.clone(),
                }
            }
        }
    }

    fn ty(&self, t: &Type) -> Type {
        if self.is_empty() {
            return t.clone();
        }
        let go = |t: &Arc<Type>| Arc::new(self.ty(t));
        match t {
            Type::Base(_) | Type::Cap(_) => t.clone(),
            Type::Var(a) => find(&self.tys, a).unwrap_or(t).clone(),
            Type::Fun { params, ret, row } => {
                let mut s = self.clone();
                let mut ps = vec![];
                for p in params {
                    let ty = s.ty(&p.ty);
                    let mut name = p.name.clone();
                    if let Some(x) = &p.name {
                        let (s2, x2) = s.under(x);
                        (s, name) = (s2, Some(x2));
                    }
                    ps.push(Param { name, m: p.m, ty });
                }
                Type::Fun {
                    params: ps,
                    ret: Arc::new(s.ty(ret)),
                    row: self.row(row),
                }
            }
            Type::Pair(a, b) => Type::Pair(go(a), go(b)),
            Type::Data(d, ts) => Type::Data(d.clone(), ts.iter().map(|t| self.ty(t)).collect()),
            Type::Refined { x, base, pred } => {
                let (s, x) = self.under(x);
                Type::Refined {
                    x,
                    base: go(base),
                    pred: s.pred(pred),
                }
            }
            Type::RefCell(t) => Type::RefCell(go(t)),
            Type::Hnd {
                effect,
                arg,
                ret,
                row,
            } => Type::Hnd {
                effect: effect.clone(),
                arg: go(arg),
                ret: go(ret),
                row: self.row(row),
            },
            Type::Cont {
                kappa,
                arg,
                ret,
                row,
            } => Type::Cont {
                kappa: *kappa,
                arg: go(arg),
                ret: go(ret),
                row: self.row(row),
            },
        }
    }

    fn pred(&self, p: &Pred) -> Pred {
        let go = |p: &Pred| Box::new(self.pred(p));
        match p {
            Pred::Cmp(op, a, b) => Pred::Cmp(*op, self.pt(a), self.pt(b)),
            Pred::Term(t) => Pred::Term(self.pt(t)),
            Pred::And(a, b) => Pred::And(go(a), go(b)),
            Pred::Or(a, b) => Pred::Or(go(a), go(b)),
            Pred::Not(a) => Pred::Not(go(a)),
            Pred::Implies(a, b) => Pred::Implies(go(a), go(b)),
        }
    }

    fn pt(&self, t: &PTerm) -> PTerm {
        let go = |t: &PTerm| Box::new(self.pt(t));
        let all = |ts: &[PTerm]| ts.iter().map(|t| self.pt(t)).collect();
        match t {
            PTerm::Var(x) => find(&self.vars, x).unwrap_or(t).clone(),
            PTerm::Lit(_) => t.clone(),
            PTerm::Bin(op, a, b) => PTerm::Bin(*op, go(a), go(b)),
            PTerm::Neg(a) => PTerm::Neg(go(a)),
            PTerm::Con(c, ts) => PTerm::Con(c.clone(), all(ts)),
            PTerm::Pair(a, b) => PTerm::Pair(go(a), go(b)),
            PTerm::Call(f, ts) => PTerm::Call(f.clone(), all(ts)),
            PTerm::If(c, a, b) => PTerm::If(Box::new(self.pred(c)), go(a), go(b)),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Subtyping (C.6), without obligations

/// `t` without the refinements around it: (R-Elim), (S-Forget).
fn bare(mut t: &Type) -> &Type {
    while let Type::Refined { base, .. } = t {
        t = base;
    }
    t
}

fn is_true(p: &Pred) -> bool {
    matches!(p, Pred::Term(PTerm::Lit(Lit::Bool(true))))
}

/// `Gamma |- a <: b`
fn sub(a: &Type, b: &Type) -> bool {
    // (S-Forget), and (S-Refine), whose obligation is not generated.
    let (a, b) = (bare(a), bare(b));
    match (a, b) {
        // (S-Fun)
        (
            Type::Fun {
                params: ps,
                ret: s,
                row: e,
            },
            Type::Fun {
                params: qs,
                ret: s2,
                row: e2,
            },
        ) => {
            let Some((sa, sb)) = zip_params(ps, qs, |p, q| sub(q, p), Mult::leq) else {
                return false;
            };
            sub(&sa.ty(s), &sb.ty(s2)) && Eff::of(e).within(e2)
        }
        // (S-Pair)
        (Type::Pair(a1, a2), Type::Pair(b1, b2)) => sub(a1, b1) && sub(a2, b2),
        // (S-Refl), and invariance for the arguments of the others.
        _ => same(a, b),
    }
}

/// Compares two parameter lists under common names, and gives those names to what follows.
fn zip_params(
    ps: &[Param],
    qs: &[Param],
    ty: impl Fn(&Type, &Type) -> bool,
    m: impl Fn(Mult, Mult) -> bool,
) -> Option<(Subst, Subst)> {
    if ps.len() != qs.len() {
        return None;
    }
    let (mut sa, mut sb) = (Subst::default(), Subst::default());
    for (p, q) in ps.iter().zip(qs) {
        if !ty(&sa.ty(&p.ty), &sb.ty(&q.ty)) || !m(p.m, q.m) {
            return None;
        }
        let x = fresh("x");
        for (s, n) in [(&mut sa, named(p)), (&mut sb, named(q))] {
            if let Some(n) = n {
                s.vars.retain(|(y, _)| y != n);
                s.vars.push((n.clone(), PTerm::Var(x.clone())));
            }
        }
    }
    Some((sa, sb))
}

/// Equality in an invariant position: up to the names of bound variables, the order of the labels of a
/// row, and `t` for `{v: t | true}`.
fn same(a: &Type, b: &Type) -> bool {
    fn skip(mut t: &Type) -> &Type {
        while let Type::Refined { base, pred, .. } = t {
            if !is_true(pred) {
                break;
            }
            t = base;
        }
        t
    }
    match (skip(a), skip(b)) {
        (Type::Base(a), Type::Base(b)) => a == b,
        (Type::Var(a), Type::Var(b)) | (Type::Cap(a), Type::Cap(b)) => a == b,
        (
            Type::Fun {
                params: ps,
                ret: s,
                row: e,
            },
            Type::Fun {
                params: qs,
                ret: s2,
                row: e2,
            },
        ) => match zip_params(ps, qs, same, |m, n| m == n) {
            Some((sa, sb)) => same(&sa.ty(s), &sb.ty(s2)) && same_row(e, e2),
            None => false,
        },
        (Type::Pair(a1, a2), Type::Pair(b1, b2)) => same(a1, b1) && same(a2, b2),
        (Type::Data(d, ss), Type::Data(d2, ts)) => {
            d == d2 && ss.len() == ts.len() && ss.iter().zip(ts).all(|(s, t)| same(s, t))
        }
        (
            Type::Refined {
                x,
                base: s,
                pred: p,
            },
            Type::Refined {
                x: y,
                base: t,
                pred: q,
            },
        ) => {
            let z = fresh("v");
            same(s, t) && Subst::var(x, &z).pred(p) == Subst::var(y, &z).pred(q)
        }
        (Type::RefCell(s), Type::RefCell(t)) => same(s, t),
        (
            Type::Hnd {
                effect: e1,
                arg: a1,
                ret: r1,
                row: w1,
            },
            Type::Hnd {
                effect: e2,
                arg: a2,
                ret: r2,
                row: w2,
            },
        ) => e1 == e2 && same(a1, a2) && same(r1, r2) && same_row(w1, w2),
        (
            Type::Cont {
                kappa: k1,
                arg: a1,
                ret: r1,
                row: w1,
            },
            Type::Cont {
                kappa: k2,
                arg: a2,
                ret: r2,
                row: w2,
            },
        ) => k1 == k2 && same(a1, a2) && same(r1, r2) && same_row(w1, w2),
        _ => false,
    }
}

fn show(t: &Type) -> String {
    verai_core::print::ty(t)
}

// ---------------------------------------------------------------------------------------------
// Terms

fn children(t: &Term) -> Vec<&Arc<Term>> {
    match &t.kind {
        TermKind::Fn { body, .. } | TermKind::Handle { body, .. } => vec![body],
        TermKind::Handler { ret, ops, .. } => std::iter::once(&ret.1)
            .chain(ops.iter().map(|c| &c.body))
            .collect(),
        TermKind::Let { rhs, body, .. } => vec![rhs, body],
        TermKind::If { t, e, .. } => vec![t, e],
        TermKind::Match { arms, .. } => arms.iter().map(|a| &a.body).collect(),
        _ => vec![],
    }
}

/// How deep `t` is, or 41 if it is deeper than 40.
fn depth(t: &Term) -> usize {
    let mut level: Vec<&Term> = vec![t];
    for d in 1..=40 {
        level = level
            .into_iter()
            .flat_map(|t| children(t).into_iter().map(|c| &**c))
            .collect();
        if level.is_empty() {
            return d;
        }
    }
    41
}

fn atoms(t: &Term) -> Vec<&Atom> {
    match &t.kind {
        TermKind::Atom(a) | TermKind::New(a) | TermKind::Get(a) => vec![a],
        TermKind::Con { args, .. } | TermKind::Prim { args, .. } => args.iter().collect(),
        TermKind::Pair(a, b) | TermKind::Put(a, b) | TermKind::Resume { k: a, arg: b } => {
            vec![a, b]
        }
        TermKind::App { f, args } => std::iter::once(f).chain(args).collect(),
        TermKind::If { c: a, .. }
        | TermKind::Match { scrut: a, .. }
        | TermKind::Do { arg: a, .. }
        | TermKind::Handle { handler: a, .. } => vec![a],
        _ => vec![],
    }
}

type Names = Rc<BTreeSet<Id>>;

fn atom_names(a: &Atom) -> Names {
    Rc::new(match a {
        Atom::Var(x) => BTreeSet::from([x.clone()]),
        _ => BTreeSet::new(),
    })
}

/// The base type of a literal.
fn lit_ty(l: &Lit) -> Type {
    Type::Base(match l {
        Lit::Int(_) => BaseTy::Int,
        Lit::Bool(_) => BaseTy::Bool,
        Lit::Str(_) => BaseTy::Str,
        Lit::Unit => BaseTy::Unit,
    })
}

fn at_pt(a: &Atom) -> PTerm {
    match a {
        Atom::Var(x) | Atom::Global(x) => PTerm::Var(x.clone()),
        Atom::Lit(l) => PTerm::Lit(l.clone()),
    }
}

const INT: Type = Type::Base(BaseTy::Int);
const BOOL: Type = Type::Base(BaseTy::Bool);
const STR: Type = Type::Base(BaseTy::Str);

/// The types that an expression synthesises, the first one the least, and its row.
type Synth = (Vec<Type>, Eff);

/// The premises of a rule: `run(i, Gamma_i')`, where `Gamma_i'` is the part of the context that the
/// i-th premise gets, its factor not yet taken into account.
type Run<'a, 'p> = &'a mut dyn FnMut(&mut Slow<'p>, usize, &Gamma) -> R<()>;

struct Slow<'p> {
    p: &'p Program,
    /// The type parameters and the row parameters in scope.
    tyvars: Vec<Id>,
    kinds: Vec<(Id, RowKind)>,
    /// For each datatype, which of its arguments must be refinable (C.1).
    asked: HashMap<Id, Vec<bool>>,
    /// (Exact) can matter: some invariant position of the program has a refinement `v = q`.
    exact: bool,
    /// The variables that occur free in a term, types and predicates apart, by its address.
    names: HashMap<usize, Names>,
    /// Whether there is a `new` in a term, by its address.
    refs: HashMap<usize, bool>,
    /// A number for each path from the body of the definition. The type of every variable, and the
    /// goal, depend only on the path.
    paths: HashMap<(u32, u32), u32>,
    /// What was found at a path with given multiplicities.
    checked: HashMap<(u32, Vec<u8>), R<Eff>>,
    synthesised: HashMap<(u32, Vec<u8>), R<Synth>>,
}

impl<'p> Slow<'p> {
    fn new(p: &'p Program) -> Slow<'p> {
        Slow {
            p,
            tyvars: vec![],
            kinds: vec![],
            asked: refinable_arguments(p),
            exact: exact_matters(p),
            names: HashMap::new(),
            refs: HashMap::new(),
            paths: HashMap::new(),
            checked: HashMap::new(),
            synthesised: HashMap::new(),
        }
    }

    // -----------------------------------------------------------------------------------------
    // Lookup

    fn data(&self, d: &Id) -> Option<&'p DataDecl> {
        self.p.datas.iter().find(|x| x.id == *d)
    }

    fn ctor(&self, c: &Id) -> Option<(&'p DataDecl, &'p CtorDecl)> {
        let ctors = |d: &'p DataDecl| d.ctors.iter().flatten().map(move |c| (d, c));
        self.p
            .datas
            .iter()
            .flat_map(ctors)
            .find(|(_, x)| x.id == *c)
    }

    fn effect(&self, e: &Id) -> Option<&'p EffectDecl> {
        self.p.effects.iter().find(|x| x.label == *e)
    }

    fn prim(&self, x: &Id) -> Option<&'p PrimDecl> {
        self.p.prims.iter().find(|p| p.id == *x)
    }

    fn def(&self, g: &Id) -> Option<&'p Def> {
        self.p.def(g.as_str())
    }

    fn kind(&self, r: &Id) -> Option<RowKind> {
        self.kinds.iter().find(|(x, _)| x == r).map(|(_, k)| *k)
    }

    // -----------------------------------------------------------------------------------------
    // Properties of types and rows

    /// Definition 2.2.
    fn ceil(&self, t: &Type) -> Mult {
        match t {
            Type::Pair(a, b) if self.ceil(a) == Mult::Many => self.ceil(b),
            Type::Pair(..) => Mult::One,
            Type::Data(d, _) if self.data(d).is_some_and(|d| d.affine) => Mult::One,
            Type::Cont {
                kappa: Kappa::One, ..
            } => Mult::One,
            _ => Mult::Many,
        }
    }

    /// Definition 4.1.
    fn refinable(&self, t: &Type) -> bool {
        fn go(s: &Slow, t: &Type, seen: &mut Vec<Id>) -> bool {
            match t {
                Type::Base(_) | Type::Var(_) => true,
                Type::Pair(a, b) => go(s, a, seen) && go(s, b, seen),
                Type::Refined { base, .. } => go(s, base, seen),
                Type::Data(d, ts) => {
                    if !ts.iter().all(|t| go(s, t, seen)) {
                        return false;
                    }
                    if seen.contains(d) {
                        return true;
                    }
                    seen.push(d.clone());
                    let Some(d) = s.data(d) else { return false };
                    !d.affine
                        && has_ctors(d)
                        && d.ctors
                            .iter()
                            .flatten()
                            .flat_map(|c| &c.fields)
                            .all(|t| go(s, t, seen))
                }
                _ => false,
            }
        }
        go(self, t, &mut vec![])
    }

    /// P.2. A type parameter stands for an equality type inside the declaration of a datatype only.
    fn equality(&self, t: &Type) -> bool {
        fn go(s: &Slow, t: &Type, inside: bool, seen: &mut Vec<Id>) -> bool {
            match t {
                Type::Base(_) => true,
                Type::Var(_) => inside,
                Type::Pair(a, b) => go(s, a, inside, seen) && go(s, b, inside, seen),
                Type::Refined { base, .. } => go(s, base, inside, seen),
                Type::Data(d, ts) => {
                    if !ts.iter().all(|t| go(s, t, inside, seen)) {
                        return false;
                    }
                    if seen.contains(d) {
                        return true;
                    }
                    seen.push(d.clone());
                    let Some(d) = s.data(d) else { return false };
                    let mut fields = d.ctors.iter().flatten().flat_map(|c| &c.fields);
                    !d.affine && has_ctors(d) && fields.all(|t| go(s, t, true, seen))
                }
                _ => false,
            }
        }
        go(self, t, false, &mut vec![])
    }

    /// `ms(eps)` (B.5).
    fn ms(&self, e: &Eff) -> bool {
        e.labels
            .iter()
            .any(|l| self.effect(l).is_some_and(|e| e.multishot))
            || e.tails
                .iter()
                .any(|r| self.kind(r) == Some(RowKind::MultiShot))
    }

    /// A primitive has the label in its own row; those in its parameters and result do not count.
    fn native(&self, e: &Id) -> bool {
        self.p.prims.iter().any(|d| d.row.labels.contains(e))
    }

    // -----------------------------------------------------------------------------------------
    // Well-formed types (C.1)

    /// `inner` are the variables that the type itself binds, and whether their types are refinable.
    fn wf(&self, g: &Gamma, inner: &mut Vec<(Id, bool)>, t: &Type) -> R<()> {
        match t {
            Type::Base(_) => Ok(()),
            Type::Var(a) if self.tyvars.contains(a) => Ok(()),
            Type::Var(a) => no("E-202", format!("type variable {a} is not in scope")),
            Type::Fun { params, ret, row } => {
                let n = inner.len();
                for p in params {
                    self.wf(g, inner, &p.ty)?;
                    self.fits(p.m, &p.ty)?;
                    if let Some(x) = named(p) {
                        // The parameters of one function type have distinct names.
                        if inner[n..].iter().any(|(y, _)| x == y) {
                            return no("E-203", format!("two parameters {x}"));
                        }
                        inner.push((x.clone(), self.refinable(&p.ty)));
                    }
                }
                self.wf(g, inner, ret)?;
                inner.truncate(n);
                self.wf_row(row)
            }
            Type::Pair(a, b) => {
                self.wf(g, inner, a)?;
                self.wf(g, inner, b)
            }
            Type::Data(d, ts) => {
                let Some(decl) = self.data(d) else {
                    return no("E-202", format!("type {d} is not declared"));
                };
                if decl.params.len() != ts.len() {
                    return no("E-204", format!("{d} has {} parameters", decl.params.len()));
                }
                for t in ts {
                    self.wf(g, inner, t)?;
                    self.copyable(t)?;
                }
                for (t, asked) in ts.iter().zip(&self.asked[d]) {
                    if *asked && !self.refinable(t) {
                        return no("E-206", format!("{d} refines its argument {}", show(t)));
                    }
                }
                Ok(())
            }
            Type::Refined { x, base, pred } => {
                self.wf(g, inner, base)?;
                if !self.refinable(base) {
                    return no("E-206", format!("{} is not refinable", show(base)));
                }
                let n = inner.len();
                if !x.is_wildcard() {
                    inner.push((x.clone(), true));
                }
                self.wf_pred(g, inner, pred)?;
                inner.truncate(n);
                Ok(())
            }
            Type::RefCell(t) => {
                self.wf(g, inner, t)?;
                self.copyable(t)
            }
            Type::Cap(p) if self.p.permissions.contains(p) => Ok(()),
            Type::Cap(p) => no("E-202", format!("permission {p} is not declared")),
            Type::Hnd {
                effect,
                arg,
                ret,
                row,
            } => {
                if self.effect(effect).is_none() {
                    return no("E-202", format!("effect {effect} is not declared"));
                }
                if self.native(effect) {
                    return no("E-405", format!("effect {effect} is native"));
                }
                self.wf(g, inner, arg)?;
                self.wf(g, inner, ret)?;
                self.wf_row(row)
            }
            Type::Cont { arg, ret, row, .. } => {
                self.wf(g, inner, arg)?;
                self.wf(g, inner, ret)?;
                self.wf_row(row)
            }
        }
    }

    fn wf_row(&self, r: &Row) -> R<()> {
        for l in &r.labels {
            if !matches!(l.as_str(), "IO" | "ST") && self.effect(l).is_none() {
                return no("E-202", format!("effect {l} is not declared"));
            }
        }
        match &r.tail {
            Some(t) if self.kind(t).is_none() => {
                no("E-202", format!("row variable {t} is not in scope"))
            }
            _ => Ok(()),
        }
    }

    /// Only the names: sorts and phi-0 are not looked at.
    fn wf_pred(&self, g: &Gamma, inner: &[(Id, bool)], p: &Pred) -> R<()> {
        match p {
            Pred::Cmp(_, a, b) => {
                self.wf_pt(g, inner, a)?;
                self.wf_pt(g, inner, b)
            }
            Pred::Term(t) => self.wf_pt(g, inner, t),
            Pred::Not(a) => self.wf_pred(g, inner, a),
            Pred::And(a, b) | Pred::Or(a, b) | Pred::Implies(a, b) => {
                self.wf_pred(g, inner, a)?;
                self.wf_pred(g, inner, b)
            }
        }
    }

    fn wf_pt(&self, g: &Gamma, inner: &[(Id, bool)], t: &PTerm) -> R<()> {
        let all = |ts: &[PTerm]| ts.iter().try_for_each(|t| self.wf_pt(g, inner, t));
        match t {
            PTerm::Var(x) => {
                let here = inner.iter().rev().find(|(y, _)| x == y).map(|(_, r)| *r);
                let outer = || lookup(g, x).map(|b| self.refinable(&b.ty));
                match here.or_else(outer) {
                    Some(true) => Ok(()),
                    Some(false) => no("E-501", format!("the type of {x} is not refinable")),
                    None => no("E-501", format!("{x} is not in scope in a predicate")),
                }
            }
            PTerm::Lit(_) => Ok(()),
            PTerm::Bin(_, a, b) | PTerm::Pair(a, b) => {
                self.wf_pt(g, inner, a)?;
                self.wf_pt(g, inner, b)
            }
            PTerm::Neg(a) => self.wf_pt(g, inner, a),
            PTerm::Con(c, ts) => match self.ctor(c) {
                None => no("E-202", format!("constructor {c} is not declared")),
                Some((_, d)) if d.fields.len() != ts.len() => {
                    no("E-204", format!("{c} has {} fields", d.fields.len()))
                }
                Some(_) => all(ts),
            },
            PTerm::Call(f, _) if self.def(f).is_none() && self.prim(f).is_none() => {
                no("E-501", format!("{f} is not defined"))
            }
            PTerm::Call(_, ts) => all(ts),
            PTerm::If(c, a, b) => {
                self.wf_pred(g, inner, c)?;
                self.wf_pt(g, inner, a)?;
                self.wf_pt(g, inner, b)
            }
        }
    }

    /// `m fits t`: m <= ceil(t), and if m = 0 then ceil(t) = w (2.2).
    fn fits(&self, m: Mult, t: &Type) -> R<()> {
        let c = self.ceil(t);
        if m.leq(c) && (m != Mult::Zero || c == Mult::Many) {
            return Ok(());
        }
        no(
            "E-306",
            format!("multiplicity {m} does not fit the type {}", show(t)),
        )
    }

    /// `ceil(t) = w`
    fn copyable(&self, t: &Type) -> R<()> {
        if self.ceil(t) == Mult::Many {
            return Ok(());
        }
        no("E-308", format!("{} is a once-only type", show(t)))
    }

    /// The premises of (Inst), for a scheme `forall a1..aj, r1..rk. t`.
    fn instance(
        &self,
        g: &Gamma,
        (avars, rvars): (&[Id], &[(Id, RowKind)]),
        t: &Type,
        (tys, rows): (&[Type], &[Row]),
    ) -> R<Type> {
        if avars.len() != tys.len() || rvars.len() != rows.len() {
            return no("E-204", "wrong number of type or row arguments");
        }
        let mut s = Subst::default();
        for (a, t) in avars.iter().zip(tys) {
            self.written(g, t)?;
            self.copyable(t)?;
            s.tys.push((a.clone(), t.clone()));
        }
        for ((r, k), e) in rvars.iter().zip(rows) {
            self.wf_row(e)?;
            if *k == RowKind::OneShot && self.ms(&Eff::of(e)) {
                return no(
                    "E-407",
                    format!("a multishot row for the one-shot variable {r}"),
                );
            }
            s.rows.push((r.clone(), e.clone()));
        }
        // t[s/a, eps/r] is well-formed.
        let t = s.ty(t);
        self.written(g, &t)?;
        Ok(t)
    }

    /// A type written in a term is well-formed.
    fn written(&self, g: &Gamma, t: &Type) -> R<()> {
        self.wf(g, &mut vec![], t)
    }

    // -----------------------------------------------------------------------------------------
    // Contexts

    /// `Gamma, x:m t`, where x is not in Gamma. `_` is not a name, so nothing refers to it.
    fn bind(&self, g: &mut Gamma, x: &Id, m: Mult, t: Type) -> R<()> {
        if x.is_wildcard() {
            return Ok(());
        }
        if lookup(g, x).is_some() {
            return no("E-203", format!("{x} is bound while it is in scope"));
        }
        g.push(Bind {
            name: x.clone(),
            m,
            why: Why::Zero,
            ty: Rc::new(t),
            inst: None,
        });
        Ok(())
    }

    /// Looks for `Gamma_1 + ... + Gamma_n <= g` such that each premise `i..` holds in its part.
    ///
    /// A variable of multiplicity 0 or w has it in every part. One of multiplicity 1 goes to one part.
    /// That is a choice only when it occurs in several premises. The parts for premise `i` are tried
    /// from the smallest; one that contains a part that was enough leaves less for the others, which by
    /// (Weaken) cannot help.
    fn split(&mut self, g: &Gamma, uses: &[Names], i: usize, run: Run<'_, 'p>) -> R<()> {
        if i + 1 >= uses.len() {
            return if i < uses.len() {
                run(self, i, g)
            } else {
                Ok(())
            };
        }
        let shared: Vec<&Id> = (g.iter().filter(|b| b.m == Mult::One).map(|b| &b.name))
            .filter(|x| uses[i].contains(*x) && uses[i + 1..].iter().any(|u| u.contains(*x)))
            .collect();
        let mut parts: Vec<u32> = (0..1 << shared.len()).collect();
        parts.sort_by_key(|p| p.count_ones());
        let has = |p: u32, x: &Id| shared.iter().position(|y| *y == x).map(|j| p >> j & 1 == 1);
        let mut enough: Vec<u32> = vec![];
        let (mut here, mut later) = (None, None);
        for p in parts {
            if enough.iter().any(|q| p & q == *q) {
                continue;
            }
            let (mut mine, mut rest) = (g.clone(), g.clone());
            take(&mut mine, Why::Spent, |x| has(p, x) == Some(false));
            take(&mut rest, Why::Spent, |x| has(p, x) == Some(true));
            match run(self, i, &mine) {
                Ok(()) => enough.push(p),
                Err(e) if usage(&e) => {
                    here = Some(e);
                    continue;
                }
                Err(e) => return Err(e),
            }
            match self.split(&rest, uses, i + 1, run) {
                Err(e) if usage(&e) => later = later.or(Some(e)),
                r => return r,
            }
        }
        // `parts` is not empty, so one of the two is there.
        later.or(here).map_or(Ok(()), Err)
    }

    fn child(&mut self, n: u32, i: usize) -> u32 {
        let next = self.paths.len() as u32 + 1;
        *self.paths.entry((n, i as u32)).or_insert(next)
    }

    /// The variables free in `t`, types and predicates apart.
    fn free(&mut self, t: &Term) -> Names {
        let key = std::ptr::from_ref(t) as usize;
        if let Some(n) = self.names.get(&key) {
            return n.clone();
        }
        let mut all: BTreeSet<Id> = BTreeSet::new();
        for a in atoms(t) {
            all.extend(atom_names(a).iter().cloned());
        }
        let mut under = |t: &Term, xs: &[&Id]| {
            let n = self.free(t);
            all.extend(n.iter().filter(|x| !xs.contains(x)).cloned());
        };
        match &t.kind {
            TermKind::Fn { params, body } => {
                under(
                    body,
                    &params
                        .iter()
                        .filter_map(|p| p.name.as_ref())
                        .collect::<Vec<_>>(),
                );
            }
            TermKind::Handler { ret, ops, .. } => {
                under(&ret.1, &[&ret.0]);
                ops.iter().for_each(|c| under(&c.body, &[&c.x, &c.k]));
            }
            TermKind::Let { x, rhs, body, .. } => {
                under(rhs, &[]);
                under(body, &[x]);
            }
            TermKind::Match { arms, .. } => {
                for a in arms {
                    match &a.pat {
                        CorePat::Con(_, xs) => under(&a.body, &xs.iter().collect::<Vec<_>>()),
                        CorePat::Pair(x, y) => under(&a.body, &[x, y]),
                        CorePat::Lit(_) | CorePat::Wild => under(&a.body, &[]),
                    }
                }
            }
            _ => children(t).into_iter().for_each(|c| under(c, &[])),
        }
        let all = Rc::new(all);
        self.names.insert(key, all.clone());
        all
    }

    /// There is a `new` in `t`.
    fn makes_refs(&mut self, t: &Term) -> bool {
        let key = std::ptr::from_ref(t) as usize;
        if let Some(b) = self.refs.get(&key) {
            return *b;
        }
        let b = matches!(t.kind, TermKind::New(_))
            || children(t).into_iter().any(|c| self.makes_refs(c));
        self.refs.insert(key, b);
        b
    }

    /// The free variables of a term, with those that `xs` binds in it taken out.
    fn free_under(&mut self, t: &Term, xs: &[&Id]) -> Names {
        let all = self.free(t);
        Rc::new(all.iter().filter(|x| !xs.contains(x)).cloned().collect())
    }

    /// The part of the context that a judgement about `t` depends on.
    fn mults(&mut self, g: &Gamma, t: &Term) -> Vec<u8> {
        let free = self.free(t);
        let one = |x: &Id| lookup(g, x).map_or(255, |b| b.m as u8 * 4 + b.why as u8);
        free.iter().map(one).collect()
    }

    // -----------------------------------------------------------------------------------------
    // Atoms (C.2, C.5)

    /// `Gamma |- at => t ! <>`
    fn atom(&self, g: &Gamma, a: &Atom) -> R<Type> {
        match a {
            // (Var)
            Atom::Var(x) => {
                let Some(b) = lookup(g, x) else {
                    return no("E-201", format!("{x} is not in scope"));
                };
                if b.m == Mult::Zero {
                    return match b.why {
                        Why::Zero => no("E-302", format!("(Var) {x} has multiplicity 0")),
                        Why::Spent => no("E-301", format!("(Var) {x} is used more than once")),
                        Why::Gate => no("E-305", format!("(Let) {x} is used after the gate")),
                        Why::Captured => no("E-307", format!("(Abs), (Handler) {x} is captured")),
                    };
                }
                Ok((*b.ty).clone())
            }
            // (Lit)
            Atom::Lit(l) => Ok(lit_ty(l)),
            // (Global)
            Atom::Global(f) => {
                let Some(d) = self.def(f) else {
                    return no("E-201", format!("{f} is not defined"));
                };
                if !d.ty_params.is_empty() || !d.row_params.is_empty() {
                    return no("E-406", format!("(Global) {f} is polymorphic"));
                }
                Ok(scheme(d))
            }
        }
    }

    /// `Gamma |- at <= t ! <>`: (Sub) and (R-Intro), whose obligation is not generated.
    fn atom_is(&self, g: &Gamma, a: &Atom, t: &Type) -> R<()> {
        subtype(&self.atom(g, a)?, t)
    }

    /// (Exact): `{v: t | v = q}`.
    fn exactly(&self, t: &Type, q: &PTerm) -> Option<Type> {
        let x = fresh("v");
        let pred = Pred::Cmp(BinOp::Eq, PTerm::Var(x.clone()), q.clone());
        self.refinable(t).then(|| Type::Refined {
            x,
            base: Arc::new(t.clone()),
            pred,
        })
    }

    /// The predicate term of table H2 for `e`.
    fn exact_term(&self, e: &Term) -> Option<PTerm> {
        let all = |ts: &[Atom]| ts.iter().map(at_pt).collect::<Vec<_>>();
        let q = match &e.kind {
            TermKind::Atom(a) => at_pt(a),
            TermKind::Con { ctor, args } => PTerm::Con(ctor.clone(), all(args)),
            TermKind::Pair(a, b) => PTerm::Pair(Box::new(at_pt(a)), Box::new(at_pt(b))),
            TermKind::App {
                f: Atom::Global(f),
                args,
            } if self.def(f)?.total => PTerm::Call(f.clone(), all(args)),
            TermKind::Prim { op, args, .. } => match (op, &args[..]) {
                (PrimOp::Named(p), _) if p.as_str() != "absurd" => {
                    PTerm::Call(p.clone(), all(args))
                }
                (PrimOp::Un(UnOp::Neg), [a]) => PTerm::Neg(Box::new(at_pt(a))),
                (PrimOp::Bin(op @ (BinOp::Add | BinOp::Sub | BinOp::Mul)), [a, b])
                | (PrimOp::Bin(op @ (BinOp::Div | BinOp::Mod)), [a, b]) => {
                    PTerm::Bin(*op, Box::new(at_pt(a)), Box::new(at_pt(b)))
                }
                _ => return None,
            },
            _ => return None,
        };
        Some(q)
    }

    // -----------------------------------------------------------------------------------------
    // Synthesis: Gamma |- e => t ! eps

    fn synth(&mut self, g: &Gamma, e: &Term, n: u32) -> R<Synth> {
        if children(e).is_empty() {
            return self.synth_now(g, e, n);
        }
        let key = (n, self.mults(g, e));
        if let Some(r) = self.synthesised.get(&key) {
            return r.clone();
        }
        let r = self.synth_now(g, e, n);
        self.synthesised.insert(key, r.clone());
        r
    }

    fn synth_now(&mut self, g: &Gamma, e: &Term, n: u32) -> R<Synth> {
        let pure = Eff::default();
        let (mut types, eff) = match &e.kind {
            // (Var), (Lit), (Global)
            TermKind::Atom(a) => (vec![self.atom(g, a)?], pure),
            TermKind::Inst { def, tys, rows } => (vec![self.inst(g, def, tys, rows)?], pure),
            TermKind::Fn { params, body } => (self.abs(g, n, params, body, None)?, pure),
            TermKind::Con { ctor, args } => (vec![self.con(g, ctor, args, None)?], pure),
            TermKind::Pair(a, b) => (vec![self.pair(g, a, b)?], pure),
            TermKind::App { f, args } => {
                let (t, eff) = self.app(g, f, args)?;
                (vec![t], eff)
            }
            TermKind::Prim {
                op,
                tys,
                rows,
                args,
            } => {
                let (t, eff) = self.prim_app(g, op, (tys, rows), args)?;
                (vec![t], eff)
            }
            TermKind::Do { effect, op, arg } => {
                let (t, eff) = self.do_(g, effect, op, arg)?;
                (vec![t], eff)
            }
            TermKind::Handle { body, handler } => {
                let (t, eff) = self.handle(g, n, body, handler)?;
                (vec![t], eff)
            }
            TermKind::Resume { k, arg } => {
                let (t, eff) = self.resume(g, k, arg)?;
                (vec![t], eff)
            }
            TermKind::New(a) => (vec![self.new_ref(g, a)?], Eff::one("ST")),
            // (Get)
            TermKind::Get(a) => match bare(&self.atom(g, a)?) {
                Type::RefCell(t) => (vec![(**t).clone()], Eff::one("ST")),
                t => return no("E-401", format!("(Get) of a value of type {}", show(t))),
            },
            TermKind::Put(a, b) => {
                self.put(g, a, b)?;
                (vec![Type::UNIT], Eff::one("ST"))
            }
            // (Unfold): its other premises are E-504 and obligations. The refinement of the result
            // says something to a solver only.
            TermKind::Unfold { def, args } => {
                if self.def(def).is_none() {
                    return no("E-201", format!("(Unfold) {def} is not defined"));
                }
                args.iter().try_for_each(|q| self.wf_pt(g, &[], q))?;
                (vec![Type::UNIT], pure)
            }
            TermKind::Hole(h) => return no("E-106", format!("hole ?{h}")),
            // These have checking rules only.
            TermKind::Let { .. } | TermKind::If { .. } | TermKind::Match { .. } => {
                return no(
                    "E-205",
                    "a let, an if or a match where nothing gives the type",
                );
            }
            TermKind::Handler { .. } => {
                return no(
                    "E-205",
                    "(Handler) a handler where a type must be synthesised",
                );
            }
        };
        if self.exact
            && let Some(q) = self.exact_term(e)
        {
            types.extend(self.exactly(&types[0], &q));
        }
        Ok((types, eff))
    }

    /// (Inst)
    fn inst(&mut self, g: &Gamma, def: &Id, tys: &[Type], rows: &[Row]) -> R<Type> {
        let Some(d) = self.def(def) else {
            return no("E-201", format!("(Inst) {def} is not defined"));
        };
        self.instance(g, (&d.ty_params, &d.row_params), &scheme(d), (tys, rows))
    }

    /// (Abs). `goal` is the function type expected, if there is one: then s and eps are those of the
    /// goal, which is what (Sub) with (S-Fun) asks for. If not, s is a type that the body synthesises.
    fn abs(
        &mut self,
        g: &Gamma,
        n: u32,
        params: &[Param],
        body: &Term,
        goal: Option<(&[Param], &Type, &Row)>,
    ) -> R<Vec<Type>> {
        // w * Gamma
        let mut g = unscale(Mult::Many, g, Why::Captured);
        let mut ps = vec![];
        for p in params {
            self.written(&g, &p.ty)?;
            self.fits(p.m, &p.ty)?;
            // One without a name is a variable of its own all the same.
            let x = named(p).cloned().unwrap_or_else(|| fresh("_"));
            self.bind(&mut g, &x, p.m, p.ty.clone())?;
            ps.push(Param {
                name: Some(x),
                m: p.m,
                ty: p.ty.clone(),
            });
        }
        let n = self.child(n, 0);
        let Some((qs, s, eps)) = goal else {
            let (ss, eff) = self.synth(&g, body, n)?;
            let row = eff.row()?;
            let made = ss.into_iter().map(|s| Type::Fun {
                params: ps.clone(),
                ret: Arc::new(s),
                row: row.clone(),
            });
            return Ok(made.collect());
        };
        let same_name =
            |(p, q): (&Param, &Param)| Some((named(q)?.clone(), PTerm::Var(named(p)?.clone())));
        let vars = ps.iter().zip(qs).filter_map(same_name).collect();
        let s = Subst {
            vars,
            ..Subst::default()
        }
        .ty(s);
        self.check(&g, body, n, &s, eps)?;
        Ok(vec![Type::Fun {
            params: ps,
            ret: Arc::new(s),
            row: eps.clone(),
        }])
    }

    /// (Con). `goal` gives the type arguments; without it the datatype must have no parameters.
    fn con(&mut self, g: &Gamma, c: &Id, args: &[Atom], goal: Option<&Type>) -> R<Type> {
        let Some((d, decl)) = self.ctor(c) else {
            return no("E-202", format!("(Con) {c} is not declared"));
        };
        let targs = match goal.map(bare) {
            Some(Type::Data(d2, s)) if *d2 == d.id => s.clone(),
            Some(t) => return no("E-401", format!("(Con) {c} against {}", show(t))),
            None if d.params.is_empty() => vec![],
            None => {
                return no(
                    "E-205",
                    format!("(Con) the type arguments of {c} are not known"),
                );
            }
        };
        if decl.fields.len() != args.len() {
            return no(
                "E-204",
                format!("(Con) {c} has {} fields", decl.fields.len()),
            );
        }
        targs.iter().try_for_each(|t| self.copyable(t))?;
        let made = Type::Data(d.id.clone(), targs.clone());
        self.written(g, &made)?;
        let tys = d
            .params
            .iter()
            .cloned()
            .zip(targs.iter().cloned())
            .collect();
        let s = Subst {
            tys,
            ..Subst::default()
        };
        let uses: Vec<Names> = args.iter().map(atom_names).collect();
        self.split(g, &uses, 0, &mut |me, i, g| {
            me.atom_is(g, &args[i], &s.ty(&decl.fields[i]))
        })?;
        Ok(made)
    }

    /// (Pair)
    fn pair(&mut self, g: &Gamma, a: &Atom, b: &Atom) -> R<Type> {
        let mut ts = [Type::UNIT, Type::UNIT];
        self.split(g, &[atom_names(a), atom_names(b)], 0, &mut |me, i, g| {
            ts[i] = me.atom(g, [a, b][i])?;
            Ok(())
        })?;
        let [t1, t2] = ts;
        Ok(Type::Pair(Arc::new(t1), Arc::new(t2)))
    }

    /// (App)
    fn app(&mut self, g: &Gamma, f: &Atom, args: &[Atom]) -> R<(Type, Eff)> {
        let uses: Vec<Names> = std::iter::once(f).chain(args).map(atom_names).collect();
        let mut fty = Type::UNIT;
        self.split(g, &uses, 0, &mut |me, i, g| {
            if i > 0 {
                return me.arg(g, &fty, args, i - 1);
            }
            fty = bare(&me.atom(g, f)?).clone();
            match &fty {
                Type::Fun { params, .. } if params.len() == args.len() => Ok(()),
                Type::Fun { params, .. } => no(
                    "E-402",
                    format!("(App) a function of {} arguments", params.len()),
                ),
                t => no("E-402", format!("(App) {} is not a function type", show(t))),
            }
        })?;
        Ok(result(&fty, args))
    }

    /// The premise of (App) and (Prim) for the `i`-th argument: `m_i * Gamma_i` is within `g`, and
    /// `Gamma_i |- at_i <= t_i[at_1..at_(i-1) / x_1..x_(i-1)] ! <>`.
    fn arg(&self, g: &Gamma, fty: &Type, args: &[Atom], i: usize) -> R<()> {
        let Type::Fun { params, .. } = fty else {
            return no("E-402", "not a function type");
        };
        let ty = earlier(params, args, i).ty(&params[i].ty);
        self.atom_is(&unscale(params[i].m, g, Why::Spent), &args[i], &ty)
    }

    /// (Prim)
    fn prim_app(
        &mut self,
        g: &Gamma,
        op: &PrimOp,
        (tys, rows): (&[Type], &[Row]),
        args: &[Atom],
    ) -> R<(Type, Eff)> {
        let uses: Vec<Names> = args.iter().map(atom_names).collect();
        let fty = match op {
            PrimOp::Named(p) => {
                let Some(d) = self.prim(p) else {
                    return no("E-201", format!("(Prim) {p} is not declared"));
                };
                let ret = Arc::new(d.ret.clone());
                let t = &Type::Fun {
                    params: d.params.clone(),
                    ret,
                    row: d.row.clone(),
                };
                self.instance(g, (&d.ty_params, &d.row_params), t, (tys, rows))?
            }
            _ if !tys.is_empty() || !rows.is_empty() => {
                return no("E-204", "(Prim) an operator has no type arguments");
            }
            PrimOp::Bin(BinOp::Eq | BinOp::Ne) => {
                // (t, t) -> Bool with t an equality type (P.2). The type of the first operand, without
                // its refinement, is as good as any other t.
                let [a, _] = args else {
                    return no("E-402", "(Prim) two operands");
                };
                let every = unscale(Mult::Zero, g, Why::Spent);
                let t = bare(&self.atom(&every, a)?).clone();
                if !self.equality(&t) {
                    return no(
                        "E-408",
                        format!("(Prim) {} is not an equality type", show(&t)),
                    );
                }
                fun(&[&t, &t], BOOL)
            }
            PrimOp::Bin(op) => match op {
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod => {
                    fun(&[&INT, &INT], INT)
                }
                BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => fun(&[&INT, &INT], BOOL),
                BinOp::Concat => fun(&[&STR, &STR], STR),
                BinOp::And | BinOp::Or | BinOp::Eq | BinOp::Ne => {
                    return no("E-402", "(Prim) && and || are not primitives of the core");
                }
            },
            PrimOp::Un(UnOp::Not) => fun(&[&BOOL], BOOL),
            PrimOp::Un(UnOp::Neg) => fun(&[&INT], INT),
        };
        match &fty {
            Type::Fun { params, .. } if params.len() == args.len() => {}
            _ => return no("E-402", "(Prim) wrong number of arguments"),
        }
        self.split(g, &uses, 0, &mut |me, i, g| me.arg(g, &fty, args, i))?;
        Ok(result(&fty, args))
    }

    /// (Do)
    fn do_(&mut self, g: &Gamma, effect: &Id, op: &Id, arg: &Atom) -> R<(Type, Eff)> {
        let decl = self
            .effect(effect)
            .and_then(|e| e.ops.iter().find(|o| o.id == *op));
        let Some(o) = decl else {
            return no("E-202", format!("(Do) {effect}.{op} is not declared"));
        };
        self.atom_is(g, arg, &o.arg)?;
        Ok((o.ret.clone(), Eff::one(effect.as_str())))
    }

    /// (Handle). The handler goes first because its type gives the t of the other premise.
    fn handle(&mut self, g: &Gamma, n: u32, body: &Term, handler: &Atom) -> R<(Type, Eff)> {
        let uses = [atom_names(handler), self.free(body)];
        let n = self.child(n, 0);
        let mut h = Type::UNIT;
        self.split(g, &uses, 0, &mut |me, i, g| {
            if i == 0 {
                h = bare(&me.atom(g, handler)?).clone();
                return match &h {
                    Type::Hnd { .. } => Ok(()),
                    t => no(
                        "E-405",
                        format!("(Handle) {} is not a handler type", show(t)),
                    ),
                };
            }
            let Type::Hnd {
                effect, arg, row, ..
            } = &h
            else {
                return Ok(());
            };
            let labels = std::iter::once(effect)
                .chain(&row.labels)
                .cloned()
                .collect();
            let inner = Row {
                labels,
                tail: row.tail.clone(),
            };
            me.check(g, body, n, arg, &inner).map(|_| ())
        })?;
        match &h {
            Type::Hnd { ret, row, .. } => Ok(((**ret).clone(), Eff::of(row))),
            _ => no("E-405", "(Handle) not a handler type"),
        }
    }

    /// (Resume)
    fn resume(&mut self, g: &Gamma, k: &Atom, arg: &Atom) -> R<(Type, Eff)> {
        let mut c = Type::UNIT;
        self.split(g, &[atom_names(k), atom_names(arg)], 0, &mut |me, i, g| {
            if i == 0 {
                c = bare(&me.atom(g, k)?).clone();
            }
            match &c {
                Type::Cont { .. } if i == 0 => Ok(()),
                Type::Cont { arg: tb, .. } => me.atom_is(g, arg, tb),
                t => no(
                    "E-409",
                    format!("(Resume) {} is not a continuation type", show(t)),
                ),
            }
        })?;
        match &c {
            Type::Cont { ret, row, .. } => Ok(((**ret).clone(), Eff::of(row))),
            _ => no("E-409", "(Resume) not a continuation type"),
        }
    }

    /// (New)
    fn new_ref(&mut self, g: &Gamma, a: &Atom) -> R<Type> {
        let t = bare(&self.atom(g, a)?).clone();
        self.copyable(&t)?;
        Ok(Type::RefCell(Arc::new(t)))
    }

    /// (Put)
    fn put(&mut self, g: &Gamma, r: &Atom, v: &Atom) -> R<()> {
        let mut c = Type::UNIT;
        self.split(g, &[atom_names(r), atom_names(v)], 0, &mut |me, i, g| {
            if i == 0 {
                c = bare(&me.atom(g, r)?).clone();
            }
            match &c {
                Type::RefCell(_) if i == 0 => Ok(()),
                Type::RefCell(t) => me.atom_is(g, v, t),
                t => no("E-401", format!("(Put) in a value of type {}", show(t))),
            }
        })
    }

    // -----------------------------------------------------------------------------------------
    // Checking: Gamma |- e <= t ! eps

    /// Gives back the least row of `e`, which is within `eps`.
    fn check(&mut self, g: &Gamma, e: &Term, n: u32, t: &Type, eps: &Row) -> R<Eff> {
        if children(e).is_empty() {
            return self.check_now(g, e, n, t, eps);
        }
        let key = (n, self.mults(g, e));
        if let Some(r) = self.checked.get(&key) {
            return r.clone();
        }
        let r = self.check_now(g, e, n, t, eps);
        self.checked.insert(key, r.clone());
        r
    }

    fn check_now(&mut self, g: &Gamma, e: &Term, n: u32, t: &Type, eps: &Row) -> R<Eff> {
        let pure = Eff::default();
        match &e.kind {
            TermKind::Let { .. } => self.let_(g, e, n, t, eps),
            TermKind::If { c, t: e1, e: e2 } => self.if_(g, n, (c, e1, e2), t, eps),
            TermKind::Match { scrut, arms } => self.match_(g, n, scrut, arms, t, eps),
            TermKind::Handler { effect, ret, ops } => {
                self.handler(g, n, effect, ret, ops, t)?;
                Ok(pure)
            }
            // (New), its checking form.
            TermKind::New(a) if matches!(bare(t), Type::RefCell(_)) => {
                if let Type::RefCell(s) = bare(t) {
                    self.atom_is(g, a, s)?;
                    self.copyable(s)?;
                }
                self.sub_row(Eff::one("ST"), eps)
            }
            // The rules below synthesise, and (Sub) follows. What is expected decides a guess.
            TermKind::Con { ctor, args } => {
                subtype(&self.con(g, ctor, args, Some(t))?, t)?;
                Ok(pure)
            }
            TermKind::Fn { params, body } => {
                let Type::Fun {
                    params: qs,
                    ret,
                    row,
                } = bare(t)
                else {
                    return no(
                        "E-401",
                        format!("(Abs) a function value against {}", show(t)),
                    );
                };
                let ts = self.abs(g, n, params, body, Some((qs, ret, row)))?;
                ts.iter().try_for_each(|s| subtype(s, t))?;
                Ok(pure)
            }
            // (Sub)
            _ => {
                let (ts, eff) = self.synth(g, e, n)?;
                if !ts.iter().any(|s| sub(s, t)) {
                    subtype(&ts[0], t)?;
                }
                self.sub_row(eff, eps)
            }
        }
    }

    /// `eps' <= eps`
    fn sub_row(&self, e: Eff, eps: &Row) -> R<Eff> {
        if e.within(eps) {
            return Ok(e);
        }
        let max = verai_core::print::row(eps);
        no("E-403", format!("(Sub) effects {:?} in the row {max}", e))
    }

    /// (Let)
    fn let_(&mut self, g: &Gamma, e: &Term, n: u32, t2: &Type, eps: &Row) -> R<Eff> {
        let TermKind::Let {
            x,
            m,
            ty,
            rhs,
            body,
        } = &e.kind
        else {
            return no("E-903", "not a let");
        };
        let uses = [self.free(rhs), self.free_under(body, &[x])];
        let (n1, n2) = (self.child(n, 0), self.child(n, 1));
        let mut one: Synth = (vec![], Eff::default());
        let mut two = Eff::default();
        self.split(g, &uses, 0, &mut |me, i, g| {
            if i == 0 {
                // m0 * Gamma1 |- e1 => t1 ! eps1, with m0 = 0 if m = 0, else m0 = 1.
                let m0 = if *m == Mult::Zero {
                    Mult::Zero
                } else {
                    Mult::One
                };
                let g1 = unscale(m0, g, Why::Spent);
                one = match ty {
                    None => me.synth(&g1, rhs, n1)?,
                    Some(t) => {
                        me.written(&g1, t)?;
                        (vec![t.clone()], me.check(&g1, rhs, n1, t, eps)?)
                    }
                };
                // eps1 <= eps
                me.sub_row(one.1.clone(), eps)?;
                one.0.iter().try_for_each(|t1| me.fits(*m, t1))?;
                return if *m == Mult::Zero {
                    me.erased(g, rhs, &one.1)
                } else {
                    Ok(())
                };
            }
            // c * Gamma2, x:m t1 |- e2 <= t2 ! eps, with c = w if ms(eps1), else c = 1: the gate.
            let c = if me.ms(&one.1) { Mult::Many } else { Mult::One };
            let g2 = unscale(c, g, Why::Gate);
            // Which refinement t1 has matters only where it gets into the type of a new reference, and
            // only for subtyping.
            if !(me.makes_refs(rhs) || me.makes_refs(body)) {
                one.0.truncate(1);
            }
            let mut failed = None;
            for (j, t1) in one.0.iter().enumerate() {
                let mut g2 = g2.clone();
                me.bind(&mut g2, x, *m, t1.clone())?;
                if let (TermKind::Inst { def, .. }, Some(b)) = (&rhs.kind, g2.last_mut())
                    && b.name == *x
                {
                    b.inst = Some(def.clone());
                }
                let nj = me.child(n2, j);
                match me.check(&g2, body, nj, t2, eps) {
                    Ok(eff) => {
                        two = eff;
                        return Ok(());
                    }
                    Err(e) if e.code == "E-401" => failed = failed.or(Some(e)),
                    Err(e) => return Err(e),
                }
            }
            failed.map_or(Ok(()), Err)
        })?;
        Ok(one.1.or(&two))
    }

    /// The condition of (Let) for m = 0: `e1` is erasable, `eps1` is `<>`, and no free variable of `e1`
    /// has a type of ceiling 1.
    fn erased(&mut self, g: &Gamma, e1: &Term, eps1: &Eff) -> R<()> {
        if !eps1.within(&Row::default()) || !self.erasable(g, &mut vec![], e1) {
            return no(
                "E-309",
                "(Let) of multiplicity 0: the bound computation is not erasable",
            );
        }
        for x in self.free(e1).iter() {
            if lookup(g, x).is_some_and(|b| self.ceil(&b.ty) == Mult::One) {
                return no(
                    "E-309",
                    format!("(Let) of multiplicity 0: {x} is of a once-only type"),
                );
            }
        }
        Ok(())
    }

    /// The list after (Let), the row apart. `inner` are the variables bound on the way from the bound
    /// computation to `e`, each with the definition if a `let` binds it directly to an instantiation.
    fn erasable(&self, g: &Gamma, inner: &mut Vec<(Id, Option<Id>)>, e: &Term) -> bool {
        let n = inner.len();
        let ok = match &e.kind {
            // A value.
            TermKind::Atom(_)
            | TermKind::Inst { .. }
            | TermKind::Fn { .. }
            | TermKind::Handler { .. }
            | TermKind::Pair(..)
            | TermKind::Con { .. } => true,
            // An operator or a primitive, and `unfold`.
            TermKind::Prim { .. } | TermKind::Unfold { .. } => true,
            // A call of a total definition.
            TermKind::App { f, .. } => {
                let called = match f {
                    Atom::Global(f) => Some(f),
                    Atom::Var(x) => match find(inner, x) {
                        Some(def) => def.as_ref(),
                        None => lookup(g, x).and_then(|b| b.inst.as_ref()),
                    },
                    Atom::Lit(_) => None,
                };
                called.and_then(|f| self.def(f)).is_some_and(|d| d.total)
            }
            // An `if`, a `match` or a `let` whose parts are all erasable.
            TermKind::If { t, e, .. } => self.erasable(g, inner, t) && self.erasable(g, inner, e),
            TermKind::Match { arms, .. } => arms.iter().all(|a| {
                let n = inner.len();
                match &a.pat {
                    CorePat::Con(_, xs) => inner.extend(xs.iter().map(|x| (x.clone(), None))),
                    CorePat::Pair(x, y) => inner.extend([(x.clone(), None), (y.clone(), None)]),
                    CorePat::Lit(_) | CorePat::Wild => {}
                }
                let ok = self.erasable(g, inner, &a.body);
                inner.truncate(n);
                ok
            }),
            TermKind::Let { x, rhs, body, .. } => {
                self.erasable(g, inner, rhs) && {
                    let def = match &rhs.kind {
                        TermKind::Inst { def, .. } => Some(def.clone()),
                        _ => None,
                    };
                    inner.push((x.clone(), def));
                    self.erasable(g, inner, body)
                }
            }
            _ => false,
        };
        inner.truncate(n);
        ok
    }

    /// (If)
    fn if_(
        &mut self,
        g: &Gamma,
        n: u32,
        (c, e1, e2): (&Atom, &Term, &Term),
        t: &Type,
        eps: &Row,
    ) -> R<Eff> {
        let mut both: BTreeSet<Id> = (*self.free(e1)).clone();
        both.extend(self.free(e2).iter().cloned());
        let mut out = Eff::default();
        self.split(g, &[atom_names(c), Rc::new(both)], 0, &mut |me, i, g| {
            if i == 0 {
                return me.atom_is(g, c, &BOOL);
            }
            // Both branches in the same Gamma2.
            out = Eff::default();
            for (j, b) in [e1, e2].into_iter().enumerate() {
                let nj = me.child(n, j);
                let eff = me.check(g, b, nj, t, eps)?;
                out = std::mem::take(&mut out).or(&eff);
            }
            Ok(())
        })?;
        Ok(out)
    }

    /// (Match), (MatchPair), (MatchLit)
    fn match_(
        &mut self,
        g: &Gamma,
        n: u32,
        scrut: &Atom,
        arms: &[Arm],
        t: &Type,
        eps: &Row,
    ) -> R<Eff> {
        let mut all = BTreeSet::new();
        for a in arms {
            let xs: Vec<&Id> = match &a.pat {
                CorePat::Con(_, xs) => xs.iter().collect(),
                CorePat::Pair(x, y) => vec![x, y],
                CorePat::Lit(_) | CorePat::Wild => vec![],
            };
            all.extend(self.free_under(&a.body, &xs).iter().cloned());
        }
        let mut binders: Vec<Vec<(Id, Type)>> = vec![];
        let mut out = Eff::default();
        self.split(g, &[atom_names(scrut), Rc::new(all)], 0, &mut |me, i, g| {
            if i == 0 {
                let t = me.atom(g, scrut)?;
                binders = me.patterns(bare(&t), arms)?;
                return Ok(());
            }
            // All arms in the same Gamma2, and each variable at the ceiling of its type.
            out = Eff::default();
            for (j, a) in arms.iter().enumerate() {
                let mut g = g.clone();
                let nj = me.child(n, j);
                for (x, u) in &binders[j] {
                    me.bind(&mut g, x, me.ceil(u), u.clone())?;
                }
                let eff = me.check(&g, &a.body, nj, t, eps)?;
                out = std::mem::take(&mut out).or(&eff);
            }
            Ok(())
        })?;
        Ok(out)
    }

    /// Which of the match rules applies to a scrutinee of type `t`, and what each arm binds.
    fn patterns(&self, t: &Type, arms: &[Arm]) -> R<Vec<Vec<(Id, Type)>>> {
        let distinct = |xs: &[&Id]| {
            for (i, x) in xs.iter().enumerate() {
                if !x.is_wildcard() && xs[..i].contains(x) {
                    return no("E-203", format!("{x} is bound twice in a pattern"));
                }
            }
            Ok(())
        };
        let other = || {
            no(
                "E-401",
                format!("a pattern that is not of type {}", show(t)),
            )
        };
        let mut out = vec![];
        match t {
            // (Match)
            Type::Data(d, targs) => {
                let Some(decl) = self.data(d) else {
                    return no("E-202", format!("type {d} is not declared"));
                };
                let tys = decl
                    .params
                    .iter()
                    .cloned()
                    .zip(targs.iter().cloned())
                    .collect();
                let s = Subst {
                    tys,
                    ..Subst::default()
                };
                for a in arms {
                    match &a.pat {
                        CorePat::Con(c, xs) => {
                            let Some((d2, ctor)) = self.ctor(c) else {
                                return no("E-202", format!("(Match) {c} is not declared"));
                            };
                            if d2.id != *d {
                                return other();
                            }
                            if ctor.fields.len() != xs.len() {
                                return no(
                                    "E-204",
                                    format!("(Match) wrong number of fields of {c}"),
                                );
                            }
                            distinct(&xs.iter().collect::<Vec<_>>())?;
                            let us = ctor.fields.iter().map(|u| s.ty(u));
                            out.push(xs.iter().cloned().zip(us).collect());
                        }
                        CorePat::Wild => out.push(vec![]),
                        CorePat::Pair(..) | CorePat::Lit(_) => return other(),
                    }
                }
                let covers = |c: &CtorDecl| {
                    arms.iter()
                        .any(|a| matches!(&a.pat, CorePat::Con(d, _) if *d == c.id))
                };
                let wild = arms.iter().any(|a| a.pat == CorePat::Wild);
                // The constructors of an abstract type are not known: only `_` covers it.
                if !wild && !decl.ctors.as_ref().is_some_and(|cs| cs.iter().all(covers)) {
                    return no(
                        "E-207",
                        format!("(Match) not every value of {d} has an arm"),
                    );
                }
            }
            // (MatchPair)
            Type::Pair(t1, t2) => match arms {
                [
                    Arm {
                        pat: CorePat::Pair(x, y),
                        ..
                    },
                ] => {
                    distinct(&[x, y])?;
                    out.push(vec![
                        (x.clone(), (**t1).clone()),
                        (y.clone(), (**t2).clone()),
                    ]);
                }
                [] => return no("E-207", "(MatchPair) without an arm"),
                _ => return other(),
            },
            // (MatchLit)
            Type::Base(_) => {
                for (i, a) in arms.iter().enumerate() {
                    match &a.pat {
                        CorePat::Lit(l) if lit_ty(l) != *t => return other(),
                        CorePat::Lit(_) => {}
                        CorePat::Wild if i + 1 == arms.len() => {}
                        CorePat::Wild => return no("E-207", "(MatchLit) an arm after `_`"),
                        CorePat::Con(..) | CorePat::Pair(..) => return other(),
                    }
                    out.push(vec![]);
                }
                if arms.last().is_none_or(|a| a.pat != CorePat::Wild) {
                    return no("E-207", "(MatchLit) the last arm is not `_`");
                }
            }
            _ => return no("E-401", format!("no match rule for the type {}", show(t))),
        }
        Ok(out)
    }

    /// (Handler)
    fn handler(
        &mut self,
        g: &Gamma,
        n: u32,
        effect: &Id,
        ret: &(Id, Arc<Term>),
        ops: &[OpClause],
        goal: &Type,
    ) -> R<()> {
        let Some(decl) = self.effect(effect) else {
            return no(
                "E-202",
                format!("(Handler) effect {effect} is not declared"),
            );
        };
        let Type::Hnd {
            effect: e2,
            arg: t,
            ret: t2,
            row: eps,
        } = bare(goal)
        else {
            return no(
                "E-401",
                format!("(Handler) a handler against {}", show(goal)),
            );
        };
        if e2 != effect {
            return no(
                "E-405",
                format!("(Handler) a handler for {effect}, not for {e2}"),
            );
        }
        let once = |o: &Id| ops.iter().filter(|c| c.op == *o).count() == 1;
        if ops.len() != decl.ops.len() || !decl.ops.iter().all(|o| once(&o.id)) {
            return no(
                "E-405",
                format!("(Handler) not one clause per operation of {effect}"),
            );
        }
        // w * Gamma
        let g = unscale(Mult::Many, g, Why::Captured);
        let mut gr = g.clone();
        let nr = self.child(n, 0);
        self.bind(&mut gr, &ret.0, self.ceil(t), (**t).clone())?;
        self.check(&gr, &ret.1, nr, t2, eps)?;
        let (kappa, km) = if decl.multishot {
            (Kappa::Many, Mult::Many)
        } else {
            (Kappa::One, Mult::One)
        };
        for (j, c) in ops.iter().enumerate() {
            let Some(o) = decl.ops.iter().find(|o| o.id == c.op) else {
                continue;
            };
            let mut gj = g.clone();
            let nj = self.child(n, j + 1);
            self.bind(&mut gj, &c.x, self.ceil(&o.arg), o.arg.clone())?;
            let (arg, ret) = (Arc::new(o.ret.clone()), t2.clone());
            self.bind(
                &mut gj,
                &c.k,
                km,
                Type::Cont {
                    kappa,
                    arg,
                    ret,
                    row: eps.clone(),
                },
            )?;
            self.check(&gj, &c.body, nj, t2, eps)?;
        }
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // Declarations and programs (C.1, C.8)

    fn program(&mut self) -> R<()> {
        let p = self.p;
        // (Hole) needs a Delta, which only a session has (E-106).
        for d in &p.defs {
            let mut todo: Vec<&Term> = vec![&d.body];
            while let Some(t) = todo.pop() {
                if let TermKind::Hole(h) = &t.kind {
                    return no("E-106", format!("hole ?{h} in {}", d.id));
                }
                todo.extend(children(t).into_iter().map(|c| &**c));
            }
        }
        own(p)?;
        // Names are unique per kind (A.2, E-203). A top-level name is that of a definition or of a
        // primitive (A.7, step 1), and `g(..)` in a predicate may be either.
        unique("type", p.datas.iter().map(|d| &d.id))?;
        let ctors = p.datas.iter().flat_map(|d| d.ctors.iter().flatten());
        unique("constructor", ctors.map(|c| &c.id))?;
        let primitive = [Id::new("IO"), Id::new("ST")];
        unique(
            "effect",
            primitive.iter().chain(p.effects.iter().map(|e| &e.label)),
        )?;
        for e in &p.effects {
            unique("operation", e.ops.iter().map(|o| &o.id))?;
        }
        unique("permission", p.permissions.iter())?;
        let prims = p.prims.iter().map(|d| &d.id);
        unique(
            "primitive or definition",
            prims.chain(p.defs.iter().map(|d| &d.id)),
        )?;
        for d in &p.datas {
            self.data_decl(d).map_err(|e| within(&d.id, e))?;
        }
        for e in &p.effects {
            self.scope(&[], &[])?;
            for o in &e.ops {
                let ok = self.wf(&vec![], &mut vec![], &o.arg);
                let ok = ok.and_then(|()| self.wf(&vec![], &mut vec![], &o.ret));
                ok.map_err(|r| within(&e.label, r))?;
            }
        }
        for d in &p.prims {
            self.scope(&d.ty_params, &d.row_params)
                .and_then(|()| self.signature(&d.params, &d.ret, &d.row))
                .map_err(|e| within(&d.id, e))?;
        }
        for d in &p.defs {
            self.scope(&d.ty_params, &d.row_params)
                .and_then(|()| self.signature(&d.params, &d.ret, &d.row))
                .map_err(|e| within(&d.id, e))?;
        }
        for d in &p.defs {
            self.def_body(d).map_err(|e| within(&d.id, e))?;
        }
        self.main()
    }

    /// Puts the parameters of a declaration in scope.
    fn scope(&mut self, tys: &[Id], rows: &[(Id, RowKind)]) -> R<()> {
        self.tyvars = tys.to_vec();
        self.kinds = rows.to_vec();
        unique(
            "type or row parameter",
            tys.iter().chain(rows.iter().map(|(r, _)| r)),
        )
    }

    fn data_decl(&mut self, d: &DataDecl) -> R<()> {
        self.scope(&d.params, &[])?;
        for t in d.ctors.iter().flatten().flat_map(|c| &c.fields) {
            self.wf(&vec![], &mut vec![], t)?;
            if !d.affine {
                self.copyable(t)?;
            }
        }
        Ok(())
    }

    /// A signature is well-formed as the function type is.
    fn signature(&self, params: &[Param], ret: &Type, row: &Row) -> R<()> {
        let (params, ret) = (params.to_vec(), Arc::new(ret.clone()));
        self.wf(
            &vec![],
            &mut vec![],
            &Type::Fun {
                params,
                ret,
                row: row.clone(),
            },
        )
    }

    /// (Def). `total` is believed.
    fn def_body(&mut self, d: &Def) -> R<()> {
        self.scope(&d.ty_params, &d.row_params)?;
        self.paths.clear();
        self.checked.clear();
        self.synthesised.clear();
        let mut g = vec![];
        for p in &d.params {
            if let Some(x) = &p.name {
                self.bind(&mut g, x, p.m, p.ty.clone())?;
            }
        }
        self.check(&g, &d.body, 0, &d.ret, &d.row).map(|_| ())
    }

    /// (Main). A `main` without capabilities has one parameter, of type Unit (A.2).
    fn main(&self) -> R<()> {
        let Some(d) = self.p.def("main") else {
            return no("E-209", "(Main) there is no main");
        };
        if !d.ty_params.is_empty() || !d.row_params.is_empty() {
            return no("E-209", "(Main) main is polymorphic");
        }
        if !matches!(
            &d.params[..],
            [Param {
                name,
                ty: Type::Base(BaseTy::Unit),
                ..
            }] if name.as_ref().is_none_or(Id::is_wildcard)
        ) {
            if d.params.is_empty() {
                return no("E-209", "(Main) an empty parameter list");
            }
            let mut seen = vec![];
            for p in &d.params {
                match &p.ty {
                    Type::Cap(c) if self.p.permissions.contains(c) && !seen.contains(&c) => {
                        seen.push(c);
                    }
                    t => return no("E-209", format!("(Main) a parameter of type {}", show(t))),
                }
            }
        }
        if d.ret != Type::UNIT {
            return no("E-209", format!("(Main) a result of type {}", show(&d.ret)));
        }
        // The primitive row, and the effects that the host handles (H.5).
        let host = self
            .p
            .effects
            .iter()
            .filter(|e| e.host)
            .map(|e| e.label.clone());
        let labels = [Id::new("IO"), Id::new("ST")]
            .into_iter()
            .chain(host)
            .collect();
        if !Eff::of(&d.row).within(&Row { labels, tail: None }) {
            return no("E-209", "(Main) the row of main is not within <IO, ST>");
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------
// Small things

fn lookup<'a>(g: &'a Gamma, x: &Id) -> Option<&'a Bind> {
    g.iter().rev().find(|b| b.name == *x)
}

/// A fault that another split of the context could repair.
fn usage(e: &Reject) -> bool {
    matches!(e.code, "E-301" | "E-305" | "E-307")
}

fn within(d: &Id, e: Reject) -> Reject {
    Reject {
        code: e.code,
        why: format!("{d}: {}", e.why),
    }
}

fn unique<'a>(what: &str, ids: impl Iterator<Item = &'a Id>) -> R<()> {
    let mut seen = BTreeSet::new();
    for x in ids {
        if !seen.insert(x) {
            return no("E-203", format!("{what} {x} is declared twice"));
        }
    }
    Ok(())
}

/// `Gamma |- a <: b`, or E-401.
fn subtype(a: &Type, b: &Type) -> R<()> {
    if sub(a, b) {
        return Ok(());
    }
    no(
        "E-401",
        format!("(Sub) {} is not a subtype of {}", show(a), show(b)),
    )
}

/// `G(g)`, the parameters of the scheme apart.
fn scheme(d: &Def) -> Type {
    Type::Fun {
        params: d.params.clone(),
        ret: Arc::new(d.ret.clone()),
        row: d.row.clone(),
    }
}

/// A pure function type for an operator, which uses each operand once (P.3).
fn fun(ps: &[&Type], ret: Type) -> Type {
    let param = |t: &&Type| Param {
        name: None,
        m: Mult::One,
        ty: (*t).clone(),
    };
    Type::Fun {
        params: ps.iter().map(param).collect(),
        ret: Arc::new(ret),
        row: Row::default(),
    }
}

/// No variable of the program, those that a type binds included, has a name that this checker makes.
fn own(p: &Program) -> R<()> {
    fn name(x: &Id) -> R<()> {
        if x.as_str().contains(MADE) {
            return no("E-203", "a variable has a name that the checker makes");
        }
        Ok(())
    }
    fn params(ps: &[Param]) -> R<()> {
        ps.iter().try_for_each(|p| {
            p.name.iter().try_for_each(name)?;
            ty(&p.ty)
        })
    }
    fn ty(t: &Type) -> R<()> {
        match t {
            Type::Base(_) | Type::Var(_) | Type::Cap(_) => Ok(()),
            Type::Fun {
                params: ps, ret, ..
            } => params(ps).and_then(|()| ty(ret)),
            Type::Pair(a, b) => ty(a).and_then(|()| ty(b)),
            Type::Data(_, ts) => ts.iter().try_for_each(ty),
            Type::Refined { x, base, .. } => name(x).and_then(|()| ty(base)),
            Type::RefCell(t) => ty(t),
            Type::Hnd { arg, ret, .. } | Type::Cont { arg, ret, .. } => {
                ty(arg).and_then(|()| ty(ret))
            }
        }
    }
    fn term(t: &Term) -> R<()> {
        match &t.kind {
            TermKind::Fn { params: ps, .. } => params(ps)?,
            TermKind::Let { x, ty: t, .. } => {
                name(x)?;
                t.iter().try_for_each(ty)?;
            }
            TermKind::Inst { tys, .. } | TermKind::Prim { tys, .. } => {
                tys.iter().try_for_each(ty)?
            }
            TermKind::Match { arms, .. } => arms.iter().try_for_each(|a| match &a.pat {
                CorePat::Con(_, xs) => xs.iter().try_for_each(name),
                CorePat::Pair(x, y) => name(x).and_then(|()| name(y)),
                CorePat::Lit(_) | CorePat::Wild => Ok(()),
            })?,
            TermKind::Handler { ret, ops, .. } => {
                name(&ret.0)?;
                ops.iter()
                    .try_for_each(|c| name(&c.x).and_then(|()| name(&c.k)))?;
            }
            _ => {}
        }
        children(t).into_iter().try_for_each(|c| term(c))
    }
    for c in p.datas.iter().flat_map(|d| d.ctors.iter().flatten()) {
        c.fields.iter().try_for_each(ty)?;
    }
    for o in p.effects.iter().flat_map(|e| &e.ops) {
        ty(&o.arg).and_then(|()| ty(&o.ret))?;
    }
    for d in &p.prims {
        params(&d.params).and_then(|()| ty(&d.ret))?;
    }
    for d in &p.defs {
        params(&d.params).and_then(|()| ty(&d.ret))?;
        term(&d.body).map_err(|e| within(&d.id, e))?;
    }
    Ok(())
}

/// `[at_1..at_i / x_1..x_i]`
fn earlier(params: &[Param], args: &[Atom], i: usize) -> Subst {
    let one = |(p, a): (&Param, &Atom)| Some((named(p)?.clone(), at_pt(a)));
    let vars = params.iter().zip(args).take(i).filter_map(one).collect();
    Subst {
        vars,
        ..Subst::default()
    }
}

/// `s[at/x] ! eps`
fn result(fty: &Type, args: &[Atom]) -> (Type, Eff) {
    match fty {
        Type::Fun { params, ret, row } => (earlier(params, args, args.len()).ty(ret), Eff::of(row)),
        _ => (Type::UNIT, Eff::default()),
    }
}

/// The type variable `a` occurs in `t`.
fn has_var(t: &Type, a: &Id) -> bool {
    match t {
        Type::Var(b) => a == b,
        Type::Base(_) | Type::Cap(_) => false,
        Type::Fun { params, ret, .. } => {
            params.iter().any(|p| has_var(&p.ty, a)) || has_var(ret, a)
        }
        Type::Pair(s, t) => has_var(s, a) || has_var(t, a),
        Type::Data(_, ts) => ts.iter().any(|t| has_var(t, a)),
        Type::Refined { base, .. } => has_var(base, a),
        Type::RefCell(t) => has_var(t, a),
        Type::Hnd { arg, ret, .. } | Type::Cont { arg, ret, .. } => {
            has_var(arg, a) || has_var(ret, a)
        }
    }
}

/// C.1: the parameters of each datatype whose arguments must be refinable. The least solution: one is
/// asked for only if some field asks for it.
fn refinable_arguments(p: &Program) -> HashMap<Id, Vec<bool>> {
    type Asked = HashMap<Id, Vec<bool>>;
    fn asks(t: &Type, a: &Id, known: &Asked) -> bool {
        match t {
            Type::Base(_) | Type::Cap(_) | Type::Var(_) => false,
            // In a type that is refined.
            Type::Refined { base, .. } => has_var(base, a),
            // In the type of a variable that a predicate mentions.
            Type::Fun { params, ret, .. } => {
                let later = |i: usize, x: &Id| {
                    let (params, row) = (params[i + 1..].to_vec(), Row::default());
                    ty_mentions(
                        &Type::Fun {
                            params,
                            ret: ret.clone(),
                            row,
                        },
                        x,
                    )
                };
                let named = |(i, p): (usize, &Param)| {
                    has_var(&p.ty, a) && p.name.as_ref().is_some_and(|x| later(i, x))
                };
                params.iter().enumerate().any(named)
                    || params.iter().any(|p| asks(&p.ty, a, known))
                    || asks(ret, a, known)
            }
            // In what a datatype application asks this of.
            Type::Data(d, ts) => {
                let asked = |i: usize| known.get(d).and_then(|v| v.get(i)) == Some(&true);
                ts.iter()
                    .enumerate()
                    .any(|(i, t)| (asked(i) && has_var(t, a)) || asks(t, a, known))
            }
            Type::Pair(s, t) => asks(s, a, known) || asks(t, a, known),
            Type::RefCell(t) => asks(t, a, known),
            Type::Hnd { arg, ret, .. } | Type::Cont { arg, ret, .. } => {
                asks(arg, a, known) || asks(ret, a, known)
            }
        }
    }
    let mut known: Asked = p
        .datas
        .iter()
        .map(|d| (d.id.clone(), vec![false; d.params.len()]))
        .collect();
    loop {
        let one = |d: &DataDecl| {
            let fields = d.ctors.iter().flatten().flat_map(|c| &c.fields);
            let of = |a: &Id| fields.clone().any(|t| asks(t, a, &known));
            (d.id.clone(), d.params.iter().map(of).collect())
        };
        let next: Asked = p.datas.iter().map(one).collect();
        if next == known {
            return known;
        }
        known = next;
    }
}

/// Some type written in the program has a refinement `{v: t | v = q}` in an invariant position, the only
/// place where the type of (Exact) can be told from the others when no obligation is generated.
fn exact_matters(p: &Program) -> bool {
    fn ty(t: &Type, inv: bool) -> bool {
        match t {
            Type::Base(_) | Type::Var(_) | Type::Cap(_) => false,
            Type::Fun { params, ret, .. } => params.iter().any(|p| ty(&p.ty, inv)) || ty(ret, inv),
            Type::Pair(a, b) => ty(a, inv) || ty(b, inv),
            Type::Data(_, ts) => ts.iter().any(|t| ty(t, true)),
            Type::Refined { base, pred, .. } => {
                (inv && matches!(pred, Pred::Cmp(BinOp::Eq, ..))) || ty(base, inv)
            }
            Type::RefCell(t) => ty(t, true),
            Type::Hnd { arg, ret, .. } | Type::Cont { arg, ret, .. } => {
                ty(arg, true) || ty(ret, true)
            }
        }
    }
    fn term(t: &Term) -> bool {
        let here = match &t.kind {
            TermKind::Fn { params, .. } => params.iter().any(|p| ty(&p.ty, false)),
            TermKind::Let { ty: Some(t), .. } => ty(t, false),
            TermKind::Inst { tys, .. } | TermKind::Prim { tys, .. } => {
                tys.iter().any(|t| ty(t, true))
            }
            _ => false,
        };
        here || children(t).into_iter().any(|c| term(c))
    }
    let sig = |ps: &[Param], r: &Type| ps.iter().any(|p| ty(&p.ty, false)) || ty(r, false);
    p.datas
        .iter()
        .flat_map(|d| d.ctors.iter().flatten())
        .any(|c| c.fields.iter().any(|t| ty(t, true)))
        || p.effects
            .iter()
            .flat_map(|e| &e.ops)
            .any(|o| ty(&o.arg, true) || ty(&o.ret, true))
        || p.prims.iter().any(|d| sig(&d.params, &d.ret))
        || p.defs
            .iter()
            .any(|d| sig(&d.params, &d.ret) || term(&d.body))
}
