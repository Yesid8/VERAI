//! The rules of Appendix C, read as an algorithm (C.9). Each method names the rules that it is.
//!
//! The checker guesses nothing. A form that no rule synthesises a type for (`let`, `if`, `match`), a
//! handler, and a constructor of a datatype with parameters are checked against a type; where none is
//! expected, the elaborator writes it at the binder, and its absence is E-205.
//!
//! The rows that it computes are the least ones: what a term was found to perform. The row that a
//! rule expects comes from the outside, so that an effect that is not permitted is reported where it
//! is performed.

use crate::ctx::{COMPARED, Ctx, Delta, is_reserved};
use crate::env::{Env, Scheme};
use crate::rows;
use crate::usage::{Usage, Use, Why};
use crate::wf::Scope;
use std::collections::HashSet;
use std::sync::Arc;
use verai_core::{
    Arm, Atom, CorePat, Id, Kappa, Lit, Mult, OpClause, PTerm, Param, PrimOp, Row, RowKind, Subst,
    Term, TermKind, Type, UNNAMED, print,
};
use verai_syntax::ast::{BaseTy, BinOp, UnOp};
use verai_syntax::{Code, Diag, Note, Span};

const INT: Type = Type::Base(BaseTy::Int);
const BOOL: Type = Type::Base(BaseTy::Bool);
const STR: Type = Type::Base(BaseTy::Str);

/// The row that is expected of a term. `None` in the body of a function value whose type is not
/// known, where any row will do.
type Expected<'r> = Option<&'r Row>;

/// Synthesises the type of `e`, the row it performs and what it uses.
pub fn infer(env: &Env, ctx: &Ctx, d: &mut Delta, e: &Term) -> Result<(Type, Row, Usage), Diag> {
    let mut c = Checker::new(env, ctx.clone(), d);
    let out = c.infer(e, None)?;
    c.first_error().map_or(Ok(out), Err)
}

/// Checks `e` against the type `ty` and the row `row`. The result is the row that it performs and what
/// it uses. The caller compares the usage of the variables of `ctx` with their multiplicities.
pub fn check(
    env: &Env,
    ctx: &Ctx,
    d: &mut Delta,
    e: &Term,
    ty: &Type,
    row: &Row,
) -> Result<(Row, Usage), Diag> {
    let mut c = Checker::new(env, ctx.clone(), d);
    let out = c.check(e, ty, Some(row))?;
    c.first_error().map_or(Ok(out), Err)
}

/// `t1 <: t2` (C.6) in mode NoRefinements: the obligations of (S-Refine) are not generated.
pub fn subtype(env: &Env, t1: &Type, t2: &Type, at: Span) -> Result<(), Diag> {
    let _ = env;
    if is_subtype(t1, t2, &mut 0) {
        Ok(())
    } else {
        Err(mismatch(t1, t2, at))
    }
}

fn error<T>(code: Code, at: Span, msg: impl Into<String>) -> Result<T, Diag> {
    Err(Diag::new(code, at, msg))
}

fn mismatch(found: &Type, expected: &Type, at: Span) -> Diag {
    let msg = format!(
        "this has the type `{}`, and `{}` is expected here",
        print::ty(found),
        print::ty(expected)
    );
    Diag::new(Code::E401, at, msg)
}

fn needs_type<T>(what: &str, at: Span) -> Result<T, Diag> {
    error(
        Code::E205,
        at,
        format!("the type of {what} must be written"),
    )
}

/// `fresh` counts the names given to the parameters of the function types compared so far.
fn is_subtype(t1: &Type, t2: &Type, fresh: &mut usize) -> bool {
    // (S-Forget), and (S-Refine) without its obligation.
    match (t1.unrefined(), t2.unrefined()) {
        // (S-Pair)
        (Type::Pair(a1, b1), Type::Pair(a2, b2)) => {
            is_subtype(a1, a2, fresh) && is_subtype(b1, b2, fresh)
        }
        // (S-Fun)
        (
            Type::Fun { params, ret, row },
            Type::Fun {
                params: params2,
                ret: ret2,
                row: row2,
            },
        ) => {
            if params.len() != params2.len() || rows::leq(row, row2).is_err() {
                return false;
            }
            // Both parameters take one new name, which no program can contain.
            let (mut s1, mut s2) = (Subst::new(), Subst::new());
            for (p, q) in params.iter().zip(params2) {
                if !(p.m.leq(q.m) && is_subtype(&s2.ty(&q.ty), &s1.ty(&p.ty), fresh)) {
                    return false;
                }
                *fresh += 1;
                let z = Atom::Var(Id::new(&format!("{COMPARED}{fresh}")));
                for (s, p) in [(&mut s1, p), (&mut s2, q)] {
                    if let Some(x) = &p.name {
                        s.atom(x, &z);
                    }
                }
            }
            is_subtype(&s1.ty(ret), &s2.ty(ret2), fresh)
        }
        // (S-Refl), and the invariance of the other types.
        (a, b) => a.same(b),
    }
}

/// `t` without the refinements around it and around the components of a pair: a supertype of `t`.
pub fn widened(t: &Type) -> Type {
    match t.unrefined() {
        Type::Pair(a, b) => Type::Pair(Arc::new(widened(a)), Arc::new(widened(b))),
        t => t.clone(),
    }
}

