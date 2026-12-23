//! The types that elaboration infers (A.7, steps 4 and 6): unknown types and rows, subtyping that
//! finds them, and record types.
//!
//! An unknown type is a type variable whose name begins with `?`, and an unknown row is a row variable
//! of that kind (verai-types, `rows`): no source name begins so. What is found here has no authority:
//! the core checker checks the result again (H.4).
//!
//! The core has no record types, so inside the elaborator the type `{x: Int, y: Str}` is the datatype
//! named `{x,y}` with the arguments `Int` and `Str`. [`plain`] turns it into the pairs that it denotes
//! (A.3) in everything that leaves this crate.

use crate::{Elab, MAX_TYPE_NODES};
use std::borrow::Cow;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use verai_core::{Atom, Id, Lit, Mult, Param, Row, RowKind, Subst, Type, print};
use verai_syntax::ast::BaseTy;
use verai_syntax::{Code, Diag, Span};
use verai_types::rows::{self, RowSubst, row_leq, row_unify};
use verai_types::{Scheme, widened};

pub(crate) const INT: Type = Type::Base(BaseTy::Int);
pub(crate) const BOOL: Type = Type::Base(BaseTy::Bool);
pub(crate) const STR: Type = Type::Base(BaseTy::Str);

/// The type of what was reported: it fits everywhere, so that one error is reported once.
pub(crate) fn unknown() -> Type {
    Type::Var(Id::new("?!"))
}

pub(crate) fn is_error(t: &Type) -> bool {
    matches!(t, Type::Var(a) if a.as_str() == "?!")
}

/// Why there is an unknown type, which decides what is reported if it stays unknown.
#[derive(Clone, Debug)]
pub(crate) enum Origin {
    /// An argument of the polymorphic name (E-406).
    Name(String),
    /// An argument of the type of a constructor (E-205).
    Ctor(String),
    /// The type of a hole, which its session reports.
    Hole,
}

/// The unknowns of one definition.
pub(crate) struct Solver {
    /// What each unknown that was found stands for.
    known: HashMap<Id, Type>,
    /// How many nodes a type may have. After one that had more, which is reported, the program is not
    /// accepted, and no other is worth the time.
    limit: Cell<usize>,
    /// A type was larger than that, and stands for an unknown one since then.
    huge: Cell<bool>,
    metas: Vec<(Id, Span, Origin)>,
    row_metas: Vec<(Id, Span, String)>,
    pub(crate) rows: RowSubst,
    /// Why the last comparison failed, when it was a row with an unknown.
    row_error: Option<Diag>,
    names: usize,
}

impl Solver {
    pub(crate) fn new(multishot: std::collections::HashSet<Id>, fixed: &[(Id, RowKind)]) -> Solver {
        Solver {
            known: HashMap::new(),
            limit: Cell::new(MAX_TYPE_NODES),
            huge: Cell::new(false),
            metas: Vec::new(),
            row_metas: Vec::new(),
            rows: RowSubst::new(multishot, fixed),
            row_error: None,
            names: 0,
        }
    }

    pub(crate) fn fresh(&mut self, at: Span, origin: Origin) -> Type {
        let a = Id::new(&format!("?{}", self.metas.len() + 1));
        self.metas.push((a.clone(), at, origin));
        Type::Var(a)
    }

    pub(crate) fn is_open(&self, t: &Type) -> bool {
        matches!(t, Type::Var(a) if a.as_str().starts_with('?') && !self.known.contains_key(a))
            && !is_error(t)
    }

    /// True, and noted for [`Solver::was_huge`], if `t` has too many nodes once its unknowns are
    /// replaced. It is asked before anything goes through the whole type.
    pub(crate) fn is_huge(&self, t: &Type) -> bool {
        let mut nodes = 0;
        let mut todo = vec![t];
        while let Some(t) = todo.pop() {
            nodes += 1;
            if nodes > self.limit.get() {
                self.huge.set(true);
                self.limit.set(1000);
                return true;
            }
            match t {
                Type::Var(a) => todo.extend(self.known.get(a)),
                Type::Base(_) | Type::Cap(_) => {}
                Type::Fun { params, ret, .. } => {
                    todo.extend(params.iter().map(|p| &p.ty));
                    todo.push(ret);
                }
                Type::Data(_, args) => todo.extend(args),
                Type::Refined { base: t, .. } | Type::RefCell(t) => todo.push(t),
                Type::Pair(a, b)
                | Type::Hnd { arg: a, ret: b, .. }
                | Type::Cont { arg: a, ret: b, .. } => todo.extend([&**a, &**b]),
            }
        }
        false
    }

