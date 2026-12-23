//! The constructs of 2.6 that are neither names nor types: controlled inputs, event attributes and the
//! slot.

use aura_syntax::ast::*;
use aura_syntax::{Diag, UiCode};
use std::collections::BTreeSet;
use verai_syntax::Span;

/// The event attributes of 2.6.
const EVENTS: [&str; 7] = [
    "onClick",
    "onFocus",
    "onBlur",
    "onKeyDown",
    "onSubmit",
    "onInput",
    "onToggle",
];

/// Checks every component of a program.
pub fn check(program: &Program) -> Vec<Diag> {
    let mut slots = BTreeSet::new();
    let mut known = BTreeSet::new();
    for d in &program.decls {
        match &d.kind {
            DeclKind::Ext(AuraDecl::Component(c)) => {
                known.insert(c.name.text.as_str());
                let mut found = Vec::new();
                c.renders.iter().for_each(|r| slot(&r.node, &mut found));
                if !found.is_empty() {
                    slots.insert(c.name.text.as_str());
                }
            }
            DeclKind::Ext(AuraDecl::Extern(x)) => {
                known.insert(x.name.text.as_str());
                let slot = |i: &A11yItem| matches!(i.kind, A11yKind::Slot(_));
                if x.a11y.items.iter().any(slot) {
                    slots.insert(x.name.text.as_str());
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for d in &program.decls {
        let DeclKind::Ext(AuraDecl::Component(c)) = &d.kind else {
            continue;
        };
        let mut found = Vec::new();
        for r in &c.renders {
            slot(&r.node, &mut found);
            each(&r.node, &mut |e| {
                if e.is_call() {
                    let name = e.tag.text.as_str();
                    if let Some(first) = e.children.first()
                        && known.contains(name)
                        && !slots.contains(name)
                    {
                        let msg = format!("`{name}` has no slot for these children");
                        let d = Diag::new(UiCode::Ui724, first.span, msg);
                        out.push(d.with_note(None, "`<slot/>` says where they are placed (2.6)"));
                    }
                } else {
                    events(e, &mut out);
                    controlled(e, &mut out);
                }
            });
        }
        if let [first, second, ..] = found[..] {
            let msg = format!("`{}` has a second slot", c.name.text);
            let d = Diag::new(UiCode::Ui724, second, msg);
            out.push(d.with_note(Some(first), "the first one is here"));
        }
    }
    out
}

/// Calls `f` on every element and call of a node.
fn each<'a>(n: &'a VNode, f: &mut dyn FnMut(&'a Element)) {
    if let VNode::Node(e) = n {
        f(e);
        within(&e.children, &mut |n| each(n, f));
    }
}

fn slot(n: &VNode, out: &mut Vec<Span>) {
    match n {
        VNode::Slot(at) => out.push(*at),
        VNode::Node(e) => within(&e.children, &mut |n| slot(n, out)),
    }
}

/// Calls `f` on the nodes directly among these children, on every branch.
fn within<'a>(cs: &'a [Child], f: &mut dyn FnMut(&'a VNode)) {
    for c in cs {
        match &c.kind {
            ChildKind::Node(n) => f(n),
            ChildKind::Text(_) | ChildKind::Interp(_) => {}
            ChildKind::If { then, els, .. } => {
                within(then, f);
                els.iter().for_each(|e| within(e, f));
            }
            ChildKind::Match { arms, .. } => arms.iter().for_each(|a| within(&a.body, f)),
            ChildKind::For { body, .. } => within(body, f),
        }
    }
}

/// True for an `input` with a type that is on or off.
fn toggles(e: &Element) -> bool {
    let kind = e.attr("type").map(|a| &a.value);
    e.tag.text == "input"
        && matches!(kind, Some(AttrValue::Str(s)) if s.value == "checkbox" || s.value == "radio")
}

/// True for an element whose value a person edits.
fn edits(e: &Element) -> bool {
    matches!(e.tag.text.as_str(), "input" | "textarea" | "select") && !toggles(e)
}

fn events(e: &Element, out: &mut Vec<Diag>) {
    for a in &e.attrs {
        let name = a.name.text.as_str();
        // An attribute of HTML has no upper-case letter, and one that begins with `on` is an event.
        if !name.starts_with("on") {
            continue;
        }
        let tag = &e.tag.text;
        let (ok, takes) = match name {
            "onClick" | "onFocus" | "onBlur" | "onKeyDown" => (true, ""),
            "onSubmit" => (tag == "form", "only a `form` has it"),
            "onInput" => (
                edits(e),
                "a `textarea`, a `select` and an `input` that is not a checkbox or a radio have it",
            ),
            "onToggle" => (
                toggles(e),
                "only an `input` that is a checkbox or a radio has it",
            ),
            _ => (false, ""),
        };
        if ok {
            continue;
        }
        let d = if EVENTS.contains(&name) {
            Diag::new(
                UiCode::Ui105,
                a.name.span,
                format!("`{tag}` has no event `{name}`"),
            )
            .with_note(None, format!("{takes} (2.6)"))
        } else {
            let msg = format!("there is no event `{name}`");
            let near = EVENTS.iter().find(|x| x.eq_ignore_ascii_case(name));
            let d = Diag::new(UiCode::Ui105, a.name.span, msg);
            match near {
                Some(x) => d.with_note(None, format!("is it `{x}`?")),
                None if name == "onChange" => {
                    d.with_note(None, "a control has `onInput`, or `onToggle` (2.6)")
                }
                None => d.with_note(None, format!("the events are {} (2.6)", EVENTS.join(", "))),
            }
        };
        out.push(d);
    }
}

/// A form control is always controlled: it has its value and its handler.
fn controlled(e: &Element, out: &mut Vec<Diag>) {
    let (value, handler) = if toggles(e) {
        ("checked", "onToggle")
    } else if edits(e) {
        ("value", "onInput")
    } else {
        return;
    };
    let missing: Vec<&str> = [value, handler]
        .into_iter()
        .filter(|n| e.attr(n).is_none())
        .collect();
    if missing.is_empty() {
        return;
    }
    let what = match e.attr("type").map(|a| &a.value) {
        Some(AttrValue::Str(s)) if e.tag.text == "input" => format!("this {}", s.value),
        _ => format!("this `{}`", e.tag.text),
    };
    let msg = format!(
        "{what} is not controlled: it has no `{}`",
        missing.join("` and no `")
    );
    let why = format!("a control has both `{value}` and `{handler}` (2.6)");
    out.push(Diag::new(UiCode::Ui103, e.tag.span, msg).with_note(None, why));
}
