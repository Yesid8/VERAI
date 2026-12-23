//! Components, module signals and machines: which expressions they hold, and what each must be.

use crate::env::{Mode, PropInfo, Signal, handler_row, unknown};
use crate::expr::{Checker, Entry};
use crate::types::{Row, Type};
use crate::{RegionKind, UiCode};
use aura_syntax::Diag;
use aura_syntax::ast::*;
use verai_syntax::{Code, Span};

/// Checks every declaration that holds an expression.
pub(crate) fn program<'a>(c: &mut Checker<'a>, program: &'a Program) {
    for d in &program.decls {
        match &d.kind {
            DeclKind::Def(d) => c.def(d),
            DeclKind::Ext(AuraDecl::Signal(s)) => signal(c, s, RegionKind::Signal),
            DeclKind::Ext(AuraDecl::Derive(s)) => signal(c, s, RegionKind::Derive),
            DeclKind::Ext(AuraDecl::Fsm(f)) => machine(c, f),
            DeclKind::Ext(AuraDecl::Component(x)) => component(c, x),
            _ => {}
        }
    }
}

/// The first value of a signal is computed at the empty row (B.3); a derived signal is judged by
/// UI-403.
fn signal<'a>(c: &mut Checker<'a>, s: &'a SignalDecl, kind: RegionKind) {
    let ty = c.written(&s.ty);
    let empty = Row::default();
    let allowed = (kind == RegionKind::Signal).then_some(&empty);
    c.region(kind, Some(&s.name), s.body.span, Vec::new(), allowed, |c| {
        c.check(&s.body, &ty);
    });
}

fn machine<'a>(c: &mut Checker<'a>, f: &'a FsmDecl) {
    let Some(m) = c.env.machines.get(&f.name.text).cloned() else {
        return;
    };
    let name = f.name.text.as_str();
    let field = |c: &mut Checker<'a>, n: &Name| match m.context.iter().find(|(x, _)| *x == n.text) {
        Some((_, t)) => t.clone(),
        None => {
            let known = m.context.iter().map(|(n, _)| n.as_str());
            let what = format!("context field of `{name}`");
            c.diags.push(unknown(UiCode::Ui603, &what, n, known));
            Type::Unknown
        }
    };
    let state = |c: &mut Checker<'a>, n: &Name| {
        if !f.states.iter().any(|s| s.text == n.text) {
            let known = f.states.iter().map(|s| s.text.as_str());
            let what = format!("state of `{name}`");
            c.diags.push(unknown(UiCode::Ui603, &what, n, known));
        }
    };
    let clock = |c: &mut Checker<'a>, n: &Name| {
        // Without a declared clock the machine is ill-formed, which is UI-612 (4.4).
        if let Some(clock) = f.clock.as_ref().filter(|x| x.text != n.text) {
            let known = std::iter::once(clock.text.as_str());
            let what = format!("clock of `{name}`");
            c.diags.push(unknown(UiCode::Ui603, &what, n, known));
        }
    };
    for x in f.context.iter().flatten() {
        let ty = field(c, &x.name);
        let empty = Row::default();
        let kind = RegionKind::Context;
        c.region(
            kind,
            Some(&x.name),
            x.init.span,
            Vec::new(),
            Some(&empty),
            |c| {
                c.check(&x.init, &ty);
            },
        );
    }
    let fields: Vec<(&'a str, Type)> = f
        .context
        .iter()
        .flatten()
        .zip(&m.context)
        .map(|(x, (_, t))| (x.name.text.as_str(), t.clone()))
        .collect();
    for t in &f.transitions {
        state(c, &t.from);
        state(c, &t.to);
        let mut scope = fields.clone();
        if let Trigger::Event { name: e, binder } = &t.trigger {
            let payload = c.event(name, e);
            match (payload, binder) {
                (Some(Some(ty)), Some(b)) => scope.push((&b.text, ty)),
                (Some(Some(ty)), None) => {
                    let msg = format!("the event `{}` carries a value of type {ty}", e.text);
                    let d = Diag::new(Code::E204, e.span, msg);
                    c.diags
                        .push(d.with_note(None, format!("write `{}(v)`", e.text)));
                }
                (Some(None), Some(b)) => {
                    let msg = format!("the event `{}` carries no value", e.text);
                    c.error(Code::E204, b.span, msg);
                }
                (None, Some(b)) => scope.push((&b.text, Type::Unknown)),
                _ => {}
            }
        }
        if let Some(g) = &t.guard {
            c.region(RegionKind::Guard, None, g.span, scope.clone(), None, |c| {
                let ty = c.infer(g);
                if !c.store.attempt(|s| s.below(&ty, &Type::Bool)) {
                    let ty = c.store.resolve(&ty);
                    let msg = format!("a guard is a Bool, and this one is {ty}");
                    c.error(UiCode::Ui604, g.span, msg);
                }
            });
        }
        for a in &t.actions {
            match &a.kind {
                ActionKind::Reset(n) => clock(c, n),
                ActionKind::Set { field: n, value } => {
                    let ty = field(c, n);
                    let kind = RegionKind::Action;
                    c.region(kind, Some(n), value.span, scope.clone(), None, |c| {
                        c.check(value, &ty);
                    });
                }
            }
        }
    }
    for i in &f.invariants {
        state(c, &i.state);
        clock(c, &i.clock);
    }
}

