//! Expressions: resolution, desugaring, A-normalisation and the inference of types (A.7).
//!
//! An expression is elaborated with the type that its place expects, if there is one. What it needs
//! computed first goes into a list of bindings, in evaluation order. The bindings of the right-hand
//! side of a `let` join those of the `let` itself, so the core has no `let` inside the right-hand
//! side of another, and a type can still mention what was computed there. Those of a `let` of
//! multiplicity 0 are of multiplicity 0 too.

use crate::infer::{self, BOOL, INT, Origin, STR, as_pair, is_error, record, show, unknown, widen};
use crate::{Elab, Global};
use std::sync::Arc;
use verai_core::{
    Atom, Id, Kappa, Lit, Mult, OpClause, Param, PrimOp, Row, Subst, Term, TermKind, Type,
};
use verai_syntax::ast::{self, BinOp, Binder, Expr, ExprKind, LetLhs, Name, UnOp};
use verai_syntax::{Code, Diag, Span};
use verai_types::{Scheme, no_equality, rows};

/// A `let` that is waiting for its body.
struct Bind {
    x: Id,
    m: Mult,
    ty: Option<Type>,
    rhs: Arc<Term>,
    /// The span of the `let`; that of its body for one that the source does not write.
    span: Option<Span>,
}

/// The computations that come before an expression, in evaluation order.
#[derive(Default)]
pub(crate) struct Binds(Vec<Bind>);

impl Binds {
    /// The bindings around `t`.
    fn wrap(self, t: Term) -> Term {
        self.0.into_iter().rev().fold(t, |body, b| {
            let span = b.span.unwrap_or(body.span);
            let kind = TermKind::Let {
                x: b.x,
                m: b.m,
                ty: b.ty,
                rhs: b.rhs,
                body: Arc::new(body),
            };
            Term::new(kind, span)
        })
    }
}

/// What an expression becomes, after its bindings.
pub(crate) struct Out {
    term: Term,
    ty: Type,
    /// The source wrote this type, and the core has to be told it even where another is expected.
    written: bool,
    /// It was compared with the type expected already.
    fitted: bool,
}

impl Out {
    fn new(kind: TermKind, ty: Type, span: Span) -> Out {
        Out {
            term: Term::new(kind, span),
            ty,
            written: false,
            fitted: false,
        }
    }

    fn atom(a: Atom, ty: Type, span: Span) -> Out {
        Out::new(TermKind::Atom(a), ty, span)
    }

    /// What stands for something that was reported.
    fn nothing(span: Span) -> Out {
        Out::atom(Atom::Lit(Lit::Unit), unknown(), span)
    }

    fn fitted(self, fitted: bool) -> Out {
        Out { fitted, ..self }
    }
}

/// The unification variable of a row, alone.
fn open_row(v: &Id) -> Row {
    Row {
        labels: Vec::new(),
        tail: Some(v.clone()),
    }
}

fn label(l: &str) -> Row {
    Row {
        labels: vec![Id::new(l)],
        tail: None,
    }
}

/// `e` without the parentheses around it.
fn strip(mut e: &Expr) -> &Expr {
    while let ExprKind::Paren(inner) = &e.kind {
        e = inner;
    }
    e
}

/// A handler as [`Elab::handler`] leaves it.
struct Handler {
    kind: TermKind,
    /// The type that its clauses give.
    result: Type,
    /// Its row.
    row: Row,
    /// What its clauses perform.
    performed: Vec<Row>,
}

/// The arguments of a polymorphic name, and its type with them.
struct Instance {
    tys: Vec<Type>,
    rows: Vec<Row>,
    ty: Type,
}

/// A function type taken apart.
struct Fun {
    params: Vec<Param>,
    ret: Type,
    row: Row,
}

impl<'a> Elab<'a> {
    // ---- the three ways to elaborate an expression ---------------------------------------------------

    /// `e` with its bindings in `binds`. If a type is expected, that of the result fits it.
    fn go(&mut self, e: &'a Expr, want: Option<&Type>, binds: &mut Binds) -> Out {
        let want = want.map(|t| self.solver.apply(t));
        let known = want
            .as_ref()
            .filter(|t| !self.solver.is_open(t) && !is_error(t));
        let mut out = self.form(e, known, binds);
        // These have the type of a part of them.
        let own = !matches!(
            e.kind,
            ExprKind::Paren(_) | ExprKind::Let { .. } | ExprKind::Seq(..)
        );
        if own && self.solver.is_huge(&out.ty) {
            out.ty = unknown();
        }
        if self.solver.was_huge() && !self.too_large {
            self.too_large = true;
            self.not_yet(e.span, "the type of this expression is too large");
        }
        if let Some(want) = want.as_ref().filter(|_| !out.fitted) {
            self.fits(&out.ty, want, e.span);
        }
        out
    }

    /// `e` as an operand: itself if it is an atom, and otherwise a fresh variable, bound in `binds`.
    fn operand(&mut self, e: &'a Expr, want: Option<&Type>, binds: &mut Binds) -> (Atom, Type) {
        let out = self.go(e, want, binds);
        if let TermKind::Atom(a) = &out.term.kind {
            return (a.clone(), out.ty);
        }
        let ty = out.ty.clone();
        let x = self.fresh();
        self.bind_term(x.clone(), None, None, out, None, binds);
        (Atom::Var(x), ty)
    }

    /// `e` as a term of its own: the body of a `let`, a branch, an arm, a clause, a function or a
    /// definition. Its type does not mention what is bound inside.
    pub(crate) fn tail(&mut self, e: &'a Expr, want: Option<&Type>) -> (Arc<Term>, Type) {
        let mark = self.order;
        let mut binds = Binds::default();
        let mut out = self.go(e, want, &mut binds);
        if out.written {
            let (ty, span) = (out.ty.clone(), out.term.span);
            let x = self.fresh();
            self.bind_term(x.clone(), None, None, out, None, &mut binds);
            out = Out::atom(Atom::Var(x), ty, span);
        }
        let ty = match want {
            Some(_) => out.ty,
            None => self.leave(&out.ty, mark, e.span),
        };
        (Arc::new(binds.wrap(out.term)), ty)
    }

