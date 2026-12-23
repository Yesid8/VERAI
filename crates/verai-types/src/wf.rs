//! Well-formed types (C.1).

use crate::check::{once_only, unfit};
use crate::env::Env;
use std::collections::HashSet;
use verai_core::{Id, Mult, PTerm, Param, Pred, Row, RowKind, Type, print};
use verai_syntax::{Code, Diag, Span};

/// The names bound inside a type, and whether each one has a refinable type.
pub(crate) type Bound = Vec<(Id, bool)>;

/// The names that a type may mention besides those of the declarations.
pub(crate) struct Scope<'a> {
    pub(crate) env: &'a Env,
    /// The type parameters.
    pub(crate) tys: &'a [Id],
    /// The row parameters.
    pub(crate) rows: &'a [(Id, RowKind)],
    /// The type of a variable that is in scope.
    pub(crate) vars: &'a dyn Fn(&Id) -> Option<&'a Type>,
    /// The place of the diagnostics.
    pub(crate) at: Span,
}

/// The E-405 of a handler for the effect `effect`, which the primitive `prim` performs by itself.
pub fn no_handler(effect: &str, prim: &str) -> String {
    format!(
        "`{effect}` has no handler: the primitive `{prim}` performs it by itself, and a handler would hide \
         that"
    )
}

