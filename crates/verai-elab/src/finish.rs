//! The last pass over the body of a definition: what was unknown while it was elaborated is written
//! in, and record types become the pairs that they denote.

use crate::Elab;
use crate::infer::{plain, show};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use verai_core::{Arm, CorePat, Id, OpClause, Param, Row, Term, TermKind, Type};
use verai_syntax::{Code, Span};

struct Finish<'e, 'a> {
    elab: &'e mut Elab<'a>,
    scope: HashSet<Id>,
    /// The terms that are the body of several arms, by address: they stay shared.
    shared: HashMap<usize, Arc<Term>>,
}

/// The address of a term, which says which one it is while it exists.
pub(crate) fn address(t: &Arc<Term>) -> usize {
    Arc::as_ptr(t) as usize
}

impl Elab<'_> {
    /// `body`, the body of a definition with these parameters, with every type known. A type that
    /// was found and that mentions a variable that is not in scope where it is needed is E-205.
    pub(crate) fn finish(&mut self, params: &[Param], body: &Arc<Term>) -> Arc<Term> {
        let scope = params.iter().filter_map(|p| p.name.clone()).collect();
        let mut f = Finish {
            elab: self,
            scope,
            shared: HashMap::new(),
        };
        f.term(body)
    }
}

impl Finish<'_, '_> {
    fn ty(&mut self, t: &Type, at: Span) -> Type {
        let t = self.elab.solver.apply(t);
        if let Some(x) = t.free_vars().iter().find(|x| !self.scope.contains(x)) {
            let msg = format!(
                "the type `{}` was found here, and it mentions `{x}`, which is not in scope; write \
                 the type",
                show(&t)
            );
            self.elab.error(Code::E205, at, msg);
        }
        plain(&t)
    }

    fn rows(&self, rows: &[Row]) -> Vec<Row> {
        rows.iter()
            .map(|r| self.elab.solver.rows.apply(r))
            .collect()
    }

    fn under(&mut self, xs: &[&Id], body: &Arc<Term>) -> Arc<Term> {
        self.scope.extend(xs.iter().copied().cloned());
        let body = self.term(body);
        xs.iter().for_each(|x| {
            self.scope.remove(*x);
        });
        body
    }

    fn term(&mut self, t: &Arc<Term>) -> Arc<Term> {
        let is_shared = Arc::strong_count(t) > 1;
        if is_shared && let Some(done) = self.shared.get(&address(t)) {
            return done.clone();
        }
        // A chain of `let`s can be very long, so it is not a recursion.
        let mut lets = Vec::new();
        let mut last = t;
        while let TermKind::Let {
            x,
            m,
            ty,
            rhs,
            body,
        } = &last.kind
        {
            // The ceiling of a type that was not known.
            let m = match self.elab.unsettled.get(&address(rhs)) {
                Some((_, t)) => self.elab.ceiling(t),
                None => *m,
            };
            let ty = ty.as_ref().map(|t| self.ty(t, rhs.span));
            lets.push((x.clone(), m, ty, self.term(rhs), last.span));
            self.scope.insert(x.clone());
            last = body;
        }
        let kind = self.last(&last.kind, last.span);
        let mut out = Arc::new(Term::new(kind, last.span));
        for (x, m, ty, rhs, span) in lets.into_iter().rev() {
            self.scope.remove(&x);
            let kind = TermKind::Let {
                x,
                m,
                ty,
                rhs,
                body: out,
            };
            out = Arc::new(Term::new(kind, span));
        }
        if is_shared {
            self.shared.insert(address(t), out.clone());
        }
        out
    }

    /// A term that is not a `let`.
    fn last(&mut self, kind: &TermKind, at: Span) -> TermKind {
        match kind {
            TermKind::Fn { params, body } => {
                let mut own: Vec<Param> = Vec::new();
                let mut names = Vec::new();
                for p in params {
                    own.push(Param {
                        name: p.name.clone(),
                        m: p.m,
                        ty: self.ty(&p.ty, at),
                    });
                    if let Some(x) = &p.name {
                        self.scope.insert(x.clone());
                        names.push(x);
                    }
                }
                let body = self.under(&names, body);
                TermKind::Fn { params: own, body }
            }
            TermKind::Handler { effect, ret, ops } => {
                let (x, body) = ret;
                let ret = (x.clone(), self.under(&[x], body));
                let op = |c: &OpClause| OpClause {
                    op: c.op.clone(),
                    x: c.x.clone(),
                    k: c.k.clone(),
                    body: self.under(&[&c.x, &c.k], &c.body),
                };
                let ops = ops.iter().map(op).collect();
                let effect = effect.clone();
                TermKind::Handler { effect, ret, ops }
            }
            TermKind::Inst { def, tys, rows } => TermKind::Inst {
                def: def.clone(),
                tys: tys.iter().map(|t| self.ty(t, at)).collect(),
                rows: self.rows(rows),
            },
            TermKind::Prim {
                op,
                tys,
                rows,
                args,
            } => TermKind::Prim {
                op: op.clone(),
                tys: tys.iter().map(|t| self.ty(t, at)).collect(),
                rows: self.rows(rows),
                args: args.clone(),
            },
            TermKind::If { c, t, e } => TermKind::If {
                c: c.clone(),
                t: self.term(t),
                e: self.term(e),
            },
            TermKind::Match { scrut, arms } => {
                let arm = |a: &Arm| {
                    let xs: Vec<&Id> = match &a.pat {
                        CorePat::Con(_, xs) => xs.iter().collect(),
                        CorePat::Pair(x, y) => vec![x, y],
                        CorePat::Lit(_) | CorePat::Wild => Vec::new(),
                    };
                    Arm {
                        pat: a.pat.clone(),
                        body: self.under(&xs, &a.body),
                    }
                };
                TermKind::Match {
                    scrut: scrut.clone(),
                    arms: arms.iter().map(arm).collect(),
                }
            }
            TermKind::Handle { body, handler } => TermKind::Handle {
                body: self.term(body),
                handler: handler.clone(),
            },
            other => other.clone(),
        }
    }
}