    /// `let x = out`. The core is told the type if the source writes it or if no rule synthesises it.
    fn bind_term(
        &mut self,
        x: Id,
        m: Option<Mult>,
        written: Option<Type>,
        out: Out,
        span: Option<Span>,
        binds: &mut Binds,
    ) {
        let tell = written.is_some() || out.written || self.needs_type(&out.term, &out.ty);
        let ty = written.unwrap_or(out.ty);
        self.declare(&x, ty.clone());
        let rhs = Arc::new(out.term);
        if m.is_none() && infer::has_unknown(&self.solver.apply(&ty)) {
            let at = crate::finish::address(&rhs);
            self.unsettled.insert(at, (rhs.clone(), ty.clone()));
        }
        binds.0.push(Bind {
            x,
            m: m.unwrap_or_else(|| self.ceiling(&ty)),
            ty: tell.then_some(ty),
            rhs,
            span,
        });
    }

    /// True if the core checker does not synthesise the type `ty` for `t` (C.9).
    pub(crate) fn needs_type(&self, t: &Term, ty: &Type) -> bool {
        match &t.kind {
            TermKind::Con { ctor, .. } => {
                let params = self.fields.get(ctor.as_str()).map(|c| !c.params.is_empty());
                params.unwrap_or(false)
            }
            TermKind::New(a) => match self.solver.apply(ty) {
                Type::RefCell(ref t) => {
                    infer::has_unknown(t) || !self.atom_ty(a).unrefined().same(t)
                }
                _ => false,
            },
            TermKind::Fn { .. }
            | TermKind::Handler { .. }
            | TermKind::Let { .. }
            | TermKind::If { .. }
            | TermKind::Match { .. }
            | TermKind::Hole(_) => true,
            _ => false,
        }
    }

    // ---- the forms -------------------------------------------------------------------------------

    /// `want` is known, at least in its outermost form.
    fn form(&mut self, e: &'a Expr, want: Option<&Type>, binds: &mut Binds) -> Out {
        let span = e.span;
        match &e.kind {
            ExprKind::Paren(inner) => self.go(inner, want, binds).fitted(want.is_some()),
            ExprKind::Int(n) => {
                let n = Lit::Int(crate::types::int(n));
                Out::atom(Atom::Lit(n), INT, span)
            }
            ExprKind::Str(s) => Out::atom(Atom::Lit(Lit::Str(s.as_str().into())), STR, span),
            ExprKind::Bool(b) => Out::atom(Atom::Lit(Lit::Bool(*b)), BOOL, span),
            ExprKind::Unit => Out::atom(Atom::Lit(Lit::Unit), Type::UNIT, span),
            ExprKind::Var(x) => self.var(x, want),
            ExprKind::Let { lhs, rhs, body } => self.let_(span, lhs, rhs, body, want, binds),
            ExprKind::Seq(a, b) => {
                let at = a.span;
                let a = self.go(a, None, binds);
                self.dropped.push((a.ty.clone(), at));
                self.bind_term(Id::wildcard(), None, None, a, Some(span), binds);
                self.go(b, want, binds).fitted(want.is_some())
            }
            ExprKind::If { cond, then, els } => {
                let (c, _) = self.operand(cond, Some(&BOOL), binds);
                let (t, t1) = self.tail(then, want);
                let (e, t2) = self.tail(els, want);
                let ty = match want {
                    Some(t) => t.clone(),
                    None => self.common(&t1, &t2, els.span),
                };
                Out::new(TermKind::If { c, t, e }, ty, span).fitted(want.is_some())
            }
            ExprKind::Match { scrut, arms } => {
                let at = scrut.span;
                let (mut scrut, ty) = self.operand(scrut, None, binds);
                // The field of a record with one field is the variable of the record, which is known by
                // the type of the record. The patterns need a variable of the type of the field.
                if infer::fields(self.atom_ty(&scrut).unrefined()).is_some_and(|f| f.len() == 1)
                    && infer::fields(self.solver.apply(&ty).unrefined()).is_none()
                {
                    let x = self.fresh();
                    let out = Out::atom(scrut, ty.clone(), at);
                    self.bind_term(x.clone(), None, None, out, None, binds);
                    scrut = Atom::Var(x);
                }
                let (t, ty) = self.match_(span, scrut, &ty, arms, want);
                Out::new(t.kind.clone(), ty, span).fitted(want.is_some())
            }
            ExprKind::Fn {
                params,
                ret,
                row,
                body,
            } => self.function(span, params, ret.as_deref(), row.as_deref(), body, want),
            ExprKind::Handle { body, handler } => self.handle(span, body, handler, want, binds),
            ExprKind::Binary { op, lhs, rhs } => self.binary(span, *op, lhs, rhs, binds),
            ExprKind::Unary { op, operand } => {
                let t = if *op == UnOp::Neg { INT } else { BOOL };
                let (a, _) = self.operand(operand, Some(&t), binds);
                Out::new(prim(PrimOp::Un(*op), vec![a]), t, span)
            }
            ExprKind::Call { callee, args } => self.call(span, callee, args, want, binds),
            ExprKind::TyApp { .. } => match self.written_instance(e) {
                Some((x, global, scheme, args)) => self.global(x, global, &scheme, args, span),
                None => Out::nothing(span),
            },
            ExprKind::Field { record, field } => self.field(span, record, field, binds),
            ExprKind::Record(fs) if !self.parts_fit(fs.len(), span) => Out::nothing(span),
            ExprKind::Tuple(es) if !self.parts_fit(es.len(), span) => Out::nothing(span),
            ExprKind::Record(fs) => self.record(span, fs, want, binds),
            ExprKind::Ctor { name, args } => self.constructor(span, name, args, want, binds),
            ExprKind::Tuple(items) => self.tuple(span, items, want, binds),
            ExprKind::Do { effect, op, arg } => {
                let types = self.operation(effect, op);
                let (arg, _) = self.operand(arg, types.as_ref().map(|t| &t.0), binds);
                let Some((_, ret)) = types else {
                    return Out::nothing(span);
                };
                self.perform(&label(&effect.text), span);
                let (effect, op) = (Id::new(&effect.text), Id::new(&op.text));
                Out::new(TermKind::Do { effect, op, arg }, ret, span)
            }
            ExprKind::Resume { k, arg } => {
                let k_out = self.var(k, None);
                let t = self.solver.apply(&k_out.ty).unrefined().clone();
                let (
                    TermKind::Atom(k_atom),
                    Type::Cont {
                        arg: tb, ret, row, ..
                    },
                ) = (&k_out.term.kind, &t)
                else {
                    self.operand(arg, None, binds);
                    if !is_error(&t) {
                        let msg = format!(
                            "only a continuation can be resumed, and `{}` has the type `{}`",
                            k.text,
                            show(&t)
                        );
                        self.error(Code::E409, k.span, msg);
                    }
                    return Out::nothing(span);
                };
                let (arg, _) = self.operand(arg, Some(tb), binds);
                self.perform(row, span);
                let k = k_atom.clone();
                Out::new(TermKind::Resume { k, arg }, (**ret).clone(), span)
            }
            ExprKind::New(a) => {
                let content = match want.map(Type::unrefined) {
                    Some(Type::RefCell(t)) => Some((**t).clone()),
                    _ => None,
                };
                let (a, t) = self.operand(a, content.as_ref(), binds);
                self.perform(&label("ST"), span);
                // Like an inferred instantiation, it takes the base type of its content (D-022).
                let t = content.unwrap_or_else(|| widen(&self.solver.apply(&t)));
                Out::new(TermKind::New(a), Type::RefCell(Arc::new(t)), span)
            }
            ExprKind::Get(r) => {
                let (r, t) = self.reference(r, binds);
                self.perform(&label("ST"), span);
                Out::new(TermKind::Get(r), t, span)
            }
            ExprKind::Put(r, v) => {
                let (r, t) = self.reference(r, binds);
                let (v, _) = self.operand(v, Some(&t), binds);
                self.perform(&label("ST"), span);
                Out::new(TermKind::Put(r, v), Type::UNIT, span)
            }
            ExprKind::Unfold { def, args } => {
                match self.sigs.get(&def.text).map(|s| &s.ty) {
                    Some(Type::Fun { params, .. }) if params.len() != args.len() => {
                        let n = params.len();
                        self.wrong_number(n, args.len(), span);
                    }
                    Some(_) => {}
                    None => self.unbound_variable(def),
                }
                let args = args.iter().map(|t| self.pterm(t)).collect();
                let def = Id::new(&def.text);
                Out::new(TermKind::Unfold { def, args }, Type::UNIT, span)
            }
            ExprKind::Handler { effect, .. } => {
                let Some(Type::Hnd {
                    effect: wanted,
                    arg,
                    ret,
                    row,
                }) = want.map(Type::unrefined)
                else {
                    if want.is_none() {
                        let msg = "the type of a handler must be written here, as in \
                                   `let h: Hnd(E, Int, Int, <>) = handler E { ... } in ...`";
                        self.error(Code::E205, span, msg);
                    }
                    let given = (unknown(), Some(unknown()), None);
                    // Nothing says which effects are permitted in it.
                    self.collect_rows(None, |s| s.handler(e, given));
                    return Out::nothing(span).fitted(want.is_none());
                };
                if wanted.as_str() != effect.text {
                    let msg = format!(
                        "this handles `{}`, and a handler of `{wanted}` is expected here",
                        effect.text
                    );
                    self.error(Code::E405, effect.span, msg);
                }
                let given = ((**arg).clone(), Some((**ret).clone()), Some(row.clone()));
                let kind = self.handler(e, given).kind;
                Out::new(kind, want.cloned().unwrap_or_else(unknown), span).fitted(true)
            }
            ExprKind::Hole(h) => {
                let ty = match want {
                    Some(t) => t.clone(),
                    None => self.solver.fresh(span, Origin::Hole),
                };
                Out::new(TermKind::Hole(Id::new(&h.text)), ty, span)
            }
            ExprKind::Ext(x) => match *x {},
        }
    }

