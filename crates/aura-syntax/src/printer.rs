//! The pretty-printer of AURA: the inverse of the parser up to layout and comments.
//!
//! [`print`] writes a tree in one fixed layout, with VERAI's printer for the phrases of VERAI. It keeps
//! what the grammar lets a program choose, except the commas after the last item of a list; parsing
//! what it writes gives the same tree, spans aside (the fixpoint of S-M0).

use crate::ast::*;
use crate::parser::Front;
use verai_syntax::ast::NoExt;
use verai_syntax::{PrintExt, Printer, on_deep_stack, print_program_with, quote};

type P<'a> = Printer<'a, Front>;

/// Prints a program, without comments.
pub fn print(program: &Program) -> String {
    on_deep_stack(|| print_program_with(program, &Front))
}

impl PrintExt for Front {
    fn print_decl(&self, d: &AuraDecl, p: &mut P<'_>) {
        match d {
            AuraDecl::Theme(t) => {
                words(p, &["theme", &t.name.text]);
                lines(p, &t.tokens, |p, t| {
                    p.token(&t.name.text);
                    colon(p);
                    match &t.value {
                        TokenLit::Color(c) => p.token(&c.value),
                        TokenLit::Length(n) => unit(p, n, "px"),
                        TokenLit::Text { size, bold, .. } => {
                            p.token("text");
                            p.token("(");
                            unit(p, size, "px");
                            comma(p);
                            p.token(if *bold { "bold" } else { "regular" });
                            p.token(")");
                        }
                    }
                });
            }
            AuraDecl::Breakpoints(all) => {
                p.token("breakpoints");
                lines(p, all, |p, b| {
                    p.token(&b.name.text);
                    colon(p);
                    unit(p, &b.bound, "px");
                });
            }
            AuraDecl::Component(c) => component(p, c),
            AuraDecl::Extern(x) => {
                words(p, &["extern", "component", &x.name.text, "from"]);
                p.space();
                p.token(&quote(&x.module.value));
                p.space();
                p.token("{");
                p.indent();
                p.newline();
                props(p, &x.props);
                p.newline();
                a11y(p, &x.a11y);
                close(p);
            }
            AuraDecl::Fsm(f) => fsm(p, f),
            AuraDecl::Compose(c) => {
                words(
                    p,
                    &[
                        "fsm",
                        &c.name.text,
                        "=",
                        &c.left.text,
                        "||",
                        &c.right.text,
                        "sync",
                    ],
                );
                p.space();
                set(p, &c.sync, |p, n| p.token(&n.text));
            }
            AuraDecl::Telemetry(t) => {
                words(p, &["telemetry", &t.name.text]);
                lines(p, &t.events, |p, e| {
                    p.token("event");
                    p.space();
                    p.token(&quote(&e.name.value));
                    p.space();
                    set(p, &e.fields, |p, f| {
                        p.token(&f.name.text);
                        if f.optional {
                            p.token("?");
                        }
                        colon(p);
                        if f.pii {
                            p.token("pii");
                            p.space();
                        }
                        p.ty(&f.ty);
                    });
                });
            }
            AuraDecl::Signal(s) => signal(p, "signal", s),
            AuraDecl::Derive(s) => signal(p, "derive", s),
        }
    }

