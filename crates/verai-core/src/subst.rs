//! Substitution in types, rows and predicates, and equality of types up to the names of bound
//! variables (H.1, C.6).
//!
//! A type binds variables in two places: a refinement binds the variable it refines, and a function
//! type binds its parameters in the later parameters and in the result. What is put in place of a
//! variable may mention the variables of the place that uses the type, so a binder with one of those
//! names is renamed first.

use crate::{Atom, Id, PTerm, Param, Pred, Row, Type};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// A simultaneous substitution of terms for variables, types for type variables and rows for row
/// variables.
#[derive(Clone, Debug, Default)]
pub struct Subst {
    terms: HashMap<Id, PTerm>,
    tys: HashMap<Id, Type>,
    rows: HashMap<Id, Row>,
    /// The variables free in what is put in.
    avoid: HashSet<Id>,
}

impl Subst {
    /// The substitution that changes nothing.
    pub fn new() -> Subst {
        Subst::default()
    }

    /// Puts the atom `at` in place of the variable `x`.
    pub fn atom(&mut self, x: &Id, at: &Atom) {
        let t = match at {
            Atom::Var(y) | Atom::Global(y) => PTerm::Var(y.clone()),
            Atom::Lit(l) => PTerm::Lit(l.clone()),
        };
        self.term(x, t);
    }

    /// Puts the term `t` in place of the variable `x`.
    pub fn term(&mut self, x: &Id, t: PTerm) {
        free_in_term(&t, &mut Vec::new(), &mut self.avoid);
        self.terms.insert(x.clone(), t);
    }

    /// Puts the type `t` in place of the type variable `a`.
    pub fn ty_var(&mut self, a: &Id, t: Type) {
        self.avoid.extend(t.free_vars());
        self.tys.insert(a.clone(), t);
    }

    /// Puts the row `r` in place of the row variable `v`.
    pub fn row_var(&mut self, v: &Id, r: Row) {
        self.rows.insert(v.clone(), r);
    }

    fn is_identity(&self) -> bool {
        self.terms.is_empty() && self.tys.is_empty() && self.rows.is_empty()
    }

    /// The substitution to use under the binder `x`, and the name that the binder takes. `free` gives
    /// the variables free in what `x` binds in.
    fn under(&self, x: &Id, free: impl FnOnce() -> HashSet<Id>) -> (Id, Cow<'_, Subst>) {
        if self.avoid.contains(x) {
            let free = free();
            let mut n = 1;
            let new = loop {
                let y = Id::new(&format!("{x}$r{n}"));
                if !self.avoid.contains(&y) && !free.contains(&y) {
                    break y;
                }
                n += 1;
            };
            let mut s = self.clone();
            s.term(x, PTerm::Var(new.clone()));
            (new, Cow::Owned(s))
        } else if self.terms.contains_key(x) {
            let mut s = self.clone();
            s.terms.remove(x);
            (x.clone(), Cow::Owned(s))
        } else {
            (x.clone(), Cow::Borrowed(self))
        }
    }

    /// Applied to a row.
    pub fn row(&self, r: &Row) -> Row {
        let mut out = r.clone();
        if let Some(by) = r.tail.as_ref().and_then(|v| self.rows.get(v)) {
            out.labels.extend(by.labels.iter().cloned());
            out.tail = by.tail.clone();
        }
        out
    }

    /// Applied to a type.
    pub fn ty(&self, t: &Type) -> Type {
        if self.is_identity() {
            return t.clone();
        }
        let sub = |t: &Type| Arc::new(self.ty(t));
        match t {
            Type::Base(_) | Type::Cap(_) => t.clone(),
            Type::Var(a) => self.tys.get(a).cloned().unwrap_or_else(|| t.clone()),
            Type::Fun { params, ret, row } => self.fun(params, ret, row),
            Type::Pair(a, b) => Type::Pair(sub(a), sub(b)),
            Type::Data(d, args) => Type::Data(d.clone(), args.iter().map(|t| self.ty(t)).collect()),
            Type::Refined { x, base, pred } => {
                let base = sub(base);
                let (x, s) = self.under(x, || {
                    let mut out = HashSet::new();
                    free_in_pred(pred, &mut Vec::new(), &mut out);
                    out
                });
                let pred = s.pred(pred);
                Type::Refined { x, base, pred }
            }
            Type::RefCell(t) => Type::RefCell(sub(t)),
            Type::Hnd {
                effect,
                arg,
                ret,
                row,
            } => Type::Hnd {
                effect: effect.clone(),
                arg: sub(arg),
                ret: sub(ret),
                row: self.row(row),
            },
            Type::Cont {
                kappa,
                arg,
                ret,
                row,
            } => Type::Cont {
                kappa: *kappa,
                arg: sub(arg),
                ret: sub(ret),
                row: self.row(row),
            },
        }
    }