    /// True once after some type was too large.
    pub(crate) fn was_huge(&self) -> bool {
        self.huge.replace(false)
    }

    /// `t` with what is known about its unknowns.
    pub(crate) fn apply(&self, t: &Type) -> Type {
        if self.is_huge(t) {
            return unknown();
        }
        if !has_unknown(t) {
            return t.clone();
        }
        let mut t = self.solution(t, &mut HashMap::new());
        apply_rows(&mut t, &self.rows);
        t
    }

    /// `t` with the types that were found, `done` having those that were asked for already: an unknown
    /// can stand for a type that mentions another one, twice.
    fn solution(&self, t: &Type, done: &mut HashMap<Id, Type>) -> Type {
        let mut found = Vec::new();
        each_unknown(t, &mut |a| {
            if self.known.contains_key(a) && !found.contains(a) {
                found.push(a.clone());
            }
        });
        if found.is_empty() {
            return t.clone();
        }
        let mut s = Subst::new();
        for a in found {
            if !done.contains_key(&a)
                && let Some(t) = self.known.get(&a)
            {
                let t = self.solution(t, done);
                done.insert(a.clone(), t);
            }
            if let Some(t) = done.get(&a) {
                s.ty_var(&a, t.clone());
            }
        }
        s.ty(t)
    }

