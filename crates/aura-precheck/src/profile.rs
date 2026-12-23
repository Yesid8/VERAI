//! The gate of the S-profile (H.1.1): the constructs that need the core checker, the solver or the
//! capability model are UI-190 in a Stage S build.

use aura_syntax::ast::*;
use aura_syntax::visit::{plain, walk};
use aura_syntax::{Diag, UiCode};
use verai_syntax::Span;
use verai_syntax::ast::{BinOp, LetLhs, Mult, MultAnn, Param, TyKind};

/// The tokens, with the operations that give or take one.
const TOKENS: [&str; 3] = ["SubToken", "TrapToken", "NavToken"];
const TOKEN_OPS: [(&str, &str); 7] = [
    ("Fetch", "subscribe"),
    ("Fetch", "unsubscribe"),
    ("Dom", "trapFocus"),
    ("Dom", "releaseFocus"),
    ("Navigate", "begin"),
    ("Navigate", "commit"),
    ("Navigate", "cancel"),
];

const SOLVER: &str = "a refinement needs the solver";
const CORE: &str = "only the core checker counts the uses of a value";
const HANDLER: &str = "handlers and declarations of effects need the core checker";

struct Gate(Vec<Diag>);

/// Every construct of the program that is outside the S-profile.
pub fn profile(program: &Program) -> Vec<Diag> {
    let mut g = Gate(Vec::new());
    for d in &program.decls {
        g.decl(d);
    }
    g.0
}

impl Gate {
    fn found(&mut self, at: Span, what: &str, why: &str) {
        let msg = format!("{what} is outside what Stage S can check: {why} (H.1.1)");
        self.0.push(Diag::new(UiCode::Ui190, at, msg));
    }

    fn decl(&mut self, d: &Decl) {
        match &d.kind {
            DeclKind::Type(t) => {
                if t.affine {
                    self.found(t.name.span, "an `affine type`", CORE);
                }
                for f in t.ctors.iter().flatten().flat_map(|c| &c.fields) {
                    self.ty(f);
                }
            }
            DeclKind::Alias(a) => self.ty(&a.ty),
            DeclKind::Effect(e) => self.found(e.name.span, "an `effect` declaration", HANDLER),
            DeclKind::Permission(n) => {
                let why = "it belongs to the capability model";
                self.found(n.span, "a `permission`", why);
            }
            DeclKind::Primitive(p) => {
                let why = "a primitive is implemented by a host";
                self.found(p.name.span, "a `primitive`", why);
            }
            DeclKind::Def(f) => {
                self.params(&f.params);
                self.ty(&f.ret);
                if let Some(m) = &f.decreases {
                    self.found(m.span, "`decreases`", "a measure needs the solver");
                }
                self.expr(&f.body);
            }
            DeclKind::Ext(x) => self.aura(x),
        }
    }

    fn aura(&mut self, x: &AuraDecl) {
        match x {
            AuraDecl::Theme(_) | AuraDecl::Breakpoints(_) | AuraDecl::Compose(_) => {}
            AuraDecl::Signal(s) | AuraDecl::Derive(s) => {
                self.ty(&s.ty);
                self.expr(&s.body);
            }
            AuraDecl::Telemetry(t) => {
                let why = "it belongs to the capability model";
                self.found(t.name.span, "a `telemetry` declaration", why);
            }
            AuraDecl::Extern(x) => {
                let why = "it needs a host wrapper";
                self.found(x.name.span, "an extern component", why);
                self.props(&x.props);
            }
            AuraDecl::Fsm(f) => {
                f.events
                    .iter()
                    .filter_map(|e| e.payload.as_ref())
                    .for_each(|t| self.ty(t));
                for c in f.context.iter().flatten() {
                    self.ty(&c.ty);
                    self.expr(&c.init);
                }
                for t in &f.transitions {
                    t.guard.iter().for_each(|g| self.expr(g));
                    for a in &t.actions {
                        if let ActionKind::Set { value, .. } = &a.kind {
                            self.expr(value);
                        }
                    }
                }
            }
            AuraDecl::Component(c) => self.component(c),
        }
    }

    fn component(&mut self, c: &Component) {
        if c.export {
            let why = "it needs a host wrapper with guards";
            self.found(c.name.span, "an `export`", why);
        }
        self.props(&c.props);
        for s in &c.state {
            match &s.kind {
                StateKind::Signal(s) | StateKind::Derive(s) => {
                    self.ty(&s.ty);
                    self.expr(&s.body);
                }
                StateKind::Machine { .. } => {}
                StateKind::Enter { body, .. } => self.expr(body),
            }
        }
        if let Some(l) = &c.lifecycle {
            self.expr(&l.mount);
            self.expr(&l.unmount);
        }
        if let Some(d) = &c.degradation {
            let why = "it needs guards";
            self.found(d.span, "a `degradation` block", why);
        }
        c.renders.iter().for_each(|r| self.node(&r.node));
    }