    fn fun(&self, params: &[Param], ret: &Type, row: &Row) -> Type {
        let mut s = Cow::Borrowed(self);
        let mut out = Vec::new();
        for (i, p) in params.iter().enumerate() {
            let ty = s.ty(&p.ty);
            let mut name = p.name.clone();
            if let Some(x) = &p.name {
                let (new, under) = s.under(x, || fun_free(&params[i + 1..], ret));
                name = Some(new);
                if let Cow::Owned(under) = under {
                    s = Cow::Owned(under);
                }
            }
            out.push(Param { name, m: p.m, ty });
        }
        Type::Fun {
            params: out,
            ret: Arc::new(s.ty(ret)),
            row: self.row(row),
        }
    }

    /// Applied to a predicate.
    pub fn pred(&self, p: &Pred) -> Pred {
        let sub = |p: &Pred| Box::new(self.pred(p));
        match p {
            Pred::Cmp(op, a, b) => Pred::Cmp(*op, self.pterm(a), self.pterm(b)),
            Pred::Term(t) => Pred::Term(self.pterm(t)),
            Pred::And(a, b) => Pred::And(sub(a), sub(b)),
            Pred::Or(a, b) => Pred::Or(sub(a), sub(b)),
            Pred::Not(a) => Pred::Not(sub(a)),
            Pred::Implies(a, b) => Pred::Implies(sub(a), sub(b)),
        }
    }

    /// Applied to a predicate term.
    pub fn pterm(&self, t: &PTerm) -> PTerm {
        let sub = |t: &PTerm| Box::new(self.pterm(t));
        let all = |ts: &[PTerm]| ts.iter().map(|t| self.pterm(t)).collect();
        match t {
            PTerm::Var(x) => self.terms.get(x).cloned().unwrap_or_else(|| t.clone()),
            PTerm::Lit(_) => t.clone(),
            PTerm::Bin(op, a, b) => PTerm::Bin(*op, sub(a), sub(b)),
            PTerm::Neg(a) => PTerm::Neg(sub(a)),
            PTerm::Con(c, ts) => PTerm::Con(c.clone(), all(ts)),
            PTerm::Pair(a, b) => PTerm::Pair(sub(a), sub(b)),
            PTerm::Call(f, ts) => PTerm::Call(f.clone(), all(ts)),
            PTerm::If(c, a, b) => PTerm::If(Box::new(self.pred(c)), sub(a), sub(b)),
        }
    }
}

// ---- free variables -------------------------------------------------------------------------------

fn free_in_term(t: &PTerm, bound: &mut Vec<Id>, out: &mut HashSet<Id>) {
    match t {
        PTerm::Var(x) => {
            if !bound.contains(x) {
                out.insert(x.clone());
            }
        }
        PTerm::Lit(_) => {}
        PTerm::Bin(_, a, b) | PTerm::Pair(a, b) => {
            free_in_term(a, bound, out);
            free_in_term(b, bound, out);
        }
        PTerm::Neg(a) => free_in_term(a, bound, out),
        PTerm::Con(_, ts) | PTerm::Call(_, ts) => {
            ts.iter().for_each(|t| free_in_term(t, bound, out));
        }
        PTerm::If(c, a, b) => {
            free_in_pred(c, bound, out);
            free_in_term(a, bound, out);
            free_in_term(b, bound, out);
        }
    }
}

fn free_in_pred(p: &Pred, bound: &mut Vec<Id>, out: &mut HashSet<Id>) {
    match p {
        Pred::Cmp(_, a, b) => {
            free_in_term(a, bound, out);
            free_in_term(b, bound, out);
        }
        Pred::Term(t) => free_in_term(t, bound, out),
        Pred::And(a, b) | Pred::Or(a, b) | Pred::Implies(a, b) => {
            free_in_pred(a, bound, out);
            free_in_pred(b, bound, out);
        }
        Pred::Not(a) => free_in_pred(a, bound, out),
    }
}

fn free_in_fun(params: &[Param], ret: &Type, bound: &mut Vec<Id>, out: &mut HashSet<Id>) {
    let depth = bound.len();
    for p in params {
        free_in_ty(&p.ty, bound, out);
        bound.extend(p.name.clone());
    }
    free_in_ty(ret, bound, out);
    bound.truncate(depth);
}

