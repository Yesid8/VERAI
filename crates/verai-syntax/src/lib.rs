//! verai-syntax: lexer, parser, surface AST and pretty-printer of VERAI 5.1 (Appendix A).
//!
//! So far this crate holds the diagnostic types that every VERAI crate, and AURA's front end,
//! share: [`Span`], [`Code`] and [`Diag`] (H.2). They live here because this is the crate everything
//! else depends on (DECISIONS.md D-005). The lexer and parser are stage 0 tasks still to come.

#![deny(missing_docs)]

pub mod diag;
pub mod span;

pub use diag::{Code, Diag, Group, Model, ModelEntry, Note, Severity};
pub use span::{FileId, Span};