/// The parameters and the result of an operator (P.3), other than `=` and `!=`. The precondition of
/// `/` and `%` is an obligation, which stage 3 generates.
fn operator(op: &PrimOp) -> Option<(Vec<Type>, Type)> {
    use BinOp::*;
    match op {
        PrimOp::Bin(Add | Sub | Mul | Div | Mod) => Some((vec![INT, INT], INT)),
        PrimOp::Bin(Lt | Le | Gt | Ge) => Some((vec![INT, INT], BOOL)),
        PrimOp::Bin(Concat) => Some((vec![STR, STR], STR)),
        PrimOp::Un(UnOp::Neg) => Some((vec![INT], INT)),
        PrimOp::Un(UnOp::Not) => Some((vec![BOOL], BOOL)),
        PrimOp::Bin(Eq | Ne | And | Or) | PrimOp::Named(_) => None,
    }
}

pub(crate) struct Checker<'a> {
    env: &'a Env,
    ctx: Ctx,
    delta: &'a mut Delta,
    /// The variables that stand for an instantiation of a total definition: applying one is a call of
    /// that definition (E-309).
    total: HashSet<Id>,
    /// How many parameters without a name were given one.
    unnamed: usize,
    /// The errors in the use of variables, which do not stop the check.
    pub(crate) errors: Vec<Diag>,
    /// The resources that are never used (W-310).
    pub(crate) warnings: Vec<Diag>,
}

/// The name of the source for a variable of the core (`x$2` is an `x`).
fn source_name(x: &Id) -> Option<&str> {
    x.as_str()
        .split('$')
        .next()
        .filter(|n| !n.is_empty() && *n != "_")
}

fn named(x: &Id) -> String {
    source_name(x).map_or_else(|| "this value".to_string(), |n| format!("`{n}`"))
}