fn fun_free(params: &[Param], ret: &Type) -> HashSet<Id> {
    let mut out = HashSet::new();
    free_in_fun(params, ret, &mut Vec::new(), &mut out);
    out
}

fn free_in_ty(t: &Type, bound: &mut Vec<Id>, out: &mut HashSet<Id>) {
    match t {
        Type::Base(_) | Type::Cap(_) | Type::Var(_) => {}
        Type::Fun { params, ret, .. } => free_in_fun(params, ret, bound, out),
        Type::Pair(a, b) => {
            free_in_ty(a, bound, out);
            free_in_ty(b, bound, out);
        }
        Type::Data(_, args) => args.iter().for_each(|t| free_in_ty(t, bound, out)),
        Type::Refined { x, base, pred } => {
            free_in_ty(base, bound, out);
            bound.push(x.clone());
            free_in_pred(pred, bound, out);
            bound.pop();
        }
        Type::RefCell(t) => free_in_ty(t, bound, out),
        Type::Hnd { arg, ret, .. } | Type::Cont { arg, ret, .. } => {
            free_in_ty(arg, bound, out);
            free_in_ty(ret, bound, out);
        }
    }
}

impl Type {
    /// The variables that the predicates of the type mention and the type does not bind.
    pub fn free_vars(&self) -> HashSet<Id> {
        let mut out = HashSet::new();
        free_in_ty(self, &mut Vec::new(), &mut out);
        out
    }

    /// The type without the refinements around it: `t` for `{x: {y: t | phi} | psi}` (R-Elim).
    pub fn unrefined(&self) -> &Type {
        let mut t = self;
        while let Type::Refined { base, .. } = t {
            t = base;
        }
        t
    }

    /// Equal up to the names of bound variables, the order of distinct labels in a row (B.5), and
    /// refinements by `true`: what C.6 asks of a type in an invariant position.
    pub fn same(&self, other: &Type) -> bool {
        same_ty(self, other, &mut Vec::new())
    }
}

impl Pred {
    /// True for the predicate written `true`.
    pub fn is_true(&self) -> bool {
        matches!(self, Pred::Term(PTerm::Lit(crate::Lit::Bool(true))))
    }
}

impl Row {
    /// Equal up to the order of distinct labels (B.5). Repeated labels are equal, so how many there
    /// are of each is all that counts.
    pub fn same(&self, other: &Row) -> bool {
        let sorted = |r: &Row| {
            let mut ls = r.labels.clone();
            ls.sort();
            ls
        };
        self.tail == other.tail && sorted(self) == sorted(other)
    }
}

// ---- equality up to bound names -------------------------------------------------------------------

/// The binders passed so far, on each side, innermost last. A parameter without a name is `None`, and
/// nothing refers to it: any name in its place would be one that a type can bind.
type Names = Vec<(Option<Id>, Option<Id>)>;

fn same_var(x: &Id, y: &Id, names: &Names) -> bool {
    let is = |a: &Option<Id>, x: &Id| a.as_ref() == Some(x);
    let bound = names.iter().rev().find(|(a, b)| is(a, x) || is(b, y));
    match bound {
        Some((a, b)) => is(a, x) && is(b, y),
        None => x == y,
    }
}

/// `t` without outer refinements by `true`.
fn skip_true(mut t: &Type) -> &Type {
    while let Type::Refined { base, pred, .. } = t
        && pred.is_true()
    {
        t = base;
    }
    t
}

