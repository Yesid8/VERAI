//! verai-eval: the abstract machine of Appendix B, with its instrumented semantics, the primitives of
//! Appendix P and the host interface of H.5.
//!
//! [`Machine`] runs a core program. What the program does to the outside goes through a [`World`]:
//! [`Computer`] is the real one and [`Rehearsal`] one for tests. A program that embeds the
//! interpreter extends it with a [`Host`].
//!
//! The depth of a computation is limited by memory and not by the stack of the interpreter: no
//! function here calls itself on the terms, the values or the frames of a run.

#![deny(missing_docs)]

mod given;
mod host;
mod int;
mod kont;
mod machine;
mod memory;
mod prims;
mod value;
mod world;

pub use host::{Host, HostAction, NoHost, PrimResult, Suspended};
pub use int::Int;
pub use machine::{DEFAULT_LIMIT, Machine, Outcome, RULES, Store};
pub use prims::PRIMITIVES;
pub use value::{
    Closure, ContValue, DataValue, HandlerValue, PairValue, Tag, Tags, Text, Token, Value,
};
pub use world::{Computer, Rehearsal, World};
