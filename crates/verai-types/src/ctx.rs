//! The context Gamma (C.1, H.2) and the goals of holes.

use std::collections::{BTreeMap, HashMap};
use verai_core::{Id, Mult, NO_NAME, Row, RowKind, Type, UNNAMED};

/// A context: the variables in scope with their multiplicities and types, and the type and row
/// parameters of the definition. The hypotheses of 4.2 join it at stage 3.
#[derive(Clone, Debug, Default)]
pub struct Ctx {
    /// The type parameters.
    pub ty_vars: Vec<Id>,
    /// The row parameters with their kinds.
    pub row_vars: Vec<(Id, RowKind)>,
    bindings: Vec<(Id, Mult, Type)>,
    /// Where each variable is in `bindings`.
    index: HashMap<Id, usize>,
}

impl Ctx {
    /// A context with these type and row parameters and no variable.
    pub fn new(ty_vars: &[Id], row_vars: &[(Id, RowKind)]) -> Ctx {
        Ctx {
            ty_vars: ty_vars.to_vec(),
            row_vars: row_vars.to_vec(),
            ..Ctx::default()
        }
    }

    /// Adds the binder `x:m t`; `_` binds nothing. False if `x` is already in scope, or is a name that the
    /// checker makes ([`is_reserved`]): no name of the core hides another, so that a name in a type means
    /// one thing.
    #[must_use]
    pub fn push(&mut self, x: &Id, m: Mult, t: Type) -> bool {
        if !x.is_wildcard() {
            if is_reserved(x) || self.index.contains_key(x) {
                return false;
            }
            self.index.insert(x.clone(), self.bindings.len());
        }
        self.bindings.push((x.clone(), m, t));
        true
    }

    /// How many binders there are.
    pub fn len(&self) -> usize {
        self.bindings.len()
    }

    /// True if there is no binder.
    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    /// Removes the binders after the first `n`. They are the result, innermost first.
    pub fn pop(&mut self, n: usize) -> Vec<(Id, Mult, Type)> {
        let mut gone = self.bindings.split_off(n.min(self.bindings.len()));
        gone.iter().for_each(|(x, ..)| {
            self.index.remove(x);
        });
        gone.reverse();
        gone
    }

    /// The binder of `x`.
    pub fn get(&self, x: &Id) -> Option<(Mult, &Type)> {
        let (_, m, t) = self.bindings.get(*self.index.get(x)?)?;
        Some((*m, t))
    }

    /// The binders, outermost first.
    pub fn bindings(&self) -> &[(Id, Mult, Type)] {
        &self.bindings
    }
}

/// True if `x` is a name that the checker makes for itself, which no variable of a program may have (C.1):
/// a parameter in the comparison of two function types, one that has no name, and `$` for one that has no
/// name where two types must be equal. A free name of a well-formed type is always in the context, so to
/// keep these names out of it is enough.
pub(crate) fn is_reserved(x: &Id) -> bool {
    x.as_str() == NO_NAME || x.as_str().starts_with(COMPARED) || x.as_str().starts_with(UNNAMED)
}

/// What the names of parameters that are compared begin with.
pub(crate) const COMPARED: &str = "parameter ";

/// What a hole has to be filled with (Definition 5.1).
#[derive(Clone, Debug)]
pub struct Goal {
    /// The context at the hole.
    pub ctx: Ctx,
    /// The type expected.
    pub ty: Type,
    /// The row expected.
    pub row: Row,
}

/// The goals of the holes of a program. Outside a TCLP session it is empty, and every hole is E-106.
#[derive(Clone, Debug, Default)]
pub struct Delta(pub BTreeMap<Id, Goal>);
