//! What a component does with its machines: coverage (4.2), and the two things that a clause can hide.

use crate::declared::decide;
use crate::list;
use crate::model::{Answer, Model, State};
use aura_precheck::Checked;
use aura_syntax::ast::*;
use aura_syntax::visit::{children, walk};
use aura_syntax::{Diag, UiCode};
use std::collections::{BTreeMap, BTreeSet};
use verai_syntax::Span;

/// The operations that move the focus (UI-617).
const FOCUS: [&str; 4] = ["focus", "restoreFocus", "focusItem", "trapFocus"];

/// A machine instance of a component.
struct Instance<'c, 'a> {
    name: &'a Name,
    model: &'c Model<'a>,
}

/// Checks the clauses, the state tests and the reactions of a component.
pub fn check<'a>(
    c: &'a Component,
    program: &'a Program,
    checked: &Checked<'a>,
    models: &BTreeMap<&'a str, Model<'a>>,
) -> Vec<Diag> {
    let mut out = Vec::new();
    let clauses = || c.renders.iter().filter_map(|r| r.when.as_ref());
    if let Some((first, _)) = clauses().next() {
        for (m, _) in clauses().filter(|(m, _)| m.text != first.text) {
            let msg = format!(
                "this clause tests `{}`, and the clauses before it test `{}`",
                m.text, first.text
            );
            out.push(Diag::new(UiCode::Ui602, m.span, msg).with_note(
                None,
                "every `when` of a component tests the same machine; the others are tested inside with \
                 `m is S` (4.2)",
            ));
        }
    }
    let tests = tests(c);
    let controls = Controls::new(program);
    for s in &c.state {
        let StateKind::Machine { name, fsm } = &s.kind else {
            continue;
        };
        let Some(model) = models.get(fsm.text.as_str()) else {
            continue;
        };
        let m = Instance { name, model };
        let ours: Vec<&(&'a Name, &'a SPat, Place)> =
            tests.iter().filter(|(n, ..)| n.text == name.text).collect();
        // A pattern with an unknown state has its own diagnostic (UI-603).
        if !ours.iter().all(|(_, p, _)| model.knows(p)) {
            continue;
        }
        m.dead_patterns(&ours, &mut out);
        m.coverage(c, &mut out);
        m.alike(&ours, &mut out);
        m.dropped(c, &mut out);
        m.focus(c, checked, &controls, &mut out);
    }
    out
}

/// Where a state pattern is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Clause,
    Test,
    Reaction,
}

/// Every state pattern of a component, with its machine.
fn tests(c: &Component) -> Vec<(&Name, &SPat, Place)> {
    let mut out: Vec<(&Name, &SPat, Place)> = Vec::new();
    for s in &c.state {
        if let StateKind::Enter { machine, pat, .. } = &s.kind {
            out.push((machine, pat, Place::Reaction));
        }
    }
    let when = c.renders.iter().filter_map(|r| r.when.as_ref());
    out.extend(when.map(|(m, p)| (m, p, Place::Clause)));
    each_expr(c, &mut |e| {
        walk(e, &mut |e| {
            if let ExprKind::Ext(AuraExpr::Is { machine, pat }) = &e.kind {
                out.push((machine, pat, Place::Test));
            }
        });
    });
    out
}

/// Calls `f` on every expression of a component that is not inside another.
fn each_expr<'a>(c: &'a Component, f: &mut dyn FnMut(&'a Expr)) {
    for s in &c.state {
        match &s.kind {
            StateKind::Signal(s) | StateKind::Derive(s) => f(&s.body),
            StateKind::Machine { .. } => {}
            StateKind::Enter { body, .. } => f(body),
        }
    }
    if let Some(l) = &c.lifecycle {
        f(&l.mount);
        f(&l.unmount);
    }
    c.renders.iter().for_each(|r| node_exprs(&r.node, f));
}

fn node_exprs<'a>(n: &'a VNode, f: &mut dyn FnMut(&'a Expr)) {
    let VNode::Node(e) = n else { return };
    for a in &e.attrs {
        if let AttrValue::Expr(x) = &a.value {
            f(x);
        }
    }
    child_exprs(&e.children, f);
}

