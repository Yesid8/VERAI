//! aura-syntax: the lexer, the parser and the pretty-printer of AURA 3.3 (Appendix A), and the
//! diagnostics of Appendix D.
//!
//! AURA's surface syntax is VERAI's with declarations and expressions added, and this crate holds only
//! what is added (H.0): the tokens, the productions and the tree of the rest are those of
//! [`verai_syntax`], reached through its extension points (VERAI 5.1 H.3). A production of VERAI is
//! never copied here (R-17).
//!
//! - [`lexer`]: the lexical additions of A.1 over the tokens of VERAI's lexer;
//! - [`ast`]: the nodes of A.2 to A.6, which go in the `Ext` variants of VERAI's tree;
//! - [`parser`]: [`parse`], from text to tree, with the first error of every declaration;
//! - [`printer`]: [`print`], from tree to text, the inverse up to layout;
//! - [`visit`]: walking the expressions of a tree, inside AURA's nodes too;
//! - [`diag`]: [`Diag`], the one error type of the AURA crates.

#![deny(missing_docs)]

pub mod ast;
pub mod diag;
pub mod lexer;
pub mod parser;
pub mod printer;
pub mod visit;

pub use ast::Aura;
pub use diag::{Code, Diag, Repair, Severity, UiCode};
pub use lexer::KEYWORDS;
pub use parser::parse;
pub use printer::print;