impl<'a> Checker<'a> {
    pub(crate) fn new(env: &'a Env, ctx: Ctx, delta: &'a mut Delta) -> Checker<'a> {
        Checker {
            env,
            ctx,
            delta,
            total: HashSet::new(),
            unnamed: 0,
            errors: Vec::new(),
            warnings: Vec::new(),
        }
    }

    /// A name for a parameter that has none, or `_` (C.1): different from every name of a program, from the
    /// others given here, and from those of [`is_subtype`]. A message shows it as `_`.
    fn unnamed(&mut self) -> Id {
        self.unnamed += 1;
        Id::new(&format!("{UNNAMED}{}", self.unnamed))
    }

    fn first_error(&mut self) -> Option<Diag> {
        (!self.errors.is_empty()).then(|| self.errors.remove(0))
    }

    /// Ends the scope of the binders after the first `depth`: compares the use of each one with its
    /// multiplicity (C.9). `at` is the place of the binders. The rest of `used` is what is used of the
    /// variables outside.
    pub(crate) fn pop(&mut self, depth: usize, mut used: Usage, at: Span) -> Usage {
        for (x, m, t) in self.ctx.pop(depth) {
            // The next binder of this name may stand for something else.
            self.total.remove(&x);
            let u = used.remove(&x);
            let times = u.as_ref().map_or(Mult::Zero, |u| u.m);
            if let Some(u) = u
                && !u.m.leq(m)
            {
                self.errors.push(overuse(&x, m, &u));
            }
            if times == Mult::Zero
                && m != Mult::Zero
                && let Some(name) = source_name(&x)
                && self.env.datas.resource(&t)
            {
                let msg = format!(
                    "`{name}` is never consumed: a value of the type `{}` can be used once, and it is \
                     dropped here",
                    print::ty(&t)
                );
                self.warnings.push(Diag::new(Code::W310, at, msg));
            }
        }
        used
    }

    fn scope<T>(&self, at: Span, f: impl FnOnce(&Scope<'_>) -> T) -> T {
        f(&Scope {
            env: self.env,
            tys: &self.ctx.ty_vars,
            rows: &self.ctx.row_vars,
            vars: &|x| self.ctx.get(x).map(|(_, t)| t),
            at,
        })
    }

    fn well_formed(&self, t: &Type, at: Span) -> Result<(), Diag> {
        self.scope(at, |s| s.ty(t))
    }

    fn push(&mut self, x: &Id, m: Mult, t: Type, at: Span) -> Result<(), Diag> {
        if self.ctx.push(x, m, t) {
            Ok(())
        } else if is_reserved(x) {
            let msg = format!("`{x}` is a name that the checker keeps for itself");
            error(Code::E203, at, msg)
        } else {
            error(Code::E203, at, format!("`{x}` is bound twice"))
        }
    }

    /// Adds a binder at the ceiling of its type.
    fn push_at_ceiling(&mut self, x: &Id, t: Type, at: Span) -> Result<(), Diag> {
        self.push(x, self.env.datas.ceil(&t), t, at)
    }

    /// Notes that `r` is performed at `at` (the premise `eps' <= eps` of (Sub)).
    fn perform(&self, r: Row, expected: Expected<'_>, at: Span) -> Result<Row, Diag> {
        if let Some(eps) = expected
            && let Err(what) = rows::leq(&r, eps)
        {
            return Err(rows::not_permitted(&what, eps, at));
        }
        Ok(r)
    }

    /// The row of a term that performs both.
    fn both(&self, r1: &Row, r2: &Row, at: Span) -> Result<Row, Diag> {
        rows::join(r1, r2).map_err(|v| {
            let msg = format!(
                "this performs `{v}` besides the effects of another row variable, and no row has two"
            );
            Diag::new(Code::E403, at, msg)
        })
    }

    // ---- atoms -------------------------------------------------------------------------------------

    /// (Var), (Lit), (Global)
    fn atom(&self, a: &Atom, at: Span) -> Result<Type, Diag> {
        match a {
            Atom::Var(x) => match self.ctx.get(x) {
                Some((_, t)) => Ok(t.clone()),
                None => error(Code::E201, at, format!("there is no variable `{x}`")),
            },
            Atom::Lit(Lit::Int(_)) => Ok(INT),
            Atom::Lit(Lit::Bool(_)) => Ok(BOOL),
            Atom::Lit(Lit::Str(_)) => Ok(STR),
            Atom::Lit(Lit::Unit) => Ok(Type::UNIT),
            Atom::Global(g) => match self.env.def(g) {
                Some(s) if s.is_polymorphic() => {
                    let msg = format!("the type and row arguments of `{g}` must be written");
                    error(Code::E406, at, msg)
                }
                Some(s) => Ok(s.ty.clone()),
                None => error(Code::E201, at, format!("there is no definition `{g}`")),
            },
        }
    }

    /// (Sub) and (R-Intro) for an atom, without the obligation.
    fn atom_against(&self, a: &Atom, want: &Type, at: Span) -> Result<(), Diag> {
        subtype(self.env, &self.atom(a, at)?, want, at)
    }

    // ---- synthesis ---------------------------------------------------------------------------------

    pub(crate) fn infer(
        &mut self,
        e: &Term,
        eps: Expected<'_>,
    ) -> Result<(Type, Row, Usage), Diag> {
        let at = e.span;
        let pure = Row::default();
        let one = |a: &Atom| Usage::of(a, at);
        match &e.kind {
            TermKind::Atom(a) => Ok((self.atom(a, at)?, pure, one(a))),
            TermKind::Fn { params, body } => {
                let depth = self.ctx.len();
                self.params(params, at)?;
                let (ret, row, used) = self.infer(body, None)?;
                let used = self.pop(depth, used, at);
                let s = Scheme::new(&[], &[], params, &ret, &row);
                Ok((s.ty, pure, used.scale_for(Mult::Many, &FUNCTION)))
            }
            // (Con)
            TermKind::Con { ctor, args } => {
                let (d, _) = self.ctor(ctor, args.len(), at)?;
                if !d.params.is_empty() {
                    return needs_type(&format!("a value of `{}`", d.id), at);
                }
                let t = Type::Data(d.id.clone(), Vec::new());
                self.con(ctor, args, &[], at)?;
                Ok((t, pure, sum(args, at)))
            }
            // (Pair)
            TermKind::Pair(a, b) => {
                let (ta, tb) = (self.atom(a, at)?, self.atom(b, at)?);
                let t = Type::Pair(Arc::new(ta), Arc::new(tb));
                Ok((t, pure, one(a).add(one(b))))
            }
            TermKind::Handler { .. } => needs_type("a handler", at),
            // (App)
            TermKind::App { f, args } => {
                let t = self.atom(f, at)?;
                let (ret, row, used) = self.apply(&t, args, at)?;
                Ok((ret, self.perform(row, eps, at)?, one(f).add(used)))
            }
            // (Inst)
            TermKind::Inst { def, tys, rows } => {
                let Some(s) = self.env.def(def) else {
                    return error(Code::E201, at, format!("there is no definition `{def}`"));
                };
                Ok((
                    self.instance(def, s, tys, rows, at)?,
                    pure,
                    Usage::default(),
                ))
            }
            TermKind::Prim {
                op,
                tys,
                rows,
                args,
            } => {
                let (ret, row, used) = self.prim(op, tys, rows, args, at)?;
                Ok((ret, self.perform(row, eps, at)?, used))
            }
            TermKind::Let { .. } => needs_type("this `let`", at),
            TermKind::If { .. } => needs_type("this `if`", at),
            TermKind::Match { .. } => needs_type("this `match`", at),
            // (Do)
            TermKind::Do { effect, op, arg } => {
                if self.env.effect(effect).is_none() {
                    return error(Code::E202, at, format!("there is no effect `{effect}`"));
                }
                let Some(o) = self.env.op(effect, op) else {
                    let msg = format!("the effect `{effect}` has no operation `{op}`");
                    return error(Code::E202, at, msg);
                };
                self.atom_against(arg, &o.arg, at)?;
                let row = Row {
                    labels: vec![effect.clone()],
                    tail: None,
                };
                Ok((o.ret.clone(), self.perform(row, eps, at)?, one(arg)))
            }
            // (Handle)
            TermKind::Handle { body, handler } => {
                let h = self.atom(handler, at)?;
                let Type::Hnd {
                    effect,
                    arg,
                    ret,
                    row,
                } = &h
                else {
                    let msg = format!(
                        "a handler is expected after `with`, and this is a value of type `{}`",
                        print::ty(&h)
                    );
                    return error(Code::E405, at, msg);
                };
                let (_, used) = self.check(body, arg, Some(&rows::with(effect, row)))?;
                let row = self.perform(row.clone(), eps, at)?;
                Ok(((**ret).clone(), row, used.add(one(handler))))
            }
            // (Resume)
            TermKind::Resume { k, arg } => {
                let t = self.atom(k, at)?;
                let Type::Cont {
                    arg: tb, ret, row, ..
                } = &t
                else {
                    let msg = format!(
                        "only a continuation can be resumed, and this has the type `{}`",
                        print::ty(&t)
                    );
                    return error(Code::E409, at, msg);
                };
                self.atom_against(arg, tb, at)?;
                let row = self.perform(row.clone(), eps, at)?;
                Ok(((**ret).clone(), row, one(k).add(one(arg))))
            }
            // (New), with the base type of the content (R-Elim)
            TermKind::New(a) => {
                let t = self.atom(a, at)?.unrefined().clone();
                self.scope(at, |s| s.unrestricted(&t, "the content of a reference"))?;
                let row = self.perform(st(), eps, at)?;
                Ok((Type::RefCell(Arc::new(t)), row, one(a)))
            }
            // (Get)
            TermKind::Get(a) => {
                let t = self.reference(a, at)?;
                Ok((t, self.perform(st(), eps, at)?, one(a)))
            }
            // (Put)
            TermKind::Put(a, b) => {
                let t = self.reference(a, at)?;
                self.atom_against(b, &t, at)?;
                Ok((Type::UNIT, self.perform(st(), eps, at)?, one(a).add(one(b))))
            }
            // (Unfold), without the equation, which only an obligation can use
            TermKind::Unfold { def, args } => {
                let Some(s) = self.env.def(def) else {
                    return error(Code::E201, at, format!("there is no definition `{def}`"));
                };
                if let Type::Fun { params, .. } = &s.ty
                    && params.len() != args.len()
                {
                    return wrong_number(params.len(), args.len(), at);
                }
                self.scope(at, |s| args.iter().try_for_each(|q| s.pterm(q, &[])))?;
                Ok((Type::UNIT, pure, Usage::default()))
            }
            // (Hole)
            TermKind::Hole(h) => match self.delta.0.get(h) {
                Some(g) => {
                    let (t, r) = (g.ty.clone(), g.row.clone());
                    // One use of each variable offered at multiplicity 1.
                    let offered = g.ctx.bindings().iter().filter(|(_, m, _)| *m == Mult::One);
                    let offered = offered.map(|(x, ..)| one(&Atom::Var(x.clone())));
                    let used = offered.fold(Usage::default(), Usage::add);
                    Ok((t, self.perform(r, eps, at)?, used))
                }
                None => {
                    let msg = format!("the hole `?{h}` has to be filled: only a session has holes");
                    error(Code::E106, at, msg)
                }
            },
        }
    }

    /// The content type of the reference `a`.
    fn reference(&self, a: &Atom, at: Span) -> Result<Type, Diag> {
        match self.atom(a, at)? {
            Type::RefCell(ref t) => Ok((**t).clone()),
            ref t => {
                let msg = format!(
                    "a reference is expected here, and this has the type `{}`",
                    print::ty(t)
                );
                error(Code::E401, at, msg)
            }
        }
    }

    /// Adds the parameters of a function value or definition, each well-formed in those before it.
    pub(crate) fn params(&mut self, params: &[Param], at: Span) -> Result<(), Diag> {
        for p in params {
            self.well_formed(&p.ty, at)?;
            let x = p.name.clone().unwrap_or_else(Id::wildcard);
            if !self.env.datas.fits(p.m, &p.ty) {
                self.errors.push(unfit(&x, p.m, &p.ty, at));
            }
            self.push(&x, p.m, p.ty.clone(), at)?;
        }
        Ok(())
    }

    /// The result type, the row and the measure of a definition whose parameters are in scope.
    pub(crate) fn signature(
        &self,
        ret: &Type,
        row: &Row,
        measure: Option<&PTerm>,
        at: Span,
    ) -> Result<(), Diag> {
        self.scope(at, |s| {
            s.ty(ret)?;
            s.row(row)?;
            measure.map_or(Ok(()), |q| s.pterm(q, &[]))
        })
    }

    /// (App), and (Prim) for a primitive with a name.
    fn apply(&self, f: &Type, args: &[Atom], at: Span) -> Result<(Type, Row, Usage), Diag> {
        let Type::Fun { params, ret, row } = f else {
            let msg = format!(
                "only a function can be applied, and this has the type `{}`",
                print::ty(f)
            );
            return error(Code::E402, at, msg);
        };
        if params.len() != args.len() {
            return wrong_number(params.len(), args.len(), at);
        }
        let mut s = Subst::new();
        let mut used = Usage::default();
        for (p, a) in params.iter().zip(args) {
            self.atom_against(a, &s.ty(&p.ty), at)?;
            used = used.add(Usage::of(a, at).scale(p.m));
            if let Some(x) = &p.name {
                s.atom(x, a);
            }
        }
        Ok((s.ty(ret), row.clone(), used))
    }

    /// `g[t.. ; eps..]` (Inst)
    fn instance(
        &self,
        g: &Id,
        scheme: &Scheme,
        tys: &[Type],
        rows: &[Row],
        at: Span,
    ) -> Result<Type, Diag> {
        let (n, m) = (scheme.ty_params.len(), scheme.row_params.len());
        if n != tys.len() || m != rows.len() {
            let msg = format!(
                "`{g}` takes {n} type arguments and {m} row arguments, and here it has {} and {}",
                tys.len(),
                rows.len()
            );
            return error(Code::E204, at, msg);
        }
        let mut s = Subst::new();
        for (a, t) in scheme.ty_params.iter().zip(tys) {
            self.well_formed(t, at)?;
            self.scope(at, |s| {
                s.unrestricted(t, &format!("a type argument of `{g}`"))
            })?;
            s.ty_var(a, t.clone());
        }
        for ((r, kind), eps) in scheme.row_params.iter().zip(rows) {
            self.scope(at, |s| s.row(eps))?;
            if *kind == RowKind::OneShot && self.ms(eps) {
                let msg = format!(
                    "`{}` is multishot, and the parameter `{r}` of `{g}` is not declared so",
                    print::row(eps)
                );
                return error(Code::E407, at, msg);
            }
            s.row_var(r, eps.clone());
        }
        let t = s.ty(&scheme.ty);
        self.well_formed(&t, at)?;
        Ok(t)
    }

    /// `ms(eps)` (B.5)
    fn ms(&self, eps: &Row) -> bool {
        let var = |v: &Id| {
            let mut vars = self.ctx.row_vars.iter();
            vars.any(|(w, k)| w == v && *k == RowKind::MultiShot)
        };
        eps.labels.iter().any(|l| self.env.is_multishot(l)) || eps.tail.as_ref().is_some_and(var)
    }

    /// (Prim)
    fn prim(
        &self,
        op: &PrimOp,
        tys: &[Type],
        rows: &[Row],
        args: &[Atom],
        at: Span,
    ) -> Result<(Type, Row, Usage), Diag> {
        if let PrimOp::Named(p) = op {
            let Some(s) = self.env.prim(p) else {
                return error(Code::E201, at, format!("there is no primitive `{p}`"));
            };
            let f = self.instance(p, s, tys, rows, at)?;
            return self.apply(&f, args, at);
        }
        if !(tys.is_empty() && rows.is_empty()) {
            return error(Code::E204, at, "an operator takes no type or row arguments");
        }
        if let Some((params, ret)) = operator(op) {
            if params.len() != args.len() {
                return wrong_number(params.len(), args.len(), at);
            }
            for (t, a) in params.iter().zip(args) {
                self.atom_against(a, t, at)?;
            }
            return Ok((ret, Row::default(), sum(args, at)));
        }
        // `=` and `!=`, at one equality type (P.2)
        let (PrimOp::Bin(BinOp::Eq | BinOp::Ne), [a, b]) = (op, args) else {
            return error(Code::E402, at, "this is not an application of a primitive");
        };
        let (a, b) = (widened(&self.atom(a, at)?), widened(&self.atom(b, at)?));
        if !self.env.datas.equality(&a) {
            return error(Code::E408, at, no_equality(&a));
        }
        if !b.same(&a) {
            return Err(mismatch(&b, &a, at));
        }
        Ok((BOOL, Row::default(), sum(args, at)))
    }

    fn ctor(
        &self,
        c: &Id,
        n: usize,
        at: Span,
    ) -> Result<(&'a verai_core::DataDecl, &'a verai_core::CtorDecl), Diag> {
        let Some((d, decl)) = self.env.datas.ctor(c) else {
            return error(Code::E202, at, format!("there is no constructor `{c}`"));
        };
        if decl.fields.len() != n {
            let m = decl.fields.len();
            let msg = format!("the constructor `{c}` takes {m} arguments, and here it has {n}");
            return error(Code::E204, at, msg);
        }
        Ok((d, decl))
    }

    /// (Con), with the type arguments `s`
    fn con(&self, c: &Id, args: &[Atom], s: &[Type], at: Span) -> Result<(), Diag> {
        let fields = self.fields(c, args.len(), s, at)?;
        let mut args = args.iter().zip(&fields);
        args.try_for_each(|(a, t)| self.atom_against(a, t, at))
    }

    /// The field types of the constructor `c` when the type parameters are `s`.
    fn fields(&self, c: &Id, n: usize, s: &[Type], at: Span) -> Result<Vec<Type>, Diag> {
        let (d, decl) = self.ctor(c, n, at)?;
        let mut by = Subst::new();
        for (a, t) in d.params.iter().zip(s) {
            by.ty_var(a, t.clone());
        }
        Ok(decl.fields.iter().map(|t| by.ty(t)).collect())
    }

    // ---- checking ----------------------------------------------------------------------------------

    /// `Gamma |- e <= want ! eps`. The result is the row that `e` performs, which `eps` permits, and
    /// what it uses.
    pub(crate) fn check(
        &mut self,
        e: &Term,
        want: &Type,
        eps: Expected<'_>,
    ) -> Result<(Row, Usage), Diag> {
        let mut row = Row::default();
        let mut e = e;
        // (Let): a term can be a very long chain of them, so they are not a recursion.
        let mut lets = Vec::new();
        while let TermKind::Let {
            x,
            m,
            ty,
            rhs,
            body,
        } = &e.kind
        {
            let (t, r, used) = match ty {
                Some(t) => {
                    self.well_formed(t, rhs.span)?;
                    let (r, used) = self.check(rhs, t, eps)?;
                    (t.clone(), r, used)
                }
                None => self.infer(rhs, eps)?,
            };
            if !self.env.datas.fits(*m, &t) {
                self.errors.push(unfit(x, *m, &t, e.span));
            }
            if *m == Mult::Zero {
                self.erased(rhs, &r, &used);
            }
            if let TermKind::Inst { def, .. } = &rhs.kind
                && self.env.is_total(def)
            {
                self.total.insert(x.clone());
            }
            let gate = self.ms(&r).then(|| Why::Gate(self.many(rhs, &r), rhs.span));
            row = self.both(&row, &r, rhs.span)?;
            lets.push((self.ctx.len(), *m, used, gate, e.span));
            self.push(x, *m, t, e.span)?;
            e = body;
        }
        let (r, mut used) = self.check_last(e, want, eps)?;
        for (depth, m, first, gate, at) in lets.into_iter().rev() {
            used = self.pop(depth, used, at);
            if let Some(why) = gate {
                used = used.scale_for(Mult::Many, &why);
            }
            // The computation is evaluated once, whatever its result is bound at.
            let once = if m == Mult::Zero { m } else { Mult::One };
            used = first.scale(once).add(used);
        }
        Ok((self.both(&row, &r, e.span)?, used))
    }

    /// The condition of (Let) on what is bound at multiplicity 0, a term with this row and usage.
    fn erased(&mut self, rhs: &Term, row: &Row, used: &Usage) {
        if *row != Row::default() || !self.erasable(rhs, &mut Vec::new()) {
            let msg = "what is bound at multiplicity 0 must end and perform nothing: it is made of \
                       values, pure primitives and calls of total definitions";
            self.errors.push(Diag::new(Code::E309, rhs.span, msg));
            return;
        }
        let spent = used.uses().find(|(x, _)| {
            let t = self.ctx.get(x).map(|(_, t)| self.env.datas.ceil(t));
            t == Some(Mult::One)
        });
        if let Some((x, u)) = spent {
            let msg = format!(
                "{} can be used once, and what is bound at multiplicity 0 cannot mention it",
                named(x)
            );
            self.errors.push(Diag::new(Code::E309, u.at, msg));
        }
    }

    /// Whether `e`, whose row is `<>`, is erasable (C.3). `bound` has the names bound around it inside
    /// the computation, and whether each one stands for an instantiation of a total definition.
    fn erasable<'t>(&self, e: &'t Term, bound: &mut Vec<(&'t Id, bool)>) -> bool {
        let depth = bound.len();
        let mut e = e;
        while let TermKind::Let { x, rhs, body, .. } = &e.kind {
            if !self.erasable(rhs, bound) {
                return false;
            }
            let total = matches!(&rhs.kind, TermKind::Inst { def, .. } if self.env.is_total(def));
            bound.push((x, total));
            e = body;
        }
        let ok = match &e.kind {
            TermKind::Atom(_)
            | TermKind::Fn { .. }
            | TermKind::Con { .. }
            | TermKind::Pair(..)
            | TermKind::Handler { .. }
            | TermKind::Inst { .. }
            | TermKind::Prim { .. }
            | TermKind::Unfold { .. } => true,
            TermKind::App { f, .. } => match f {
                Atom::Global(g) => self.env.is_total(g),
                Atom::Var(x) => {
                    let inner = bound.iter().rev().find(|(y, _)| *y == x);
                    inner.map_or_else(|| self.total.contains(x), |(_, total)| *total)
                }
                Atom::Lit(_) => false,
            },
            TermKind::If { t, e, .. } => self.erasable(t, bound) && self.erasable(e, bound),
            TermKind::Match { arms, .. } => arms.iter().all(|arm| {
                let depth = bound.len();
                match &arm.pat {
                    CorePat::Con(_, xs) => bound.extend(xs.iter().map(|x| (x, false))),
                    CorePat::Pair(x, y) => bound.extend([(x, false), (y, false)]),
                    CorePat::Lit(_) | CorePat::Wild => {}
                }
                let ok = self.erasable(&arm.body, bound);
                bound.truncate(depth);
                ok
            }),
            _ => false,
        };
        bound.truncate(depth);
        ok
    }

    /// What `rhs`, whose row `r` is multishot, is called in E-305.
    fn many(&self, rhs: &Term, r: &Row) -> Arc<str> {
        match &rhs.kind {
            TermKind::Do { effect, op, .. } => {
                format!("the operation `{op}` of the multishot effect `{effect}`").into()
            }
            TermKind::App {
                f: Atom::Var(f) | Atom::Global(f),
                ..
            } if source_name(f).is_some() => format!(
                "the call of {}, whose row `{}` is multishot",
                named(f),
                print::row(r)
            )
            .into(),
            _ => format!("a computation whose row `{}` is multishot", print::row(r)).into(),
        }
    }

    /// `check` for a term that is not a `let`.
    fn check_last(
        &mut self,
        e: &Term,
        want: &Type,
        eps: Expected<'_>,
    ) -> Result<(Row, Usage), Diag> {
        let at = e.span;
        let pure = Row::default();
        match (&e.kind, want.unrefined()) {
            // (If)
            (TermKind::If { c, t, e }, _) => {
                self.atom_against(c, &BOOL, at)?;
                let (r1, u1) = self.check(t, want, eps)?;
                let (r2, u2) = self.check(e, want, eps)?;
                Ok((self.both(&r1, &r2, at)?, Usage::of(c, at).add(u1.max(u2))))
            }
            (TermKind::Match { scrut, arms }, _) => self.match_(scrut, arms, want, eps, at),
            // (Abs), with the result type and the row that are expected
            (
                TermKind::Fn { params, body },
                Type::Fun {
                    params: wanted,
                    ret,
                    row,
                },
            ) => {
                if params.len() != wanted.len() {
                    let msg = format!(
                        "this function takes {} arguments, and one of {} is expected here",
                        params.len(),
                        wanted.len()
                    );
                    return error(Code::E401, at, msg);
                }
                let depth = self.ctx.len();
                let mut names = Subst::new();
                for (p, q) in params.iter().zip(wanted) {
                    let t = names.ty(&q.ty);
                    subtype(self.env, &t, &p.ty, at)?;
                    if !p.m.leq(q.m) {
                        let msg = format!(
                            "a parameter of multiplicity {} cannot stand for one of {}",
                            p.m, q.m
                        );
                        return error(Code::E401, at, msg);
                    }
                    self.params(std::slice::from_ref(p), at)?;
                    if let Some(y) = &q.name {
                        let x = p.name.clone().filter(|x| !x.is_wildcard());
                        let x = x.unwrap_or_else(|| self.unnamed());
                        names.atom(y, &Atom::Var(x));
                    }
                }
                let ret = names.ty(ret);
                let (_, used) = self.check(body, &ret, Some(row))?;
                let used = self.pop(depth, used, at);
                Ok((pure, used.scale_for(Mult::Many, &FUNCTION)))
            }
            // (Con)
            (TermKind::Con { ctor, args }, Type::Data(d, s)) => {
                let (own, _) = self.ctor(ctor, args.len(), at)?;
                if own.id != *d {
                    let msg = format!(
                        "`{ctor}` is a value of `{}`, and `{}` is expected here",
                        own.id,
                        print::ty(want)
                    );
                    return error(Code::E401, at, msg);
                }
                self.con(ctor, args, s, at)?;
                Ok((pure, sum(args, at)))
            }
            (TermKind::Pair(a, b), Type::Pair(t1, t2)) => {
                self.atom_against(a, t1, at)?;
                self.atom_against(b, t2, at)?;
                Ok((pure, Usage::of(a, at).add(Usage::of(b, at))))
            }
            (TermKind::Handler { effect, ret, ops }, Type::Hnd { .. }) => {
                let used = self.handler(effect, ret, ops, want.unrefined(), at)?;
                Ok((pure, used))
            }
            // (New)
            (TermKind::New(a), Type::RefCell(t)) => {
                self.atom_against(a, t, at)?;
                Ok((self.perform(st(), eps, at)?, Usage::of(a, at)))
            }
            // (Sub)
            _ => {
                let (t, row, used) = self.infer(e, eps)?;
                subtype(self.env, &t, want, at)?;
                Ok((row, used))
            }
        }
    }

    /// (Match), (MatchPair) and (MatchLit)
    fn match_(
        &mut self,
        scrut: &Atom,
        arms: &[Arm],
        want: &Type,
        eps: Expected<'_>,
        at: Span,
    ) -> Result<(Row, Usage), Diag> {
        let t = self.atom(scrut, at)?;
        let t = t.unrefined();
        let depth = self.ctx.len();
        let mut row = Row::default();
        let mut used = Usage::default();
        let other = |found: &str| {
            let msg = format!(
                "this pattern is {found}, and the value has the type `{}`",
                print::ty(t)
            );
            error(Code::E401, at, msg)
        };
        let mut seen: HashSet<&Id> = HashSet::new();
        for (i, arm) in arms.iter().enumerate() {
            match (&arm.pat, t) {
                (CorePat::Con(c, xs), Type::Data(d, s)) => {
                    let (own, _) = self.ctor(c, xs.len(), at)?;
                    if own.id != *d {
                        return other(&format!("of the type `{}`", own.id));
                    }
                    let fields = self.fields(c, xs.len(), s, at)?;
                    for (x, t) in xs.iter().zip(fields) {
                        self.push_at_ceiling(x, t, at)?;
                    }
                    seen.insert(c);
                }
                (CorePat::Pair(x, y), Type::Pair(a, b)) if arms.len() == 1 => {
                    self.push_at_ceiling(x, (**a).clone(), at)?;
                    self.push_at_ceiling(y, (**b).clone(), at)?;
                }
                (CorePat::Lit(l), Type::Base(b)) if lit_type(l) == *b => {}
                (CorePat::Wild, Type::Data(..)) => {}
                (CorePat::Wild, Type::Base(_)) if i + 1 == arms.len() => {}
                (CorePat::Con(c, _), _) => return other(&format!("the constructor `{c}`")),
                (CorePat::Pair(..), _) => return other("a pair"),
                (CorePat::Lit(_), _) => return other("a literal"),
                (CorePat::Wild, _) => return other("a wildcard"),
            }
            let (r, u) = self.check(&arm.body, want, eps)?;
            row = self.both(&row, &r, at)?;
            used = used.max(self.pop(depth, u, at));
        }
        // Exhaustive arms (E-207).
        let missing = match t {
            _ if arms.iter().any(|a| a.pat == CorePat::Wild) => None,
            Type::Data(d, _) => {
                let ctors = self.env.datas.get(d).and_then(|d| d.ctors.as_ref());
                match ctors {
                    Some(cs) => {
                        let missing = cs.iter().find(|c| !seen.contains(&c.id));
                        missing.map(|c| c.id.to_string())
                    }
                    None => Some("_".to_string()),
                }
            }
            Type::Pair(..) if arms.len() == 1 => None,
            _ => Some("_".to_string()),
        };
        match missing {
            None => Ok((row, Usage::of(scrut, at).add(used))),
            Some(c) => error(Code::E207, at, format!("no arm of this match covers `{c}`")),
        }
    }

    /// (Handler)
    fn handler(
        &mut self,
        effect: &Id,
        ret: &(Id, std::sync::Arc<Term>),
        ops: &[OpClause],
        want: &Type,
        at: Span,
    ) -> Result<Usage, Diag> {
        let Type::Hnd {
            effect: wanted,
            arg,
            ret: result,
            row,
        } = want
        else {
            return needs_type("a handler", at);
        };
        if effect != wanted {
            let msg = format!("this handles `{effect}`, and a handler of `{wanted}` is expected");
            return error(Code::E405, at, msg);
        }
        let Some(decl) = self.env.effect(effect) else {
            return error(Code::E202, at, format!("there is no effect `{effect}`"));
        };
        for (i, c) in ops.iter().enumerate() {
            let known = decl.ops.iter().any(|o| o.id == c.op);
            if !known || ops[..i].iter().any(|d| d.op == c.op) {
                let msg = format!("the clause `{}` is one too many for `{effect}`", c.op);
                return error(Code::E405, at, msg);
            }
        }
        let depth = self.ctx.len();
        self.push_at_ceiling(&ret.0, (**arg).clone(), at)?;
        let (_, u) = self.check(&ret.1, result, Some(row))?;
        let mut used = self.pop(depth, u, ret.1.span);
        for o in &decl.ops {
            let Some(c) = ops.iter().find(|c| c.op == o.id) else {
                let msg = format!("this handler of `{effect}` has no clause for `{}`", o.id);
                return error(Code::E405, at, msg);
            };
            let kappa = if decl.multishot {
                Kappa::Many
            } else {
                Kappa::One
            };
            let k = Type::Cont {
                kappa,
                arg: Arc::new(o.ret.clone()),
                ret: result.clone(),
                row: row.clone(),
            };
            self.push_at_ceiling(&c.x, o.arg.clone(), at)?;
            self.push_at_ceiling(&c.k, k, at)?;
            let (_, u) = self.check(&c.body, result, Some(row))?;
            used = used.max(self.pop(depth, u, c.body.span));
        }
        Ok(used.scale_for(Mult::Many, &Why::Capture("handler")))
    }
}