fn child_exprs<'a>(cs: &'a [Child], f: &mut dyn FnMut(&'a Expr)) {
    for c in cs {
        match &c.kind {
            ChildKind::Node(n) => node_exprs(n, f),
            ChildKind::Text(_) => {}
            ChildKind::Interp(e) => f(e),
            ChildKind::If { cond, then, els } => {
                f(cond);
                child_exprs(then, f);
                els.iter().for_each(|e| child_exprs(e, f));
            }
            ChildKind::Match { scrut, arms } => {
                f(scrut);
                arms.iter().for_each(|a| child_exprs(&a.body, f));
            }
            ChildKind::For {
                list, key, body, ..
            } => {
                f(list);
                f(key);
                child_exprs(body, f);
            }
        }
    }
}

impl<'a> Instance<'_, 'a> {
    fn show(&self, states: impl IntoIterator<Item = State>) -> String {
        let all: Vec<String> = states.into_iter().map(|s| self.model.show(&s)).collect();
        list(&all)
    }

    /// UI-601: a pattern that no reachable state matches.
    fn dead_patterns(&self, tests: &[&(&'a Name, &'a SPat, Place)], out: &mut Vec<Diag>) {
        let mut dead = None;
        for (_, p, place) in tests {
            if self.model.reached.iter().any(|s| self.model.matches(p, s)) {
                continue;
            }
            let dead = dead.get_or_insert_with(|| self.model.dead());
            let matched = dead.iter().filter(|s| self.model.matches(p, s)).cloned();
            let what = match place {
                Place::Clause => "this clause is never rendered",
                Place::Test => "this test is never true",
                Place::Reaction => "this reaction never runs",
            };
            let msg = format!(
                "{what}: `{}` is never in {}",
                self.name.text,
                self.show(matched)
            );
            out.push(Diag::new(UiCode::Ui601, p.span, msg));
        }
    }

    /// The clause that is rendered in a state, or every clause that may be when others decide.
    fn clauses<'c>(&self, c: &'c Component, s: &State) -> Vec<&'c RenderClause> {
        let mut out = Vec::new();
        for r in &c.renders {
            match &r.when {
                Some((m, p)) if m.text == self.name.text => {
                    if self.model.matches(p, s) {
                        out.push(r);
                        return out;
                    }
                }
                Some(_) => out.push(r),
                None => {
                    out.push(r);
                    return out;
                }
            }
        }
        out
    }

    /// UI-602: every reachable state has a rendering.
    fn coverage(&self, c: &Component, out: &mut Vec<Diag>) {
        let first = c.renders.iter().find_map(|r| r.when.as_ref());
        if first.is_none_or(|(m, _)| m.text != self.name.text) {
            return;
        }
        let states = self.model.reached.iter();
        let bare: Vec<State> = states
            .filter(|s| self.clauses(c, s).is_empty())
            .cloned()
            .collect();
        if bare.is_empty() {
            return;
        }
        let (n, shown) = (bare.len(), self.show(bare));
        let what = if n == 1 { "this state" } else { "these states" };
        let msg = format!(
            "`{}` has no `render` clause for {what} of `{}`: {shown}",
            c.name.text, self.name.text
        );
        out.push(Diag::new(UiCode::Ui602, c.name.span, msg));
    }

    /// UI-615: reachable states that nothing in the component tells apart.
    fn alike(&self, tests: &[&(&'a Name, &'a SPat, Place)], out: &mut Vec<Diag>) {
        let shown: Vec<&SPat> = tests
            .iter()
            .filter(|(_, _, place)| *place != Place::Reaction)
            .map(|(_, p, _)| *p)
            .collect();
        let seen = |s: &State| shown.iter().map(|p| self.model.matches(p, s)).collect();
        let groups = self.model.alike(&seen);
        if groups.is_empty() {
            return;
        }
        let each: Vec<String> = groups
            .iter()
            .map(|g| self.show(g.iter().map(|s| (*s).clone())))
            .collect();
        let msg = format!(
            "nothing that is shown tells these states of `{}` apart: {}",
            self.name.text,
            each.join("; ")
        );
        out.push(Diag::new(UiCode::Ui615, self.name.span, msg));
    }

    /// The value of a test on this machine, in a state.
    fn test(&self, s: &State) -> impl Fn(&Name, &SPat) -> Option<bool> {
        move |m, p| (m.text == self.name.text).then(|| self.model.matches(p, s))
    }

    /// Calls `f` on every element and call that may be rendered in a state.
    fn rendered<'c>(&self, c: &'c Component, s: &State, f: &mut dyn FnMut(&'c Element)) {
        for r in self.clauses(c, s) {
            self.node(&r.node, s, f);
        }
    }

    fn node<'c>(&self, n: &'c VNode, s: &State, f: &mut dyn FnMut(&'c Element)) {
        if let VNode::Node(e) = n {
            f(e);
            self.children(&e.children, s, f);
        }
    }

    fn children<'c>(&self, cs: &'c [Child], s: &State, f: &mut dyn FnMut(&'c Element)) {
        for c in cs {
            match &c.kind {
                ChildKind::Node(n) => self.node(n, s, f),
                ChildKind::Text(_) | ChildKind::Interp(_) => {}
                ChildKind::If { cond, then, els } => {
                    let holds = decide(cond, &self.test(s));
                    if holds != Some(false) {
                        self.children(then, s, f);
                    }
                    if holds != Some(true) {
                        els.iter().for_each(|e| self.children(e, s, f));
                    }
                }
                ChildKind::Match { arms, .. } => {
                    arms.iter().for_each(|a| self.children(&a.body, s, f));
                }
                ChildKind::For { body, .. } => self.children(body, s, f),
            }
        }
    }

    /// The events that an expression may send to this machine in a state, with where.
    fn sends<'c>(&self, e: &'c Expr, s: &State, out: &mut Vec<(&'c Name, Span)>) {
        match &e.kind {
            ExprKind::If { cond, then, els } => {
                self.sends(cond, s, out);
                let holds = decide(cond, &self.test(s));
                if holds != Some(false) {
                    self.sends(then, s, out);
                }
                if holds != Some(true) {
                    self.sends(els, s, out);
                }
                return;
            }
            ExprKind::Ext(AuraExpr::Send { machine, event, .. })
                if machine.text == self.name.text =>
            {
                out.push((event, e.span));
            }
            _ => {}
        }
        children(e, &mut |x| self.sends(x, s, out));
    }

    /// UI-616: a control sends an event in a state that may drop it.
    fn dropped(&self, c: &Component, out: &mut Vec<Diag>) {
        type Found = (String, String, Vec<State>, Vec<State>);
        let mut found: BTreeMap<Span, Found> = BTreeMap::new();
        for s in &self.model.reached {
            self.rendered(c, s, &mut |e| {
                for a in &e.attrs {
                    let AttrValue::Expr(x) = &a.value else {
                        continue;
                    };
                    let mut sent = Vec::new();
                    self.sends(x, s, &mut sent);
                    for (event, at) in sent {
                        let known = self.model.leaves.iter();
                        let mut known = known.flat_map(|f| &f.events);
                        if !known.any(|x| x.name.text == event.text) {
                            continue;
                        }
                        let answer = self.model.answer(s, &event.text);
                        if answer == Answer::Always {
                            continue;
                        }
                        let entry = found.entry(at).or_insert_with(|| {
                            (event.text.clone(), shown(e), Vec::new(), Vec::new())
                        });
                        let states = if answer == Answer::Never {
                            &mut entry.2
                        } else {
                            &mut entry.3
                        };
                        if !states.contains(s) {
                            states.push(s.clone());
                        }
                    }
                }
            });
        }
        for (at, (event, control, never, perhaps)) in found {
            let mut parts = Vec::new();
            if !never.is_empty() {
                parts.push(format!("has no transition on it in {}", self.show(never)));
            }
            if !perhaps.is_empty() {
                parts.push(format!("may refuse it in {}", self.show(perhaps)));
            }
            let msg = format!(
                "{control} sends `{event}`, and `{}` {}: there, nothing happens",
                self.name.text,
                parts.join(", and ")
            );
            out.push(Diag::new(UiCode::Ui616, at, msg));
        }
    }

    /// UI-617: a move takes away a node that may have the focus, and no reaction moves it.
    fn focus(
        &self,
        c: &Component,
        checked: &Checked<'_>,
        controls: &Controls<'_>,
        out: &mut Vec<Diag>,
    ) {
        let nodes: BTreeMap<&State, BTreeMap<Key, Span>> = self
            .model
            .reached
            .iter()
            .map(|s| {
                let mut found = BTreeMap::new();
                self.rendered(c, s, &mut |e| {
                    if controls.focusable(e) {
                        found.entry(key(e)).or_insert(e.tag.span);
                    }
                });
                (s, found)
            })
            .collect();
        let moves = |s: &State| {
            c.state.iter().any(|d| {
                matches!(&d.kind, StateKind::Enter { machine, pat, body }
                    if machine.text == self.name.text
                        && self.model.matches(pat, s)
                        && moves_focus(body, checked))
            })
        };
        let mut told: BTreeSet<State> = BTreeSet::new();
        for s in &self.model.reached {
            // A state without a clause is UI-602, and has no rendering to compare.
            for m in self.model.moves(s) {
                if self.clauses(c, &m.to).is_empty() {
                    continue;
                }
                let (Some(before), Some(after)) = (nodes.get(s), nodes.get(&m.to)) else {
                    continue;
                };
                let lost = before.iter().find(|(k, _)| !after.contains_key(*k));
                let Some((key, at)) = lost else { continue };
                if told.contains(&m.to) || moves(&m.to) {
                    continue;
                }
                let what = match key {
                    Key::Label(n) => format!("`@{n}`"),
                    Key::Site(_) => "this node".to_string(),
                };
                let (from, to) = (self.model.show(s), self.model.show(&m.to));
                let msg = format!(
                    "{what} is not there in {to}: whoever has the focus on it in {from} loses it"
                );
                out.push(Diag::new(UiCode::Ui617, *at, msg).with_note(
                    None,
                    format!(
                        "a reaction on entering {to} can move it, with `do Dom.restoreFocus (@..)` (2.7)"
                    ),
                ));
                told.insert(m.to);
            }
        }
    }
}