fn same_ty(a: &Type, b: &Type, names: &mut Names) -> bool {
    match (skip_true(a), skip_true(b)) {
        (Type::Base(a), Type::Base(b)) => a == b,
        (Type::Var(a), Type::Var(b)) | (Type::Cap(a), Type::Cap(b)) => a == b,
        (Type::Pair(a1, b1), Type::Pair(a2, b2)) => {
            same_ty(a1, a2, names) && same_ty(b1, b2, names)
        }
        (Type::Data(d1, a1), Type::Data(d2, a2)) => {
            d1 == d2 && a1.len() == a2.len() && a1.iter().zip(a2).all(|(a, b)| same_ty(a, b, names))
        }
        (Type::RefCell(a), Type::RefCell(b)) => same_ty(a, b, names),
        (
            Type::Refined {
                x: x1,
                base: b1,
                pred: p1,
            },
            Type::Refined {
                x: x2,
                base: b2,
                pred: p2,
            },
        ) => {
            if !same_ty(b1, b2, names) {
                return false;
            }
            names.push((Some(x1.clone()), Some(x2.clone())));
            let same = same_pred(p1, p2, names);
            names.pop();
            same
        }
        (
            Type::Fun {
                params: p1,
                ret: r1,
                row: e1,
            },
            Type::Fun {
                params: p2,
                ret: r2,
                row: e2,
            },
        ) => {
            let depth = names.len();
            let mut same = p1.len() == p2.len() && e1.same(e2);
            for (a, b) in p1.iter().zip(p2) {
                same = same && a.m == b.m && same_ty(&a.ty, &b.ty, names);
                names.push((a.name.clone(), b.name.clone()));
            }
            same = same && same_ty(r1, r2, names);
            names.truncate(depth);
            same
        }
        (
            Type::Hnd {
                effect: l1,
                arg: a1,
                ret: r1,
                row: e1,
            },
            Type::Hnd {
                effect: l2,
                arg: a2,
                ret: r2,
                row: e2,
            },
        ) => l1 == l2 && e1.same(e2) && same_ty(a1, a2, names) && same_ty(r1, r2, names),
        (
            Type::Cont {
                kappa: k1,
                arg: a1,
                ret: r1,
                row: e1,
            },
            Type::Cont {
                kappa: k2,
                arg: a2,
                ret: r2,
                row: e2,
            },
        ) => k1 == k2 && e1.same(e2) && same_ty(a1, a2, names) && same_ty(r1, r2, names),
        _ => false,
    }
}

fn same_pred(p: &Pred, q: &Pred, names: &Names) -> bool {
    match (p, q) {
        (Pred::Cmp(o1, a1, b1), Pred::Cmp(o2, a2, b2)) => {
            o1 == o2 && same_term(a1, a2, names) && same_term(b1, b2, names)
        }
        (Pred::Term(a), Pred::Term(b)) => same_term(a, b, names),
        (Pred::And(a1, b1), Pred::And(a2, b2))
        | (Pred::Or(a1, b1), Pred::Or(a2, b2))
        | (Pred::Implies(a1, b1), Pred::Implies(a2, b2)) => {
            same_pred(a1, a2, names) && same_pred(b1, b2, names)
        }
        (Pred::Not(a), Pred::Not(b)) => same_pred(a, b, names),
        _ => false,
    }
}