    fn head<'t>(&self, t: &'t Type) -> Cow<'t, Type> {
        match t {
            Type::Var(a) if self.known.contains_key(a) => Cow::Owned(self.apply(t)),
            _ => Cow::Borrowed(t),
        }
    }

    /// `a := t`. False if `t` contains `a`, or a parameter of a function type being compared.
    fn bind(&mut self, a: &Id, t: Type) -> bool {
        if t == Type::Var(a.clone()) {
            return true;
        }
        let local = |x: &Id| x.as_str().starts_with("parameter ");
        if mentions_unknown(&t, &|b| a == b) || t.free_vars().iter().any(local) {
            return false;
        }
        self.known.insert(a.clone(), t);
        true
    }

    /// A name for the parameters of two function types that are compared, or for the variables of two
    /// refinements.
    fn common(&mut self) -> Atom {
        self.names += 1;
        Atom::Var(Id::new(&format!("parameter {}", self.names)))
    }

    fn row_result(&mut self, r: Result<(), Diag>) -> bool {
        match r {
            Ok(()) => true,
            Err(d) => {
                self.row_error = Some(d);
                false
            }
        }
    }

    /// `a <: b` (C.6), finding what is unknown in both. An unknown that is above a type takes it
    /// without its refinements (D-022).
    pub(crate) fn sub(&mut self, a: &Type, b: &Type) -> bool {
        let (a, b) = (self.head(a), self.head(b));
        if is_error(&a) || is_error(&b) {
            return true;
        }
        match (&*a, &*b) {
            (Type::Var(x), Type::Var(y)) if x == y => true,
            (_, Type::Var(y)) if self.is_open(&b) => {
                let t = widen(&self.apply(&a));
                self.bind(y, t)
            }
            (Type::Var(x), _) if self.is_open(&a) => {
                let t = self.apply(&b);
                self.bind(x, t)
            }
            (Type::Refined { base, .. }, _) => self.sub(base, &b),
            (_, Type::Refined { base, .. }) => self.sub(&a, base),
            (
                Type::Fun { params, ret, row },
                Type::Fun {
                    params: params2,
                    ret: ret2,
                    row: row2,
                },
            ) => {
                if params.len() != params2.len() {
                    return false;
                }
                let (mut s1, mut s2) = (Subst::new(), Subst::new());
                for (p, q) in params.iter().zip(params2) {
                    if !(p.m.leq(q.m) && self.sub(&s2.ty(&q.ty), &s1.ty(&p.ty))) {
                        return false;
                    }
                    let z = self.common();
                    rename(&mut s1, p, &z);
                    rename(&mut s2, q, &z);
                }
                self.sub(&s1.ty(ret), &s2.ty(ret2)) && self.sub_row(row, row2)
            }
            (a, b) => match (self.pairs(a, b), one_field(a, b)) {
                (Some((a1, b1, a2, b2)), _) => self.sub(&a1, &a2) && self.sub(&b1, &b2),
                (None, Some((a, b))) => self.sub(a, b),
                (None, None) => self.eq(a, b),
            },
        }
    }

    /// `r1 <= r2`. Between rows without unknowns the failure is that of the types they are in.
    fn sub_row(&mut self, r1: &Row, r2: &Row) -> bool {
        let (r1, r2) = (self.rows.apply(r1), self.rows.apply(r2));
        if self.rows.open(&r1).is_none() && self.rows.open(&r2).is_none() {
            return rows::leq(&r1, &r2).is_ok();
        }
        let r = row_leq(&r1, &r2, &mut self.rows);
        self.row_result(r)
    }

    fn eq_row(&mut self, r1: &Row, r2: &Row) -> bool {
        let (r1, r2) = (self.rows.apply(r1), self.rows.apply(r2));
        if self.rows.open(&r1).is_none() && self.rows.open(&r2).is_none() {
            return r1.same(&r2);
        }
        let r = row_unify(&r1, &r2, &mut self.rows);
        self.row_result(r)
    }

    /// The components of two types that are both pairs, or both records with the same fields. A record
    /// type is no other type, not even the pair type that it denotes (A.3).
    fn pairs(&self, a: &Type, b: &Type) -> Option<(Type, Type, Type, Type)> {
        if fields(a) != fields(b) {
            return None;
        }
        let ((a1, b1), (a2, b2)) = (as_pair(a)?, as_pair(b)?);
        Some((a1, b1, a2, b2))
    }

    /// Equality in an invariant position (C.6): up to bound names and refinements by `true`.
    pub(crate) fn eq(&mut self, a: &Type, b: &Type) -> bool {
        let (a, b) = (self.head(a), self.head(b));
        if is_error(&a) || is_error(&b) {
            return true;
        }
        match (&*a, &*b) {
            (Type::Var(x), Type::Var(y)) if x == y => true,
            (Type::Refined { base, pred, .. }, _) if pred.is_true() => self.eq(base, &b),
            (_, Type::Refined { base, pred, .. }) if pred.is_true() => self.eq(&a, base),
            (Type::Var(x), _) if self.is_open(&a) => {
                let t = self.apply(&b);
                self.bind(x, t)
            }
            (_, Type::Var(y)) if self.is_open(&b) => {
                let t = self.apply(&a);
                self.bind(y, t)
            }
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
                let z = self.common();
                let (mut s1, mut s2) = (Subst::new(), Subst::new());
                s1.atom(x1, &z);
                s2.atom(x2, &z);
                s1.pred(p1) == s2.pred(p2) && self.eq(b1, b2)
            }
            (
                Type::Fun { params, ret, row },
                Type::Fun {
                    params: params2,
                    ret: ret2,
                    row: row2,
                },
            ) => {
                if params.len() != params2.len() {
                    return false;
                }
                let (mut s1, mut s2) = (Subst::new(), Subst::new());
                for (p, q) in params.iter().zip(params2) {
                    if p.m != q.m || !self.eq(&s1.ty(&p.ty), &s2.ty(&q.ty)) {
                        return false;
                    }
                    let z = self.common();
                    rename(&mut s1, p, &z);
                    rename(&mut s2, q, &z);
                }
                self.eq(&s1.ty(ret), &s2.ty(ret2)) && self.eq_row(row, row2)
            }
            (Type::Base(a), Type::Base(b)) => a == b,
            (Type::Cap(a), Type::Cap(b)) => a == b,
            (Type::RefCell(a), Type::RefCell(b)) => self.eq(a, b),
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
            ) => l1 == l2 && self.eq(a1, a2) && self.eq(r1, r2) && self.eq_row(e1, e2),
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
            ) => k1 == k2 && self.eq(a1, a2) && self.eq(r1, r2) && self.eq_row(e1, e2),
            (a, b) => match (self.pairs(a, b), a, b) {
                (Some((a1, b1, a2, b2)), ..) => self.eq(&a1, &a2) && self.eq(&b1, &b2),
                (None, Type::Data(d, s), Type::Data(e, t)) => {
                    d == e && s.len() == t.len() && s.iter().zip(t).all(|(a, b)| self.eq(a, b))
                }
                _ => false,
            },
        }
    }

    /// A type that both `a` and `b` are subtypes of: `a` if they are equal, and otherwise what they
    /// have in common without refinements.
    pub(crate) fn join(&mut self, a: &Type, b: &Type) -> Option<Type> {
        let (a, b) = (self.apply(a), self.apply(b));
        if is_error(&a) || a.same(&b) {
            return Some(b);
        }
        let (u, v) = (a.unrefined(), b.unrefined());
        if let Some((a1, b1, a2, b2)) = self.pairs(u, v) {
            let (l, r) = (self.join(&a1, &a2)?, self.join(&b1, &b2)?);
            return Some(match u {
                Type::Data(..) => record_of(u, l, r),
                _ => Type::Pair(Arc::new(l), Arc::new(r)),
            });
        }
        if self.sub(u, v) {
            return Some(self.apply(v));
        }
        self.row_error = None;
        self.sub(v, u).then(|| self.apply(u))
    }

    /// Takes from the type `want`, which is expected, what is unknown in `t`.
    pub(crate) fn guide(&mut self, t: &Type, want: &Type) {
        let (t, want) = (self.head(t), self.head(want));
        if self.is_open(&want) || is_error(&want) {
            return;
        }
        if let Type::Var(a) = &*t
            && self.is_open(&t)
        {
            let want = self.apply(&want);
            self.bind(a, want);
            return;
        }
        match (&*t, want.unrefined()) {
            (Type::Refined { base, .. }, want) => self.guide(base, want),
            (
                Type::Fun { params, ret, .. },
                Type::Fun {
                    params: p2,
                    ret: r2,
                    ..
                },
            ) if params.len() == p2.len() => {
                // A type that mentions a parameter says nothing outside of the function type.
                let closed = |t: &Type| t.free_vars().is_empty();
                for (p, q) in params.iter().zip(p2).filter(|(_, q)| closed(&q.ty)) {
                    self.guide(&p.ty, &q.ty);
                }
                if closed(r2) {
                    self.guide(ret, r2);
                }
            }
            (Type::RefCell(a), Type::RefCell(b)) => self.guide(a, b),
            (
                Type::Hnd { arg, ret, .. } | Type::Cont { arg, ret, .. },
                Type::Hnd {
                    arg: a2, ret: r2, ..
                }
                | Type::Cont {
                    arg: a2, ret: r2, ..
                },
            ) => {
                self.guide(arg, a2);
                self.guide(ret, r2);
            }
            (a, b) => match (self.pairs(a, b), a, b) {
                (Some((a1, b1, a2, b2)), ..) => {
                    self.guide(&a1, &a2);
                    self.guide(&b1, &b2);
                }
                (None, Type::Data(d, s), Type::Data(e, t)) if d == e => {
                    s.iter().zip(t).for_each(|(a, b)| self.guide(a, b));
                }
                _ => {}
            },
        }
    }

    /// An instance of `scheme` with unknown arguments: them, and the type.
    pub(crate) fn instance(
        &mut self,
        name: &str,
        scheme: &Scheme,
        at: Span,
    ) -> (Vec<Type>, Vec<Row>, Type) {
        let mut tys = Vec::new();
        for _ in &scheme.ty_params {
            tys.push(self.fresh(at, Origin::Name(name.to_string())));
        }
        let mut rows = Vec::new();
        for (_, kind) in &scheme.row_params {
            let v = self.rows.fresh(*kind);
            self.row_metas.push((v.clone(), at, name.to_string()));
            rows.push(Row {
                labels: Vec::new(),
                tail: Some(v),
            });
        }
        let ty = instantiated(scheme, &tys, &rows);
        (tys, rows, ty)
    }

    /// The unknowns that nothing determined, each as a diagnostic; they stand for `Unit` and `<>` from
    /// then on.
    pub(crate) fn leftovers(&mut self) -> Vec<Diag> {
        self.rows.close(0);
        let mut out: Vec<Diag> = Vec::new();
        let mut add = |code, at: Span, msg: String| {
            if !out.iter().any(|d| d.span() == at) {
                out.push(Diag::new(code, at, msg));
            }
        };
        for (a, at, origin) in std::mem::take(&mut self.metas) {
            let t = Type::Var(a.clone());
            if self.is_open(&t) {
                match origin {
                    Origin::Name(g) => add(
                        Code::E406,
                        at,
                        format!(
                            "the type arguments of `{g}` cannot be inferred here; write them, as in \
                             `{g}[Int]`"
                        ),
                    ),
                    Origin::Ctor(c) => add(
                        Code::E205,
                        at,
                        format!(
                            "nothing here says the type of `{c}`; write it, as in \
                             `let x: List Int = Nil in ...`"
                        ),
                    ),
                    Origin::Hole => {}
                }
                self.bind(&a, Type::UNIT);
            }
            self.metas.push((a, at, Origin::Hole));
        }
        for (v, at, g) in std::mem::take(&mut self.row_metas) {
            let r = self.rows.apply(&Row {
                labels: Vec::new(),
                tail: Some(v),
            });
            if let Some(v) = self.rows.open(&r) {
                add(
                    Code::E406,
                    at,
                    format!(
                        "the row arguments of `{g}` cannot be inferred here; write them after `;`, as \
                         in `{g}[; <>]`"
                    ),
                );
                // `<>` has no label that a kind forbids.
                let _ = self.rows.bind(&v, Row::default());
            }
        }
        out
    }
}

