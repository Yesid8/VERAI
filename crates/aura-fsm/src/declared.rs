//! The declaration of a machine: reachability, timed progress, purity, and composition.

use crate::{list, model};
use aura_precheck::env::{Machine, MachineDecl};
use aura_precheck::{Checked, RegionKind};
use aura_syntax::ast::*;
use aura_syntax::visit::{plain, walk};
use aura_syntax::{Diag, UiCode};
use std::collections::{BTreeMap, BTreeSet};
use verai_syntax::ast::BinOp;

/// Checks the declaration of a machine.
pub fn check(m: &Machine<'_>, checked: &Checked<'_>, budget: usize) -> Vec<Diag> {
    match m.decl {
        MachineDecl::Base(f) => {
            let mut out = reachable(f);
            out.extend(shadowed(f));
            out.extend(clocks(f));
            out.extend(progress(f));
            out
        }
        MachineDecl::Composite(c) => composite(c, checked, budget),
    }
}

/// UI-601: every declared state is reachable from the first.
fn reachable(f: &FsmDecl) -> Vec<Diag> {
    let known = |n: &Name| f.states.iter().any(|s| s.text == n.text);
    // A transition with an unknown state has its own diagnostic, and says nothing about the others.
    if !f.transitions.iter().all(|t| known(&t.from) && known(&t.to)) {
        return Vec::new();
    }
    let mut next: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for t in &f.transitions {
        next.entry(&t.from.text).or_default().push(&t.to.text);
    }
    let Some(first) = f.states.first() else {
        return Vec::new();
    };
    let mut seen = BTreeSet::from([first.text.as_str()]);
    let mut todo = vec![first.text.as_str()];
    while let Some(s) = todo.pop() {
        for &t in next.get(s).into_iter().flatten() {
            if seen.insert(t) {
                todo.push(t);
            }
        }
    }
    f.states
        .iter()
        .filter(|s| !seen.contains(s.text.as_str()))
        .map(|s| {
            let msg = format!(
                "no sequence of transitions of `{}` leads from `{}` to `{}`",
                f.name.text, first.text, s.text
            );
            Diag::new(UiCode::Ui601, s.span, msg)
        })
        .collect()
}

/// UI-611: a transition that is never selected, because one before it always is.
fn shadowed(f: &FsmDecl) -> Vec<Diag> {
    let same = |a: &Trigger, b: &Trigger| match (a, b) {
        (Trigger::Event { name: a, .. }, Trigger::Event { name: b, .. }) => a.text == b.text,
        (Trigger::After(a), Trigger::After(b)) => a.value() == b.value(),
        _ => false,
    };
    let mut out = Vec::new();
    for (i, t) in f.transitions.iter().enumerate() {
        let before = f.transitions[..i].iter().find(|x| {
            x.guard.is_none() && x.from.text == t.from.text && same(&x.trigger, &t.trigger)
        });
        if let Some(x) = before {
            let msg = "this transition is never taken: one before it has the same source and trigger, \
                       and no guard";
            out.push(Diag::new(UiCode::Ui611, t.span, msg).with_note(Some(x.span), "that one"));
        }
    }
    out
}

/// The least bound of the invariants of a state.
fn bound<'a>(f: &'a FsmDecl, state: &str) -> Option<&'a Invariant> {
    f.invariants
        .iter()
        .filter(|i| i.state.text == state)
        .min_by_key(|i| i.bound.value())
}

fn after(t: &Transition) -> Option<&Num> {
    match &t.trigger {
        Trigger::After(n) => Some(n),
        Trigger::Event { .. } => None,
    }
}

/// UI-612: a timed construct has a clock, and each transition into a timed state resets it.
fn clocks(f: &FsmDecl) -> Vec<Diag> {
    let mut out = Vec::new();
    let Some(clock) = &f.clock else {
        let after = f.transitions.iter().filter(|t| after(t).is_some());
        let invariants = f.invariants.iter().map(|i| (i.span, "an invariant"));
        let resets = f.transitions.iter().flat_map(|t| &t.actions);
        let resets = resets
            .filter(|a| matches!(a.kind, ActionKind::Reset(_)))
            .map(|a| (a.span, "`reset`"));
        for (at, what) in after
            .map(|t| (t.span, "`after`"))
            .chain(invariants)
            .chain(resets)
        {
            let msg = format!("{what} needs a clock, and `{}` declares none", f.name.text);
            out.push(
                Diag::new(UiCode::Ui612, at, msg)
                    .with_note(None, "write `clock c` before the transitions (4.4)"),
            );
        }
        return out;
    };
    let timed = |s: &str| {
        bound(f, s).is_some()
            || f.transitions
                .iter()
                .any(|t| t.from.text == s && after(t).is_some())
    };
    for t in &f.transitions {
        let resets = t
            .actions
            .iter()
            .any(|a| matches!(&a.kind, ActionKind::Reset(c) if c.text == clock.text));
        if timed(&t.to.text) && !resets {
            let msg = format!(
                "`{}` is timed, and this transition enters it without `reset {}`",
                t.to.text, clock.text
            );
            out.push(Diag::new(UiCode::Ui612, t.span, msg).with_note(
                None,
                "without it nothing says what the clock reads on entry (4.4)",
            ));
        }
    }
    out
}