fn same_term(a: &PTerm, b: &PTerm, names: &Names) -> bool {
    let all = |ts: &[PTerm], us: &[PTerm]| {
        ts.len() == us.len() && ts.iter().zip(us).all(|(t, u)| same_term(t, u, names))
    };
    match (a, b) {
        (PTerm::Var(x), PTerm::Var(y)) => same_var(x, y, names),
        (PTerm::Lit(a), PTerm::Lit(b)) => a == b,
        (PTerm::Bin(o1, a1, b1), PTerm::Bin(o2, a2, b2)) => {
            o1 == o2 && same_term(a1, a2, names) && same_term(b1, b2, names)
        }
        (PTerm::Neg(a), PTerm::Neg(b)) => same_term(a, b, names),
        (PTerm::Con(c, ts), PTerm::Con(d, us)) | (PTerm::Call(c, ts), PTerm::Call(d, us)) => {
            c == d && all(ts, us)
        }
        (PTerm::Pair(a1, b1), PTerm::Pair(a2, b2)) => {
            same_term(a1, a2, names) && same_term(b1, b2, names)
        }
        (PTerm::If(c1, a1, b1), PTerm::If(c2, a2, b2)) => {
            same_pred(c1, c2, names) && same_term(a1, a2, names) && same_term(b1, b2, names)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Lit, Mult};
    use verai_syntax::ast::{BaseTy, BinOp};

    const INT: Type = Type::Base(BaseTy::Int);

    fn v(x: &str) -> PTerm {
        PTerm::Var(Id::new(x))
    }

    /// `{x: Int | x > y}`
    fn above(x: &str, y: PTerm) -> Type {
        Type::Refined {
            x: Id::new(x),
            base: Arc::new(INT),
            pred: Pred::Cmp(BinOp::Gt, v(x), y),
        }
    }

    fn list(t: Type) -> Type {
        Type::Data(Id::new("List"), vec![t])
    }

    fn fun(x: &str, t: Type, ret: Type) -> Type {
        Type::Fun {
            params: vec![Param {
                name: Some(Id::new(x)),
                m: Mult::Many,
                ty: t,
            }],
            ret: Arc::new(ret),
            row: Row::default(),
        }
    }

    #[test]
    fn a_substitution_does_not_capture() {
        // `{v: Int | v > x}` with the variable `v` of the caller in place of `x`.
        let mut s = Subst::new();
        s.atom(&Id::new("x"), &Atom::Var(Id::new("v")));
        let got = s.ty(&above("v", v("x")));
        assert!(got.same(&above("z", v("v"))), "{got:?}");
        assert!(!got.same(&above("v", v("v"))));

        // The same with a type argument under a parameter of a function type.
        let mut s = Subst::new();
        s.ty_var(&Id::new("a"), above("v", v("x")));
        let got = s.ty(&fun("x", INT, Type::Var(Id::new("a"))));
        assert!(got.same(&fun("z", INT, above("v", v("x")))), "{got:?}");
        assert!(!got.same(&fun("x", INT, above("v", v("x")))));
    }

    #[test]
    fn a_binder_hides_the_variable_that_is_replaced() {
        let mut s = Subst::new();
        s.atom(&Id::new("x"), &Atom::Lit(Lit::Int(3.into())));
        let t = fun("x", above("v", v("x")), above("v", v("x")));
        let want = fun(
            "x",
            above("v", PTerm::Lit(Lit::Int(3.into()))),
            above("v", v("x")),
        );
        assert_eq!(s.ty(&t), want);
    }

    #[test]
    fn a_new_name_is_not_one_that_the_type_already_uses() {
        let mut s = Subst::new();
        s.atom(&Id::new("x"), &Atom::Var(Id::new("v")));
        // `{v: Int | v > (x, v$r1)}`
        let t = above("v", PTerm::Pair(Box::new(v("x")), Box::new(v("v$r1"))));
        let want = above("z", PTerm::Pair(Box::new(v("v")), Box::new(v("v$r1"))));
        assert!(s.ty(&t).same(&want));
    }

    #[test]
    fn types_are_equal_up_to_bound_names_and_true() {
        let zero = || PTerm::Lit(Lit::Int(0.into()));
        assert!(list(above("v", zero())).same(&list(above("w", zero()))));
        assert!(!list(above("v", zero())).same(&list(INT)));
        assert!(!above("v", v("y")).same(&above("v", v("z"))));
        // The bound `y` on one side is not the free `y` of the other.
        assert!(!above("y", v("y")).same(&above("v", v("y"))));
        let any = Type::Refined {
            x: Id::new("v"),
            base: Arc::new(INT),
            pred: Pred::Term(PTerm::Lit(Lit::Bool(true))),
        };
        assert!(list(any.clone()).same(&list(INT)) && INT.same(&any));
        let row = |ls: &[&str]| Row {
            labels: ls.iter().map(|l| Id::new(l)).collect(),
            tail: None,
        };
        assert!(row(&["A", "B", "A"]).same(&row(&["B", "A", "A"])));
        assert!(!row(&["A", "B", "A"]).same(&row(&["B", "B", "A"])));
    }

    /// S-33: every pair of types `(p: Int, q: Int) -> (r: Int) -> {b: Int | b > y}`, where each name is one of
    /// three, or there is none. They are the same exactly when `b` and `y` mean the same binder in both, or
    /// the same free variable: that is found here from their places alone.
    #[test]
    fn types_are_the_same_when_their_names_mean_the_same() {
        let names = [None, Some("x"), Some("$"), Some("_ 1")];
        let int = Type::Base(verai_syntax::ast::BaseTy::Int);
        let fun = |ps: &[Option<&str>], ret: Type| Type::Fun {
            params: ps
                .iter()
                .map(|x| Param {
                    name: x.map(Id::new),
                    m: crate::Mult::Many,
                    ty: int.clone(),
                })
                .collect(),
            ret: Arc::new(ret),
            row: Row::default(),
        };
        let mut all = Vec::new();
        for p in names {
            for q in names {
                for r in names {
                    for b in names.into_iter().flatten() {
                        for y in names.into_iter().flatten() {
                            let var = |x| PTerm::Var(Id::new(x));
                            let pred = Pred::Cmp(verai_syntax::ast::BinOp::Gt, var(b), var(y));
                            let ret = Type::Refined {
                                x: Id::new(b),
                                base: Arc::new(int.clone()),
                                pred,
                            };
                            // The place of the innermost binder of that name, or the name.
                            let place = [p, q, r, Some(b)].iter().rposition(|x| *x == Some(y));
                            let means = place.ok_or(y);
                            all.push((fun(&[p, q], fun(&[r], ret)), means));
                        }
                    }
                }
            }
        }
        let mut same = 0;
        for (a, x) in &all {
            for (b, y) in &all {
                assert_eq!(a.same(b), x == y, "{a:?}\n{b:?}");
                same += usize::from(x == y);
            }
        }
        assert!(same > 10_000 && all.len() == 576, "{same}");
    }
}
