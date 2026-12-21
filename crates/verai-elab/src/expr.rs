//! Expressions: resolution, desugaring and A-normalisation (A.7, steps 1 to 3).

use crate::{Elab, Global};
use std::sync::Arc;
use verai_core::{
    Arm, Atom, CorePat, Id, Lit, Mult, OpClause, Param, PrimOp, Term, TermKind, Type,
};
use verai_syntax::ast::{self, BinOp, Binder, Expr, ExprKind, LetLhs, Name};
use verai_syntax::{Code, Span};

/// The computations that A-normalisation takes out of an expression, in evaluation order.
#[derive(Default)]
pub(crate) struct Binds(Vec<(Id, Term)>);

/// `let x = rhs in body`, without a multiplicity or a type: the source writes none.
pub(crate) fn bind_to(x: Id, rhs: Arc<Term>, body: Arc<Term>, span: Span) -> Term {
    let (m, ty) = (None, None);
    let kind = TermKind::Let {
        x,
        m,
        ty,
        rhs,
        body,
    };
    Term::new(kind, span)
}

impl Binds {
    /// The bindings around `t`.
    pub(crate) fn wrap(self, t: Term) -> Term {
        self.0.into_iter().rev().fold(t, |body, (x, rhs)| {
            let span = body.span;
            bind_to(x, Arc::new(rhs), Arc::new(body), span)
        })
    }
}

fn unit(span: Span) -> Term {
    Term::atom(Atom::Lit(Lit::Unit), span)
}

fn boolean(b: bool, span: Span) -> Term {
    Term::atom(Atom::Lit(Lit::Bool(b)), span)
}

/// `e` without the parentheses around it.
fn strip(mut e: &Expr) -> &Expr {
    while let ExprKind::Paren(inner) = &e.kind {
        e = inner;
    }
    e
}

impl<'a> Elab<'a> {
    /// `e` as an operand: itself if it is an atom, and otherwise a fresh variable, bound in `binds`.
    pub(crate) fn operand(&mut self, e: &'a Expr, binds: &mut Binds) -> Atom {
        let t = self.expr(e);
        if let TermKind::Atom(a) = &t.kind {
            return a.clone();
        }
        let x = self.fresh();
        binds.0.push((x.clone(), t));
        Atom::Var(x)
    }

    fn operands(&mut self, es: impl IntoIterator<Item = &'a Expr>, binds: &mut Binds) -> Vec<Atom> {
        es.into_iter().map(|e| self.operand(e, binds)).collect()
    }

    fn arc(&mut self, e: &'a Expr) -> Arc<Term> {
        Arc::new(self.expr(e))
    }

    /// A form whose parts are all operands.
    fn simple(
        &mut self,
        span: Span,
        es: impl IntoIterator<Item = &'a Expr>,
        make: impl FnOnce(&mut std::vec::IntoIter<Atom>) -> Option<TermKind>,
    ) -> Term {
        let mut binds = Binds::default();
        let mut atoms = self.operands(es, &mut binds).into_iter();
        match make(&mut atoms) {
            Some(kind) => binds.wrap(Term::new(kind, span)),
            // As many atoms come back as expressions were given, so this does not happen.
            None => unit(span),
        }
    }