/// What makes two nodes of two renderings the same for the focus (2.7): the label or, without one, being
/// the same node of the source.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Label(String),
    Site(Span),
}

fn key(e: &Element) -> Key {
    match &e.label {
        Some(n) if !e.is_call() => Key::Label(n.text.clone()),
        _ => Key::Site(e.span),
    }
}

/// A control in words.
fn shown(e: &Element) -> String {
    match &e.label {
        Some(n) => format!("`<{} @{}>`", e.tag.text, n.text),
        None => format!("`<{}>`", e.tag.text),
    }
}

/// True if an expression performs an operation that moves the focus, itself or through a definition.
fn moves_focus(e: &Expr, checked: &Checked<'_>) -> bool {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut todo = vec![e];
    let mut found = false;
    while let Some(e) = todo.pop() {
        walk(e, &mut |e| match &e.kind {
            ExprKind::Do { effect, op, .. } => {
                found |= effect.text == "Dom" && FOCUS.contains(&op.text.as_str());
            }
            ExprKind::Var(n) => {
                if let Some((name, d)) = checked.env.defs.get_key_value(&n.text)
                    && let Some(d) = d.decl
                    && seen.insert(name)
                {
                    todo.push(&d.body);
                }
            }
            _ => {}
        });
    }
    found
}