    /// The type of a form whose alternatives have the types `a` and `b`.
    pub(crate) fn common(&mut self, a: &Type, b: &Type, at: Span) -> Type {
        self.solver.rows.at = at;
        match self.solver.join(a, b) {
            Some(t) => t,
            None => {
                self.mismatch(b, a, at);
                unknown()
            }
        }
    }

    // ---- names -----------------------------------------------------------------------------------

    fn unbound_variable(&mut self, x: &Name) {
        let msg = format!("there is no variable or definition `{}`", x.text);
        self.error(Code::E201, x.span, msg);
    }

    fn var(&mut self, x: &Name, want: Option<&Type>) -> Out {
        if let Some(id) = self.lookup(&x.text) {
            let a = Atom::Var(id.clone());
            let ty = self.atom_ty(&a);
            return Out::atom(a, ty, x.span);
        }
        let Some(global) = self.globals.get(&x.text).copied() else {
            self.unbound_variable(x);
            return Out::nothing(x.span);
        };
        let Some(scheme) = self.sigs.get(&x.text).cloned() else {
            return Out::nothing(x.span);
        };
        let (tys, rows, ty) = self.solver.instance(&x.text, &scheme, x.span);
        if let Some(want) = want {
            self.solver.guide(&ty, want);
        }
        let args = Instance { tys, rows, ty };
        self.global(x, global, &scheme, args, x.span)
    }

    /// The top-level name `x` with these arguments, as a value.
    fn global(
        &mut self,
        x: &Name,
        global: Global,
        scheme: &Scheme,
        Instance { tys, rows, ty }: Instance,
        span: Span,
    ) -> Out {
        let def = Id::new(&x.text);
        match global {
            Global::Prim => self.primitive_value(def, Instance { tys, rows, ty }, span),
            Global::Def if scheme.is_polymorphic() => {
                Out::new(TermKind::Inst { def, tys, rows }, ty, span)
            }
            Global::Def => Out::atom(Atom::Global(def), ty, span),
        }
    }

    /// A primitive used as a value. An atom of the core is a variable, a literal or a definition, so
    /// it stands for the function that calls it.
    fn primitive_value(&mut self, p: Id, Instance { tys, rows, ty }: Instance, span: Span) -> Out {
        let Type::Fun { params, ret, row } = &ty else {
            return Out::nothing(span);
        };
        let mut names = Subst::new();
        let (mut own, mut args) = (Vec::new(), Vec::new());
        for q in params {
            let x = match &q.name {
                Some(n) => self.unique(n.as_str()),
                None => self.fresh(),
            };
            let ty = names.ty(&q.ty);
            self.declare(&x, ty.clone());
            let a = Atom::Var(x.clone());
            if let Some(n) = &q.name {
                names.atom(n, &a);
            }
            args.push(a);
            own.push(Param {
                name: Some(x),
                m: q.m,
                ty,
            });
        }
        let op = PrimOp::Named(p);
        let call = TermKind::Prim {
            op,
            tys,
            rows,
            args,
        };
        let ty = Type::Fun {
            params: own.clone(),
            ret: Arc::new(names.ty(ret)),
            row: row.clone(),
        };
        let body = Arc::new(Term::new(call, span));
        Out::new(TermKind::Fn { params: own, body }, ty, span)
    }