/// UI-605, UI-611 and UI-613: Theorem 4.4.
fn progress(f: &FsmDecl) -> Vec<Diag> {
    let mut out = Vec::new();
    let mut done: BTreeSet<&str> = BTreeSet::new();
    for i in &f.invariants {
        let state = i.state.text.as_str();
        // An unknown state has its own diagnostic, and a second invariant is judged with the first.
        if !f.states.iter().any(|s| s.text == state) || !done.insert(state) {
            continue;
        }
        let Some(i) = bound(f, state) else {
            continue;
        };
        let b = i.bound.value();
        let exits = || f.transitions.iter().filter(|t| t.from.text == state);
        let first = exits().filter_map(after).map(Num::value).min();
        let event = exits().any(|t| after(t).is_none());
        let in_time = first.is_some_and(|t| t <= b);
        for t in exits() {
            if let Some(n) = after(t).filter(|n| n.value() > b) {
                let msg = format!(
                    "this transition never fires: `{state}` is left by {b}ms, before {}ms",
                    n.value()
                );
                out.push(
                    Diag::new(UiCode::Ui611, t.span, msg).with_note(Some(i.span), "the bound"),
                );
            }
        }
        if !event && !in_time {
            let why = match first {
                Some(t) => format!("its first timed exit is at {t}ms"),
                None => "it has no exit".to_string(),
            };
            let msg = format!("`{state}` cannot be left within its bound of {b}ms: {why}");
            out.push(Diag::new(UiCode::Ui605, i.span, msg));
        } else if !in_time {
            let msg = format!(
                "only events leave `{state}` within {b}ms, so the machine cannot keep this bound by itself"
            );
            out.push(Diag::new(UiCode::Ui613, i.span, msg).with_note(
                None,
                "when the bound passes and no event came, UI-502 is reported and the state stays (4.4)",
            ));
        }
    }
    out
}

/// UI-604: guards and the values of actions have no effect, and call only total definitions.
pub fn pure(checked: &Checked<'_>) -> Vec<Diag> {
    let mut out = Vec::new();
    for r in &checked.regions {
        let what = match r.kind {
            RegionKind::Guard => "a guard",
            RegionKind::Action => "the value of an action",
            _ => continue,
        };
        for p in r.effects.iter().filter(|p| !p.row.is_empty()) {
            let msg = format!("{what} is pure, and {} has the effect {}", p.what, p.row);
            out.push(Diag::new(UiCode::Ui604, p.span, msg));
        }
        for (name, at) in &r.calls {
            if checked.env.defs.get(name).is_some_and(|d| !d.total) {
                let msg = format!("{what} calls only total definitions, and `{name}` is not one");
                out.push(
                    Diag::new(UiCode::Ui604, *at, msg)
                        .with_note(None, format!("declare it `total def {name}` (4.1)")),
                );
            }
        }
    }
    // A function that comes from the context or from a payload may do anything.
    for m in checked.env.machines.values() {
        let MachineDecl::Base(f) = m.decl else {
            continue;
        };
        for t in &f.transitions {
            let binder = match &t.trigger {
                Trigger::Event { binder, .. } => binder.as_ref().map(|b| b.text.as_str()),
                Trigger::After(_) => None,
            };
            let value = |n: &str| binder == Some(n) || m.context.iter().any(|(x, _)| x == n);
            let actions = t.actions.iter().filter_map(|a| match &a.kind {
                ActionKind::Set { value, .. } => Some(value),
                ActionKind::Reset(_) => None,
            });
            for e in t.guard.iter().chain(actions) {
                walk(e, &mut |e| {
                    let ExprKind::Call { callee, .. } = &e.kind else {
                        return;
                    };
                    let callee = plain(callee);
                    let from_data = match &callee.kind {
                        ExprKind::Var(n) => value(&n.text),
                        ExprKind::Field { .. } => true,
                        _ => false,
                    };
                    if from_data {
                        let msg = "a guard or an action calls only total definitions, and this \
                                   function is a value of the machine";
                        out.push(Diag::new(UiCode::Ui604, callee.span, msg));
                    }
                });
            }
        }
    }
    out
}