    fn print_expr(&self, e: &AuraExpr, p: &mut P<'_>) {
        match e {
            AuraExpr::Write { target, rhs, then } => {
                words(p, &[&target.text, ":="]);
                p.space();
                p.expr(rhs);
                if let Some(then) = then {
                    p.token(";");
                    p.newline();
                    p.expr(then);
                }
            }
            AuraExpr::Is { machine, pat } => {
                words(p, &[&machine.text, "is"]);
                p.space();
                spat(p, pat);
            }
            AuraExpr::Read(x) => words(p, &["read", &x.text]),
            AuraExpr::Send {
                machine,
                event,
                arg,
            } => {
                words(p, &["send", &machine.text]);
                p.token(".");
                p.token(&event.text);
                if let Some(a) = arg {
                    p.token("(");
                    p.expr(a);
                    p.token(")");
                }
            }
            AuraExpr::Emit {
                schema,
                event,
                fields,
            } => {
                words(p, &["emit", &schema.text]);
                p.token(".");
                p.token(&quote(&event.value));
                p.space();
                set(p, fields, |p, (n, v)| {
                    words(p, &[&n.text, "="]);
                    p.space();
                    p.expr(v);
                });
            }
            AuraExpr::NodeRef(n) => label(p, n),
            AuraExpr::It => p.token("it"),
        }
    }

    fn print_ty(&self, ty: &NoExt, _: &mut P<'_>) {
        match *ty {}
    }
}

/// Words with a space between them.
fn words(p: &mut P<'_>, all: &[&str]) {
    for (i, w) in all.iter().enumerate() {
        if i > 0 {
            p.space();
        }
        p.token(w);
    }
}

fn colon(p: &mut P<'_>) {
    p.token(":");
    p.space();
}

fn comma(p: &mut P<'_>) {
    p.token(",");
    p.space();
}

fn unit(p: &mut P<'_>, n: &Num, unit: &str) {
    p.token(&format!("{}{unit}", n.digits));
}

fn label(p: &mut P<'_>, n: &Name) {
    p.token("@");
    p.token(&n.text);
}

/// `{`, the items on lines of their own, and `}`.
fn lines<T>(p: &mut P<'_>, items: &[T], mut each: impl FnMut(&mut P<'_>, &T)) {
    p.space();
    p.token("{");
    p.indent();
    for i in items {
        p.newline();
        each(p, i);
    }
    close(p);
}

fn close(p: &mut P<'_>) {
    p.dedent();
    p.newline();
    p.token("}");
}

/// `{ a, b }` on one line.
fn set<T>(p: &mut P<'_>, items: &[T], mut each: impl FnMut(&mut P<'_>, &T)) {
    p.token("{");
    for (i, x) in items.iter().enumerate() {
        if i > 0 {
            p.token(",");
        }
        p.space();
        each(p, x);
    }
    p.space();
    p.token("}");
}

fn signal(p: &mut P<'_>, word: &str, s: &SignalDecl) {
    words(p, &[word, &s.name.text]);
    colon(p);
    p.ty(&s.ty);
    p.space();
    p.token("=");
    p.space();
    p.expr(&s.body);
}

/// An expression after `=>`, on the same line or, when it is laid out on several, one step in.
fn body(p: &mut P<'_>, e: &Expr) {
    p.space();
    p.indent();
    p.expr(e);
    p.dedent();
}

