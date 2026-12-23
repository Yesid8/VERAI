//! Types and effects of expressions (H.1.1), with VERAI's codes for VERAI's rules.
//!
//! The types are those of [`crate::types`]. What a type decides is asked when a whole region has been
//! read: an unknown type may be fixed by something further on.

use crate::env::{Env, Mode, REACTIVE, Signal, handler_row, is_row, unknown};
use crate::matching::{self, Shape};
use crate::types::{Row, Store, Subst, Type};
use crate::{Performed, Region, RegionKind, Use, UseKind, literal};
use aura_syntax::ast::*;
use aura_syntax::{Diag, UiCode};
use std::collections::BTreeSet;
use verai_syntax::ast::{BinOp, Binder, LetLhs, Param, PatKind, TParam, UnOp};
use verai_syntax::{Code, Span};

/// What a name of a component stands for.
#[derive(Clone, Debug)]
pub enum Entry {
    /// An ordinary prop.
    Prop(Type),
    /// A signal, a derived signal or a signal prop.
    Signal(Signal),
    /// An instance of the machine with this name.
    Machine(String),
}

/// A question to ask when the types of the region are known.
enum Later<'a> {
    /// `=` compares values of this type.
    Equality(Type, Span),
    /// This is shown as text.
    Text(Type, Span),
    /// This is the value of an attribute.
    Attribute(Type, Span),
    /// This is the key of a `for`.
    Key(Type, Span),
    /// These patterns have to cover this type.
    Match(Type, Vec<&'a Pat>, Span),
    /// The arguments of a polymorphic name have to be known.
    Known(Vec<Type>, Code, &'a str, Span),
    /// This is what a `mount` expression returns.
    Mount(Type, Span),
}

/// The checker of expressions, with the scope it is in.
pub struct Checker<'a> {
    /// The declarations.
    pub env: Env<'a>,
    /// Unknown types and rows.
    pub store: Store,
    /// What was found.
    pub diags: Vec<Diag>,
    /// Occurrences that a surface analysis judges.
    pub uses: Vec<Use>,
    /// The finished regions.
    pub regions: Vec<Region<'a>>,
    /// The names of the component, in source order.
    pub component: Vec<(String, Entry)>,
    /// The labels of its nodes.
    pub labels: BTreeSet<&'a str>,
    /// The component that is being checked.
    pub owner: Option<&'a str>,
    locals: Vec<(&'a str, Type)>,
    tparams: BTreeSet<&'a str>,
    frames: Vec<Vec<Performed>>,
    reads: Vec<(String, Span, Type)>,
    calls: Vec<(String, Span)>,
    props: Vec<(String, Span, Type)>,
    later: Vec<Later<'a>>,
    /// The regions before this one hold no unknown type.
    settled: usize,
}

impl<'a> Checker<'a> {
    /// A checker for the declarations of `env`, in no scope.
    pub fn new(env: Env<'a>) -> Checker<'a> {
        Checker {
            env,
            store: Store::default(),
            diags: Vec::new(),
            uses: Vec::new(),
            regions: Vec::new(),
            component: Vec::new(),
            labels: BTreeSet::new(),
            owner: None,
            locals: Vec::new(),
            tparams: BTreeSet::new(),
            frames: Vec::new(),
            reads: Vec::new(),
            calls: Vec::new(),
            props: Vec::new(),
            later: Vec::new(),
            settled: 0,
        }
    }

    pub(crate) fn error(&mut self, code: impl Into<aura_syntax::Code>, at: Span, msg: String) {
        self.diags.push(Diag::new(code, at, msg));
    }

    /// Checks a region of the program: `locals` are in scope, `body` checks it. `allowed` is the row it
    /// may have, or `None` if a surface analysis decides.
    pub fn region(
        &mut self,
        kind: RegionKind,
        name: Option<&'a Name>,
        span: Span,
        locals: Vec<(&'a str, Type)>,
        allowed: Option<&Row>,
        body: impl FnOnce(&mut Self),
    ) {
        // A region may be inside another: a handler in a render expression.
        let outer = (
            std::mem::take(&mut self.reads),
            std::mem::take(&mut self.calls),
            std::mem::take(&mut self.props),
        );
        let depth = self.locals.len();
        self.locals.extend(locals);
        self.frames.push(Vec::new());
        body(self);
        self.locals.truncate(depth);
        let effects = self.frames.pop().unwrap_or_default();
        if let Some(allowed) = allowed {
            self.permit(&effects, allowed);
        }
        self.regions.push(Region {
            kind,
            component: self.owner,
            name,
            span,
            effects,
            reads: std::mem::replace(&mut self.reads, outer.0),
            calls: std::mem::replace(&mut self.calls, outer.1),
            props: std::mem::replace(&mut self.props, outer.2),
        });
        if self.frames.is_empty() {
            self.settle(span);
        }
    }

    /// Asks what had to wait, and forgets the unknown types.
    fn settle(&mut self, span: Span) {
        for q in std::mem::take(&mut self.later) {
            self.answer(q);
        }
        if let Some(g) = self.store.failed_goal() {
            let msg = format!("the row {} is not contained in {}", g.actual, g.allowed);
            self.error(Code::E403, span, msg);
        }
        for r in &mut self.regions[self.settled..] {
            for p in &mut r.effects {
                p.row = self.store.row(&p.row);
                p.row.metas.clear();
            }
            for (_, _, t) in r.reads.iter_mut().chain(&mut r.props) {
                *t = self.store.resolve(t);
            }
        }
        self.settled = self.regions.len();
        self.store = Store::default();
    }

    fn answer(&mut self, q: Later<'a>) {
        match q {
            Later::Equality(t, at) => {
                let t = self.store.resolve(&t);
                if !self.env.has_equality(&t) {
                    self.error(
                        Code::E408,
                        at,
                        format!("values of type {t} cannot be compared with `=`"),
                    );
                }
            }
            Later::Text(t, at) => {
                let t = self.store.base(&t);
                let text = matches!(t, Type::Unknown | Type::Str | Type::Int | Type::Bool);
                if !text && !t.is("NonEmptyStr") {
                    let shown = self.store.resolve(&t);
                    let d = Diag::new(
                        UiCode::Ui723,
                        at,
                        format!("a value of type {shown} cannot be shown as text"),
                    );
                    self.diags.push(d.with_note(
                        None,
                        "what can be shown is a Str, a NonEmptyStr, an Int or a Bool (2.6)",
                    ));
                }
            }
            Later::Attribute(t, at) => {
                let t = self.store.base(&t);
                let plain = matches!(t, Type::Unknown | Type::Str | Type::Int | Type::Bool);
                if !plain && !["NonEmptyStr", "Url", "NodeRef"].iter().any(|n| t.is(n)) {
                    let shown = self.store.resolve(&t);
                    self.error(
                        Code::E401,
                        at,
                        format!("an attribute cannot hold a value of type {shown}"),
                    );
                }
            }
            Later::Key(t, at) => {
                let t = self.store.base(&t);
                if !matches!(t, Type::Unknown | Type::Str | Type::Int) {
                    let shown = self.store.resolve(&t);
                    self.error(
                        UiCode::Ui102,
                        at,
                        format!("a key is an Int or a Str, and this one is {shown}"),
                    );
                }
            }
            Later::Match(t, pats, at) => {
                let t = self.store.resolve(&t);
                let shapes: Vec<Shape> = pats.iter().map(|p| shape(p)).collect();
                let env = &self.env;
                let ctors = |t: &Type| env.ctors_of(t);
                let missing = matching::missing(&shapes, &t, &ctors);
                let dead = matching::unreachable(&shapes, &t, &ctors);
                if let Some(case) = missing {
                    self.error(Code::E207, at, format!("no arm matches `{case}`"));
                }
                for i in dead {
                    let msg = "the arms before this one match everything it matches".to_string();
                    self.error(Code::W208, pats[i].span, msg);
                }
            }
            Later::Known(ts, code, name, at) => {
                let open = |t: &Type| has_meta(&self.store.resolve(t));
                if ts.iter().any(open) {
                    self.error(
                        code,
                        at,
                        format!("nothing here says what the type arguments of `{name}` are"),
                    );
                }
            }
            Later::Mount(t, at) => {
                let t = self.store.resolve(&t);
                if !mountable(&t) {
                    self.error(
                        UiCode::Ui305,
                        at,
                        format!(
                            "a `mount` expression returns Unit, a token or a pair of these, and this \
                             one returns {t}"
                        ),
                    );
                }
            }
        }
    }

    /// Reports the effects that `allowed` does not contain.
    fn permit(&mut self, effects: &[Performed], allowed: &Row) {
        for p in effects {
            let fun = |row: &Row| Type::Fun(Vec::new(), Type::Unit.into(), row.clone());
            if self.store.below(&fun(&p.row), &fun(allowed)) {
                continue;
            }
            let (row, allowed) = (self.store.row(&p.row), self.store.row(allowed));
            let extra: Vec<&str> = row
                .labels
                .difference(&allowed.labels)
                .chain(row.params.difference(&allowed.params))
                .map(String::as_str)
                .collect();
            let msg = format!(
                "{} has the effect {}, and the row here is {allowed}",
                p.what,
                extra.join(", ")
            );
            self.error(Code::E403, p.span, msg);
        }
    }

    pub(crate) fn perform(&mut self, row: Row, span: Span, what: impl Into<String>) {
        if row.is_empty() {
            return;
        }
        if let Some(f) = self.frames.last_mut() {
            f.push(Performed {
                row,
                span,
                what: what.into(),
            });
        }
    }

    /// A type written in the scope of this checker.
    pub fn written(&mut self, t: &Ty) -> Type {
        self.env.ty(t, &self.tparams, &mut self.diags)
    }

    /// Checks the body of a definition.
    pub fn def(&mut self, d: &'a verai_syntax::ast::DefDecl<Aura>) {
        let Some(def) = self.env.defs.get(&d.name.text).cloned() else {
            return;
        };
        if def.decl.is_none_or(|x| !std::ptr::eq(x, d)) {
            return;
        }
        self.tparams = d.tparams.iter().map(|t| t.name.text.as_str()).collect();
        let locals = self.params(&d.params, &def.params);
        let kind = RegionKind::Def;
        self.region(
            kind,
            Some(&d.name),
            d.body.span,
            locals,
            Some(&def.row),
            |c| {
                c.check(&d.body, &def.ret);
            },
        );
        self.tparams.clear();
    }

    /// The parameters of a function as local names; a name that is there twice is reported.
    fn params(&mut self, params: &'a [Param<Aura>], types: &[Type]) -> Vec<(&'a str, Type)> {
        let mut out: Vec<(&str, Type)> = Vec::new();
        for (p, t) in params.iter().zip(types) {
            if out.iter().any(|(n, _)| *n == p.name.text) {
                let msg = format!("the parameter `{}` is declared twice", p.name.text);
                self.error(Code::E203, p.name.span, msg);
            }
            out.push((&p.name.text, t.clone()));
        }
        out
    }

    /// Asks later whether a type can be shown as text.
    pub fn text(&mut self, e: &'a Expr) {
        let t = self.infer(e);
        self.later.push(Later::Text(t, e.span));
    }

    /// Asks later whether an attribute can hold the value of an expression.
    pub fn attribute(&mut self, e: &'a Expr) {
        let t = self.infer(e);
        self.later.push(Later::Attribute(t, e.span));
    }

    /// Asks later whether an expression can be a key.
    pub fn key(&mut self, e: &'a Expr) {
        let t = self.infer(e);
        self.later.push(Later::Key(t, e.span));
    }

    /// Checks that an expression is a list of `item`.
    pub fn check_list(&mut self, e: &'a Expr, item: &Type) {
        let found = self.infer(e);
        let list = Type::Data("List".into(), vec![item.clone()]);
        self.expect(e.span, "this", &found, &list);
    }

    /// Asks later whether an expression can stand after `mount`. Gives its type.
    pub fn mount(&mut self, e: &'a Expr) -> Type {
        let t = self.infer(e);
        self.later.push(Later::Mount(t.clone(), e.span));
        t
    }

    /// Reads the patterns of a match on `t`, each with its body.
    pub fn arms(
        &mut self,
        t: &Type,
        at: Span,
        pats: Vec<&'a Pat>,
        mut body: impl FnMut(&mut Self, usize),
    ) {
        for (i, p) in pats.iter().enumerate() {
            let depth = self.locals.len();
            self.pattern(p, t, depth);
            body(self, i);
            self.locals.truncate(depth);
        }
        self.later.push(Later::Match(t.clone(), pats, at));
    }

    /// Runs `body` with one more name in scope.
    pub fn with(&mut self, name: &'a str, t: Type, body: impl FnOnce(&mut Self)) {
        self.locals.push((name, t));
        body(self);
        self.locals.pop();
    }

    fn pattern(&mut self, p: &'a Pat, t: &Type, depth: usize) {
        let literal = match &p.kind {
            PatKind::Var(n) => {
                if self.locals[depth..].iter().any(|(x, _)| *x == n.text) {
                    let msg = format!("the pattern binds `{}` twice", n.text);
                    self.error(Code::E203, n.span, msg);
                }
                self.locals.push((&n.text, t.clone()));
                return;
            }
            PatKind::Wildcard => return,
            PatKind::Int(_) => Type::Int,
            PatKind::Str(_) => Type::Str,
            PatKind::Bool(_) => Type::Bool,
            PatKind::Unit => Type::Unit,
            PatKind::Tuple(ps) => {
                let parts: Vec<Type> = ps.iter().map(|_| self.store.fresh()).collect();
                let whole = tuple(parts.clone());
                self.expect(p.span, "this pattern", &whole, t);
                for (p, t) in ps.iter().zip(&parts) {
                    self.pattern(p, t, depth);
                }
                return;
            }
            PatKind::Ctor { name, args } => {
                let Some(data) = self.env.ctors.get(&name.text).cloned() else {
                    self.no_ctor(name);
                    for p in args {
                        self.pattern(p, &Type::Unknown, depth);
                    }
                    return;
                };
                let n = self.env.data[&data].params.len();
                let targs: Vec<Type> = (0..n).map(|_| self.store.fresh()).collect();
                let whole = Type::Data(data, targs.clone());
                self.expect(p.span, "this pattern", &whole, t);
                let fields = self.env.fields(&name.text, &targs);
                self.arity(name, fields.len(), args.len());
                for (i, p) in args.iter().enumerate() {
                    let t = fields.get(i).unwrap_or(&Type::Unknown);
                    self.pattern(p, t, depth);
                }
                return;
            }
        };
        let t = self.store.base(t);
        self.expect(p.span, "this pattern", &literal, &t);
    }

    fn no_ctor(&mut self, n: &Name) {
        let hidden = crate::env::ELABORATOR_ONLY.contains(&n.text.as_str());
        if hidden {
            self.env.forbidden.push((n.text.clone(), n.span));
            return;
        }
        let known = self.env.ctors.keys().map(String::as_str);
        let d = unknown(Code::E202, "constructor", n, known);
        let state = self.env.machines.values().any(|m| match m.decl {
            crate::env::MachineDecl::Base(f) => f.states.iter().any(|s| s.text == n.text),
            crate::env::MachineDecl::Composite(_) => false,
        });
        self.diags.push(if state {
            d.with_note(
                None,
                "it is a state of a machine: a state is tested with `m is S`, and is not a value",
            )
        } else {
            d
        });
    }

    fn arity(&mut self, name: &Name, expected: usize, found: usize) {
        if expected != found {
            let s = if expected == 1 { "" } else { "s" };
            let msg = format!(
                "`{}` takes {expected} argument{s}, and has {found}",
                name.text
            );
            self.error(Code::E204, name.span, msg);
        }
    }

    /// Reports a value of type `found` where one of type `wanted` is expected.
    pub fn expect(&mut self, at: Span, what: &str, found: &Type, wanted: &Type) -> bool {
        let before = std::mem::replace(&mut self.store.needs_solver, false);
        let ok = self.store.attempt(|s| s.below(found, wanted));
        if ok && self.store.needs_solver {
            let wanted = self.store.resolve(wanted);
            let msg =
                format!("only a solver can say that {what} is {wanted}, and Stage S has none");
            self.error(UiCode::Ui190, at, msg);
        }
        self.store.needs_solver = before;
        if !ok {
            let (found, wanted) = (self.store.resolve(found), self.store.resolve(wanted));
            let msg = format!("{what} has the type {found}, and {wanted} is expected here");
            self.error(Code::E401, at, msg);
        }
        ok
    }

    /// Checks `e` against a type.
    pub fn check(&mut self, e: &'a Expr, t: &Type) {
        let want = self.store.head(t);
        match (&e.kind, &want) {
            (_, Type::Meta(_)) => {}
            (ExprKind::Paren(e), _) => return self.check(e, t),
            (ExprKind::Let { lhs, rhs, body }, _) => {
                return self.binding(lhs, rhs, |c| c.check(body, t));
            }
            (ExprKind::Seq(a, b), _) => {
                self.read(a);
                return self.check(b, t);
            }
            (ExprKind::If { cond, then, els }, _) => {
                self.check(cond, &Type::Bool);
                self.check(then, t);
                return self.check(els, t);
            }
            (ExprKind::Match { scrut, arms }, _) => {
                let s = self.infer(scrut);
                let pats = arms.iter().map(|a| &a.pat).collect();
                return self.arms(&s, scrut.span, pats, |c, i| c.check(&arms[i].body, t));
            }
            (
                ExprKind::Ext(AuraExpr::Write {
                    target,
                    rhs,
                    then: Some(then),
                }),
                _,
            ) => {
                self.write(target, rhs, e.span);
                return self.check(then, t);
            }
            (ExprKind::Str(s), Type::Data(n, _)) if n == "NonEmptyStr" || n == "Url" => {
                if let Some(d) = literal::check(n, s, e.span) {
                    self.diags.push(d);
                }
                return;
            }
            (
                ExprKind::Fn {
                    params,
                    ret,
                    row,
                    body,
                },
                Type::Fun(wanted, wret, wrow),
            ) if params.len().max(1) == wanted.len() => {
                let mut types = Vec::new();
                for (p, w) in params.iter().zip(wanted) {
                    let written = self.written(&p.ty);
                    let msg = format!("the parameter `{}`", p.name.text);
                    // A function takes at least what its caller gives.
                    if !self.store.attempt(|s| s.below(w, &written)) {
                        let (w, t) = (self.store.resolve(w), self.store.resolve(&written));
                        let msg = format!("{msg} has the type {t}, and {w} is given here");
                        self.error(Code::E401, p.ty.span, msg);
                    }
                    types.push(written);
                }
                let locals = self.params(params, &types);
                let own = row
                    .as_deref()
                    .map(|r| self.env.row(r, &self.tparams, &mut self.diags));
                let result = match ret {
                    Some(r) => {
                        let written = self.written(r);
                        self.expect(r.span, "the result", &written, wret);
                        written
                    }
                    None => (**wret).clone(),
                };
                let effects = self.function(locals, |c| c.check(body, &result));
                match own {
                    Some(own) => {
                        self.permit(&effects, &own);
                        let whole = Performed {
                            row: own,
                            span: row.as_deref().map_or(e.span, |r| r.span),
                            what: "this function".into(),
                        };
                        self.permit(&[whole], wrow);
                    }
                    None => self.permit(&effects, wrow),
                }
                return;
            }
            (ExprKind::Record(fields), Type::Record(wanted)) => {
                self.record(fields, wanted, e.span);
                return;
            }
            (ExprKind::Tuple(es), Type::Pair(..)) => {
                let mut rest = want.clone();
                for (i, e) in es.iter().enumerate() {
                    match self.store.head(&rest) {
                        Type::Pair(a, b) if i + 1 < es.len() => {
                            self.check(e, &a);
                            rest = *b;
                        }
                        _ if i + 1 == es.len() => self.check(e, &rest),
                        _ => {
                            let found: Vec<Type> = es[i..].iter().map(|e| self.infer(e)).collect();
                            let at = e.span;
                            self.expect(at, "this part of the pair", &tuple(found), &rest);
                            return;
                        }
                    }
                }
                return;
            }
            (ExprKind::Ctor { name, args }, Type::Data(d, targs))
                if self.env.ctors.get(&name.text) == Some(d) =>
            {
                let fields = self.env.fields(&name.text, targs);
                self.arity(name, fields.len(), args.len());
                for (i, e) in args.iter().enumerate() {
                    self.check(e, fields.get(i).unwrap_or(&Type::Unknown));
                }
                return;
            }
            _ => {}
        }
        let found = self.infer(e);
        self.expect(e.span, "this", &found, t);
    }

    fn function(
        &mut self,
        locals: Vec<(&'a str, Type)>,
        body: impl FnOnce(&mut Self),
    ) -> Vec<Performed> {
        let depth = self.locals.len();
        self.locals.extend(locals);
        self.frames.push(Vec::new());
        body(self);
        self.locals.truncate(depth);
        self.frames.pop().unwrap_or_default()
    }

    fn record(
        &mut self,
        fields: &'a [verai_syntax::ast::FieldExpr<Aura>],
        want: &[(String, Type)],
        at: Span,
    ) {
        for (i, f) in fields.iter().enumerate() {
            let twice = fields[..i].iter().any(|x| x.name.text == f.name.text);
            match want.iter().find(|(n, _)| *n == f.name.text) {
                _ if twice => {
                    let msg = format!("the field `{}` is given twice", f.name.text);
                    self.error(Code::E204, f.name.span, msg);
                    self.read(&f.value);
                }
                Some((_, t)) => self.check(&f.value, t),
                None => {
                    let known = want.iter().map(|(n, _)| n.as_str());
                    let d = unknown(Code::E204, "field of this record", &f.name, known);
                    self.diags.push(d);
                    self.read(&f.value);
                }
            }
        }
        for (n, _) in want {
            if !fields.iter().any(|f| f.name.text == *n) {
                self.error(Code::E204, at, format!("the field `{n}` is missing"));
            }
        }
    }

    fn binding<T>(
        &mut self,
        lhs: &'a LetLhs<Aura>,
        rhs: &'a Expr,
        body: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let depth = self.locals.len();
        match lhs {
            LetLhs::Bind { binder, ty, .. } => {
                let t = match ty {
                    Some(t) => {
                        let t = self.written(t);
                        self.check(rhs, &t);
                        t
                    }
                    None => self.infer(rhs),
                };
                if let Binder::Name(n) = binder {
                    self.locals.push((&n.text, t));
                }
            }
            LetLhs::Pair(x, y) => {
                let (a, b) = (self.store.fresh(), self.store.fresh());
                let found = self.infer(rhs);
                let pair = Type::Pair(a.clone().into(), b.clone().into());
                self.expect(rhs.span, "this", &found, &pair);
                if x.text == y.text {
                    let msg = format!("the pattern binds `{}` twice", x.text);
                    self.error(Code::E203, y.span, msg);
                }
                self.locals.extend([(x.text.as_str(), a), (&y.text, b)]);
            }
        }
        let out = body(self);
        self.locals.truncate(depth);
        out
    }

    /// The type of `e`.
    pub fn infer(&mut self, e: &'a Expr) -> Type {
        match &e.kind {
            ExprKind::Paren(e) => self.infer(e),
            ExprKind::Int(_) => Type::Int,
            ExprKind::Str(_) => Type::Str,
            ExprKind::Bool(_) => Type::Bool,
            ExprKind::Unit => Type::Unit,
            ExprKind::Let { lhs, rhs, body } => self.binding(lhs, rhs, |c| c.infer(body)),
            ExprKind::Seq(a, b) => {
                self.read(a);
                self.infer(b)
            }
            ExprKind::If { cond, then, els } => {
                self.check(cond, &Type::Bool);
                let t = self.infer(then);
                self.check(els, &t);
                t
            }
            ExprKind::Match { scrut, arms } => {
                let s = self.infer(scrut);
                let pats = arms.iter().map(|a| &a.pat).collect();
                let mut out: Option<Type> = None;
                self.arms(&s, scrut.span, pats, |c, i| match &out {
                    None => out = Some(c.infer(&arms[i].body)),
                    Some(t) => c.check(&arms[i].body, t),
                });
                out.unwrap_or(Type::Unknown)
            }
            ExprKind::Fn {
                params,
                ret,
                row,
                body,
            } => {
                let mut types: Vec<Type> = params.iter().map(|p| self.written(&p.ty)).collect();
                let locals = self.params(params, &types);
                let ret = ret.as_deref().map(|r| self.written(r));
                let mut out = Type::Unknown;
                let effects = self.function(locals, |c| match ret {
                    Some(r) => {
                        c.check(body, &r);
                        out = r;
                    }
                    None => out = c.infer(body),
                });
                let row = match row.as_deref() {
                    Some(r) => {
                        let r = self.env.row(r, &self.tparams, &mut self.diags);
                        self.permit(&effects, &r);
                        r
                    }
                    None => {
                        let mut all = Row::default();
                        for p in effects {
                            all.labels.extend(p.row.labels);
                            all.params.extend(p.row.params);
                            all.metas.extend(p.row.metas);
                        }
                        all
                    }
                };
                if types.is_empty() {
                    types.push(Type::Unit);
                }
                Type::Fun(types, out.into(), row)
            }
            ExprKind::Binary { op, lhs, rhs } => self.binary(*op, lhs, rhs, e.span),
            ExprKind::Unary { op, operand } => {
                let t = match op {
                    UnOp::Not => Type::Bool,
                    UnOp::Neg => Type::Int,
                };
                self.check(operand, &t);
                t
            }
            ExprKind::Var(n) => self.variable(n),
            ExprKind::Call { callee, args } => self.call(callee, args, e.span),
            ExprKind::TyApp { callee, tys, rows } => match &callee.kind {
                ExprKind::Var(n) if !self.is_local(&n.text) => {
                    let tys: Vec<Type> = tys.iter().map(|t| self.written(t)).collect();
                    let rows: Vec<Row> = rows
                        .iter()
                        .map(|r| self.env.row(r, &self.tparams, &mut self.diags))
                        .collect();
                    self.instance(n, Some((tys, rows)))
                }
                _ => {
                    self.read(callee);
                    let msg = "only a definition takes type arguments".to_string();
                    self.error(Code::E402, callee.span, msg);
                    Type::Unknown
                }
            },
            ExprKind::Field { record, field } => self.field(record, field),
            ExprKind::Ctor { name, args } => {
                let Some(data) = self.env.ctors.get(&name.text).cloned() else {
                    self.no_ctor(name);
                    args.iter().for_each(|a| {
                        self.read(a);
                    });
                    return Type::Unknown;
                };
                let n = self.env.data[&data].params.len();
                let targs: Vec<Type> = (0..n).map(|_| self.store.fresh()).collect();
                let fields = self.env.fields(&name.text, &targs);
                self.arity(name, fields.len(), args.len());
                for (i, a) in args.iter().enumerate() {
                    self.check(a, fields.get(i).unwrap_or(&Type::Unknown));
                }
                if n > 0 {
                    let q = Later::Known(targs.clone(), Code::E205, &name.text, name.span);
                    self.later.push(q);
                }
                Type::Data(data, targs)
            }
            ExprKind::Tuple(es) => tuple(es.iter().map(|e| self.infer(e)).collect()),
            ExprKind::Record(fields) => {
                let mut out: Vec<(String, Type)> = Vec::new();
                for f in fields {
                    let t = self.infer(&f.value);
                    if out.iter().any(|(n, _)| *n == f.name.text) {
                        let msg = format!("the field `{}` is given twice", f.name.text);
                        self.error(Code::E204, f.name.span, msg);
                    }
                    out.push((f.name.text.clone(), t));
                }
                Type::Record(out)
            }
            ExprKind::Do { effect, op, arg } => self.operation(effect, op, arg, e.span),
            ExprKind::New(a) | ExprKind::Get(a) => {
                self.raw(e.span, "a reference of the core");
                self.read(a);
                Type::Unknown
            }
            ExprKind::Put(a, b) => {
                self.raw(e.span, "a reference of the core");
                self.read(a);
                self.read(b);
                Type::Unit
            }
            // The rest is outside the S-profile (UI-190). What is inside is read for its errors.
            ExprKind::Handle { body, handler } => {
                let effects = self.function(Vec::new(), |c| {
                    c.infer(body);
                });
                drop(effects);
                self.read(handler);
                Type::Unknown
            }
            ExprKind::Handler {
                effect,
                ret_var,
                ret_body,
                clauses,
            } => {
                if REACTIVE.contains(&effect.text.as_str()) {
                    self.raw(effect.span, &format!("a handler of {}", effect.text));
                } else if !self.env.effects.contains_key(&effect.text) {
                    let known = self.env.effects.keys().map(String::as_str);
                    let d = unknown(Code::E202, "effect", effect, known);
                    self.diags.push(d);
                }
                self.function(vec![(&ret_var.text, Type::Unknown)], |c| {
                    c.infer(ret_body);
                });
                for x in clauses {
                    let names = vec![
                        (x.arg.text.as_str(), Type::Unknown),
                        (&x.k.text, Type::Unknown),
                    ];
                    self.function(names, |c| {
                        c.infer(&x.body);
                    });
                }
                Type::Unknown
            }
            ExprKind::Resume { arg, .. } => {
                self.read(arg);
                Type::Unknown
            }
            ExprKind::Unfold { .. } => Type::Unit,
            ExprKind::Hole(n) => {
                let msg = format!("the hole `?{}` has to be filled", n.text);
                self.error(Code::E106, e.span, msg);
                Type::Unknown
            }
            ExprKind::Ext(x) => self.aura(x, e.span),
        }
    }

    /// Reads an expression for its errors only: nothing is known of the type it should have.
    pub fn read(&mut self, e: &'a Expr) {
        let t = self.infer(e);
        self.store.give_up(&t);
    }

    fn raw(&mut self, at: Span, what: &str) {
        self.uses.push(Use {
            kind: UseKind::Raw(what.to_string()),
            span: at,
        });
    }

    fn is_local(&self, name: &str) -> bool {
        self.locals.iter().any(|(n, _)| *n == name)
    }

    fn binary(&mut self, op: BinOp, lhs: &'a Expr, rhs: &'a Expr, at: Span) -> Type {
        let (args, ret) = match op {
            BinOp::Or | BinOp::And => (Type::Bool, Type::Bool),
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => (Type::Int, Type::Bool),
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod => {
                (Type::Int, Type::Int)
            }
            BinOp::Concat => (Type::Str, Type::Str),
            BinOp::Eq | BinOp::Ne => {
                let t = self.infer(lhs);
                let t = self.store.base(&t);
                self.check(rhs, &t);
                self.later.push(Later::Equality(t, at));
                return Type::Bool;
            }
        };
        self.check(lhs, &args);
        self.check(rhs, &args);
        ret
    }

    /// The entry of a name of the component, or of a signal of the module.
    fn entry(&self, name: &str) -> Option<Entry> {
        self.component
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, e)| e.clone())
            .or_else(|| self.env.signals.get(name).cloned().map(Entry::Signal))
    }

    fn variable(&mut self, n: &'a Name) -> Type {
        if let Some((_, t)) = self.locals.iter().rev().find(|(x, _)| *x == n.text) {
            return t.clone();
        }
        match self.entry(&n.text) {
            Some(Entry::Prop(t)) => {
                self.props.push((n.text.clone(), n.span, t.clone()));
                return t;
            }
            Some(Entry::Signal(_)) => {
                self.uses.push(Use {
                    kind: UseKind::SignalAsValue(n.text.clone()),
                    span: n.span,
                });
                return Type::Unknown;
            }
            Some(Entry::Machine(_)) => {
                self.uses.push(Use {
                    kind: UseKind::MachineAsValue(n.text.clone()),
                    span: n.span,
                });
                return Type::Unknown;
            }
            None => {}
        }
        self.instance(n, None)
    }

    /// The type of a definition at a use, with its parameters replaced.
    fn instance(&mut self, n: &'a Name, args: Option<(Vec<Type>, Vec<Row>)>) -> Type {
        let Some(def) = self.env.defs.get(&n.text).cloned() else {
            if crate::env::ELABORATOR_ONLY.contains(&n.text.as_str()) {
                self.env.forbidden.push((n.text.clone(), n.span));
                return Type::Unknown;
            }
            let known: BTreeSet<&str> = self
                .locals
                .iter()
                .map(|(n, _)| *n)
                .chain(self.component.iter().map(|(n, _)| n.as_str()))
                .chain(self.env.signals.keys().map(String::as_str))
                .chain(self.env.defs.keys().map(String::as_str))
                .collect();
            let d = unknown(Code::E201, "variable", n, known.into_iter());
            self.diags.push(d);
            return Type::Unknown;
        };
        self.calls.push((n.text.clone(), n.span));
        let mut subst = Subst::default();
        let (types, rows): (Vec<&TParam>, Vec<&TParam>) =
            def.tparams.iter().partition(|p| !is_row(p));
        match args {
            Some((ts, rs)) => {
                if (ts.len(), rs.len()) != (types.len(), rows.len()) {
                    let msg = format!(
                        "`{}` takes {} type and {} row arguments, and has {} and {}",
                        n.text,
                        types.len(),
                        rows.len(),
                        ts.len(),
                        rs.len()
                    );
                    self.error(Code::E204, n.span, msg);
                    return Type::Unknown;
                }
                let names = types.iter().map(|p| p.name.text.clone());
                subst.types = names.zip(ts).collect();
                let names = rows.iter().map(|p| p.name.text.clone());
                subst.rows = names.zip(rs).collect();
            }
            None => {
                for p in &types {
                    let t = self.store.fresh();
                    subst.types.insert(p.name.text.clone(), t);
                }
                for p in &rows {
                    let r = self.store.fresh_row();
                    subst.rows.insert(p.name.text.clone(), r);
                }
                if !types.is_empty() {
                    let ts = subst.types.values().cloned().collect();
                    self.later
                        .push(Later::Known(ts, Code::E406, &n.text, n.span));
                }
            }
        }
        Type::Fun(
            def.params.iter().map(|p| subst.apply(p)).collect(),
            subst.apply(&def.ret).into(),
            subst.row(&def.row),
        )
    }

    fn call(&mut self, callee: &'a Expr, args: &'a [Expr], at: Span) -> Type {
        let mut name = None;
        match &aura_syntax::visit::plain(callee).kind {
            ExprKind::TyApp { callee, tys, rows } => {
                if let ExprKind::Var(n) = &callee.kind {
                    if (n.text == "decode" || n.text == "encode")
                        && !self.is_local(&n.text)
                        && !self.env.defs.contains_key(&n.text)
                    {
                        return self.codec(n, tys, rows.len(), args, at);
                    }
                    name = Some(&n.text);
                }
            }
            ExprKind::Var(n) => name = Some(&n.text),
            _ => {}
        }
        let f = self.infer(callee);
        let what = name.map_or("this call".to_string(), |n| format!("the call of `{n}`"));
        let (params, ret, row) = match self.store.head(&f) {
            Type::Fun(ps, r, e) => (ps, *r, e),
            Type::Unknown => {
                args.iter().for_each(|a| {
                    self.read(a);
                });
                return Type::Unknown;
            }
            t => {
                let t = self.store.resolve(&t);
                let msg = format!("this has the type {t}, which is not a function");
                self.error(Code::E402, callee.span, msg);
                args.iter().for_each(|a| {
                    self.read(a);
                });
                return Type::Unknown;
            }
        };
        let unit = args.is_empty() && params.len() == 1;
        if unit {
            self.expect(at, "the argument `()`", &Type::Unit, &params[0]);
        } else if params.len() != args.len() {
            let s = if params.len() == 1 { "" } else { "s" };
            let msg = format!(
                "{what} needs {} argument{s}, and has {}",
                params.len(),
                args.len()
            );
            self.error(Code::E402, at, msg);
        }
        for (i, a) in args.iter().enumerate() {
            match params.get(i) {
                Some(p) => self.check(a, p),
                None => {
                    self.read(a);
                }
            }
        }
        self.perform(row, at, what);
        ret
    }

    /// `decode[t](e)` and `encode[t](e)` (B.2).
    fn codec(
        &mut self,
        n: &'a Name,
        tys: &'a [Ty],
        rows: usize,
        args: &'a [Expr],
        at: Span,
    ) -> Type {
        let ([ty], 0, [arg]) = (tys, rows, args) else {
            let msg = format!("`{}` takes one type and one argument (B.2)", n.text);
            self.error(Code::E204, at, msg);
            return Type::Unknown;
        };
        let t = self.written(ty);
        let env = &self.env;
        let opaque = env.contains(&t, &|t| match t {
            Type::Fun(..) | Type::Cap(_) | Type::Core | Type::Param(_) => true,
            Type::Data(n, _) => {
                !["List", "Option", "NonEmptyStr", "Url", "Money"].contains(&n.as_str())
            }
            _ => false,
        });
        if opaque {
            let msg = format!("no JSON text stands for a value of type {t}");
            let d = Diag::new(Code::E401, ty.span, msg).with_note(
                None,
                "what `decode` and `encode` know is records, lists, options, base types and guarded \
                 types (B.2)",
            );
            self.diags.push(d);
        }
        if n.text == "decode" {
            self.check(arg, &Type::Str);
            Type::Data("Option".into(), vec![t])
        } else {
            self.check(arg, &t);
            Type::Str
        }
    }

    fn field(&mut self, record: &'a Expr, field: &'a Name) -> Type {
        // `m.ctx.f`, with m a machine.
        if let ExprKind::Field {
            record: m,
            field: ctx,
        } = &record.kind
            && let ExprKind::Var(m) = &m.kind
            && !self.is_local(&m.text)
            && let Some(Entry::Machine(machine)) = self.entry(&m.text)
        {
            if ctx.text != "ctx" {
                let msg = format!("a machine has a `ctx`, and no `{}`", ctx.text);
                self.error(UiCode::Ui603, ctx.span, msg);
                return Type::Unknown;
            }
            let at = field.span;
            self.perform(Row::of("fsm.read"), at, format!("`{}.ctx`", m.text));
            let Some(decl) = self.env.machines.get(&machine) else {
                return Type::Unknown;
            };
            if let Some((_, t)) = decl.context.iter().find(|(n, _)| *n == field.text) {
                return t.clone();
            }
            let known = decl.context.iter().map(|(n, _)| n.as_str());
            let what = format!("context field of `{machine}`");
            let d = unknown(UiCode::Ui603, &what, field, known);
            self.diags.push(d);
            return Type::Unknown;
        }
        let t = self.infer(record);
        match self.store.base(&t) {
            Type::Unknown => Type::Unknown,
            Type::Record(fields) => {
                if let Some((_, t)) = fields.iter().find(|(n, _)| *n == field.text) {
                    return t.clone();
                }
                let known = fields.iter().map(|(n, _)| n.as_str());
                let d = unknown(Code::E204, "field of this record", field, known);
                self.diags.push(d);
                Type::Unknown
            }
            Type::Meta(_) => {
                let msg = "the type of this record is not known here; write it".to_string();
                self.error(Code::E205, record.span, msg);
                Type::Unknown
            }
            t => {
                let t = self.store.resolve(&t);
                let msg = format!("this has the type {t}, which has no fields");
                self.error(Code::E401, record.span, msg);
                Type::Unknown
            }
        }
    }

    fn operation(&mut self, effect: &'a Name, op: &'a Name, arg: &'a Expr, at: Span) -> Type {
        if REACTIVE.contains(&effect.text.as_str()) {
            self.raw(at, &format!("`do` on {}", effect.text));
            self.read(arg);
            return Type::Unknown;
        }
        let sig = match self.env.effects.get(&effect.text) {
            None => {
                let known = self
                    .env
                    .effects
                    .keys()
                    .map(String::as_str)
                    .filter(|n| !REACTIVE.contains(n));
                Err(unknown(Code::E202, "effect", effect, known))
            }
            Some(x) => x.ops.get(&op.text).cloned().ok_or_else(|| {
                let what = format!("operation of {}", effect.text);
                unknown(Code::E202, &what, op, x.ops.keys().map(String::as_str))
            }),
        };
        match sig {
            Err(d) => {
                self.diags.push(d);
                self.read(arg);
                Type::Unknown
            }
            Ok((want, ret)) => {
                self.check(arg, &want);
                let row = Row::of(crate::env::label(&effect.text));
                self.perform(row, at, format!("`{}.{}`", effect.text, op.text));
                ret
            }
        }
    }

    fn aura(&mut self, x: &'a AuraExpr, at: Span) -> Type {
        match x {
            AuraExpr::Write { target, rhs, then } => {
                self.write(target, rhs, at);
                match then {
                    Some(e) => self.infer(e),
                    None => Type::Unit,
                }
            }
            AuraExpr::Is { machine, pat } => {
                if let Some(m) = self.machine(machine) {
                    self.state(&m, pat);
                }
                let what = format!("the test of `{}`", machine.text);
                self.perform(Row::of("fsm.read"), at, what);
                Type::Bool
            }
            AuraExpr::Read(n) => {
                let Some(s) = self.signal(n) else {
                    return Type::Unknown;
                };
                self.reads.push((n.text.clone(), at, s.ty.clone()));
                self.perform(Row::of("sig.read"), at, format!("`read {}`", n.text));
                s.ty
            }
            AuraExpr::Send {
                machine,
                event,
                arg,
            } => {
                let m = self.machine(machine);
                let what = format!("`send {}.{}`", machine.text, event.text);
                self.perform(Row::of("fsm.send"), at, what);
                let payload = m.and_then(|m| self.event(&m, event));
                match (payload, arg) {
                    (Some(Some(t)), Some(e)) => self.check(e, &t),
                    (Some(Some(t)), None) => {
                        let msg = format!("the event `{}` carries a value of type {t}", event.text);
                        self.error(Code::E204, event.span, msg);
                    }
                    (Some(None), Some(e)) => {
                        let msg = format!("the event `{}` carries no value", event.text);
                        self.error(Code::E204, event.span, msg);
                        self.read(e);
                    }
                    (_, Some(e)) => {
                        self.read(e);
                    }
                    _ => {}
                }
                Type::Unit
            }
            AuraExpr::Emit { fields, .. } => {
                for (_, e) in fields {
                    self.read(e);
                }
                self.perform(Row::of("telemetry"), at, "`emit`");
                Type::Unit
            }
            AuraExpr::NodeRef(n) => {
                if !self.labels.contains(n.text.as_str()) {
                    let labels = self.labels.iter().copied();
                    let d = unknown(Code::E201, "node of this component", n, labels);
                    self.diags.push(d);
                }
                self.perform(
                    Row::of("sig.read"),
                    at,
                    format!("the reference `@{}`", n.text),
                );
                Type::named("NodeRef")
            }
            AuraExpr::It => {
                let msg = "`it` is the value that failed, and exists only after `fallback value`";
                self.error(Code::E201, at, msg.to_string());
                Type::Unknown
            }
        }
    }

    fn signal(&mut self, n: &'a Name) -> Option<Signal> {
        match self.entry(&n.text) {
            Some(Entry::Signal(s)) if !self.is_local(&n.text) => Some(s),
            other => {
                let known = self
                    .component
                    .iter()
                    .filter(|(_, e)| matches!(e, Entry::Signal(_)))
                    .map(|(n, _)| n.as_str())
                    .chain(self.env.signals.keys().map(String::as_str));
                let d = unknown(Code::E201, "signal", n, known);
                let value = other.is_some() || self.is_local(&n.text);
                self.diags.push(if value {
                    d.with_note(
                        None,
                        "the name is here, and is no signal: it is used without `read`",
                    )
                } else {
                    d
                });
                None
            }
        }
    }

    fn write(&mut self, target: &'a Name, rhs: &'a Expr, at: Span) {
        match self.signal(target) {
            Some(s) => {
                self.check(rhs, &s.ty);
                self.uses.push(Use {
                    kind: UseKind::Write(target.text.clone(), s.mode),
                    span: target.span,
                });
            }
            None => {
                self.read(rhs);
            }
        }
        let at = target.span.join(rhs.span).unwrap_or(at);
        self.perform(Row::of("sig.write"), at, format!("`{} := ..`", target.text));
    }

    /// The signal that a call binds to a signal prop of type `t`.
    pub fn bind_signal(&mut self, n: &'a Name, prop: &str, t: &Type, mode: Mode) {
        let Some(s) = self.signal(n) else {
            return;
        };
        if !self.store.attempt(|store| store.equal(&s.ty, t)) {
            let msg = format!(
                "`{}` holds values of type {}, and `{prop}` is a signal of {t}",
                n.text, s.ty
            );
            let d = Diag::new(Code::E401, n.span, msg).with_note(
                None,
                "both types are the same, because the signal may be written (3.1)",
            );
            self.diags.push(d);
        }
        self.reads.push((n.text.clone(), n.span, s.ty));
        self.uses.push(Use {
            kind: UseKind::Bind {
                signal: n.text.clone(),
                from: s.mode,
                to: mode,
            },
            span: n.span,
        });
    }

    /// The machine that a name of the component is an instance of.
    pub fn machine(&mut self, n: &'a Name) -> Option<String> {
        match self.entry(&n.text) {
            Some(Entry::Machine(m)) if !self.is_local(&n.text) => Some(m),
            _ => {
                let known = self
                    .component
                    .iter()
                    .filter(|(_, e)| matches!(e, Entry::Machine(_)))
                    .map(|(n, _)| n.as_str());
                let d = unknown(Code::E201, "machine of this component", n, known);
                self.diags.push(d);
                None
            }
        }
    }

    /// The payload of an event, or `None` if the machine has no such event.
    pub fn event(&mut self, machine: &str, event: &Name) -> Option<Option<Type>> {
        let m = self.env.machines.get(machine)?;
        if let Some(p) = m.events.get(&event.text) {
            return Some(p.clone());
        }
        let known = m.events.keys().map(String::as_str);
        let d = unknown(
            UiCode::Ui603,
            &format!("event of `{machine}`"),
            event,
            known,
        );
        self.diags.push(d);
        None
    }

    /// Checks that a pattern names states of the machine.
    pub fn state(&mut self, machine: &str, p: &SPat) {
        use crate::env::MachineDecl as D;
        let Some(m) = self.env.machines.get(machine) else {
            return;
        };
        match (&p.kind, m.decl) {
            (SPatKind::Any, _) => {}
            (SPatKind::State(n), D::Base(f)) => {
                if !f.states.iter().any(|s| s.text == n.text) {
                    let known = f.states.iter().map(|s| s.text.as_str());
                    let d = unknown(UiCode::Ui603, &format!("state of `{machine}`"), n, known);
                    self.diags.push(d);
                }
            }
            (SPatKind::Pair(a, b), D::Composite(c)) => {
                self.state(&c.left.text, a);
                self.state(&c.right.text, b);
            }
            (SPatKind::State(n), D::Composite(_)) => {
                let msg = format!("a state of `{machine}` is a pair, and `{}` is not", n.text);
                self.error(UiCode::Ui603, p.span, msg);
            }
            (SPatKind::Pair(..), D::Base(_)) => {
                let msg = format!("a state of `{machine}` is a name and not a pair");
                self.error(UiCode::Ui603, p.span, msg);
            }
        }
    }

    /// The handler of an event attribute, whose payload has type `payload` (2.6).
    pub fn handler(&mut self, attr: &'a Name, e: &'a Expr, payload: &Type) {
        let h = handler_row();
        self.region(RegionKind::Handler, Some(attr), e.span, Vec::new(), Some(&h), |c| {
            let want = Type::Fun(vec![payload.clone()], Type::Unit.into(), h.clone());
            if let ExprKind::Fn { params, .. } = &aura_syntax::visit::plain(e).kind {
                let mut found = params.iter().map(|p| c.written(&p.ty)).collect::<Vec<_>>();
                if found.is_empty() {
                    found.push(Type::Unit);
                }
                if c.payload(attr, e.span, &found, payload) {
                    c.check(e, &want);
                } else {
                    c.infer(e);
                }
                return;
            }
            let t = c.infer(e);
            match c.store.head(&t) {
                Type::Fun(params, _, _) => {
                    if c.payload(attr, e.span, &params, payload) {
                        c.expect(e.span, "this handler", &t, &want);
                    }
                }
                Type::Unknown => {}
                t if *payload == Type::Unit => {
                    c.expect(e.span, "this handler", &t, &Type::Unit);
                }
                t => {
                    let t = c.store.resolve(&t);
                    let msg = format!(
                        "`{}` gives a {payload}: its value is a function that takes one, and this is {t}",
                        attr.text
                    );
                    c.error(UiCode::Ui104, e.span, msg);
                }
            }
        });
    }

    fn payload(&mut self, attr: &Name, at: Span, found: &[Type], payload: &Type) -> bool {
        let ok = found.len() == 1 && self.store.attempt(|s| s.below(payload, &found[0]));
        if !ok {
            let found: Vec<String> = found.iter().map(ToString::to_string).collect();
            let msg = format!(
                "`{}` gives a {payload}, and this function takes ({})",
                attr.text,
                found.join(", ")
            );
            self.error(UiCode::Ui104, at, msg);
        }
        ok
    }

    /// True if `t` is what remains of `want` when each guarded type in it is read as its base type.
    pub fn is_base_of(&mut self, t: &Type, want: &Type) -> bool {
        let base = base_type(&self.store.resolve(want));
        self.store.attempt(|s| s.below(t, &base))
    }
}

/// B.4: the base type of a type, in its parts too.
fn base_type(t: &Type) -> Type {
    match t {
        Type::Data(n, _) if n == "NonEmptyStr" || n == "Url" => Type::Str,
        Type::Data(n, _) if n == "Money" => Type::Record(vec![
            ("minor".into(), Type::Int),
            ("currency".into(), Type::Str),
        ]),
        Type::Data(n, args) => Type::Data(n.clone(), args.iter().map(base_type).collect()),
        Type::Pair(a, b) => Type::Pair(base_type(a).into(), base_type(b).into()),
        Type::Record(fs) => {
            Type::Record(fs.iter().map(|(n, t)| (n.clone(), base_type(t))).collect())
        }
        Type::Refined(b, _) => base_type(b),
        t => t.clone(),
    }
}

fn has_meta(t: &Type) -> bool {
    match t {
        Type::Meta(_) => true,
        Type::Data(_, ts) => ts.iter().any(has_meta),
        Type::Pair(a, b) => has_meta(a) || has_meta(b),
        Type::Record(fs) => fs.iter().any(|(_, t)| has_meta(t)),
        Type::Fun(ps, r, _) => ps.iter().any(has_meta) || has_meta(r),
        Type::Refined(b, _) => has_meta(b),
        _ => false,
    }
}

fn mountable(t: &Type) -> bool {
    match t {
        Type::Unknown | Type::Unit => true,
        Type::Pair(a, b) => mountable(a) && mountable(b),
        t => ["SubToken", "TrapToken", "NavToken"]
            .iter()
            .any(|n| t.is(n)),
    }
}

fn tuple(mut ts: Vec<Type>) -> Type {
    let last = ts.pop().unwrap_or(Type::Unit);
    ts.into_iter()
        .rev()
        .fold(last, |rest, t| Type::Pair(t.into(), rest.into()))
}

fn shape(p: &Pat) -> Shape {
    let of = |name: &str| Shape::Of(name.to_string(), Vec::new());
    match &p.kind {
        PatKind::Var(_) | PatKind::Wildcard => Shape::Any,
        PatKind::Int(n) => of(n),
        PatKind::Str(s) => of(&format!("{s:?}")),
        PatKind::Bool(b) => of(if *b { "true" } else { "false" }),
        PatKind::Unit => of("()"),
        PatKind::Ctor { name, args } => {
            Shape::Of(name.text.clone(), args.iter().map(shape).collect())
        }
        PatKind::Tuple(ps) => {
            let mut parts: Vec<Shape> = ps.iter().map(shape).collect();
            let last = parts.pop().unwrap_or(Shape::Any);
            parts
                .into_iter()
                .rev()
                .fold(last, |rest, p| Shape::Of(",".into(), vec![p, rest]))
        }
    }
}