    /// The name, the scheme and the arguments of `g[t.. ; eps..]`.
    fn written_instance(&mut self, e: &'a Expr) -> Option<(&'a Name, Global, Scheme, Instance)> {
        let ExprKind::TyApp { callee, tys, rows } = &e.kind else {
            return None;
        };
        let ts: Vec<Type> = tys.iter().map(|t| self.ty(t)).collect();
        let rs: Vec<Row> = rows.iter().map(|r| self.row(r)).collect();
        let name = match &strip(callee).kind {
            ExprKind::Var(x) if self.lookup(&x.text).is_none() => Some(x),
            _ => None,
        };
        let Some(x) = name else {
            let msg = "only the name of a polymorphic definition takes type or row arguments";
            self.error(Code::E204, e.span, msg);
            return None;
        };
        let (Some(global), Some(scheme)) = (
            self.globals.get(&x.text).copied(),
            self.sigs.get(&x.text).cloned(),
        ) else {
            self.unbound_variable(x);
            return None;
        };
        let (n, m) = (scheme.ty_params.len(), scheme.row_params.len());
        if n != ts.len() || m != rs.len() {
            let msg = format!(
                "`{}` takes {n} type arguments and {m} row arguments, and here it has {} and {}",
                x.text,
                ts.len(),
                rs.len()
            );
            self.error(Code::E204, e.span, msg);
            return None;
        }
        for ((_, kind), (r, written)) in scheme.row_params.iter().zip(rs.iter().zip(rows)) {
            self.solver.rows.at = written.span;
            // An unknown of the kind of the parameter says if the row is permitted.
            let v = self.solver.rows.fresh(*kind);
            if let Err(d) = self.solver.rows.bind(&v, r.clone()) {
                self.error(d.code(), written.span, d.msg());
            }
        }
        let ty = infer::instantiated(&scheme, &ts, &rs);
        let (tys, rows) = (ts, rs);
        Some((x, global, scheme, Instance { tys, rows, ty }))
    }

    /// The types of an operation, if the effect and the operation exist.
    fn operation(&mut self, effect: &Name, op: &Name) -> Option<(Type, Type)> {
        if !self.effects.contains_key(&effect.text) {
            self.unbound(effect, "effect");
            return None;
        }
        let key = (effect.text.clone(), op.text.clone());
        if let Some(t) = self.ops.get(&key) {
            return Some(t.clone());
        }
        let msg = format!(
            "the effect `{}` has no operation `{}`",
            effect.text, op.text
        );
        self.error(Code::E202, op.span, msg);
        None
    }

