//! Types, rows and predicates: names, aliases, and the sugar of A.7.

use crate::infer::{fields, has_unknown, record, show, unknown};
use crate::{Elab, MAX_TYPE_NODES};
use std::sync::Arc;
use verai_core::{Atom, BigInt, Id, Kappa, Lit, Mult, PTerm, Param, Pred, Row, Type};
use verai_syntax::ast::{self, Name, PTermKind, PredKind, RowKind, TyKind};
use verai_syntax::{Code, Span};
use verai_types::no_handler;

/// The most instances that one bounded quantifier may have (4.6).
const MAX_INSTANCES: usize = 256;
/// The most instances that nested quantifiers may have together.
const MAX_NESTED_INSTANCES: usize = 256 * 256;

pub(crate) fn mult(m: ast::Mult) -> Mult {
    match m {
        ast::Mult::Zero => Mult::Zero,
        ast::Mult::One => Mult::One,
        ast::Mult::Many => Mult::Many,
    }
}

/// The value of an integer literal: decimal digits (A.1).
pub(crate) fn int(digits: &str) -> BigInt {
    digits.parse().unwrap_or_default()
}

/// `t1, ..., tn` as a right-nested pair.
pub(crate) fn nest(mut ts: Vec<Type>) -> Type {
    let mut t = ts.pop().unwrap_or(Type::UNIT);
    while let Some(s) = ts.pop() {
        t = Type::Pair(Arc::new(s), Arc::new(t));
    }
    t
}

impl<'a> Elab<'a> {
    /// The ceiling of a type (Definition 2.2).
    pub(crate) fn ceil(&self, t: &Type) -> Mult {
        let mut t = t;
        loop {
            match t {
                Type::Pair(a, b) => {
                    if self.ceil(a) == Mult::One {
                        return Mult::One;
                    }
                    t = b;
                }
                Type::Data(_, ts) if fields(t).is_some() => {
                    let one = ts.iter().any(|t| self.ceil(t) == Mult::One);
                    return if one { Mult::One } else { Mult::Many };
                }
                Type::Data(d, _) if self.datas.get(d.as_str()).is_some_and(|d| d.affine) => {
                    return Mult::One;
                }
                Type::Cont {
                    kappa: Kappa::One, ..
                } => return Mult::One,
                _ => return Mult::Many,
            }
        }
    }

    /// The multiplicity of a parameter of the type `t`: what is written, which must fit the
    /// type (E-306, 2.2), or the ceiling.
    fn param_mult(&mut self, m: Option<&ast::MultAnn>, t: &Type) -> Mult {
        let ceil = self.ceil(t);
        let Some(m) = m else { return ceil };
        let written = mult(m.mult);
        if !written.leq(ceil) || (written == Mult::Zero && ceil == Mult::One) {
            let msg = format!(
                "the multiplicity {written} is written here, and a value of the type `{}` can be used once: only 1 fits it",
                show(t)
            );
            let at = self.place(m.span);
            self.error(Code::E306, at, msg);
        }
        written
    }

    /// Reports the type `t` of `what`, which may be used many times, if its values can be used once
    /// (E-308).
    pub(crate) fn unrestricted(&mut self, t: &Type, what: &str, span: Span) {
        if self.ceil(t) == Mult::One {
            let msg = format!(
                "a value of the type `{}` can be used once, and {what} may be used many times",
                show(t)
            );
            let at = self.place(span);
            self.error(Code::E308, at, msg);
        }
    }

    /// The parameters of a definition, a primitive or a function value, which stay in scope. An
    /// empty list stands for one parameter `_: Unit` (A.2).
    pub(crate) fn params(&mut self, ps: &'a [ast::Param]) -> Vec<Param> {
        if ps.is_empty() {
            return vec![Param {
                name: Some(Id::wildcard()),
                m: Mult::Many,
                ty: Type::UNIT,
            }];
        }
        let first = self.scope.len();
        let mut out = Vec::new();
        for p in ps {
            let ty = self.ty_of(Some(&p.name), &p.ty);
            if self.scope.has_since(first, &p.name.text) {
                self.duplicate("parameter", &p.name);
            }
            let x = self.bind(&p.name.text);
            self.declare(&x, ty.clone());
            out.push(Param {
                m: self.param_mult(p.mult.as_ref(), &ty),
                name: Some(x),
                ty,
            });
        }
        out
    }

