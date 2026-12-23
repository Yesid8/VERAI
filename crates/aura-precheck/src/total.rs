//! Total definitions (VERAI 4.4): the conditions that need no solver.
//!
//! A definition with `decreases` needs one, and is outside the S-profile (UI-190).

use crate::RegionKind;
use crate::expr::Checker;
use crate::types::Type;
use aura_syntax::Diag;
use aura_syntax::ast::*;
use aura_syntax::visit::{children, plain};
use std::collections::{BTreeMap, BTreeSet};
use verai_syntax::Code;
use verai_syntax::ast::{DefDecl, PatKind};

/// Checks every total definition of the program (E-507). The bodies have been checked before.
pub(crate) fn check<'a>(c: &mut Checker<'a>, program: &'a Program) {
    let mut found: Vec<Diag> = Vec::new();
    let mut graph: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let defs: Vec<&'a DefDecl<Aura>> = program
        .decls
        .iter()
        .filter_map(|d| match &d.kind {
            DeclKind::Def(d) if d.total => Some(d),
            _ => None,
        })
        .collect();
    for d in &defs {
        let name = d.name.text.as_str();
        let Some(def) = c.env.defs.get(name) else {
            continue;
        };
        let bad = |msg: String| Diag::new(Code::E507, d.name.span, msg);
        if !def.row.is_empty() {
            found.push(bad(format!(
                "`{name}` is total and has the row {}: a total function has no effects",
                def.row
            )));
        }
        for (p, t) in d.params.iter().zip(&def.params) {
            if c.env
                .contains(t, &|t| matches!(t, Type::Fun(..) | Type::Core))
            {
                found.push(bad(format!(
                    "the parameter `{}` of the total function `{name}` holds a function",
                    p.name.text
                )));
            }
        }
        let regions = c.regions.iter().filter(|r| {
            r.kind == RegionKind::Def && r.name.is_some_and(|n| std::ptr::eq(n, &d.name))
        });
        for (callee, at) in regions.flat_map(|r| &r.calls) {
            let Some((callee, target)) = c.env.defs.get_key_value(callee) else {
                continue;
            };
            if !target.total {
                let msg = format!("`{name}` is total and calls `{callee}`, which is not");
                found.push(Diag::new(Code::E507, *at, msg));
            } else if callee != name
                && let Some(x) = target.decl
            {
                graph.entry(name).or_default().insert(&x.name.text);
            }
        }
        if d.decreases.is_none()
            && let Some(at) = no_descent(d)
        {
            let msg = format!("this call of `{name}` in its own body is not on a smaller argument");
            found.push(Diag::new(Code::E507, at, msg).with_note(
                None,
                "in one position, each such call takes a variable bound by a match on that parameter",
            ));
        }
    }
    for d in &defs {
        let name = d.name.text.as_str();
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let mut todo = vec![name];
        while let Some(n) = todo.pop() {
            for &m in graph.get(n).into_iter().flatten() {
                if seen.insert(m) {
                    todo.push(m);
                }
            }
        }
        if seen.contains(name) {
            let msg = format!("`{name}` is total and depends on itself through another definition");
            found.push(Diag::new(Code::E507, d.name.span, msg));
        }
    }
    c.diags.extend(found);
}

/// A recursive call that no position shows to be on a strict part of the parameter in it, or `None` if
/// one position does for all calls.
fn no_descent(d: &DefDecl<Aura>) -> Option<verai_syntax::Span> {
    let mut first = None;
    for i in 0..d.params.len().max(1) {
        let param = d.params.get(i).map(|p| p.name.text.as_str());
        let mut scope: Vec<(&str, Part)> = Vec::new();
        if let Some(p) = param {
            scope.push((p, Part::Whole));
        }
        let at = descent(&d.body, &d.name.text, i, &mut scope)?;
        first = first.or(Some(at));
    }
    first
}

/// What a variable is of the parameter.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    /// The parameter itself.
    Whole,
    /// A strict part of it.
    Strict,
    /// Something else.
    Other,
}

fn part(e: &Expr, scope: &[(&str, Part)]) -> Part {
    match &plain(e).kind {
        ExprKind::Var(n) => scope
            .iter()
            .rev()
            .find(|(x, _)| *x == n.text)
            .map_or(Part::Other, |(_, p)| *p),
        _ => Part::Other,
    }
}

/// The first call of `f` in `e` whose argument `i` is not a strict part of the parameter.
fn descent<'a>(
    e: &'a Expr,
    f: &str,
    i: usize,
    scope: &mut Vec<(&'a str, Part)>,
) -> Option<verai_syntax::Span> {
    use verai_syntax::ast::{Binder, LetLhs};
    let depth = scope.len();
    let shadowed = scope.iter().any(|(x, _)| *x == f);
    let out = match &e.kind {
        ExprKind::Call { callee, args }
            if !shadowed && matches!(&plain(callee).kind, ExprKind::Var(n) if n.text == f) =>
        {
            let small = args.get(i).is_some_and(|a| part(a, scope) == Part::Strict);
            if !small {
                return Some(e.span);
            }
            args.iter().find_map(|a| descent(a, f, i, scope))
        }
        // Named without a call: nothing says what it is applied to.
        ExprKind::Var(n) if !shadowed && n.text == f => Some(e.span),
        ExprKind::Let { lhs, rhs, body } => {
            let found = descent(rhs, f, i, scope);
            match lhs {
                LetLhs::Bind {
                    binder: Binder::Name(n),
                    ..
                } => scope.push((&n.text, part(rhs, scope))),
                LetLhs::Bind { .. } => {}
                LetLhs::Pair(a, b) => {
                    let p = inside(part(rhs, scope));
                    scope.extend([(a.text.as_str(), p), (&b.text, p)]);
                }
            }
            found.or_else(|| descent(body, f, i, scope))
        }
        ExprKind::Match { scrut, arms } => {
            let whole = part(scrut, scope);
            descent(scrut, f, i, scope).or_else(|| {
                arms.iter().find_map(|a| {
                    let depth = scope.len();
                    bind(&a.pat, whole, scope);
                    let found = descent(&a.body, f, i, scope);
                    scope.truncate(depth);
                    found
                })
            })
        }
        ExprKind::Fn { params, body, .. } => {
            scope.extend(params.iter().map(|p| (p.name.text.as_str(), Part::Other)));
            descent(body, f, i, scope)
        }
        _ => {
            let mut inner = Vec::new();
            children(e, &mut |c| inner.push(c));
            inner.into_iter().find_map(|c| descent(c, f, i, scope))
        }
    };
    scope.truncate(depth);
    out
}

fn inside(p: Part) -> Part {
    if p == Part::Other {
        Part::Other
    } else {
        Part::Strict
    }
}

fn bind<'a>(p: &'a Pat, whole: Part, scope: &mut Vec<(&'a str, Part)>) {
    match &p.kind {
        PatKind::Var(n) => scope.push((&n.text, whole)),
        PatKind::Ctor { args, .. } | PatKind::Tuple(args) => {
            args.iter().for_each(|a| bind(a, inside(whole), scope));
        }
        _ => {}
    }
}