/// The type of a prop inside its component: an optional prop is an `Option` (B.3).
fn prop_type(p: &PropInfo) -> Type {
    if p.optional {
        Type::Data("Option".into(), vec![p.ty.clone()])
    } else {
        p.ty.clone()
    }
}

fn component<'a>(c: &mut Checker<'a>, x: &'a Component) {
    let ours = |c: &Checker<'a>| {
        let decl = c.env.components.get(&x.name.text)?;
        decl.decl
            .is_some_and(|d| std::ptr::eq(d, x))
            .then(|| decl.props.clone())
    };
    let Some(props) = ours(c) else {
        return;
    };
    let mut names: Vec<&'a Name> = Vec::new();
    let mut enter = |c: &mut Checker<'a>, n: &'a Name, e: Entry| {
        if let Some(first) = names.iter().find(|x| x.text == n.text) {
            let msg = format!("the name `{}` is declared twice in this component", n.text);
            let d = Diag::new(Code::E203, n.span, msg);
            c.diags
                .push(d.with_note(Some(first.span), "declared here first"));
            return;
        }
        names.push(n);
        c.component.push((n.text.clone(), e));
    };
    for (p, info) in x.props.iter().zip(&props) {
        let entry = match info.signal {
            Some(mode) => Entry::Signal(Signal {
                ty: info.ty.clone(),
                mode,
                span: p.name.span,
            }),
            None => Entry::Prop(prop_type(info)),
        };
        enter(c, &p.name, entry);
    }
    for s in &x.state {
        match &s.kind {
            StateKind::Signal(d) | StateKind::Derive(d) => {
                let mode = if matches!(s.kind, StateKind::Signal(_)) {
                    Mode::Plain
                } else {
                    Mode::Derived
                };
                // The type is read again, and its errors reported, with the body.
                let errors = c.diags.len();
                let ty = c.written(&d.ty);
                c.diags.truncate(errors);
                let span = d.name.span;
                enter(c, &d.name, Entry::Signal(Signal { ty, mode, span }));
            }
            StateKind::Machine { name, fsm } => {
                if !c.env.machines.contains_key(&fsm.text) {
                    let known = c.env.machines.keys().map(String::as_str);
                    let d = unknown(Code::E202, "machine", fsm, known);
                    c.diags.push(d);
                }
                enter(c, name, Entry::Machine(fsm.text.clone()));
            }
            StateKind::Enter { .. } => {}
        }
    }
    c.owner = Some(&x.name.text);
    x.renders.iter().for_each(|r| labels(&r.node, c));
    for s in &x.state {
        match &s.kind {
            StateKind::Signal(s) => signal(c, s, RegionKind::Signal),
            StateKind::Derive(s) => signal(c, s, RegionKind::Derive),
            StateKind::Machine { .. } => {}
            StateKind::Enter { machine, pat, body } => {
                if let Some(m) = c.machine(machine) {
                    c.state(&m, pat);
                }
                effectful(c, RegionKind::Enter, body, Vec::new(), &Type::Unit);
            }
        }
    }
    if let Some(l) = &x.lifecycle {
        let mut held = Type::Unknown;
        let h = handler_row();
        let kind = RegionKind::Mount;
        c.region(kind, None, l.mount.span, Vec::new(), Some(&h), |c| {
            let t = c.mount(&l.mount);
            held = c.store.resolve(&t);
        });
        let scope = vec![(l.param.text.as_str(), held)];
        effectful(c, RegionKind::Unmount, &l.unmount, scope, &Type::Unit);
    }
    for r in &x.renders {
        if let Some((m, p)) = &r.when
            && let Some(m) = c.machine(m)
        {
            c.state(&m, p);
        }
        c.region(RegionKind::Render, None, r.span, Vec::new(), None, |c| {
            node(c, &r.node);
        });
    }
    c.owner = None;
    c.component.clear();
    c.labels.clear();
}

/// An expression that runs at the handler row H.
fn effectful<'a>(
    c: &mut Checker<'a>,
    kind: RegionKind,
    e: &'a Expr,
    scope: Vec<(&'a str, Type)>,
    ty: &Type,
) {
    let h = handler_row();
    c.region(kind, None, e.span, scope, Some(&h), |c| c.check(e, ty));
}