    // ---- rows ------------------------------------------------------------------------------------

    pub(crate) fn opt_row(&mut self, r: Option<&'a ast::Row>) -> Row {
        r.map(|r| self.row(r)).unwrap_or_default()
    }

    pub(crate) fn row(&mut self, r: &'a ast::Row) -> Row {
        match &r.kind {
            RowKind::Var(v) => Row {
                labels: Vec::new(),
                tail: Some(self.row_var(v)),
            },
            RowKind::Labels { labels, tail } => Row {
                labels: labels.iter().map(|l| self.label(l)).collect(),
                tail: tail.as_ref().map(|v| self.row_var(v)),
            },
        }
    }

    fn row_var(&mut self, v: &Name) -> Id {
        if !self.row_vars.contains(&v.text) {
            self.unbound(v, "row variable");
        }
        Id::new(&v.text)
    }

    /// The effect of a handler or of its type, which is not a native one (C.1).
    pub(crate) fn handled(&mut self, l: &Name) -> Id {
        if let Some(prim) = self.native.get(&l.text) {
            let msg = no_handler(&l.text, prim);
            self.error(Code::E405, l.span, msg);
        }
        self.label(l)
    }

    fn label(&mut self, l: &Name) -> Id {
        if !matches!(l.text.as_str(), "IO" | "ST") && !self.effects.contains_key(&l.text) {
            self.unbound(l, "effect");
        }
        Id::new(&l.text)
    }

    // ---- types -----------------------------------------------------------------------------------

    /// A binder inside a type, for values of the type `ty`: the name of the source, unless a variable in
    /// scope has it, or one of the place that uses an alias: an argument of the alias may mention it.
    fn ty_binder(&mut self, name: &str, ty: &Type) -> Id {
        let mut id = Id::new(name);
        // `unique` counts the names of the binders of terms, and one that a type binds may be taken too.
        while self.scope.has_id(&id) || self.hidden.iter().any(|s| s.has_id(&id)) {
            id = self.unique(name);
        }
        self.scope.push(name, id.clone());
        self.binders.push((id.clone(), ty.clone()));
        id
    }

    pub(crate) fn ty(&mut self, t: &'a ast::Ty) -> Type {
        self.ty_nodes = 0;
        self.ty_inner(t)
    }

    /// The type written for the variable `x`, whose name a refinement of that type may repeat (4.1).
    pub(crate) fn ty_of(&mut self, x: Option<&Name>, t: &'a ast::Ty) -> Type {
        self.ty_nodes = 0;
        self.named_by(x, t)
    }

    fn named_by(&mut self, x: Option<&Name>, t: &'a ast::Ty) -> Type {
        self.refining = x.map(|x| x.text.clone());
        let t = self.ty_inner(t);
        self.refining = None;
        t
    }

    /// Reports a binder that repeats the name of a variable in scope (E-210). `own` is the name of the
    /// variable whose type it is in, which it may repeat.
    fn repeated(&mut self, x: &Name, own: Option<&str>) {
        let taken = self.scope.get(&x.text).is_some();
        if taken && own != Some(x.text.as_str()) {
            let msg = format!(
                "`{0}` is already the name of a variable in scope, and this contract would not be about \
                 it; give the binder another name",
                x.text
            );
            self.error(Code::E210, x.span, msg);
        }
    }

    /// The place of a fault of a type: where an alias is used, if the type is what one stands for.
    fn place(&self, span: Span) -> Span {
        match self.expanding.first() {
            Some((_, at)) if !self.declaring_alias => *at,
            _ => span,
        }
    }

    fn boxed(&mut self, t: &'a ast::Ty) -> Arc<Type> {
        Arc::new(self.ty_inner(t))
    }

