//! verai-core: the core language of VERAI 5.1 (section 2.1, shapes of H.2).
//!
//! The core is in A-normal form: every argument, operand and scrutinee is an [`Atom`]. The surface
//! language elaborates into it (A.7, crate verai-elab), the checker checks it (Appendix C) and the
//! machine runs it (Appendix B). [`print`] gives its printed form, which is what golden tests
//! compare.
//!
//! Three things are added to the shapes of H.2 (DECISIONS.md D-017 and D-022). Every [`Term`] has the
//! span of the source it comes from, so that a run that gets stuck can say where. The application of
//! a primitive with a name has the type and row arguments of the primitive. And an effect that the
//! host handles says so (H.5).

#![deny(missing_docs)]

mod mult;
pub mod print;
mod program;
mod subst;
mod term;
mod ty;

pub use mult::{Kappa, Mult, RowKind};
pub use num_bigint::BigInt;
pub use program::{CtorDecl, DataDecl, Def, EffectDecl, OpDecl, PrimDecl, Program};
pub use subst::Subst;
pub use term::{Arm, Atom, CorePat, Lit, OpClause, PrimOp, Term, TermKind};
pub use ty::{PTerm, Param, Pred, Row, Type};

use std::fmt;
use std::sync::Arc;

/// A name of the core: a variable, a definition, a constructor, a label, and so on. Cheap to clone.
///
/// Names made by the elaborator contain `$`, which no source identifier can.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(Arc<str>);

impl Id {
    /// The name spelled `s`.
    pub fn new(s: &str) -> Id {
        Id(Arc::from(s))
    }

    /// The binder that binds nothing: `_`.
    pub fn wildcard() -> Id {
        Id::new("_")
    }

    /// True for `_`, which is never referred to.
    pub fn is_wildcard(&self) -> bool {
        &*self.0 == "_"
    }

    /// The spelling.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// True if both are the same allocation, which is a fast sufficient test for equality.
    pub fn same(&self, other: &Id) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// What the names begin with that the checker makes for parameters without one (C.1). Neither this
/// nor [`NO_NAME`] is the name of a variable of an accepted program.
pub const UNNAMED: &str = "_ ";

/// What stands for a parameter without a name where two types are compared.
pub const NO_NAME: &str = "$";

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for Id {
    fn from(s: &str) -> Id {
        Id::new(s)
    }
}