/// The type of `scheme` with these arguments.
pub(crate) fn instantiated(scheme: &Scheme, tys: &[Type], rows: &[Row]) -> Type {
    let mut s = Subst::new();
    for (a, t) in scheme.ty_params.iter().zip(tys) {
        s.ty_var(a, t.clone());
    }
    for ((r, _), eps) in scheme.row_params.iter().zip(rows) {
        s.row_var(r, eps.clone());
    }
    s.ty(&scheme.ty)
}

fn rename(s: &mut Subst, p: &Param, to: &Atom) {
    if let Some(x) = &p.name {
        s.atom(x, to);
    }
}

fn any_type(t: &Type, f: &impl Fn(&Type) -> bool) -> bool {
    f(t) || match t {
        Type::Base(_) | Type::Cap(_) | Type::Var(_) => false,
        Type::Fun { params, ret, .. } => {
            params.iter().any(|p| any_type(&p.ty, f)) || any_type(ret, f)
        }
        Type::Pair(a, b) => any_type(a, f) || any_type(b, f),
        Type::Data(_, args) => args.iter().any(|t| any_type(t, f)),
        Type::Refined { base, .. } => any_type(base, f),
        Type::RefCell(t) => any_type(t, f),
        Type::Hnd { arg, ret, .. } | Type::Cont { arg, ret, .. } => {
            any_type(arg, f) || any_type(ret, f)
        }
    }
}