    fn props(&mut self, props: &[Prop]) {
        for p in props {
            let (PropKind::Value { ty, .. } | PropKind::Signal { ty, .. }) = &p.kind;
            self.ty(ty);
            if let PropKind::Value { tag: Some(_), .. } = &p.kind {
                self.found(p.span, "a `tagged` prop", SOLVER);
            }
        }
    }

    fn node(&mut self, n: &VNode) {
        let VNode::Node(e) = n else { return };
        for a in &e.attrs {
            if let AttrValue::Expr(x) = &a.value {
                self.expr(x);
            }
        }
        self.children(&e.children);
    }

    fn children(&mut self, cs: &[Child]) {
        for c in cs {
            match &c.kind {
                ChildKind::Node(n) => self.node(n),
                ChildKind::Text(_) => {}
                ChildKind::Interp(e) => self.expr(e),
                ChildKind::If { cond, then, els } => {
                    self.expr(cond);
                    self.children(then);
                    els.iter().for_each(|e| self.children(e));
                }
                ChildKind::Match { scrut, arms } => {
                    self.expr(scrut);
                    arms.iter().for_each(|a| self.children(&a.body));
                }
                ChildKind::For {
                    list, key, body, ..
                } => {
                    self.expr(list);
                    self.expr(key);
                    self.children(body);
                }
            }
        }
    }

    fn mult(&mut self, m: Option<&MultAnn>) {
        if let Some(m) = m.filter(|m| m.mult != Mult::Many) {
            self.found(m.span, "a multiplicity `0` or `1`", CORE);
        }
    }

    fn params(&mut self, ps: &[Param<Aura>]) {
        for p in ps {
            self.mult(p.mult.as_ref());
            self.ty(&p.ty);
        }
    }

    fn ty(&mut self, t: &Ty) {
        match &t.kind {
            TyKind::Fun { params, ret, .. } => {
                for p in params {
                    self.mult(p.mult.as_ref());
                    self.ty(&p.ty);
                }
                self.ty(ret);
            }
            TyKind::Arrow { arg, mult, ret, .. } => {
                self.mult(Some(mult));
                self.ty(arg);
                self.ty(ret);
            }
            TyKind::Named { name, args } => {
                let n = name.text.as_str();
                if TOKENS.contains(&n) || n == "FileH" {
                    self.found(name.span, &format!("the once-only type `{n}`"), CORE);
                } else if n == "Percentage" || n == "Nat" {
                    self.found(name.span, &format!("the refined type `{n}`"), SOLVER);
                }
                args.iter().for_each(|a| self.ty(a));
            }
            TyKind::Refine { base, .. } => {
                self.found(t.span, "a refinement", SOLVER);
                self.ty(base);
            }
            TyKind::Cap(n) => {
                let why = "it belongs to the capability model";
                self.found(t.span, &format!("`Cap[{}]`", n.text), why);
            }
            TyKind::Hnd { .. } | TyKind::Cont { .. } => self.found(t.span, "this type", HANDLER),
            TyKind::Paren(t) | TyKind::Ref(t) => self.ty(t),
            TyKind::Tuple(ts) => ts.iter().for_each(|t| self.ty(t)),
            TyKind::Record(fs) => fs.iter().for_each(|f| self.ty(&f.ty)),
            TyKind::Base(_) | TyKind::Var(_) | TyKind::Ext(_) => {}
        }
    }

    fn expr(&mut self, e: &Expr) {
        walk(e, &mut |e| match &e.kind {
            ExprKind::Let {
                lhs: LetLhs::Bind { mult, ty, .. },
                ..
            } => {
                self.mult(mult.as_ref());
                ty.iter().for_each(|t| self.ty(t));
            }
            ExprKind::Fn { params, ret, .. } => {
                self.params(params);
                ret.iter().for_each(|t| self.ty(t));
            }
            ExprKind::TyApp { tys, .. } => tys.iter().for_each(|t| self.ty(t)),
            ExprKind::Handle { .. } => self.found(e.span, "`handle`", HANDLER),
            ExprKind::Handler { .. } => self.found(e.span, "a `handler`", HANDLER),
            ExprKind::Resume { .. } => self.found(e.span, "`resume`", HANDLER),
            ExprKind::Unfold { .. } => self.found(e.span, "`unfold`", "it is for the solver"),
            ExprKind::Binary {
                op: op @ (BinOp::Div | BinOp::Mod),
                rhs,
                ..
            } => {
                let literal =
                    matches!(&plain(rhs).kind, ExprKind::Int(n) if n.bytes().any(|b| b != b'0'));
                if !literal {
                    let what = format!("`{}` by something else than a number not 0", op.as_str());
                    self.found(rhs.span, &what, "a divisor is proved not to be 0");
                }
            }
            ExprKind::Do { effect, op, .. }
                if TOKEN_OPS.contains(&(effect.text.as_str(), op.text.as_str())) =>
            {
                let what = format!("`{}.{}`", effect.text, op.text);
                self.found(e.span, &what, "it gives or takes a once-only value");
            }
            ExprKind::Ext(AuraExpr::Emit { .. }) => {
                self.found(e.span, "`emit`", "it belongs to the capability model");
            }
            _ => {}
        });
    }
}