fn component(p: &mut P<'_>, c: &Component) {
    if c.export {
        p.token("export");
        p.space();
    }
    words(p, &["component", &c.name.text]);
    p.space();
    p.token("{");
    p.indent();
    p.newline();
    props(p, &c.props);
    for s in &c.state {
        p.newline();
        match &s.kind {
            StateKind::Signal(s) => signal(p, "signal", s),
            StateKind::Derive(s) => signal(p, "derive", s),
            StateKind::Machine { name, fsm } => {
                words(p, &["machine", &name.text]);
                colon(p);
                p.token(&fsm.text);
            }
            StateKind::Enter {
                machine,
                pat,
                body: e,
            } => {
                words(p, &["on", &machine.text, "enter"]);
                p.space();
                spat(p, pat);
                p.space();
                p.token("=>");
                body(p, e);
            }
        }
    }
    if let Some(l) = &c.lifecycle {
        p.newline();
        words(p, &["mount", "=>"]);
        body(p, &l.mount);
        p.newline();
        p.token("unmount");
        p.space();
        p.token("(");
        p.token(&l.param.text);
        p.token(")");
        p.space();
        p.token("=>");
        body(p, &l.unmount);
    }
    if let Some(b) = &c.a11y {
        p.newline();
        a11y(p, b);
    }
    if let Some(s) = &c.style {
        p.newline();
        p.token("style");
        lines(p, &s.rules, style_rule);
    }
    if let Some(d) = &c.degradation {
        p.newline();
        p.token("degradation");
        lines(p, &d.clauses, |p, d| {
            words(p, &["on", "refinement_failure"]);
            p.token("(");
            p.token(&d.prop.text);
            p.token(")");
            p.space();
            words(p, &["=>", "fallback"]);
            p.space();
            match &d.fallback {
                Fallback::Value(e) => {
                    p.token("value");
                    body(p, e);
                }
                Fallback::Render(v) => {
                    p.token("render");
                    p.indent();
                    p.newline();
                    vnode(p, v);
                    p.dedent();
                }
            }
            p.space();
            p.token(if d.open { "fail_open" } else { "fail_closed" });
        });
    }
    for r in &c.renders {
        p.newline();
        p.token("render");
        if let Some((m, pat)) = &r.when {
            p.space();
            words(p, &["when", &m.text, "in"]);
            p.space();
            spat(p, pat);
        }
        p.space();
        p.token("=>");
        p.indent();
        p.newline();
        vnode(p, &r.node);
        p.dedent();
    }
    close(p);
}

fn props(p: &mut P<'_>, props: &[Prop]) {
    p.token("props");
    p.space();
    if props.is_empty() {
        p.token("{");
        p.space();
        p.token("}");
        return;
    }
    p.token("{");
    p.indent();
    for (i, x) in props.iter().enumerate() {
        if i > 0 {
            p.token(",");
        }
        p.newline();
        match &x.kind {
            PropKind::Value { optional, ty, tag } => {
                p.token(&x.name.text);
                if *optional {
                    p.token("?");
                }
                colon(p);
                p.ty(ty);
                if let Some(t) = tag {
                    p.space();
                    words(
                        p,
                        &[
                            "tagged",
                            match t {
                                Tag::Security => "security",
                                Tag::A11y => "a11y",
                            },
                        ],
                    );
                }
            }
            PropKind::Signal { write, ty } => {
                words(p, &["signal", &x.name.text]);
                colon(p);
                p.token(if *write { "write" } else { "read" });
                p.space();
                p.ty(ty);
            }
        }
    }
    close(p);
}

fn ctx_role(p: &mut P<'_>, r: &CtxRole) {
    p.token(&r.role.text);
    if let Some(w) = &r.within {
        p.space();
        words(p, &["in", &w.text]);
    }
}

fn a11y(p: &mut P<'_>, b: &A11yBlock) {
    let name = |p: &mut P<'_>, n: &Name| p.token(&n.text);
    p.token("a11y");
    lines(p, &b.items, |p, i| match &i.kind {
        A11yKind::Surface(all) => {
            words(p, &["requires", "surface", "in"]);
            p.space();
            set(p, all, name);
        }
        A11yKind::Context(all) => {
            words(p, &["requires", "context", "in"]);
            p.space();
            set(p, all, ctx_role);
        }
        A11yKind::Heading(n) => words(p, &["requires", "heading", ">=", &n.digits]),
        A11yKind::Roots(all) => {
            words(p, &["provides", "roots"]);
            p.space();
            set(p, all, name);
        }
        A11yKind::Headings {
            levels,
            passthrough,
        } => {
            words(p, &["provides", "headings"]);
            p.space();
            set(p, levels, |p, n| p.token(&n.digits));
            if *passthrough {
                p.space();
                p.token("passthrough");
            }
        }
        A11yKind::Interactive => words(p, &["provides", "interactive"]),
        A11yKind::Tabstop => words(p, &["provides", "tabstop"]),
        A11yKind::Slot(fields) => {
            p.token("slot");
            lines(p, fields, |p, f| {
                let word = |p: &mut P<'_>, a: &str, b: &str| {
                    p.token(a);
                    colon(p);
                    p.token(b);
                };
                match &f.kind {
                    SlotKind::Surface(None) => word(p, "surface", "inherit"),
                    SlotKind::Surface(Some(all)) => {
                        p.token("surface");
                        colon(p);
                        set(p, all, name);
                    }
                    SlotKind::Context(None) => word(p, "context", "inherit"),
                    SlotKind::Context(Some(r)) => {
                        p.token("context");
                        colon(p);
                        ctx_role(p, r);
                    }
                    SlotKind::Within(true) => word(p, "within", "presentational"),
                    SlotKind::Within(false) => word(p, "within", "inherit"),
                    SlotKind::Hidden => p.token("hidden"),
                    SlotKind::Root => p.token("root"),
                    SlotKind::NeedsItem => word(p, "needs", "item"),
                    SlotKind::NeedsTabstop => word(p, "needs", "tabstop"),
                }
            });
        }
    });
}