fn mentions_unknown(t: &Type, f: &impl Fn(&Id) -> bool) -> bool {
    any_type(t, &|t| matches!(t, Type::Var(a) if f(a)))
}

/// True if some part of `t` is unknown.
pub(crate) fn has_unknown(t: &Type) -> bool {
    let row = |r: &Row| r.tail.as_ref().is_some_and(|v| v.as_str().starts_with('?'));
    any_type(t, &|t| match t {
        Type::Var(a) => a.as_str().starts_with('?'),
        Type::Fun { row: r, .. } | Type::Hnd { row: r, .. } | Type::Cont { row: r, .. } => row(r),
        _ => false,
    })
}

fn apply_rows(t: &mut Type, s: &RowSubst) {
    match t {
        Type::Base(_) | Type::Cap(_) | Type::Var(_) => {}
        Type::Fun { params, ret, row } => {
            params.iter_mut().for_each(|p| apply_rows(&mut p.ty, s));
            apply_rows(Arc::make_mut(ret), s);
            *row = s.apply(row);
        }
        Type::Pair(a, b) => {
            apply_rows(Arc::make_mut(a), s);
            apply_rows(Arc::make_mut(b), s);
        }
        Type::Data(_, args) => args.iter_mut().for_each(|t| apply_rows(t, s)),
        Type::Refined { base, .. } => apply_rows(Arc::make_mut(base), s),
        Type::RefCell(t) => apply_rows(Arc::make_mut(t), s),
        Type::Hnd { arg, ret, row, .. } | Type::Cont { arg, ret, row, .. } => {
            apply_rows(Arc::make_mut(arg), s);
            apply_rows(Arc::make_mut(ret), s);
            *row = s.apply(row);
        }
    }
}

// ---- records --------------------------------------------------------------------------------------

/// The type of a record with these fields, in this order.
pub(crate) fn record(names: &[&str], tys: Vec<Type>) -> Type {
    Type::Data(Id::new(&format!("{{{}}}", names.join(","))), tys)
}

/// The names of the fields of a record type.
pub(crate) fn fields(t: &Type) -> Option<Vec<&str>> {
    let Type::Data(d, _) = t else { return None };
    let names = d.as_str().strip_prefix('{')?.strip_suffix('}')?;
    Some(names.split(',').collect())
}

/// The two components of a pair, a tuple or a record with two fields or more.
pub(crate) fn as_pair(t: &Type) -> Option<(Type, Type)> {
    match t {
        Type::Pair(a, b) => Some(((**a).clone(), (**b).clone())),
        Type::Data(_, tys) => {
            let names = fields(t)?;
            let (first, rest) = tys.split_first()?;
            match rest {
                [] => None,
                [last] => Some((first.clone(), last.clone())),
                _ => Some((first.clone(), record(&names[1..], rest.to_vec()))),
            }
        }
        _ => None,
    }
}

