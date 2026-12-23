//! Walking the expressions of a tree, through VERAI's nodes and AURA's.

use crate::ast::*;

/// Calls `f` on each expression directly inside `e`, in source order. Patterns, types and the terms of
/// a lemma call hold no expression.
pub fn children<'a>(e: &'a Expr, f: &mut dyn FnMut(&'a Expr)) {
    match &e.kind {
        ExprKind::Let {
            rhs: a, body: b, ..
        }
        | ExprKind::Handle {
            body: a,
            handler: b,
        }
        | ExprKind::Seq(a, b)
        | ExprKind::Binary { lhs: a, rhs: b, .. }
        | ExprKind::Put(a, b) => {
            f(a);
            f(b);
        }
        ExprKind::If { cond, then, els } => {
            f(cond);
            f(then);
            f(els);
        }
        ExprKind::Match { scrut, arms } => {
            f(scrut);
            arms.iter().for_each(|a| f(&a.body));
        }
        ExprKind::Fn { body: a, .. }
        | ExprKind::Unary { operand: a, .. }
        | ExprKind::TyApp { callee: a, .. }
        | ExprKind::Field { record: a, .. }
        | ExprKind::Paren(a)
        | ExprKind::Do { arg: a, .. }
        | ExprKind::Resume { arg: a, .. }
        | ExprKind::New(a)
        | ExprKind::Get(a) => f(a),
        ExprKind::Call { callee, args } => {
            f(callee);
            args.iter().for_each(f);
        }
        ExprKind::Ctor { args, .. } | ExprKind::Tuple(args) => args.iter().for_each(f),
        ExprKind::Record(fields) => fields.iter().for_each(|x| f(&x.value)),
        ExprKind::Handler {
            ret_body, clauses, ..
        } => {
            f(ret_body);
            clauses.iter().for_each(|c| f(&c.body));
        }
        ExprKind::Ext(x) => match x {
            AuraExpr::Write { rhs, then, .. } => {
                f(rhs);
                then.iter().for_each(|t| f(t));
            }
            AuraExpr::Send { arg, .. } => arg.iter().for_each(|a| f(a)),
            AuraExpr::Emit { fields, .. } => fields.iter().for_each(|(_, v)| f(v)),
            AuraExpr::Is { .. } | AuraExpr::Read(_) | AuraExpr::NodeRef(_) | AuraExpr::It => {}
        },
        ExprKind::Var(_)
        | ExprKind::Int(_)
        | ExprKind::Str(_)
        | ExprKind::Bool(_)
        | ExprKind::Unit
        | ExprKind::Unfold { .. }
        | ExprKind::Hole(_) => {}
    }
}

/// Calls `f` on `e` and on every expression inside it, each before what it contains.
pub fn walk<'a>(e: &'a Expr, f: &mut dyn FnMut(&'a Expr)) {
    let mut stack = vec![e];
    while let Some(e) = stack.pop() {
        f(e);
        let from = stack.len();
        children(e, &mut |c| stack.push(c));
        stack[from..].reverse();
    }
}

/// The expression inside any number of parentheses.
pub fn plain(mut e: &Expr) -> &Expr {
    while let ExprKind::Paren(inner) = &e.kind {
        e = inner;
    }
    e
}