fn labels<'a>(n: &'a VNode, c: &mut Checker<'a>) {
    let VNode::Node(e) = n else { return };
    c.labels.extend(e.label.as_ref().map(|n| n.text.as_str()));
    each_node(&e.children, &mut |n| labels(n, c));
}

/// Calls `f` on the nodes among these children, on every branch.
fn each_node<'a>(cs: &'a [Child], f: &mut dyn FnMut(&'a VNode)) {
    for c in cs {
        match &c.kind {
            ChildKind::Node(n) => f(n),
            ChildKind::Text(_) | ChildKind::Interp(_) => {}
            ChildKind::If { then, els, .. } => {
                each_node(then, f);
                els.iter().for_each(|e| each_node(e, f));
            }
            ChildKind::Match { arms, .. } => arms.iter().for_each(|a| each_node(&a.body, f)),
            ChildKind::For { body, .. } => each_node(body, f),
        }
    }
}

fn node<'a>(c: &mut Checker<'a>, n: &'a VNode) {
    let VNode::Node(e) = n else { return };
    if e.is_call() {
        call(c, e);
    } else {
        for (i, a) in e.attrs.iter().enumerate() {
            if e.attrs[..i].iter().any(|x| x.name.text == a.name.text) {
                let msg = format!("the attribute `{}` is given twice", a.name.text);
                c.error(Code::E204, a.name.span, msg);
            }
            attribute(c, e, a);
        }
    }
    children(c, &e.children);
}

/// The payload of an event attribute (2.6).
pub(crate) fn payload(name: &str) -> Option<Type> {
    match name {
        "onClick" | "onFocus" | "onBlur" | "onSubmit" => Some(Type::Unit),
        "onInput" | "onKeyDown" => Some(Type::Str),
        "onToggle" => Some(Type::Bool),
        _ => None,
    }
}

fn attribute<'a>(c: &mut Checker<'a>, e: &'a Element, a: &'a Attr) {
    let name = a.name.text.as_str();
    let want = match name {
        "href" | "src" => Some(Type::named("Url")),
        "value" => Some(Type::Str),
        "checked" => Some(Type::Bool),
        _ => None,
    };
    match (&a.value, payload(name), want) {
        (AttrValue::Signal(n), ..) => {
            let msg = format!("`{}` is an element and has no signal prop", e.tag.text);
            c.error(Code::E204, n.span, msg);
        }
        (AttrValue::Expr(x), Some(p), _) => c.handler(&a.name, x, &p),
        (AttrValue::Str(s), Some(_), _) => {
            let msg = format!("the value of `{name}` is a function and not a text");
            c.error(Code::E401, s.span, msg);
        }
        (AttrValue::Expr(x), None, Some(t)) => c.check(x, &t),
        (AttrValue::Expr(x), None, None) if name.starts_with("on") => {
            // An event that 2.6 does not have is UI-105; the expression is read for its errors.
            let h = handler_row();
            let kind = RegionKind::Handler;
            c.region(kind, Some(&a.name), x.span, Vec::new(), Some(&h), |c| {
                c.read(x);
            });
        }
        (AttrValue::Expr(x), None, None) => c.attribute(x),
        (AttrValue::Str(s), None, Some(t)) => {
            if t.is("Url") {
                c.diags
                    .extend(crate::literal::check("Url", &s.value, s.span));
            } else if t == Type::Bool {
                c.error(Code::E401, s.span, format!("`{name}` takes a Bool"));
            }
        }
        (AttrValue::Str(_), None, None) => {}
    }
}

/// A component call: each argument against its prop.
fn call<'a>(c: &mut Checker<'a>, e: &'a Element) {
    let Some(decl) = c.env.components.get(&e.tag.text) else {
        let known = c.env.components.keys().map(String::as_str);
        let d = unknown(Code::E202, "component", &e.tag, known);
        c.diags.push(d);
        for a in &e.attrs {
            if let AttrValue::Expr(x) = &a.value {
                c.read(x);
            }
        }
        return;
    };
    let props = decl.props.clone();
    for (i, a) in e.attrs.iter().enumerate() {
        if e.attrs[..i].iter().any(|x| x.name.text == a.name.text) {
            let msg = format!("the prop `{}` is given twice", a.name.text);
            c.error(Code::E204, a.name.span, msg);
        }
        let Some(p) = props.iter().find(|p| p.name == a.name.text) else {
            let known = props.iter().map(|p| p.name.as_str());
            let d = unknown(
                Code::E204,
                &format!("prop of {}", e.tag.text),
                &a.name,
                known,
            );
            c.diags.push(d);
            if let AttrValue::Expr(x) = &a.value {
                c.read(x);
            }
            continue;
        };
        match (&a.value, p.signal) {
            (AttrValue::Signal(n), Some(mode)) => c.bind_signal(n, &p.name, &p.ty, mode),
            (AttrValue::Signal(n), None) => {
                let msg = format!("`{}` is an ordinary prop: write `{0}={{..}}`", p.name);
                c.error(Code::E401, n.span, msg);
            }
            (_, Some(_)) => {
                let msg = format!("`{}` is a signal prop: write `signal {0} = x`", p.name);
                c.error(Code::E401, a.span, msg);
                if let AttrValue::Expr(x) = &a.value {
                    c.read(x);
                }
            }
            (AttrValue::Str(s), None) => literal(c, s, p),
            (AttrValue::Expr(x), None) => argument(c, x, p),
        }
    }
    for p in &props {
        if !p.optional && !e.attrs.iter().any(|a| a.name.text == p.name) {
            let msg = format!("the prop `{}` of {} is missing", p.name, e.tag.text);
            c.error(Code::E204, e.tag.span, msg);
        }
    }
}

