//! verai-syntax: lexer, parser, surface AST and pretty-printer of VERAI 5.1 (Appendix A).
//!
//! So far this crate holds:
//!
//! - the diagnostic types that every VERAI crate, and AURA's front end, share: [`Span`], [`Code`]
//!   and [`Diag`] (H.2). They live here because this is the crate everything else depends on
//!   (DECISIONS.md D-005);
//! - the lexer of A.1: [`lex`] turns source text into [`Token`]s, and [`lex_with_keywords`] does
//!   the same for a client front end that registers extra keywords (H.3).
//!
//! The parser and the pretty-printer are stage 0 tasks still to come.

#![deny(missing_docs)]

pub mod diag;
pub mod lexer;
pub mod span;
pub mod token;

pub use diag::{Code, Diag, Group, Model, ModelEntry, Note, Severity};
pub use lexer::{Lexed, lex, lex_with_keywords};
pub use span::{FileId, Span};
pub use token::{Keyword, ReservedTy, Sym, Token, TokenKind};