    pub(crate) fn expr(&mut self, e: &'a Expr) -> Term {
        let span = e.span;
        match &e.kind {
            ExprKind::Paren(inner) => self.expr(inner),
            ExprKind::Int(n) => Term::atom(Atom::Lit(Lit::Int(crate::types::int(n))), span),
            ExprKind::Str(s) => Term::atom(Atom::Lit(Lit::Str(s.as_str().into())), span),
            ExprKind::Bool(b) => boolean(*b, span),
            ExprKind::Unit => unit(span),
            ExprKind::Var(x) => self.var(x),
            ExprKind::Let { lhs, rhs, body } => self.let_(span, lhs, rhs, body),
            ExprKind::Seq(a, b) => {
                let rhs = self.arc(a);
                let body = self.arc(b);
                bind_to(Id::wildcard(), rhs, body, span)
            }
            ExprKind::If { cond, then, els } => {
                let mut binds = Binds::default();
                let c = self.operand(cond, &mut binds);
                let t = self.arc(then);
                let e = self.arc(els);
                binds.wrap(Term::new(TermKind::If { c, t, e }, span))
            }
            ExprKind::Match { scrut, arms } => {
                let mut binds = Binds::default();
                let scrut = self.operand(scrut, &mut binds);
                let t = self.match_(span, scrut, arms);
                binds.wrap(t)
            }
            ExprKind::Fn { params, body, .. } => {
                let depth = self.scope.len();
                let params = self.params(params);
                let body = self.arc(body);
                self.scope.truncate(depth);
                self.fn_annotations(e);
                Term::new(TermKind::Fn { params, body }, span)
            }
            ExprKind::Handle { body, handler } => {
                let mut binds = Binds::default();
                let handler = self.operand(handler, &mut binds);
                let body = self.arc(body);
                binds.wrap(Term::new(TermKind::Handle { body, handler }, span))
            }
            ExprKind::Binary { op, lhs, rhs } => self.binary(span, *op, lhs, rhs),
            ExprKind::Unary { op, operand } => self.simple(span, [&**operand], |a| {
                Some(TermKind::Prim {
                    op: PrimOp::Un(*op),
                    args: a.collect(),
                })
            }),
            ExprKind::Call { callee, args } => self.call(span, callee, args),
            ExprKind::TyApp { .. } => {
                let callee = self.instantiation(e);
                self.expr(callee)
            }
            ExprKind::Field { record, field } => {
                self.expr(record);
                let msg = format!(
                    "the field `{}`: records need types to be elaborated, which come with stage 2",
                    field.text
                );
                self.not_yet(span, msg);
                unit(span)
            }
            ExprKind::Record(fields) => {
                fields.iter().for_each(|f| {
                    self.expr(&f.value);
                });
                let msg = "a record: records need types to be elaborated, which come with stage 2";
                self.not_yet(span, msg);
                unit(span)
            }
            ExprKind::Ctor { name, args } => {
                let ctor = self.ctor(name, args.len());
                self.simple(span, args, |a| {
                    let args = a.collect();
                    Some(TermKind::Con { ctor, args })
                })
            }
            ExprKind::Tuple(items) => {
                let mut binds = Binds::default();
                let mut atoms = self.operands(items, &mut binds);
                let (Some(mut b), Some(mut a)) = (atoms.pop(), atoms.pop()) else {
                    return unit(span);
                };
                // (e1, e2, e3) = (e1, (e2, e3)), the inner pairs bound first.
                while let Some(next) = atoms.pop() {
                    let x = self.fresh();
                    let pair = Term::new(TermKind::Pair(a, b), span);
                    binds.0.push((x.clone(), pair));
                    (a, b) = (next, Atom::Var(x));
                }
                binds.wrap(Term::new(TermKind::Pair(a, b), span))
            }
            ExprKind::Do { effect, op, arg } => {
                self.operation(effect, op);
                let (effect, op) = (Id::new(&effect.text), Id::new(&op.text));
                self.simple(span, [&**arg], |a| {
                    let arg = a.next()?;
                    Some(TermKind::Do { effect, op, arg })
                })
            }
            ExprKind::Resume { k, arg } => {
                let k = self.var(k);
                let TermKind::Atom(k) = &k.kind else {
                    return unit(span);
                };
                let k = k.clone();
                self.simple(span, [&**arg], |a| {
                    let arg = a.next()?;
                    Some(TermKind::Resume { k, arg })
                })
            }
            ExprKind::New(a) => self.simple(span, [&**a], |a| Some(TermKind::New(a.next()?))),
            ExprKind::Get(a) => self.simple(span, [&**a], |a| Some(TermKind::Get(a.next()?))),
            ExprKind::Put(r, v) => self.simple(span, [&**r, &**v], |a| {
                Some(TermKind::Put(a.next()?, a.next()?))
            }),
            ExprKind::Unfold { def, args } => {
                if !self.globals.contains_key(&def.text) {
                    self.unbound_variable(def);
                }
                let args = args.iter().map(|t| self.pterm(t)).collect();
                let def = Id::new(&def.text);
                Term::new(TermKind::Unfold { def, args }, span)
            }
            ExprKind::Handler {
                effect,
                ret_var,
                ret_body,
                clauses,
            } => {
                self.clauses(effect, clauses);
                let depth = self.scope.len();
                let x = self.bind(&ret_var.text);
                let ret = (x, self.arc(ret_body));
                self.scope.truncate(depth);
                let mut ops = Vec::new();
                for c in clauses {
                    if c.arg.text == c.k.text {
                        self.duplicate("clause parameter", &c.k);
                    }
                    ops.push(OpClause {
                        op: Id::new(&c.op.text),
                        x: self.bind(&c.arg.text),
                        k: self.bind(&c.k.text),
                        body: self.arc(&c.body),
                    });
                    self.scope.truncate(depth);
                }
                let effect = Id::new(&effect.text);
                Term::new(TermKind::Handler { effect, ret, ops }, span)
            }
            ExprKind::Hole(h) => Term::new(TermKind::Hole(Id::new(&h.text)), span),
            ExprKind::Ext(x) => match *x {},
        }
    }