fn style_rule(p: &mut P<'_>, r: &StyleRule) {
    match &r.kind {
        StyleKind::Extern(class) => {
            words(p, &["extern", "style"]);
            p.space();
            label(p, &r.label);
            p.space();
            p.token(&quote(&class.value));
        }
        StyleKind::Rule { props, variants } => {
            label(p, &r.label);
            p.space();
            p.token("{");
            style_props(p, props);
            if variants.is_empty() {
                p.space();
                p.token("}");
                return;
            }
            p.indent();
            for v in variants {
                p.newline();
                words(p, &["on", &v.name.text, "{"]);
                style_props(p, &v.props);
                p.space();
                p.token("}");
            }
            close(p);
        }
    }
}

fn style_props(p: &mut P<'_>, props: &[StyleProp]) {
    for x in props {
        p.space();
        p.token(x.name.as_str());
        p.token(":");
        for v in &x.values {
            p.space();
            p.token(&v.text);
        }
    }
}

fn spat(p: &mut P<'_>, s: &SPat) {
    match &s.kind {
        SPatKind::State(n) => p.token(&n.text),
        SPatKind::Any => p.token("_"),
        SPatKind::Pair(a, b) => {
            p.token("(");
            spat(p, a);
            comma(p);
            spat(p, b);
            p.token(")");
        }
    }
}

fn vnode(p: &mut P<'_>, v: &VNode) {
    let e = match v {
        VNode::Slot(_) => {
            p.token("<");
            p.token("slot");
            p.token("/>");
            return;
        }
        VNode::Node(e) => e,
    };
    p.token("<");
    p.token(&e.tag.text);
    if let Some(n) = &e.label {
        p.space();
        label(p, n);
    }
    for a in &e.attrs {
        p.space();
        match &a.value {
            AttrValue::Signal(x) => words(p, &["signal", &a.name.text, "=", &x.text]),
            AttrValue::Str(s) => {
                p.token(&a.name.text);
                p.token("=");
                p.token(&quote(&s.value));
            }
            AttrValue::Expr(x) => {
                p.token(&a.name.text);
                p.token("=");
                braces(p, x);
            }
        }
    }
    if e.closed {
        p.token("/>");
        return;
    }
    p.token(">");
    if let [
        Child {
            kind: k @ (ChildKind::Text(_) | ChildKind::Interp(_)),
            ..
        },
    ] = e.children.as_slice()
    {
        child(p, k);
    } else if !e.children.is_empty() {
        children(p, &e.children);
    }
    p.token("</");
    p.token(&e.tag.text);
    p.token(">");
}

fn braces(p: &mut P<'_>, e: &Expr) {
    p.token("{");
    p.indent();
    p.expr(e);
    p.dedent();
    p.token("}");
}

/// The children, each on a line of its own, and the start of the line that follows them.
fn children(p: &mut P<'_>, all: &[Child]) {
    p.indent();
    for c in all {
        p.newline();
        child(p, &c.kind);
    }
    p.dedent();
    p.newline();
}