    /// Checks that a handler has exactly one clause for each operation of its effect (E-405).
    fn clauses(&mut self, effect: &Name, clauses: &[ast::OpClause]) {
        let Some(e) = self.effects.get(&effect.text).copied() else {
            return self.unbound(effect, "effect");
        };
        self.handled(effect);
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

    // ---- applications ----------------------------------------------------------------------------

    fn wrong_number(&mut self, takes: usize, has: usize, at: Span) {
        let msg = format!("this takes {takes} arguments, and here it has {has}");
        self.error(Code::E402, at, msg);
    }

    fn call(
        &mut self,
        span: Span,
        callee: &'a Expr,
        args: &'a [Expr],
        want: Option<&Type>,
        binds: &mut Binds,
    ) -> Out {
        // A primitive is applied by its name, and is not a value first.
        let name = match &strip(callee).kind {
            ExprKind::TyApp { callee, .. } => strip(callee),
            _ => strip(callee),
        };
        let prim_name = match &name.kind {
            ExprKind::Var(p) if self.lookup(&p.text).is_none() => {
                matches!(self.globals.get(&p.text), Some(Global::Prim)).then_some(p)
            }
            _ => None,
        };
        let opened = self.solver.rows.split.len();
        let (f, ty) = match prim_name {
            None => {
                let (f, ty) = self.operand(callee, None, binds);
                (Ok(f), ty)
            }
            Some(p) => {
                let args = match (&strip(callee).kind, self.sigs.get(&p.text).cloned()) {
                    (ExprKind::TyApp { .. }, _) => {
                        self.written_instance(strip(callee)).map(|(.., args)| args)
                    }
                    (_, Some(scheme)) => {
                        let (tys, rows, ty) = self.solver.instance(&p.text, &scheme, p.span);
                        Some(Instance { tys, rows, ty })
                    }
                    _ => None,
                };
                let args = args.unwrap_or_else(|| Instance {
                    tys: Vec::new(),
                    rows: Vec::new(),
                    ty: unknown(),
                });
                (Err((Id::new(&p.text), args.tys, args.rows)), args.ty)
            }
        };
        let ty = self.solver.apply(&ty);
        let Type::Fun { params, ret, row } = ty.unrefined() else {
            args.iter().for_each(|a| {
                self.operand(a, None, binds);
            });
            if !is_error(&ty) {
                let msg = format!(
                    "only a function can be applied, and this has the type `{}`",
                    show(&ty)
                );
                self.error(Code::E402, callee.span, msg);
            }
            return Out::nothing(span);
        };
        let fun = Fun {
            params: params.clone(),
            ret: (**ret).clone(),
            row: row.clone(),
        };
        if let Some(want) = want {
            self.solver.guide(&fun.ret, want);
        }
        let Some((args, ret)) = self.arguments(span, &fun, args, binds) else {
            return Out::nothing(span);
        };
        self.solver.rows.close(opened);
        self.perform(&fun.row, span);
        let kind = match f {
            Ok(f) => TermKind::App { f, args },
            Err((p, tys, rows)) => TermKind::Prim {
                op: PrimOp::Named(p),
                tys,
                rows,
                args,
            },
        };
        Out::new(kind, ret, span)
    }

    /// The arguments of an application, and the type of its result. `None` if their number is wrong.
    fn arguments(
        &mut self,
        span: Span,
        f: &Fun,
        args: &'a [Expr],
        binds: &mut Binds,
    ) -> Option<(Vec<Atom>, Type)> {
        // f() = f(())
        let n = args.len().max(1);
        if f.params.len() != n {
            args.iter().for_each(|a| {
                self.operand(a, None, binds);
            });
            self.wrong_number(f.params.len(), args.len(), span);
            return None;
        }
        if args.is_empty() {
            self.fits(&Type::UNIT, &f.params[0].ty, span);
            let unit = Atom::Lit(Lit::Unit);
            let mut s = Subst::new();
            if let Some(x) = &f.params[0].name {
                s.atom(x, &unit);
            }
            return Some((vec![unit], s.ty(&f.ret)));
        }
        let mut s = Subst::new();
        let mut later = Vec::new();
        let mut atoms = Vec::new();
        for (p, e) in f.params.iter().zip(args) {
            let t = s.ty(&p.ty);
            let a = self.argument(e, t, &mut later, binds);
            if let Some(x) = &p.name {
                s.atom(x, &a);
            }
            atoms.push(a);
        }
        self.settle(later);
        Some((atoms, s.ty(&f.ret)))
    }

    /// One argument, for a parameter of the type `t`. If `t` is an unknown type and nothing else, the
    /// comparison waits in `later`: another argument may determine `t` exactly.
    fn argument(
        &mut self,
        e: &'a Expr,
        t: Type,
        later: &mut Vec<(Type, Type, Span)>,
        binds: &mut Binds,
    ) -> Atom {
        if !self.solver.is_open(&self.solver.apply(&t)) {
            return self.operand(e, Some(&t), binds).0;
        }
        let (a, found) = self.operand(e, None, binds);
        later.push((found, t, e.span));
        a
    }

    fn settle(&mut self, later: Vec<(Type, Type, Span)>) {
        for (found, t, at) in later {
            self.fits(&found, &t, at);
        }
    }

    fn constructor(
        &mut self,
        span: Span,
        name: &'a Name,
        args: &'a [Expr],
        want: Option<&Type>,
        binds: &mut Binds,
    ) -> Out {
        let problems = self.problems.len();
        let ctor = self.ctor(name, args.len());
        let info = self.fields.get(&name.text).cloned();
        let info = info.filter(|_| self.problems.len() == problems);
        let Some(info) = info else {
            args.iter().for_each(|a| {
                self.operand(a, None, binds);
            });
            return Out::nothing(span);
        };
        let origin = || Origin::Ctor(name.text.clone());
        let params = info.params.iter();
        let tys: Vec<Type> = params.map(|_| self.solver.fresh(span, origin())).collect();
        let ty = Type::Data(info.data.clone(), tys);
        if let Some(want) = want {
            self.solver.guide(&ty, want);
        }
        let mut later = Vec::new();
        let mut atoms = Vec::new();
        for (t, e) in info.types(&ty).into_iter().zip(args) {
            atoms.push(self.argument(e, t, &mut later, binds));
        }
        self.settle(later);
        let args = atoms;
        Out::new(TermKind::Con { ctor, args }, ty, span)
    }

    /// The reference `r`, and the type of its content.
    fn reference(&mut self, r: &'a Expr, binds: &mut Binds) -> (Atom, Type) {
        let (a, t) = self.operand(r, None, binds);
        let t = self.solver.apply(&t);
        match t.unrefined() {
            Type::RefCell(c) => (a, (**c).clone()),
            t if is_error(t) => (a, unknown()),
            _ => {
                let msg = format!(
                    "a reference is expected here, and this has the type `{}`",
                    show(&t)
                );
                self.error(Code::E401, r.span, msg);
                (a, unknown())
            }
        }
    }

    fn binary(
        &mut self,
        span: Span,
        op: BinOp,
        lhs: &'a Expr,
        rhs: &'a Expr,
        binds: &mut Binds,
    ) -> Out {
        use BinOp::*;
        let (operands, ret) = match op {
            // e1 && e2 = if e1 then e2 else false;  e1 || e2 = if e1 then true else e2
            And | Or => {
                let (c, _) = self.operand(lhs, Some(&BOOL), binds);
                let (other, _) = self.tail(rhs, Some(&BOOL));
                let short = Atom::Lit(Lit::Bool(op == Or));
                let short = Arc::new(Term::atom(short, span));
                let (t, e) = if op == And {
                    (other, short)
                } else {
                    (short, other)
                };
                return Out::new(TermKind::If { c, t, e }, BOOL, span);
            }
            Eq | Ne => {
                let (a, t) = self.operand(lhs, None, binds);
                let t = widen(&self.solver.apply(&t));
                let (b, _) = self.operand(rhs, Some(&t), binds);
                self.compared.push((t, span));
                return Out::new(prim(PrimOp::Bin(op), vec![a, b]), BOOL, span);
            }
            Lt | Le | Gt | Ge => (INT, BOOL),
            Add | Sub | Mul | Div | Mod => (INT, INT),
            Concat => (STR, STR),
        };
        let (a, _) = self.operand(lhs, Some(&operands), binds);
        let (b, _) = self.operand(rhs, Some(&operands), binds);
        Out::new(prim(PrimOp::Bin(op), vec![a, b]), ret, span)
    }

    /// Reports the comparisons at types that have no equality (E-408).
    pub(crate) fn check_comparisons(&mut self) {
        for (t, at) in std::mem::take(&mut self.compared) {
            let t = self.solver.apply(&t);
            if !is_error(&t) && !self.info.equality(&infer::plain(&t)) {
                self.error(Code::E408, at, no_equality(&infer::plain(&t)));
            }
        }
    }

    // ---- pairs and records -----------------------------------------------------------------------

    /// `atoms` as right-nested pairs; the inner pairs are bound first.
    fn nested(&mut self, mut atoms: Vec<(Atom, Type)>, span: Span, binds: &mut Binds) -> Out {
        let Some((mut b, mut tb)) = atoms.pop() else {
            return Out::nothing(span);
        };
        let Some((mut a, mut ta)) = atoms.pop() else {
            return Out::atom(b, tb, span);
        };
        // The type of each inner pair contains those after it, so none is looked at as a whole.
        let mut m = self.ceiling(&tb);
        let mut unknown = infer::has_unknown(&self.solver.apply(&tb));
        loop {
            if self.ceiling(&ta) == Mult::One {
                m = Mult::One;
            }
            unknown |= infer::has_unknown(&self.solver.apply(&ta));
            let ty = Type::Pair(Arc::new(ta), Arc::new(tb));
            let pair = Out::new(TermKind::Pair(a, b), ty, span);
            let Some(next) = atoms.pop() else {
                return pair;
            };
            tb = pair.ty.clone();
            let x = self.fresh();
            if unknown {
                self.bind_term(x.clone(), None, None, pair, None, binds);
            } else {
                self.declare(&x, pair.ty);
                binds.0.push(Bind {
                    x: x.clone(),
                    m,
                    ty: None,
                    rhs: Arc::new(pair.term),
                    span: None,
                });
            }
            b = Atom::Var(x);
            (a, ta) = next;
        }
    }

    fn tuple(
        &mut self,
        span: Span,
        items: &'a [Expr],
        want: Option<&Type>,
        binds: &mut Binds,
    ) -> Out {
        let mut rest = want.map(|t| t.unrefined().clone());
        let mut atoms = Vec::new();
        for (i, e) in items.iter().enumerate() {
            let want = if i + 1 == items.len() {
                rest.take()
            } else {
                let parts = match rest.as_ref().map(Type::unrefined) {
                    Some(t @ Type::Pair(..)) => as_pair(t),
                    _ => None,
                };
                rest = parts.as_ref().map(|(_, b)| b.clone());
                parts.map(|(a, _)| a)
            };
            atoms.push(self.operand(e, want.as_ref(), binds));
        }
        self.nested(atoms, span, binds)
    }

    fn record(
        &mut self,
        span: Span,
        fs: &'a [ast::FieldExpr],
        want: Option<&Type>,
        binds: &mut Binds,
    ) -> Out {
        let want = want.map(Type::unrefined);
        let expected: Option<(Vec<&str>, &Vec<Type>)> = match want {
            Some(t @ Type::Data(_, tys)) => infer::fields(t).map(|names| (names, tys)),
            _ => None,
        };
        let mut ok = true;
        let mut values: Vec<(&str, (Atom, Type))> = Vec::new();
        for f in fs {
            let name = f.name.text.as_str();
            let place = expected.as_ref().map(|(names, tys)| {
                let i = names.iter().position(|n| *n == name);
                i.and_then(|i| tys.get(i))
            });
            let msg = if values.iter().any(|(n, _)| *n == name) {
                Some(format!("the field `{name}` is written twice"))
            } else if let (Some(None), Some(t)) = (place, want) {
                Some(format!("the type `{}` has no field `{name}`", show(t)))
            } else {
                None
            };
            if let Some(msg) = msg {
                self.error(Code::E204, f.name.span, msg);
                ok = false;
            }
            let value = self.operand(&f.value, place.flatten(), binds);
            values.push((name, value));
        }
        let names: Vec<&str> = match &expected {
            Some((names, _)) => names.clone(),
            None => fs.iter().map(|f| f.name.text.as_str()).collect(),
        };
        for n in &names {
            if !values.iter().any(|(m, _)| m == n) {
                self.error(Code::E204, span, format!("the field `{n}` is missing"));
                ok = false;
            }
        }
        if !ok {
            return Out::nothing(span);
        }
        let value = |n: &&str| values.iter().find(|(m, _)| m == n).map(|(_, v)| v.clone());
        let atoms: Vec<(Atom, Type)> = names.iter().filter_map(value).collect();
        let tys = atoms.iter().map(|(_, t)| t.clone()).collect();
        let out = self.nested(atoms, span, binds);
        let ty = record(&names, tys);
        Out { ty, ..out }
    }

    /// `e.f`: the field as nested matches on the pairs of the record.
    fn field(&mut self, span: Span, e: &'a Expr, field: &Name, binds: &mut Binds) -> Out {
        let (a, t) = self.operand(e, None, binds);
        let t = self.solver.apply(&t);
        let t = t.unrefined();
        let (Some(names), Type::Data(_, tys)) = (infer::fields(t), t) else {
            if self.solver.is_open(t) {
                let msg = "the type of this record must be written before its fields can be used";
                self.error(Code::E205, e.span, msg);
            } else if !is_error(t) {
                let msg = format!(
                    "this has the type `{}`, which is not a record type",
                    show(t)
                );
                self.error(Code::E401, e.span, msg);
            }
            return Out::nothing(span);
        };
        let Some(i) = names.iter().position(|n| *n == field.text) else {
            let msg = format!("the type `{}` has no field `{}`", show(t), field.text);
            self.error(Code::E204, field.span, msg);
            return Out::nothing(span);
        };
        let ty = tys.get(i).cloned().unwrap_or_else(unknown);
        if names.len() == 1 {
            return Out::atom(a, ty, span);
        }
        let last = i + 1 == names.len();
        // The pairs to go through: the last one gives the field.
        let steps = if last { i } else { i + 1 };
        let mut at = a;
        let mut scruts = Vec::new();
        for _ in 0..steps {
            let x = self.fresh();
            scruts.push((at, x.clone()));
            at = Atom::Var(x);
        }
        let mut term = Term::atom(at, span);
        for (j, (scrut, x)) in scruts.into_iter().enumerate().rev() {
            let first = j == i;
            let pat = crate::matching::pair(x, first);
            let body = Arc::new(term);
            let arms = vec![verai_core::Arm { pat, body }];
            term = Term::new(TermKind::Match { scrut, arms }, span);
        }
        Out::new(term.kind.clone(), ty, span)
    }

    // ---- binders ---------------------------------------------------------------------------------

    fn let_(
        &mut self,
        span: Span,
        lhs: &'a LetLhs,
        rhs: &'a Expr,
        body: &'a Expr,
        want: Option<&Type>,
        binds: &mut Binds,
    ) -> Out {
        let depth = self.scope.len();
        let out = match lhs {
            LetLhs::Bind { binder, mult, ty } => {
                let name = match binder {
                    Binder::Name(n) => Some(n),
                    Binder::Wildcard(_) => None,
                };
                let ty = ty.as_deref().map(|t| self.ty_of(name, t));
                let m = mult.as_ref().map(|m| crate::types::mult(m.mult));
                let first = binds.0.len();
                let rhs = self.go(rhs, ty.as_ref(), binds);
                if m == Some(Mult::Zero) {
                    for b in &mut binds.0[first..] {
                        b.m = Mult::Zero;
                        self.unsettled.remove(&crate::finish::address(&b.rhs));
                    }
                }
                let x = match name {
                    Some(n) => self.bind(&n.text),
                    None => Id::wildcard(),
                };
                self.bind_term(x, m, ty, rhs, Some(span), binds);
                self.go(body, want, binds)
            }
            // let (x, y) = e1 in e2  =  match e1 with (x, y) => e2
            LetLhs::Pair(a, b) => {
                let (scrut, ty) = self.operand(rhs, None, binds);
                if a.text == b.text {
                    self.duplicate("pattern variable", b);
                }
                let mark = self.order;
                let (ta, tb) = self.pair_type(&ty, rhs.span);
                let (x, y) = (self.bind(&a.text), self.bind(&b.text));
                self.declare(&x, ta);
                self.declare(&y, tb);
                let (body, ty) = self.tail(body, want);
                let ty = match want {
                    Some(t) => t.clone(),
                    None => self.leave(&ty, mark, span),
                };
                let pat = verai_core::CorePat::Pair(x, y);
                let arms = vec![verai_core::Arm { pat, body }];
                Out::new(TermKind::Match { scrut, arms }, ty, span)
            }
        };
        self.scope.truncate(depth);
        out.fitted(want.is_some())
    }

    /// The components of the type of a value that is taken apart as a pair.
    pub(crate) fn pair_type(&mut self, t: &Type, at: Span) -> (Type, Type) {
        let t = self.solver.apply(t);
        let t = t.unrefined();
        if self.solver.is_open(t) {
            let mut new = || self.solver.fresh(at, Origin::Ctor("this pair".into()));
            let (a, b) = (new(), new());
            let pair = Type::Pair(Arc::new(a.clone()), Arc::new(b.clone()));
            self.fits(t, &pair, at);
            return (a, b);
        }
        match as_pair(t) {
            Some(parts) => parts,
            None => {
                if !is_error(t) {
                    let msg = format!(
                        "a pair is expected here, and this has the type `{}`",
                        show(t)
                    );
                    self.error(Code::E401, at, msg);
                }
                (unknown(), unknown())
            }
        }
    }

    /// `fn(x1: t1, ...) : t ! eps => e`. A result type or row that is not written is the one expected,
    /// or the one that the body has.
    fn function(
        &mut self,
        span: Span,
        params: &'a [ast::Param],
        ret: Option<&'a ast::Ty>,
        row: Option<&'a ast::Row>,
        body: &'a Expr,
        want: Option<&Type>,
    ) -> Out {
        let depth = self.scope.len();
        let own = self.params(params);
        let expected = match want.map(Type::unrefined) {
            Some(Type::Fun { params: ps, .. }) if ps.len() != own.len() => {
                let msg = format!(
                    "this function takes {} arguments, and one of {} is expected here",
                    own.len(),
                    ps.len()
                );
                self.error(Code::E401, span, msg);
                None
            }
            Some(Type::Fun {
                params: ps,
                ret,
                row,
            }) => {
                let mut names = Subst::new();
                for (i, (p, q)) in own.iter().zip(ps).enumerate() {
                    let at = params.get(i).map_or(span, |p| p.span);
                    self.fits(&names.ty(&q.ty), &p.ty, at);
                    if !p.m.leq(q.m) {
                        let msg = format!(
                            "this parameter has multiplicity {}, and one of multiplicity {} is \
                             expected here",
                            p.m, q.m
                        );
                        self.error(Code::E401, at, msg);
                    }
                    if let (Some(x), Some(y)) = (&p.name, &q.name) {
                        names.atom(y, &Atom::Var(x.clone()));
                    }
                }
                Some((names.ty(ret), row.clone()))
            }
            _ => None,
        };
        let written = ret.map(|t| (self.ty(t), t.span));
        let written_row = row.map(|r| self.row(r));
        if let (Some((t, at)), Some((want, _))) = (&written, &expected) {
            self.fits(t, want, *at);
        }
        let result = match (&written, &expected) {
            (Some((t, _)), _) => Some(t.clone()),
            (None, Some((t, _))) => Some(t.clone()),
            (None, None) => None,
        };
        let allowed = match (&written_row, &expected) {
            (Some(r), _) => Some(r.clone()),
            (None, Some((_, r))) => {
                let r = self.solver.rows.apply(r);
                self.solver.rows.open(&r).is_none().then_some(r)
            }
            (None, None) => None,
        };
        let any = allowed.is_none();
        let ((body, found), performed) =
            self.collect_rows(allowed, |s| s.tail(body, result.as_ref()));
        let row = match &written_row {
            Some(r) => r.clone(),
            None => {
                if let Err(d) = self.settle_clauses(&performed, span) {
                    self.error(d.code(), span, d.msg());
                }
                self.total(performed, None, any.then_some(span))
            }
        };
        if let Some((_, want)) = &expected {
            self.solver.rows.at = span;
            let (a, b) = (function_type(&row), function_type(want));
            self.fits(&a, &b, span);
        }
        self.scope.truncate(depth);
        let ty = Type::Fun {
            params: own.clone(),
            ret: Arc::new(result.unwrap_or(found)),
            row,
        };
        let out = Out::new(TermKind::Fn { params: own, body }, ty, span);
        Out {
            written: written.is_some() || written_row.is_some(),
            fitted: matches!(want.map(Type::unrefined), Some(Type::Fun { .. })),
            ..out
        }
    }

    // ---- handlers --------------------------------------------------------------------------------

    fn handle(
        &mut self,
        span: Span,
        body: &'a Expr,
        handler: &'a Expr,
        want: Option<&Type>,
        binds: &mut Binds,
    ) -> Out {
        let literal = strip(handler);
        let ExprKind::Handler { effect, .. } = &literal.kind else {
            let (h, t) = self.operand(handler, None, binds);
            let t = self.solver.apply(&t).unrefined().clone();
            let Type::Hnd {
                effect,
                arg,
                ret,
                row,
            } = &t
            else {
                self.collect_rows(None, |s| s.tail(body, None));
                if !is_error(&t) {
                    let msg = format!(
                        "a handler is expected after `with`, and this has the type `{}`",
                        show(&t)
                    );
                    self.error(Code::E405, handler.span, msg);
                }
                return Out::nothing(span);
            };
            let inside = Some(rows::with(effect, row));
            let ((body, _), _) = self.collect_rows(inside, |s| s.tail(body, Some(arg)));
            self.perform(row, span);
            let handler = h;
            return Out::new(TermKind::Handle { body, handler }, (**ret).clone(), span);
        };
        // The type of the handled expression comes from the expression, and that of the result from the
        // place or from the return clause (C.2).
        let label = Id::new(&effect.text);
        let inside = self.allowed.as_ref().map(|r| rows::with(&label, r));
        let ((body, t), performed) = self.collect_rows(inside, |s| s.tail(body, None));
        let any = self.allowed.is_none().then_some(span);
        let h = self.handler(literal, (t.clone(), want.cloned(), None));
        // The effects of the handler are the least row that contains those of its clauses and what the
        // handled expression performs besides the effect (D-022).
        let mut all = h.performed;
        for r in performed {
            all.push(rows::without(&self.solver.rows.apply(&r), &label));
        }
        let settled = self.settle_clauses(&all, span);
        let opened = self.solver.rows.split.len();
        let fits = settled.and_then(|()| self.handler_row(&h.row, all, any, span));
        if let Err(d) = fits {
            self.error(d.code(), span, d.msg());
        }
        self.solver.rows.close(opened);
        let row = self.solver.rows.apply(&h.row);
        let (kind, result) = (h.kind, h.result);
        let ty = Type::Hnd {
            effect: label,
            arg: Arc::new(t),
            ret: Arc::new(result.clone()),
            row: row.clone(),
        };
        let x = self.fresh();
        let h = Out::new(kind, ty, handler.span);
        self.bind_term(x.clone(), None, None, h, None, binds);
        self.perform(&row, span);
        let handler = Atom::Var(x);
        Out::new(TermKind::Handle { body, handler }, result, span).fitted(want.is_some())
    }

    /// Makes `row`, that of a handler, the least one that contains what was `performed`. A clause may have
    /// settled the unknown at its end already, by giving `k` to a function: then what was performed has
    /// to fit in what `row` is now.
    fn handler_row(
        &mut self,
        row: &Row,
        performed: Vec<Row>,
        report: Option<Span>,
        at: Span,
    ) -> Result<(), Diag> {
        let row = self.solver.rows.apply(row);
        let own = self.solver.rows.open(&row);
        let least = self.total(performed, own.as_ref(), report);
        self.solver.rows.at = at;
        match own {
            Some(v) if row.labels.is_empty() => self.solver.rows.bind(&v, least),
            _ => rows::row_leq(&least, &row, &mut self.solver.rows),
        }
    }

    /// The handler `e` for computations of the type `arg`. If its result type is not given it is that
    /// of the return clause; if its row is not given, it is an unknown one.
    fn handler(
        &mut self,
        e: &'a Expr,
        (arg, result, row): (Type, Option<Type>, Option<Row>),
    ) -> Handler {
        let ExprKind::Handler {
            effect,
            ret_var,
            ret_body,
            clauses,
        } = &e.kind
        else {
            return Handler {
                kind: TermKind::Atom(Atom::Lit(Lit::Unit)),
                result: unknown(),
                row: Row::default(),
                performed: Vec::new(),
            };
        };
        self.clauses(effect, clauses);
        let given = row.map(|r| self.solver.rows.apply(&r));
        let known = given.clone().filter(|r| self.solver.rows.open(r).is_none());
        let own = self.solver.rows.fresh(verai_core::RowKind::MultiShot);
        let eps = known.clone().unwrap_or_else(|| open_row(&own));
        let allowed = match &known {
            Some(r) => Some(r.clone()),
            None if given.is_some() => None,
            None => self.allowed.clone(),
        };
        self.clause_rows.push(eps.clone());
        let depth = self.scope.len();
        let mark = self.order;
        let ((ret, ops, result), performed) = self.collect_rows(allowed, |s| {
            let x = s.bind(&ret_var.text);
            s.declare(&x, arg);
            let (body, found) = s.tail(ret_body, result.as_ref());
            let result = result.unwrap_or_else(|| s.leave(&found, mark, ret_body.span));
            s.scope.truncate(depth);
            let mut ops = Vec::new();
            for c in clauses {
                if c.arg.text == c.k.text {
                    s.duplicate("clause parameter", &c.k);
                }
                let key = (effect.text.clone(), c.op.text.clone());
                let types = s.ops.get(&key).cloned();
                let (ta, tb) = types.unwrap_or_else(|| (unknown(), unknown()));
                let multishot = s.effects.get(&effect.text).is_some_and(|e| e.multishot);
                let k_ty = Type::Cont {
                    kappa: if multishot { Kappa::Many } else { Kappa::One },
                    arg: Arc::new(tb),
                    ret: Arc::new(result.clone()),
                    row: eps.clone(),
                };
                let (x, k) = (s.bind(&c.arg.text), s.bind(&c.k.text));
                s.declare(&x, ta);
                s.declare(&k, k_ty);
                let (body, _) = s.tail(&c.body, Some(&result));
                let op = Id::new(&c.op.text);
                ops.push(OpClause { op, x, k, body });
                s.scope.truncate(depth);
            }
            ((x, body), ops, result)
        });
        self.clause_rows.pop();
        // A handler in a place that expects one with a row that is not known yet.
        if let (None, Some(given)) = (&known, &given) {
            let settled = self.settle_clauses(&performed, e.span);
            let bound = settled
                .and_then(|()| self.handler_row(&eps, performed.clone(), Some(e.span), e.span));
            let same = bound.and_then(|()| rows::row_unify(given, &eps, &mut self.solver.rows));
            if let Err(d) = same {
                self.error(d.code(), e.span, d.msg());
            }
        }
        let effect = Id::new(&effect.text);
        Handler {
            kind: TermKind::Handler { effect, ret, ops },
            result,
            row: self.solver.rows.apply(&eps),
            performed,
        }
    }
}

fn prim(op: PrimOp, args: Vec<Atom>) -> TermKind {
    let (tys, rows) = (Vec::new(), Vec::new());
    TermKind::Prim {
        op,
        tys,
        rows,
        args,
    }
}

/// `() -> Unit ! row`, to compare rows as parts of types.
fn function_type(row: &Row) -> Type {
    Type::Fun {
        params: Vec::new(),
        ret: Arc::new(Type::UNIT),
        row: row.clone(),
    }
}