    // ---- names -----------------------------------------------------------------------------------

    fn unbound_variable(&mut self, x: &Name) {
        let msg = format!("there is no variable or definition `{}`", x.text);
        self.error(Code::E201, x.span, msg);
    }

    fn var(&mut self, x: &'a Name) -> Term {
        if let Some(id) = self.lookup(&x.text) {
            return Term::atom(Atom::Var(id.clone()), x.span);
        }
        match self.globals.get(&x.text) {
            Some(Global::Def) => Term::atom(Atom::Global(Id::new(&x.text)), x.span),
            Some(Global::Prim(p)) => {
                let params = &p.params;
                self.primitive_value(x, params)
            }
            None => {
                self.unbound_variable(x);
                unit(x.span)
            }
        }
    }

    /// A primitive used as a value. An atom of the core is a variable, a literal or a definition, so
    /// it stands for the function that calls it.
    fn primitive_value(&mut self, x: &Name, params: &'a [ast::Param]) -> Term {
        // Its signature was elaborated, with its diagnostics, where it is declared.
        let problems = self.problems.len();
        let depth = self.scope.len();
        let vars = std::mem::take(&mut self.ty_vars);
        for p in params {
            // The type parameters of the primitive; stage 2 instantiates them.
            collect_ty_vars(&p.ty, &mut |v| {
                let t = (Type::Var(Id::new(v)), 1);
                self.ty_vars.insert(v.to_string(), t);
            });
        }
        let mut params = self.params(params);
        self.ty_vars = vars;
        self.scope.truncate(depth);
        self.problems.truncate(problems);
        if let [
            Param {
                name: Some(name), ..
            },
        ] = &mut params[..]
            && name.is_wildcard()
        {
            *name = self.fresh();
        }
        let args = params.iter().filter_map(|p| p.name.clone());
        let call = TermKind::Prim {
            op: PrimOp::Named(Id::new(&x.text)),
            args: args.map(Atom::Var).collect(),
        };
        let body = Arc::new(Term::new(call, x.span));
        Term::new(TermKind::Fn { params, body }, x.span)
    }

    /// Checks that the effect and its operation exist.
    fn operation(&mut self, effect: &Name, op: &Name) {
        let Some(e) = self.effects.get(&effect.text) else {
            return self.unbound(effect, "effect");
        };
        if !e.ops.iter().any(|o| o.name.text == op.text) {
            let msg = format!(
                "the effect `{}` has no operation `{}`",
                effect.text, op.text
            );
            self.error(Code::E202, op.span, msg);
        }
    }

    /// Checks that a handler has exactly one clause for each operation of its effect (E-405).
    fn clauses(&mut self, effect: &Name, clauses: &[ast::OpClause]) {
        let Some(e) = self.effects.get(&effect.text).copied() else {
            return self.unbound(effect, "effect");
        };
        for (i, c) in clauses.iter().enumerate() {
            let name = &c.op.text;
            let msg = if !e.ops.iter().any(|o| o.name.text == *name) {
                format!("the effect `{}` has no operation `{name}`", effect.text)
            } else if clauses[..i].iter().any(|d| d.op.text == *name) {
                format!("this handler has two clauses for `{name}`")
            } else {
                continue;
            };
            self.error(Code::E405, c.op.span, msg);
        }
        for o in &e.ops {
            if !clauses.iter().any(|c| c.op.text == o.name.text) {
                let msg = format!(
                    "this handler of `{}` has no clause for `{}`",
                    effect.text, o.name.text
                );
                self.error(Code::E405, effect.span, msg);
            }
        }
    }

    // ---- forms -----------------------------------------------------------------------------------

    fn let_(&mut self, span: Span, lhs: &'a LetLhs, rhs: &'a Expr, body: &'a Expr) -> Term {
        let depth = self.scope.len();
        let t = match lhs {
            LetLhs::Bind { binder, mult, ty } => {
                let rhs = self.arc(rhs);
                let ty = ty.as_deref().map(|t| self.ty(t));
                let m: Option<Mult> = self.mult(mult.as_ref(), ty.as_ref());
                let x = match binder {
                    Binder::Name(n) => self.bind(&n.text),
                    Binder::Wildcard(_) => Id::wildcard(),
                };
                let body = self.arc(body);
                let kind = TermKind::Let {
                    x,
                    m,
                    ty,
                    rhs,
                    body,
                };
                Term::new(kind, span)
            }
            // let (x, y) = e1 in e2  =  match e1 with (x, y) => e2
            LetLhs::Pair(a, b) => {
                let mut binds = Binds::default();
                let scrut = self.operand(rhs, &mut binds);
                if a.text == b.text {
                    self.duplicate("pattern variable", b);
                }
                let pat = CorePat::Pair(self.bind(&a.text), self.bind(&b.text));
                let body = self.arc(body);
                let arms = vec![Arm { pat, body }];
                binds.wrap(Term::new(TermKind::Match { scrut, arms }, span))
            }
        };
        self.scope.truncate(depth);
        t
    }