/// The types of the fields of two records with one field, of the same name.
fn one_field<'t>(a: &'t Type, b: &'t Type) -> Option<(&'t Type, &'t Type)> {
    match (a, b) {
        (Type::Data(d, s), Type::Data(e, t)) if d == e && fields(a).is_some() => {
            match (&s[..], &t[..]) {
                ([s], [t]) => Some((s, t)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The record type `t` with the components `a` and `b` in place of its own.
fn record_of(t: &Type, a: Type, b: Type) -> Type {
    let names = fields(t).unwrap_or_default();
    let mut tys = vec![a];
    match &b {
        Type::Data(_, rest) if names.len() > 2 => tys.extend(rest.iter().cloned()),
        _ => tys.push(b),
    }
    record(&names, tys)
}

/// `t` with the pairs that its record types denote (A.3).
pub(crate) fn plain(t: &Type) -> Type {
    let go = |t: &Type| Arc::new(plain(t));
    match t {
        Type::Base(_) | Type::Cap(_) | Type::Var(_) => t.clone(),
        Type::Fun { params, ret, row } => Type::Fun {
            params: params.iter().map(plain_param).collect(),
            ret: go(ret),
            row: row.clone(),
        },
        Type::Pair(a, b) => Type::Pair(go(a), go(b)),
        Type::Data(d, args) => {
            let args: Vec<Type> = args.iter().map(plain).collect();
            match fields(t) {
                Some(_) => crate::types::nest(args),
                None => Type::Data(d.clone(), args),
            }
        }
        Type::Refined { x, base, pred } => Type::Refined {
            x: x.clone(),
            base: go(base),
            pred: pred.clone(),
        },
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
            row: row.clone(),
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
            row: row.clone(),
        },
    }
}

pub(crate) fn plain_param(p: &Param) -> Param {
    Param {
        name: p.name.clone(),
        m: p.m,
        ty: plain(&p.ty),
    }
}

/// `t` without its refinements and those of the components of a pair or record.
pub(crate) fn widen(t: &Type) -> Type {
    match t.unrefined() {
        Type::Data(d, args) if fields(t.unrefined()).is_some() => {
            Type::Data(d.clone(), args.iter().map(widen).collect())
        }
        Type::Pair(a, b) => Type::Pair(Arc::new(widen(a)), Arc::new(widen(b))),
        t => widened(t),
    }
}

/// `t` for a message: record types with their fields, and `_` for what is unknown.
pub(crate) fn show(t: &Type) -> String {
    let mut s = Subst::new();
    let mut unknown = |a: &Id| s.ty_var(a, Type::Var(Id::wildcard()));
    each_unknown(t, &mut unknown);
    let mut t = s.ty(t);
    name_records(&mut t);
    print::ty(&t)
}

fn each_unknown(t: &Type, f: &mut impl FnMut(&Id)) {
    match t {
        Type::Var(a) if a.as_str().starts_with('?') => f(a),
        Type::Base(_) | Type::Cap(_) | Type::Var(_) => {}
        Type::Fun { params, ret, .. } => {
            params.iter().for_each(|p| each_unknown(&p.ty, f));
            each_unknown(ret, f);
        }
        Type::Data(_, args) => args.iter().for_each(|t| each_unknown(t, f)),
        Type::Refined { base: t, .. } | Type::RefCell(t) => each_unknown(t, f),
        Type::Pair(a, b) | Type::Hnd { arg: a, ret: b, .. } | Type::Cont { arg: a, ret: b, .. } => {
            each_unknown(a, f);
            each_unknown(b, f);
        }
    }
}

/// Writes record types as the name of a type without arguments.
fn name_records(t: &mut Type) {
    match t {
        Type::Base(_) | Type::Cap(_) | Type::Var(_) => {}
        Type::Fun { params, ret, row } => {
            params.iter_mut().for_each(|p| name_records(&mut p.ty));
            name_records(Arc::make_mut(ret));
            if row
                .tail
                .as_ref()
                .is_some_and(|v| v.as_str().starts_with('?'))
            {
                row.tail = Some(Id::wildcard());
            }
        }
        Type::Refined { base: t, .. } | Type::RefCell(t) => name_records(Arc::make_mut(t)),
        Type::Pair(a, b) | Type::Hnd { arg: a, ret: b, .. } | Type::Cont { arg: a, ret: b, .. } => {
            name_records(Arc::make_mut(a));
            name_records(Arc::make_mut(b));
        }
        Type::Data(_, args) => args.iter_mut().for_each(name_records),
    }
    if let (Some(names), Type::Data(_, tys)) = (fields(t), &*t) {
        let field = |(n, t): (&&str, &Type)| format!("{n}: {}", print::ty(t));
        let all: Vec<String> = names.iter().zip(tys).map(field).collect();
        *t = Type::Data(Id::new(&format!("{{{}}}", all.join(", "))), Vec::new());
    }
}

// ---- the elaborator's side ------------------------------------------------------------------------

impl Elab<'_> {
    /// Notes the type of the variable `x`.
    pub(crate) fn declare(&mut self, x: &Id, t: Type) {
        if !x.is_wildcard() {
            let own = &mut self.local;
            own.order += 1;
            own.types.insert(x.clone(), (own.order, t));
        }
    }

    /// The type of the atom `a`, as the core checker synthesises it.
    pub(crate) fn atom_ty(&self, a: &Atom) -> Type {
        match a {
            Atom::Var(x) => match self.types.get(x) {
                Some((_, t)) => self.solver.apply(t),
                None => unknown(),
            },
            Atom::Lit(Lit::Int(_)) => INT,
            Atom::Lit(Lit::Bool(_)) => BOOL,
            Atom::Lit(Lit::Str(_)) => STR,
            Atom::Lit(Lit::Unit) => Type::UNIT,
            Atom::Global(g) => match self.sigs.get(g.as_str()) {
                Some(s) => s.ty.clone(),
                None => unknown(),
            },
        }
    }

    /// Reports that `found` is not a `want`, or why their rows do not fit.
    pub(crate) fn mismatch(&mut self, found: &Type, want: &Type, at: Span) {
        if let Some(d) = self.solver.row_error.take() {
            self.error(d.code(), at, d.msg());
            return;
        }
        let (found, want) = (self.solver.apply(found), self.solver.apply(want));
        let msg = format!(
            "this has the type `{}`, and `{}` is expected here",
            show(&found),
            show(&want)
        );
        self.error(Code::E401, at, msg);
    }

    /// Checks `found <: want` (E-401).
    pub(crate) fn fits(&mut self, found: &Type, want: &Type, at: Span) {
        self.solver.rows.at = at;
        self.solver.row_error = None;
        if !self.solver.sub(found, want) {
            self.mismatch(found, want, at);
        }
    }

    /// Notes that `r` is performed at `at` (E-403).
    pub(crate) fn perform(&mut self, r: &Row, at: Span) {
        let r = self.solver.rows.apply(r);
        if let Some(eps) = &self.allowed {
            if self.solver.rows.open(&r).is_some() {
                self.waiting.push((r.clone(), eps.clone(), at));
            } else if let Err(what) = rows::leq(&r, eps) {
                let d = rows::not_permitted(&what, eps, at);
                self.error(d.code(), at, d.msg());
                // What is around it does not perform it too: it is reported once.
                return;
            }
        }
        if let Some(rows) = self.performed.last_mut()
            && !rows.contains(&r)
        {
            rows.push(r);
        }
    }

    /// Runs `f` where the row `allowed` is expected, and gives what it performs.
    pub(crate) fn collect_rows<T>(
        &mut self,
        allowed: Option<Row>,
        f: impl FnOnce(&mut Self) -> T,
    ) -> (T, Vec<Row>) {
        let old = std::mem::replace(&mut self.allowed, allowed);
        self.performed.push(Vec::new());
        let out = f(self);
        self.allowed = old;
        (out, self.performed.pop().unwrap_or_default())
    }

    /// A clause that performs `rows` together: if one of them is that of its own handler, not known yet, as
    /// `resume k(..)` has it, that row contains the others. Said now, because `<IO | r>` would count `IO`
    /// twice when `r` turns out to be `<IO>`.
    pub(crate) fn settle_clauses(&mut self, rows: &[Row], at: Span) -> Result<(), Diag> {
        self.solver.rows.at = at;
        for eps in self.clause_rows.clone() {
            let tail = |s: &Self, r: &Row| s.solver.rows.open(&s.solver.rows.apply(r));
            let own = tail(self, &eps);
            if own.is_none() || !rows.iter().any(|r| tail(self, r) == own) {
                continue;
            }
            for r in rows {
                if tail(self, r).is_none() {
                    self.solver.rows.contain(&eps, r)?;
                }
            }
        }
        Ok(())
    }

    /// The least row that contains `rows`, without the unknown `own`, which is that row itself.
    /// `report` is a place to report that no row contains them all; without it, that was reported.
    ///
    /// Two of the unknowns can be the rows of handlers whose clauses are around: `resume j(..); resume
    /// k(..)` has one of each. The row of the inner handler contains that of the outer one, which this
    /// notes for the inner clause, so the result ends in the inner one alone.
    pub(crate) fn total(&mut self, rows: Vec<Row>, own: Option<&Id>, report: Option<Span>) -> Row {
        let mut out = Row::default();
        for r in rows {
            let mut r = self.solver.rows.apply(&r);
            if own.is_some() && r.tail.as_ref() == own {
                r.tail = None;
            }
            out = match rows::join(&out, &r) {
                Ok(row) => row,
                Err(v) => {
                    let depth = |s: &Self, t: &Option<Id>| {
                        let rows = s.clause_rows.iter().map(|r| s.solver.rows.apply(r));
                        let ends = |r: Row| r.tail.is_some() && r.tail == *t;
                        rows.map(ends).rposition(|x| x)
                    };
                    let (one, other) = (depth(self, &out.tail), depth(self, &r.tail));
                    if let (Some(one), Some(other)) = (one, other)
                        && [&out, &r]
                            .iter()
                            .all(|r| self.solver.rows.open(r).is_some())
                    {
                        if one < other {
                            std::mem::swap(&mut out.tail, &mut r.tail);
                        }
                        let outer = Row {
                            labels: Vec::new(),
                            tail: r.tail.take(),
                        };
                        if let Some(rows) = self.performed.last_mut() {
                            rows.push(outer);
                        }
                    } else if let Some(at) = report {
                        let msg = format!(
                            "this performs `{v}` besides the effects of another row variable, and no \
                             row has two"
                        );
                        self.error(Code::E403, at, msg);
                    }
                    let tail = out.tail.take();
                    r.tail = None;
                    let mut row = rows::join(&out, &r).unwrap_or_default();
                    row.tail = tail;
                    row
                }
            };
        }
        out
    }

    /// `t` where the variables declared after the first `mark` are not in scope any more: without the
    /// refinements that mention them. If one is in a place where a refinement cannot be dropped, the
    /// type has to be written (E-205).
    pub(crate) fn leave(&mut self, t: &Type, mark: usize, at: Span) -> Type {
        let t = self.solver.apply(t);
        let gone = |x: &Id| self.types.get(x).is_some_and(|(n, _)| *n > mark);
        match forget(&t, &gone) {
            Ok(t) => t,
            Err(x) => {
                let msg = format!(
                    "the type `{}` of this expression mentions `{x}`, which is not in scope outside \
                     of it; write the type",
                    show(&t)
                );
                self.error(Code::E205, at, msg);
                unknown()
            }
        }
    }

    /// The ceiling of a type that may have unknown parts and records.
    pub(crate) fn ceiling(&self, t: &Type) -> Mult {
        self.ceil(&self.solver.apply(t))
    }
}

fn forget(t: &Type, gone: &impl Fn(&Id) -> bool) -> Result<Type, Id> {
    let Some(x) = t.free_vars().into_iter().find(|x| gone(x)) else {
        return Ok(t.clone());
    };
    match t {
        Type::Refined { x, base, pred } => {
            let base = Arc::new(forget(base, gone)?);
            let kept = Type::Refined {
                x: x.clone(),
                base: base.clone(),
                pred: pred.clone(),
            };
            Ok(if kept.free_vars().iter().any(gone) {
                (*base).clone()
            } else {
                kept
            })
        }
        Type::Pair(a, b) => Ok(Type::Pair(
            Arc::new(forget(a, gone)?),
            Arc::new(forget(b, gone)?),
        )),
        Type::Data(d, args) if fields(t).is_some() => {
            let args: Result<Vec<Type>, Id> = args.iter().map(|t| forget(t, gone)).collect();
            Ok(Type::Data(d.clone(), args?))
        }
        Type::Fun { params, ret, row } => {
            let used = |p: &Param| p.ty.free_vars().into_iter().find(|x| gone(x));
            match params.iter().find_map(used) {
                Some(x) => Err(x),
                None => Ok(Type::Fun {
                    params: params.clone(),
                    ret: Arc::new(forget(ret, gone)?),
                    row: row.clone(),
                }),
            }
        }
        _ => Err(x),
    }
}