fn literal(c: &mut Checker<'_>, s: &Str, p: &PropInfo) {
    let want = prop_type(p);
    if want.is("NonEmptyStr") || want.is("Url") {
        let name = if want.is("Url") { "Url" } else { "NonEmptyStr" };
        c.diags
            .extend(crate::literal::check(name, &s.value, s.span));
    } else if p.optional && (p.ty == Type::Str || p.ty.is("NonEmptyStr") || p.ty.is("Url")) {
        let msg = format!("`{}` is optional, so its value is an Option", p.name);
        let d = Diag::new(Code::E401, s.span, msg);
        c.diags
            .push(d.with_note(None, format!("write `{}={{Some({:?})}}`", p.name, s.value)));
    } else {
        guarded(c, s.span, &Type::Str, &want, &p.name);
    }
}

/// An argument. One that has only the base type of its prop needs a guard, which is Stage E's (H.1.1).
fn argument<'a>(c: &mut Checker<'a>, e: &'a Expr, p: &PropInfo) {
    let want = prop_type(p);
    let errors = c.diags.len();
    c.check(e, &want);
    let mismatch = |d: &Diag| d.code() == Code::E401.into();
    if c.diags.len() == errors || !c.diags[errors..].iter().all(mismatch) {
        return;
    }
    // Nothing but the type is wrong: it is read again without the prop.
    let found = c.diags.split_off(errors);
    let (uses, regions) = (c.uses.len(), c.regions.len());
    let ty = c.infer(e);
    c.uses.truncate(uses);
    c.regions.truncate(regions);
    let clean = c.diags.len() == errors;
    c.diags.truncate(errors);
    if clean && c.is_base_of(&ty, &want) {
        c.diags.push(needs_guard(e.span, &p.name, &want));
    } else {
        c.diags.extend(found);
    }
}

fn guarded(c: &mut Checker<'_>, at: Span, found: &Type, want: &Type, prop: &str) {
    if c.store.attempt(|s| s.below(found, want)) {
        return;
    }
    if c.is_base_of(found, want) {
        c.diags.push(needs_guard(at, prop, want));
    } else {
        c.expect(at, "this", found, want);
    }
}

fn needs_guard(at: Span, prop: &str, want: &Type) -> Diag {
    let msg = format!("`{prop}` has the type {want}, and this value would need a guard at runtime");
    Diag::new(UiCode::Ui190, at, msg).with_note(
        None,
        "at Stage S the argument is a literal, or already has the type of the prop (H.1.1)",
    )
}

fn children<'a>(c: &mut Checker<'a>, cs: &'a [Child]) {
    for x in cs {
        match &x.kind {
            ChildKind::Node(n) => node(c, n),
            ChildKind::Text(_) => {}
            ChildKind::Interp(e) => c.text(e),
            ChildKind::If { cond, then, els } => {
                c.check(cond, &Type::Bool);
                children(c, then);
                els.iter().for_each(|e| children(c, e));
            }
            ChildKind::Match { scrut, arms } => {
                let t = c.infer(scrut);
                let pats = arms.iter().map(|a| &a.pat).collect();
                c.arms(&t, scrut.span, pats, |c, i| children(c, &arms[i].body));
            }
            ChildKind::For {
                var,
                list,
                key,
                body,
            } => {
                let item = c.store.fresh();
                c.check_list(list, &item);
                c.with(&var.text, item, |c| {
                    c.region(RegionKind::Key, None, key.span, Vec::new(), None, |c| {
                        c.key(key)
                    });
                    if let Some(r) = c.regions.last()
                        && let Some(p) = r.effects.first()
                    {
                        let msg = format!("a key is pure, and {} has an effect", p.what);
                        c.error(UiCode::Ui102, key.span, msg);
                    }
                    children(c, body);
                });
            }
        }
    }
}