const FUNCTION: Why = Why::Capture("function value");

/// The usage of atoms, one after the other.
fn sum(args: &[Atom], at: Span) -> Usage {
    let each = args.iter().map(|a| Usage::of(a, at));
    each.fold(Usage::default(), Usage::add)
}

/// The error of a binder of multiplicity `m` that is used as `u` says (C.9).
fn overuse(x: &Id, m: Mult, u: &Use) -> Diag {
    let x = named(x);
    if m == Mult::Zero {
        let msg = format!("{x} has multiplicity 0: it does not exist when the program runs");
        return Diag::new(Code::E302, u.at, msg);
    }
    match &u.why {
        Why::Plain => {
            let msg = format!("{x} has multiplicity 1, and this is another use of it");
            Diag::new(Code::E301, u.at, msg)
        }
        Why::Argument => {
            let msg = format!(
                "{x} has multiplicity 1, and it is given here to a parameter that may be used many times"
            );
            Diag::new(Code::E301, u.at, msg)
        }
        Why::Gate(what, at) => {
            let msg = format!(
                "{x} has multiplicity 1 and is used after {what}: what follows may run many times"
            );
            let msg_there = format!("{x} is used here");
            Diag::new(Code::E305, *at, msg).with_note(Note {
                span: Some(u.at),
                msg: msg_there,
            })
        }
        Why::Capture(what) => {
            let msg = format!(
                "{x} has multiplicity 1, and a {what}, which may run many times, captures it; pass it \
                 as an argument"
            );
            Diag::new(Code::E307, u.at, msg)
        }
    }
}

