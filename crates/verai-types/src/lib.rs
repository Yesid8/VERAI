//! verai-types: the core checker of VERAI 5.1 (Appendix C, B.5; H.4).
//!
//! [`check_program`] checks a core program by the rules of Appendix C. It takes nothing from the
//! elaborator: every type that a rule needs and cannot compute is written in the core, and what the
//! elaborator wrote is checked like anything else.
//!
//! It runs in mode NoRefinements (P.5): no obligation is generated. Multiplicities are read and not
//! counted yet, so what it accepts is well-typed and may still use a resource twice.
//!
//! The elaborator uses the parts that do not judge a term: [`Datas`], [`Scheme`], and the unification
//! of rows in [`rows`].

#![deny(missing_docs)]

mod check;
mod ctx;
mod env;
mod program;
pub mod rows;
mod wf;

pub use check::{check, infer, no_equality, subtype, widened};
pub use ctx::{Ctx, Delta, Goal};
pub use env::{Datas, Env, Scheme, ceil, is_primitive};
pub use program::{Checked, STACK_SIZE, check_program, main, main_signature};
