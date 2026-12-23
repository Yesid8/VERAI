//! What the machine checks of a value that a host gives (H.5): the part of the general rule whose cost
//! does not grow with the value. The rest is trusted.

use crate::value::Value;
use std::collections::HashMap;
use verai_core::{Id, Kappa, Program, TermKind, Type, print};
use verai_syntax::ast::BaseTy;

/// A datatype or abstract type, as the check needs it.
struct Data {
    affine: bool,
    /// The number of fields of each constructor; `None` for an abstract type.
    ctors: Option<HashMap<Id, usize>>,
}

/// The types that the program and the host declare.
pub(crate) struct Declared {
    datas: HashMap<Id, Data>,
    /// The result type of each primitive with a name, and whether its row has a label.
    prims: HashMap<Id, (Type, bool)>,
    /// The result type of each operation, by effect.
    ops: HashMap<Id, HashMap<Id, Type>>,
    /// The number of parameters of each definition.
    defs: HashMap<Id, usize>,
}

impl Declared {
    pub(crate) fn new(p: &Program) -> Declared {
        let data = |d: &verai_core::DataDecl| {
            let ctors = d.ctors.as_ref().map(|cs| {
                let fields = cs.iter().map(|c| (c.id.clone(), c.fields.len()));
                fields.collect()
            });
            let (affine, ctors) = (d.affine, ctors);
            (d.id.clone(), Data { affine, ctors })
        };
        let prim = |q: &verai_core::PrimDecl| {
            let labels = !q.row.labels.is_empty();
            (q.id.clone(), (q.ret.clone(), labels))
        };
        let effect = |e: &verai_core::EffectDecl| {
            let ops = e.ops.iter().map(|o| (o.id.clone(), o.ret.clone()));
            (e.label.clone(), ops.collect())
        };
        Declared {
            datas: p.datas.iter().map(data).collect(),
            prims: p.prims.iter().map(prim).collect(),
            ops: p.effects.iter().map(effect).collect(),
            defs: p
                .defs
                .iter()
                .map(|d| (d.id.clone(), d.params.len()))
                .collect(),
        }
    }

    /// The result type of a primitive.
    pub(crate) fn prim(&self, id: &Id) -> Option<&Type> {
        self.prims.get(id).map(|(t, _)| t)
    }

    /// True if the primitive has a label in its own row, so that it may fail outside (E-901).
    pub(crate) fn acts(&self, id: &Id) -> bool {
        self.prims.get(id).is_some_and(|(_, labels)| *labels)
    }

    /// The result type of an operation.
    pub(crate) fn op(&self, effect: &Id, op: &Id) -> Option<&Type> {
        self.ops.get(effect)?.get(op)
    }

    /// Checks that each value has the outermost form of its type, the components of pairs included, and
    /// that the tags in those forms are live and different. `locations` is the number of locations of
    /// the store.
    pub(crate) fn check<'v>(
        &self,
        vs: impl IntoIterator<Item = (&'v Value, &'v Type)>,
        locations: usize,
    ) -> Result<(), String> {
        let mut tags = Vec::new();
        for (v, t) in vs {
            // A loop, because a tuple can have thousands of parts, and this runs on the stack of the host.
            let mut todo = vec![(v, t)];
            while let Some((v, t)) = todo.pop() {
                match (t.unrefined(), v) {
                    (Type::Pair(a, b), Value::Pair(p)) => {
                        todo.extend([(&p.snd, &**b), (&p.fst, &**a)])
                    }
                    _ => {
                        self.form(v, t, locations)?;
                        tags.extend(v.outer_tag());
                    }
                }
            }
        }
        for (i, a) in tags.iter().enumerate() {
            if !a.is_live() {
                return Err("a once-only value that was consumed before".into());
            }
            if tags[..i].iter().any(|b| a.same(b)) {
                return Err("one once-only value twice".into());
            }
        }
        Ok(())
    }

    /// The outermost form of a value that is not a pair.
    fn form(&self, v: &Value, t: &Type, locations: usize) -> Result<(), String> {
        let t = t.unrefined();
        let ok = match (t, v) {
            (Type::Base(b), v) => matches!(
                (b, v),
                (BaseTy::Int, Value::Int(_))
                    | (BaseTy::Bool, Value::Bool(_))
                    | (BaseTy::Str, Value::Str(_))
                    | (BaseTy::Unit, Value::Unit)
            ),
            // The type is that of the call, which the machine does not know. It has the ceiling w.
            (Type::Var(_), v) => !v.is_once_only(),
            (Type::Fun { params, .. }, v) => {
                let takes = match v {
                    Value::Fn(c) => match &c.term.kind {
                        TermKind::Fn { params, .. } => Some(params.len()),
                        _ => None,
                    },
                    Value::Global(g) => self.defs.get(g).copied(),
                    _ => None,
                };
                takes == Some(params.len())
            }
            (Type::Pair(..), _) => false,
            (Type::Data(d, _), v) => match self.datas.get(d) {
                Some(Data {
                    ctors: Some(ctors),
                    affine,
                }) => {
                    let Value::Data(x) = v else {
                        return Err(wrong(v, t));
                    };
                    ctors.get(&x.ctor) == Some(&x.args.len()) && x.tag.is_some() == *affine
                }
                Some(Data { affine: true, .. }) => {
                    matches!(v, Value::Token(k) if k.kind == *d)
                }
                // A host represents a value of an abstract type that is not affine as it likes.
                Some(Data { affine: false, .. }) | None => !v.is_once_only(),
            },
            (Type::RefCell(_), v) => matches!(v, Value::Loc(n) if *n < locations),
            (Type::Cap(p), v) => matches!(v, Value::Cap(q) if p == q),
            (Type::Hnd { effect, .. }, v) => {
                matches!(v, Value::Handler(h) if h.effect == *effect)
            }
            (Type::Cont { kappa, .. }, v) => {
                matches!(v, Value::Cont(c) if c.tag.is_some() == (*kappa == Kappa::One))
            }
            (Type::Refined { .. }, _) => true,
        };
        match ok {
            true => Ok(()),
            false => Err(wrong(v, t)),
        }
    }
}

fn wrong(v: &Value, t: &Type) -> String {
    format!("{} where `{}` is declared", v.describe(), print::ty(t))
}