/// E-306, for the binder `x:m t`, whose multiplicity does not fit its type.
pub(crate) fn unfit(x: &Id, m: Mult, t: &Type, at: Span) -> Diag {
    let msg = format!(
        "{} is bound at multiplicity {m}, and a value of the type `{}` can be used once: only 1 fits it",
        named(x),
        print::ty(t)
    );
    Diag::new(Code::E306, at, msg)
}

/// E-308, for `what`, of the type `t`.
pub(crate) fn once_only(t: &Type, what: &str, at: Span) -> Diag {
    let msg = format!(
        "a value of the type `{}` can be used once, and {what} may be used many times",
        print::ty(t)
    );
    Diag::new(Code::E308, at, msg)
}

fn st() -> Row {
    Row {
        labels: vec![Id::new("ST")],
        tail: None,
    }
}

fn lit_type(l: &Lit) -> BaseTy {
    match l {
        Lit::Int(_) => BaseTy::Int,
        Lit::Bool(_) => BaseTy::Bool,
        Lit::Str(_) => BaseTy::Str,
        Lit::Unit => BaseTy::Unit,
    }
}

fn wrong_number<T>(takes: usize, has: usize, at: Span) -> Result<T, Diag> {
    let msg = format!("this takes {takes} arguments, and here it has {has}");
    error(Code::E402, at, msg)
}

/// The message of E-408.
pub fn no_equality(t: &Type) -> String {
    format!(
        "`=` and `!=` are not defined at the type `{}` (P.2)",
        print::ty(t)
    )
}