    fn binary(&mut self, span: Span, op: BinOp, lhs: &'a Expr, rhs: &'a Expr) -> Term {
        if !matches!(op, BinOp::And | BinOp::Or) {
            return self.simple(span, [lhs, rhs], |a| {
                Some(TermKind::Prim {
                    op: PrimOp::Bin(op),
                    args: a.collect(),
                })
            });
        }
        // e1 && e2 = if e1 then e2 else false;  e1 || e2 = if e1 then true else e2
        let mut binds = Binds::default();
        let c = self.operand(lhs, &mut binds);
        let other = self.arc(rhs);
        let short = Arc::new(boolean(op == BinOp::Or, span));
        let (t, e) = if op == BinOp::And {
            (other, short)
        } else {
            (short, other)
        };
        binds.wrap(Term::new(TermKind::If { c, t, e }, span))
    }

    /// Checks the arguments of an instantiation, which stage 1 then drops (I.2), and returns what is
    /// instantiated.
    fn instantiation(&mut self, e: &'a Expr) -> &'a Expr {
        let mut e = strip(e);
        while let ExprKind::TyApp { callee, tys, rows } = &e.kind {
            tys.iter().for_each(|t| {
                self.ty(t);
            });
            rows.iter().for_each(|r| {
                self.row(r);
            });
            e = strip(callee);
        }
        e
    }

    fn call(&mut self, span: Span, callee: &'a Expr, args: &'a [Expr]) -> Term {
        let callee = self.instantiation(callee);
        let mut binds = Binds::default();
        let prim = match &callee.kind {
            ExprKind::Var(f) if self.lookup(&f.text).is_none() => {
                matches!(self.globals.get(&f.text), Some(Global::Prim(_))).then_some(f)
            }
            _ => None,
        };
        let f = match prim {
            Some(_) => None,
            None => Some(self.operand(callee, &mut binds)),
        };
        let mut args = self.operands(args, &mut binds);
        if args.is_empty() {
            // f() = f(())
            args.push(Atom::Lit(Lit::Unit));
        }
        let kind = match (f, prim) {
            (Some(f), _) => TermKind::App { f, args },
            (None, Some(p)) => TermKind::Prim {
                op: PrimOp::Named(Id::new(&p.text)),
                args,
            },
            (None, None) => return unit(span),
        };
        binds.wrap(Term::new(kind, span))
    }

    /// The result type and the row of a function value have no place in the core, where they are
    /// synthesised (C.2). Their names are resolved all the same.
    fn fn_annotations(&mut self, e: &'a Expr) {
        let ExprKind::Fn {
            params, ret, row, ..
        } = &e.kind
        else {
            return;
        };
        let depth = self.scope.len();
        params.iter().for_each(|p| {
            self.scope
                .push((p.name.text.clone(), Id::new(&p.name.text)))
        });
        if let Some(t) = ret {
            self.ty(t);
        }
        self.opt_row(row.as_deref());
        self.scope.truncate(depth);
    }
}

fn collect_ty_vars(t: &ast::Ty, f: &mut impl FnMut(&str)) {
    use ast::TyKind::*;
    match &t.kind {
        Var(v) => f(&v.text),
        Paren(t) | Ref(t) => collect_ty_vars(t, f),
        Refine { base, .. } => collect_ty_vars(base, f),
        Named { args, .. } | Tuple(args) => args.iter().for_each(|t| collect_ty_vars(t, f)),
        Record(fs) => fs.iter().for_each(|x| collect_ty_vars(&x.ty, f)),
        Fun { params, ret, .. } => {
            params.iter().for_each(|p| collect_ty_vars(&p.ty, f));
            collect_ty_vars(ret, f);
        }
        Arrow { arg, ret, .. } | Hnd { arg, ret, .. } | Cont { arg, ret, .. } => {
            collect_ty_vars(arg, f);
            collect_ty_vars(ret, f);
        }
        Base(_) | Cap(_) | Ext(_) => {}
    }
}