/// Which nodes can have the focus (C.4), calls included.
struct Controls<'a> {
    /// The components in which some node can have it.
    components: BTreeSet<&'a str>,
}

impl<'a> Controls<'a> {
    fn new(program: &'a Program) -> Controls<'a> {
        let mut out = Controls {
            components: BTreeSet::new(),
        };
        // The least fixpoint: each round adds the components that call one of the last.
        loop {
            let before = out.components.len();
            for d in &program.decls {
                match &d.kind {
                    DeclKind::Ext(AuraDecl::Component(c)) => {
                        if c.renders.iter().any(|r| out.any(&r.node)) {
                            out.components.insert(&c.name.text);
                        }
                    }
                    DeclKind::Ext(AuraDecl::Extern(x)) => {
                        let says = |i: &A11yItem| matches!(i.kind, A11yKind::Interactive);
                        if x.a11y.items.iter().any(says) {
                            out.components.insert(&x.name.text);
                        }
                    }
                    _ => {}
                }
            }
            if out.components.len() == before {
                return out;
            }
        }
    }

    fn any(&self, n: &VNode) -> bool {
        let VNode::Node(e) = n else { return false };
        self.focusable(e) || self.among(&e.children)
    }

    fn among(&self, cs: &[Child]) -> bool {
        cs.iter().any(|c| match &c.kind {
            ChildKind::Node(n) => self.any(n),
            ChildKind::Text(_) | ChildKind::Interp(_) => false,
            ChildKind::If { then, els, .. } => {
                self.among(then) || els.as_ref().is_some_and(|e| self.among(e))
            }
            ChildKind::Match { arms, .. } => arms.iter().any(|a| self.among(&a.body)),
            ChildKind::For { body, .. } => self.among(body),
        })
    }

    fn focusable(&self, e: &Element) -> bool {
        match e.tag.text.as_str() {
            "button" | "input" | "textarea" | "select" => true,
            "a" if e.attr("href").is_some() => true,
            tag if e.is_call() => self.components.contains(tag),
            _ => e.attr("tabindex").is_some(),
        }
    }
}