    fn ty_inner(&mut self, t: &'a ast::Ty) -> Type {
        if !self.count(1, t) {
            return unknown();
        }
        // Only a refinement around the whole type is about the variable.
        let own = match &t.kind {
            TyKind::Refine { .. } => self.refining.take(),
            TyKind::Paren(_) => None,
            _ => {
                self.refining = None;
                None
            }
        };
        match &t.kind {
            TyKind::Base(b) => Type::Base(*b),
            TyKind::Paren(t) => self.ty_inner(t),
            TyKind::Var(v) => {
                let Some(size) = self.ty_vars.get(&v.text).map(|(_, n)| *n) else {
                    self.unbound(v, "type variable");
                    return unknown();
                };
                let fits = self.count(size, t);
                match self.ty_vars.get(&v.text) {
                    Some((t, _)) if fits => t.clone(),
                    _ => unknown(),
                }
            }
            TyKind::Named { name, args } => self.named(name, args),
            TyKind::Ref(content) => {
                let t = self.boxed(content);
                self.unrestricted(&t, "the content of a reference", content.span);
                Type::RefCell(t)
            }
            TyKind::Cap(p) => {
                if !self.permissions.contains(&p.text) {
                    self.unbound(p, "permission");
                }
                Type::Cap(Id::new(&p.text))
            }
            TyKind::Tuple(ts) if !self.parts_fit(ts.len(), t.span) => unknown(),
            TyKind::Record(fs) if !self.parts_fit(fs.len(), t.span) => unknown(),
            TyKind::Tuple(ts) => nest(ts.iter().map(|t| self.ty_inner(t)).collect()),
            // A record type denotes the right-nested pairs of its fields (A.3).
            TyKind::Record(fs) => {
                let mut names: Vec<&str> = Vec::new();
                for f in fs {
                    if names.contains(&f.name.text.as_str()) {
                        let msg = format!("the field `{}` is written twice", f.name.text);
                        self.error(Code::E204, f.name.span, msg);
                    }
                    names.push(&f.name.text);
                }
                record(&names, fs.iter().map(|f| self.ty_inner(&f.ty)).collect())
            }
            TyKind::Refine { var, base, pred } => {
                let base = self.boxed(base);
                self.refined.push(((*base).clone(), self.place(t.span)));
                self.repeated(var, own.as_deref());
                // If its type cannot be refined, that is what is reported.
                let x = self.ty_binder(&var.text, &Type::UNIT);
                let pred = self.pred(pred);
                self.scope.pop();
                self.binders.pop();
                Type::Refined { x, base, pred }
            }
            TyKind::Fun { params, ret, row } => {
                let depth = self.scope.len();
                let binders = self.binders.len();
                let mut ps = Vec::new();
                for p in params {
                    let ty = self.named_by(p.name.as_ref(), &p.ty);
                    if let Some(x) = &p.name
                        && self.scope.has_since(depth, &x.text)
                    {
                        self.duplicate("parameter", x);
                    }
                    ps.push(Param {
                        m: self.param_mult(p.mult.as_ref(), &ty),
                        name: p.name.as_ref().map(|n| self.ty_binder(&n.text, &ty)),
                        ty,
                    });
                }
                let ret = self.boxed(ret);
                let row = self.opt_row(row.as_deref());
                self.scope.truncate(depth);
                self.binders.truncate(binders);
                Type::Fun {
                    params: ps,
                    ret,
                    row,
                }
            }
            TyKind::Arrow {
                arg,
                mult: m,
                ret,
                row,
            } => {
                let ty = self.ty_inner(arg);
                let m = self.param_mult(Some(m), &ty);
                Type::Fun {
                    params: vec![Param { name: None, m, ty }],
                    ret: self.boxed(ret),
                    row: self.opt_row(row.as_deref()),
                }
            }
            TyKind::Hnd {
                effect,
                arg,
                ret,
                row,
            } => Type::Hnd {
                effect: self.handled(effect),
                arg: self.boxed(arg),
                ret: self.boxed(ret),
                row: self.row(row),
            },
            TyKind::Cont {
                mult: m,
                arg,
                ret,
                row,
            } => Type::Cont {
                kappa: if m.mult == ast::Mult::One {
                    Kappa::One
                } else {
                    Kappa::Many
                },
                arg: self.boxed(arg),
                ret: self.boxed(ret),
                row: self.row(row),
            },
            TyKind::Ext(x) => match *x {},
        }
    }

    /// Counts `n` more nodes of the type being made; false when there are too many.
    fn count(&mut self, n: usize, t: &ast::Ty) -> bool {
        self.ty_nodes = self.ty_nodes.saturating_add(n);
        if self.ty_nodes >= MAX_TYPE_NODES && !self.too_large {
            self.too_large = true;
            let msg = "this type is too large once its aliases are expanded";
            self.not_yet(t.span, msg);
        }
        !self.too_large
    }