impl Scope<'_> {
    fn error<T>(&self, code: Code, msg: impl Into<String>) -> Result<T, Diag> {
        Err(Diag::new(code, self.at, msg))
    }

    fn unbound<T>(&self, what: &str, id: &Id) -> Result<T, Diag> {
        self.error(Code::E202, format!("there is no {what} `{id}`"))
    }

    pub(crate) fn row(&self, r: &Row) -> Result<(), Diag> {
        if let Some(l) = r.labels.iter().find(|l| !self.env.is_label(l)) {
            return self.unbound("effect", l);
        }
        match &r.tail {
            Some(v) if !self.rows.iter().any(|(w, _)| v == w) => self.unbound("row variable", v),
            _ => Ok(()),
        }
    }

    /// The parameters of a function or a definition. Their names join `bound`.
    pub(crate) fn params(&self, ps: &[Param], bound: &mut Bound) -> Result<(), Diag> {
        let mut names = HashSet::new();
        for p in ps {
            self.inner(&p.ty, bound)?;
            if !self.env.datas.fits(p.m, &p.ty) {
                let x = p.name.clone().unwrap_or_else(Id::wildcard);
                return Err(unfit(&x, p.m, &p.ty, self.at));
            }
            if let Some(x) = p.name.as_ref().filter(|x| !x.is_wildcard()) {
                if !names.insert(x) {
                    let msg = format!("the parameter `{x}` is declared twice");
                    return self.error(Code::E203, msg);
                }
                bound.push((x.clone(), self.env.datas.refinable(&p.ty)));
            }
        }
        Ok(())
    }

    /// The premise `ceil(t) = w` (E-308).
    pub(crate) fn unrestricted(&self, t: &Type, what: &str) -> Result<(), Diag> {
        if self.env.datas.ceil(t) == Mult::Many {
            return Ok(());
        }
        Err(once_only(t, what, self.at))
    }

    pub(crate) fn ty(&self, t: &Type) -> Result<(), Diag> {
        self.inner(t, &mut Vec::new())
    }

    /// A type in the scope of the parameters `bound`.
    pub(crate) fn inner(&self, t: &Type, bound: &mut Bound) -> Result<(), Diag> {
        match t {
            Type::Base(_) => Ok(()),
            Type::Var(a) if self.tys.contains(a) => Ok(()),
            Type::Var(a) => self.unbound("type variable", a),
            Type::Fun { params, ret, row } => {
                let depth = bound.len();
                self.params(params, bound)?;
                self.inner(ret, bound)?;
                bound.truncate(depth);
                self.row(row)
            }
            Type::Pair(a, b) => {
                self.inner(a, bound)?;
                self.inner(b, bound)
            }
            Type::Data(d, args) => {
                let Some(decl) = self.env.datas.get(d) else {
                    return self.unbound("type", d);
                };
                if decl.params.len() != args.len() {
                    let (n, m) = (decl.params.len(), args.len());
                    let msg = format!("the type `{d}` takes {n} arguments, and here it has {m}");
                    return self.error(Code::E204, msg);
                }
                args.iter().enumerate().try_for_each(|(i, t)| {
                    self.inner(t, bound)?;
                    self.unrestricted(t, &format!("a type argument of `{d}`"))?;
                    if self.env.datas.refines(d, i) && !self.env.datas.refinable(t) {
                        let msg = format!(
                            "the type `{}` cannot be refined, and `{d}` refines its argument",
                            print::ty(t)
                        );
                        return self.error(Code::E206, msg);
                    }
                    Ok(())
                })
            }
            Type::Refined { x, base, pred } => {
                self.inner(base, bound)?;
                if !self.env.datas.refinable(base) {
                    let msg = format!("the type `{}` cannot be refined", print::ty(base));
                    return self.error(Code::E206, msg);
                }
                bound.push((x.clone(), true));
                let ok = self.pred(pred, bound);
                bound.pop();
                ok
            }
            Type::RefCell(t) => {
                self.inner(t, bound)?;
                self.unrestricted(t, "the content of a reference")
            }
            Type::Cap(p) if self.env.permission(p) => Ok(()),
            Type::Cap(p) => self.unbound("permission", p),
            Type::Hnd {
                effect,
                arg,
                ret,
                row,
            } => {
                if self.env.effect(effect).is_none() {
                    return self.unbound("effect", effect);
                }
                if let Some(p) = self.env.native(effect) {
                    return self.error(Code::E405, no_handler(effect.as_str(), p.as_str()));
                }
                self.inner(arg, bound)?;
                self.inner(ret, bound)?;
                self.row(row)
            }
            Type::Cont { arg, ret, row, .. } => {
                self.inner(arg, bound)?;
                self.inner(ret, bound)?;
                self.row(row)
            }
        }
    }

    /// The names of a predicate. Its sorts, and the fragment of 4.1, are checked from stage 3 on.
    fn pred(&self, p: &Pred, bound: &[(Id, bool)]) -> Result<(), Diag> {
        match p {
            Pred::Cmp(_, a, b) => {
                self.pterm(a, bound)?;
                self.pterm(b, bound)
            }
            Pred::Term(t) => self.pterm(t, bound),
            Pred::And(a, b) | Pred::Or(a, b) | Pred::Implies(a, b) => {
                self.pred(a, bound)?;
                self.pred(b, bound)
            }
            Pred::Not(a) => self.pred(a, bound),
        }
    }

    pub(crate) fn pterm(&self, t: &PTerm, bound: &[(Id, bool)]) -> Result<(), Diag> {
        let all = |ts: &[PTerm]| ts.iter().try_for_each(|t| self.pterm(t, bound));
        match t {
            PTerm::Var(x) if x.is_wildcard() => {
                let msg = "a predicate uses `_`, which is not a name";
                self.error(Code::E501, msg)
            }
            PTerm::Var(x) => {
                let inner = bound.iter().rev().find(|(y, _)| x == y).map(|(_, ok)| *ok);
                let outer = || (self.vars)(x).map(|t| self.env.datas.refinable(t));
                let msg = match inner.or_else(outer) {
                    Some(true) => return Ok(()),
                    Some(false) => {
                        format!("the predicate uses `{x}`, whose type cannot be refined")
                    }
                    None => format!("the predicate uses `{x}`, which is not in scope"),
                };
                self.error(Code::E501, msg)
            }
            PTerm::Lit(_) => Ok(()),
            PTerm::Bin(_, a, b) | PTerm::Pair(a, b) => {
                self.pterm(a, bound)?;
                self.pterm(b, bound)
            }
            PTerm::Neg(a) => self.pterm(a, bound),
            PTerm::Con(c, ts) => {
                let Some((_, decl)) = self.env.datas.ctor(c) else {
                    return self.unbound("constructor", c);
                };
                if decl.fields.len() != ts.len() {
                    let (n, m) = (decl.fields.len(), ts.len());
                    let msg =
                        format!("the constructor `{c}` takes {n} arguments, and here it has {m}");
                    return self.error(Code::E204, msg);
                }
                all(ts)
            }
            PTerm::Call(f, ts) => {
                if self.env.def(f).is_none() && self.env.prim(f).is_none() {
                    return self.error(Code::E201, format!("there is no definition `{f}`"));
                }
                all(ts)
            }
            PTerm::If(c, a, b) => {
                self.pred(c, bound)?;
                self.pterm(a, bound)?;
                self.pterm(b, bound)
            }
        }
    }
}
