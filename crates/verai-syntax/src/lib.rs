//! verai-syntax: lexer, parser, surface AST and pretty-printer of VERAI 5.1 (Appendix A).
//!
//! So far this crate holds:
//!
//! - the diagnostic types that every VERAI crate, and AURA's front end, share: [`Span`], [`Code`]
//!   and [`Diag`] (H.2). They live here because this is the crate everything else depends on
//!   (DECISIONS.md D-005);
//! - the lexer of A.1: [`lex`] turns source text into [`Token`]s, and [`lex_with_keywords`] does
//!   the same for a client front end that registers extra keywords (H.3);
//! - the parser of A.2 to A.6 and the surface AST ([`ast`]): the entry points of H.3 are the
//!   `parse_*` methods of [`Parser`], a client front end extends the grammar through
//!   [`SyntaxExt`], and [`parse_source`] lexes and parses a program;
//! - the pretty-printer ([`printer`]), the inverse of the parser up to layout (H.3):
//!   [`print_program`] prints a tree, [`format_source`] formats a source text and keeps its
//!   comments, and a client prints its own nodes through [`PrintExt`].

#![deny(missing_docs)]

pub mod ast;
pub mod diag;
pub mod lexer;
pub mod parser;
pub mod printer;
pub mod span;
pub mod token;

pub use ast::{Ext, NoExt, Program};
pub use diag::{Code, Diag, Group, Model, ModelEntry, Note, Severity};
pub use lexer::{Lexed, lex, lex_with_keywords};
pub use parser::{
    MAX_NESTING, PARSE_STACK_SIZE, Parser, Plain, SyntaxExt, on_deep_stack, on_stack,
    parse_fragment, parse_source, parse_source_with,
};
pub use printer::{
    PrintExt, Printer, format_source, format_source_with, print_expr, print_program,
    print_program_with, quote,
};
pub use span::{FileId, Span};
pub use token::{Keyword, ReservedTy, Sym, Token, TokenKind};