    fn named(&mut self, name: &'a Name, args: &'a [ast::Ty]) -> Type {
        let mut sizes = Vec::new();
        let mut ts = Vec::new();
        for t in args {
            let before = self.ty_nodes;
            ts.push(self.ty_inner(t));
            sizes.push(self.ty_nodes - before);
        }
        let written = args;
        let args = ts;
        let alias = self.aliases.get(&name.text).copied();
        let arity = match (alias, self.datas.get(&name.text)) {
            (Some(a), _) => a.params.len(),
            (None, Some(d)) => d.arity,
            (None, None) => {
                self.unbound(name, "type");
                return unknown();
            }
        };
        if arity != args.len() {
            let msg = format!(
                "the type `{}` takes {arity} arguments, and here it has {}",
                name.text,
                args.len()
            );
            self.error(Code::E204, name.span, msg);
            return unknown();
        }
        let Some(a) = alias else {
            let d = Id::new(&name.text);
            for (i, (t, w)) in args.iter().zip(written).enumerate() {
                self.unrestricted(t, &format!("a type argument of `{}`", name.text), w.span);
                let at = self.place(w.span);
                self.applied.push((d.clone(), i, t.clone(), at));
            }
            return Type::Data(d, args);
        };
        if self.expanding.iter().any(|(n, _)| *n == name.text) {
            let msg = format!("the alias `{}` stands for itself", name.text);
            self.error(Code::E202, name.span, msg);
            return unknown();
        }
        // The body of an alias sees its parameters and nothing of the place that uses it.
        let names = a.params.iter().map(|p| p.text.clone());
        let vars = names.zip(args.into_iter().zip(sizes)).collect();
        let vars = std::mem::replace(&mut self.ty_vars, vars);
        let rows = std::mem::take(&mut self.row_vars);
        let scope = std::mem::take(&mut self.scope);
        self.hidden.push(scope);
        self.expanding.push((name.text.clone(), name.span));
        let t = self.ty_inner(&a.ty);
        self.expanding.pop();
        self.scope = self.hidden.pop().unwrap_or_default();
        self.row_vars = rows;
        self.ty_vars = vars;
        t
    }

    // ---- predicates ------------------------------------------------------------------------------

    fn pred(&mut self, p: &'a ast::Pred) -> Pred {
        match &p.kind {
            PredKind::Paren(p) => self.pred(p),
            PredKind::Implies(a, b) => Pred::Implies(self.pred_box(a), self.pred_box(b)),
            PredKind::Or(a, b) => Pred::Or(self.pred_box(a), self.pred_box(b)),
            PredKind::And(a, b) => Pred::And(self.pred_box(a), self.pred_box(b)),
            PredKind::Not(a) => Pred::Not(self.pred_box(a)),
            PredKind::Cmp { op, lhs, rhs } => Pred::Cmp(*op, self.pterm(lhs), self.pterm(rhs)),
            PredKind::Term(t) => Pred::Term(self.pterm(t)),
            PredKind::Forall { var, lo, hi, body } => self.forall(p, var, (lo, hi), body),
        }
    }

    fn pred_box(&mut self, p: &'a ast::Pred) -> Box<Pred> {
        Box::new(self.pred(p))
    }

    /// `forall i in [n1, n2). phi`: the conjunction of the instances (4.6).
    fn forall(
        &mut self,
        p: &'a ast::Pred,
        var: &Name,
        (lo, hi): (&str, &str),
        body: &'a ast::Pred,
    ) -> Pred {
        let truth = Pred::Term(PTerm::Lit(Lit::Bool(true)));
        if instances(p) > MAX_NESTED_INSTANCES || length(lo, hi) > MAX_INSTANCES {
            let msg = format!(
                "a bounded quantifier may have at most {MAX_INSTANCES} instances; a total \
                 recursive predicate and a lemma say the same for any number (4.5)"
            );
            self.error(Code::E506, p.span, msg);
            return truth;
        }
        self.repeated(var, None);
        let i = self.ty_binder(&var.text, &Type::UNIT);
        let phi = self.pred(body);
        self.scope.pop();
        self.binders.pop();
        let first = int(lo);
        let mut all = (0..length(lo, hi))
            .rev()
            .map(|k| phi.instance(&i, &(&first + k)));
        let Some(last) = all.next() else {
            return truth;
        };
        all.fold(last, |rest, q| Pred::And(Box::new(q), Box::new(rest)))
    }