/// UI-607 to UI-610 and UI-614.
fn composite(c: &ComposeDecl, checked: &Checked<'_>, budget: usize) -> Vec<Diag> {
    let machines = &checked.env.machines;
    let (Some(a), Some(b)) = (machines.get(&c.left.text), machines.get(&c.right.text)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let (left, right) = (&c.left.text, &c.right.text);
    for (i, e) in c.sync.iter().enumerate() {
        let msg = match (a.events.get(&e.text), b.events.get(&e.text)) {
            (Some(x), Some(y)) if x == y => {
                if !c.sync[..i].iter().any(|n| n.text == e.text) {
                    continue;
                }
                format!("the event `{}` is listed twice", e.text)
            }
            (Some(x), Some(y)) => {
                let show = |p: &Option<_>| match p {
                    Some(t) => format!("a {t}"),
                    None => "nothing".to_string(),
                };
                format!(
                    "the event `{}` carries {} in `{left}` and {} in `{right}`",
                    e.text,
                    show(x),
                    show(y)
                )
            }
            (x, _) => {
                let missing = if x.is_none() { left } else { right };
                format!("the event `{}` is not declared in `{missing}`", e.text)
            }
        };
        out.push(Diag::new(UiCode::Ui608, e.span, msg));
    }
    for e in a.events.keys().filter(|e| b.events.contains_key(*e)) {
        if !c.sync.iter().any(|n| n.text == *e) {
            let msg = format!(
                "`{left}` and `{right}` both declare the event `{e}`, and `sync` does not list it"
            );
            out.push(Diag::new(UiCode::Ui609, c.name.span, msg).with_note(
                None,
                "an event of both is synchronised, or has two names (4.3)",
            ));
        }
    }
    let (x, y) = (owned(left, checked), owned(right, checked));
    for (what, n) in x.intersection(&y) {
        let msg = format!("`{left}` and `{right}` both declare the {what} `{n}`");
        out.push(Diag::new(UiCode::Ui614, c.name.span, msg));
    }
    if let Some(size) = model::size(&c.name.text, checked).filter(|n| *n > budget) {
        let msg = format!(
            "`{}` has {size} states, and a composite may have {budget} (4.3)",
            c.name.text
        );
        out.push(Diag::new(UiCode::Ui607, c.name.span, msg));
        return out;
    }
    if out.is_empty()
        && let Some((_, m)) = model::explore(&c.name.text, checked, budget)
    {
        let dead: Vec<String> = m.dead().iter().map(|s| m.show(s)).collect();
        if !dead.is_empty() {
            let msg = format!(
                "`{}` is never in {} of its {} pairs: {}",
                c.name.text,
                dead.len(),
                dead.len() + m.reached.len(),
                list(&dead)
            );
            out.push(Diag::new(UiCode::Ui610, c.name.span, msg));
        }
    }
    out
}

/// The context fields and the clocks of a machine and of its parts.
fn owned(name: &str, checked: &Checked<'_>) -> BTreeSet<(&'static str, String)> {
    let mut out = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut todo = vec![name.to_string()];
    while let Some(n) = todo.pop() {
        if !seen.insert(n.clone()) {
            continue;
        }
        match checked.env.machines.get(&n).map(|m| m.decl) {
            Some(MachineDecl::Base(f)) => {
                let fields = f.context.iter().flatten();
                out.extend(fields.map(|x| ("context field", x.name.text.clone())));
                out.extend(f.clock.iter().map(|c| ("clock", c.text.clone())));
            }
            Some(MachineDecl::Composite(c)) => {
                todo.extend([c.left.text.clone(), c.right.text.clone()]);
            }
            None => {}
        }
    }
    out
}

/// The value of a condition when only some of its tests are known.
pub(crate) fn decide(e: &Expr, test: &dyn Fn(&Name, &SPat) -> Option<bool>) -> Option<bool> {
    match &plain(e).kind {
        ExprKind::Bool(b) => Some(*b),
        ExprKind::Ext(AuraExpr::Is { machine, pat }) => test(machine, pat),
        ExprKind::Unary {
            op: verai_syntax::ast::UnOp::Not,
            operand,
        } => decide(operand, test).map(|b| !b),
        ExprKind::Binary { op, lhs, rhs } => {
            let (a, b) = (decide(lhs, test), decide(rhs, test));
            match op {
                BinOp::And if a == Some(false) || b == Some(false) => Some(false),
                BinOp::And => Some(a? && b?),
                BinOp::Or if a == Some(true) || b == Some(true) => Some(true),
                BinOp::Or => Some(a? || b?),
                _ => None,
            }
        }
        _ => None,
    }
}