fn block(p: &mut P<'_>, all: &[Child]) {
    p.space();
    p.token("{");
    children(p, all);
    p.token("}");
}

fn child(p: &mut P<'_>, c: &ChildKind) {
    match c {
        ChildKind::Node(v) => vnode(p, v),
        ChildKind::Text(s) => p.token(&quote(s)),
        ChildKind::Interp(e) => braces(p, e),
        ChildKind::If { cond, then, els } => {
            p.token("if");
            body(p, cond);
            block(p, then);
            if let Some(els) = els {
                p.space();
                p.token("else");
                block(p, els);
            }
        }
        ChildKind::Match { scrut, arms } => {
            p.token("match");
            body(p, scrut);
            lines(p, arms, |p, a| {
                p.token("|");
                p.space();
                p.pat(&a.pat);
                p.space();
                p.token("=>");
                block(p, &a.body);
            });
        }
        ChildKind::For {
            var,
            list,
            key,
            body: kids,
        } => {
            words(p, &["for", &var.text, "in"]);
            body(p, list);
            p.space();
            p.token("key");
            body(p, key);
            block(p, kids);
        }
    }
}

fn fsm(p: &mut P<'_>, f: &FsmDecl) {
    words(p, &["fsm", &f.name.text, "{"]);
    p.indent();
    p.newline();
    p.token("states");
    p.space();
    set(p, &f.states, |p, n| p.token(&n.text));
    p.newline();
    p.token("events");
    p.space();
    set(p, &f.events, |p, e| {
        p.token(&e.name.text);
        if let Some(t) = &e.payload {
            p.token("(");
            p.ty(t);
            p.token(")");
        }
    });
    if let Some(ctx) = &f.context {
        p.newline();
        p.token("context");
        p.space();
        set(p, ctx, |p, c| {
            p.token(&c.name.text);
            colon(p);
            p.ty(&c.ty);
            p.space();
            p.token("=");
            p.space();
            p.expr(&c.init);
        });
    }
    if let Some(c) = &f.clock {
        p.newline();
        words(p, &["clock", &c.text]);
    }
    p.newline();
    p.token("transitions");
    lines(p, &f.transitions, transition);
    if !f.invariants.is_empty() {
        p.newline();
        p.token("invariants");
        p.space();
        p.token("{");
        for (i, x) in f.invariants.iter().enumerate() {
            if i > 0 {
                p.token(";");
            }
            p.space();
            p.token(&x.state.text);
            colon(p);
            words(p, &[&x.clock.text, "<="]);
            p.space();
            unit(p, &x.bound, "ms");
        }
        p.space();
        p.token("}");
    }
    close(p);
}

fn transition(p: &mut P<'_>, t: &Transition) {
    p.token(&t.from.text);
    p.space();
    p.token("-");
    match &t.trigger {
        Trigger::Event { name, binder } => {
            p.token(&name.text);
            if let Some(x) = binder {
                p.token("(");
                p.token(&x.text);
                p.token(")");
            }
        }
        Trigger::After(n) => {
            p.token("after");
            p.token("(");
            unit(p, n, "ms");
            p.token(")");
        }
    }
    p.token("->");
    p.space();
    p.token(&t.to.text);
    if let Some(g) = &t.guard {
        p.space();
        p.token("when");
        body(p, g);
    }
    if t.actions.is_empty() {
        return;
    }
    p.space();
    p.token("{");
    p.indent();
    for (i, a) in t.actions.iter().enumerate() {
        if i > 0 {
            p.token(";");
        }
        p.space();
        match &a.kind {
            ActionKind::Reset(c) => words(p, &["reset", &c.text]),
            ActionKind::Set { field, value } => {
                words(p, &["set", &field.text, "="]);
                p.space();
                p.expr(value);
            }
        }
    }
    p.dedent();
    p.space();
    p.token("}");
}