    fn pterm_box(&mut self, t: &'a ast::PTerm) -> Box<PTerm> {
        Box::new(self.pterm(t))
    }

    pub(crate) fn pterm(&mut self, t: &'a ast::PTerm) -> PTerm {
        match &t.kind {
            PTermKind::Paren(t) => self.pterm(t),
            PTermKind::Binary { op, lhs, rhs } => {
                PTerm::Bin(*op, self.pterm_box(lhs), self.pterm_box(rhs))
            }
            PTermKind::Neg(t) => PTerm::Neg(self.pterm_box(t)),
            PTermKind::Var(x) => match self.lookup(&x.text).cloned() {
                Some(id) => {
                    self.mention(&id, x);
                    PTerm::Var(id)
                }
                None => {
                    let msg = format!("the predicate uses `{}`, which is not in scope", x.text);
                    self.error(Code::E501, x.span, msg);
                    PTerm::Lit(Lit::Unit)
                }
            },
            PTermKind::Int(n) => PTerm::Lit(Lit::Int(int(n))),
            PTermKind::Str(s) => PTerm::Lit(Lit::Str(s.as_str().into())),
            PTermKind::Bool(b) => PTerm::Lit(Lit::Bool(*b)),
            PTermKind::Unit => PTerm::Lit(Lit::Unit),
            PTermKind::Pair(a, b) => PTerm::Pair(self.pterm_box(a), self.pterm_box(b)),
            PTermKind::If { cond, then, els } => PTerm::If(
                self.pred_box(cond),
                self.pterm_box(then),
                self.pterm_box(els),
            ),
            PTermKind::Ctor { name, args } => {
                let id = self.ctor(name, args.len());
                PTerm::Con(id, args.iter().map(|t| self.pterm(t)).collect())
            }
            PTermKind::Call { func, args } => {
                if !self.globals.contains_key(&func.text) {
                    let msg = format!("there is no definition `{}`", func.text);
                    self.error(Code::E201, func.span, msg);
                }
                let args = args.iter().map(|t| self.pterm(t)).collect();
                PTerm::Call(Id::new(&func.text), args)
            }
        }
    }

    /// Notes that a predicate mentions `x`, the variable `id`: its type has to be refinable (C.1). If
    /// the type is not known yet, the core checker says so.
    fn mention(&mut self, id: &Id, x: &Name) {
        let inner = self.binders.iter().rev().find(|(y, _)| y == id);
        let t = match inner {
            Some((_, t)) => t.clone(),
            None => self.atom_ty(&Atom::Var(id.clone())),
        };
        if !has_unknown(&t) {
            let at = self.place(x.span);
            self.mentioned.push((t, x.text.clone(), at));
        }
    }

    /// The constructor `name` applied to `n` arguments (E-202, E-204).
    pub(crate) fn ctor(&mut self, name: &Name, n: usize) -> Id {
        let Some(c) = self.ctors.get(&name.text) else {
            self.unbound(name, "constructor");
            return Id::new(&name.text);
        };
        let (id, arity) = (c.id.clone(), c.arity);
        if arity != n {
            let msg = format!(
                "the constructor `{}` takes {arity} arguments, and here it has {n}",
                name.text
            );
            self.error(Code::E204, name.span, msg);
        }
        id
    }
}

/// How many integers there are in `[lo, hi)`, or `usize::MAX` if they do not fit.
fn length(lo: &str, hi: &str) -> usize {
    let n = int(hi) - int(lo);
    if n < BigInt::from(0) {
        0
    } else {
        usize::try_from(n).unwrap_or(usize::MAX)
    }
}

/// How many instances of its innermost predicates `p` expands to, at least 1.
fn instances(p: &ast::Pred) -> usize {
    match &p.kind {
        PredKind::Paren(p) | PredKind::Not(p) => instances(p),
        PredKind::Implies(a, b) | PredKind::Or(a, b) | PredKind::And(a, b) => {
            instances(a).saturating_add(instances(b))
        }
        PredKind::Forall { lo, hi, body, .. } => {
            length(lo, hi).saturating_mul(instances(body)).max(1)
        }
        _ => 1,
    }
}
