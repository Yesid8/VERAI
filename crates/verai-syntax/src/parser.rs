//! The parser of VERAI 5.1 (Appendix A.2 to A.6, and the contract of H.3).
//!
//! A recursive-descent parser over the tokens of [`crate::lexer`]. The entry points of H.3 are the
//! methods [`Parser::parse_program`], [`Parser::parse_decl`], [`Parser::parse_expr`],
//! [`Parser::parse_type`], [`Parser::parse_pattern`] and [`Parser::parse_pred`], each usable on a
//! token stream positioned by the caller. A client front end registers extra keywords and three
//! hooks through [`SyntaxExt`]; [`parse_source`] and [`parse_fragment`] lex and parse text.
//!
//! The parser never panics and never backtracks. Errors are [`Diag`]s: E-103 (unexpected token),
//! E-104 (unbalanced delimiter, or `match` without `end`), E-105 (keyword or reserved type name
//! where an identifier is required) and E-107 (nesting depth beyond the limit). Two places of A.3
//! and A.6 where a production cannot be chosen from the next token are parsed through a cover form
//! (see [`Parser::parse_type`] and the predicate atoms), and chains of `let`, `if`, `fn`,
//! `handle`, `;`, `do`, prefix operators and postfix suffixes are parsed by iteration, so that a
//! long function body does not deepen the recursion. A syntax error is found at the first token
//! at which no production can continue: where a token commits to a production (the `-` of a unary
//! arrow, the `.` of a field), the parser takes it and reports what is missing after it.
//!
//! **Nesting limit** (A.6, DECISIONS.md D-007 and D-009). Reading a declaration from left to
//! right, its depth exceeds the limit at the first token after which every declaration that begins
//! with the tokens read so far nests more than [`MAX_NESTING`] deep, and the first fault is the
//! one reported: E-107 at that token, or the syntax error if it comes first. The parser computes
//! that depth as it reads. It counts the phrases open around the current position, and each time
//! it consumes a token it checks the depth that the token makes certain:
//! - a token that opens a phrase puts it one level below the phrases open around it, and if every
//!   completion of that phrase contains another phrase (after `let`, `if`, `!` or `{`, but not
//!   after the `(` of `()`), that one is a level further down;
//! - an operator or a postfix suffix opens a phrase that encloses the phrase just finished, which
//!   moves one level down with everything inside it; the deepest level inside each finished phrase
//!   is kept for this;
//! - a token after which a phrase must follow (the `(` of a constructor application, which cannot
//!   be empty) puts that phrase one level below the phrase that contains it.
//!
//! So the parser stops at the token where the depth is exceeded, never builds a tree deeper than
//! the limit, and needs stack in proportion to the limit. The functions that parse text
//! ([`parse_source`], [`parse_source_with`], [`parse_fragment`]) run on a thread of
//! [`PARSE_STACK_SIZE`] bytes; a caller of the `Parser` methods should give its own thread as much.

use crate::ast::*;
use crate::diag::{Code, Diag, Note};
use crate::lexer::lex_with_keywords;
use crate::span::{FileId, Span};
use crate::token::{Keyword, ReservedTy, Sym, Token, TokenKind};
use std::cell::Cell;

/// The largest nesting depth (A.6) of an accepted program (DECISIONS.md D-007, D-009).
pub const MAX_NESTING: usize = 1024;

/// The stack of the thread on which [`parse_source`], [`parse_source_with`] and
/// [`parse_fragment`] run (D-009). It holds the deepest recursion the parser reaches before the
/// depth exceeds [`MAX_NESTING`], with more than half to spare: measured at most 27 MiB in a build
/// without optimisation, about 5 MiB with it. Only what is used is committed by the operating
/// system.
pub const PARSE_STACK_SIZE: usize = 64 << 20;

fn too_deep(span: Span, limit: usize) -> Diag {
    Diag::new(
        Code::E107,
        span,
        format!("nesting deeper than {limit} levels (A.6)"),
    )
}

/// Runs `f` on a thread with a stack of [`PARSE_STACK_SIZE`] bytes, or on this thread if no thread
/// can be started.
///
/// Every pass that recurses on a tree of the accepted depth (A.6) needs such a stack: the parser, the
/// printer, and most passes of the later crates.
pub fn on_deep_stack<T: Send>(f: impl Fn() -> T + Sync) -> T {
    on_stack(PARSE_STACK_SIZE, f)
}

thread_local! {
    /// Where the stack of this thread begins, and its size, if [`on_stack`] made it.
    static STACK: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

/// More or less where the stack is now.
#[inline(never)]
fn stack_now() -> usize {
    let here = 0_u8;
    std::ptr::from_ref(std::hint::black_box(&here)).addr()
}

/// [`on_deep_stack`] with a stack of `size` bytes, for the passes that need more. If this thread has a
/// stack made here with that much left, `f` runs on it: a thread for each pass costs more than most
/// passes.
pub fn on_stack<T: Send>(size: usize, f: impl Fn() -> T + Sync) -> T {
    let (start, all) = STACK.get();
    if all.saturating_sub(start.abs_diff(stack_now())) >= size {
        return f();
    }
    std::thread::scope(|scope| {
        let spawned = std::thread::Builder::new()
            .name("verai-parse".into())
            .stack_size(size)
            .spawn_scoped(scope, || {
                STACK.set((stack_now(), size));
                f()
            });
        match spawned {
            Ok(handle) => match handle.join() {
                Ok(value) => value,
                // The parser does not panic; if it ever did, the panic continues here.
                Err(payload) => std::panic::resume_unwind(payload),
            },
            Err(_) => f(),
        }
    })
}

/// A client front end's extension of the grammar (H.3).
///
/// The client registers extra keywords, which the lexer reads as [`TokenKind::ExtKeyword`], and
/// three hooks. The parser calls a hook when the next token is one of the client's keywords in the
/// position of a declaration, a primary expression or a type atom. A hook that recognises the
/// construct consumes it and returns `Some`; one that does not returns `None` without consuming any
/// token, and the parser reports what it expected (or, in the argument list of a type application,
/// ends the list).
pub trait SyntaxExt: Sized {
    /// The client's node types.
    type Ext: Ext;

    /// The client's keywords.
    fn keywords(&self) -> &[&str];

    /// Parses a client declaration starting at the client keyword under the cursor.
    fn parse_decl(
        &self,
        p: &mut Parser<'_, Self>,
    ) -> Option<Result<<Self::Ext as Ext>::Decl, Diag>>;

    /// Parses a client expression in the position of `primary`.
    fn parse_primary(
        &self,
        p: &mut Parser<'_, Self>,
    ) -> Option<Result<<Self::Ext as Ext>::Expr, Diag>>;

    /// Parses a client type in the position of `tyatom`.
    fn parse_ty_atom(
        &self,
        p: &mut Parser<'_, Self>,
    ) -> Option<Result<<Self::Ext as Ext>::Ty, Diag>>;
}

/// No extension: the grammar of Appendix A alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Plain;

impl SyntaxExt for Plain {
    type Ext = NoExt;

    fn keywords(&self) -> &[&str] {
        &[]
    }

    fn parse_decl(&self, _: &mut Parser<'_, Self>) -> Option<Result<NoExt, Diag>> {
        None
    }

    fn parse_primary(&self, _: &mut Parser<'_, Self>) -> Option<Result<NoExt, Diag>> {
        None
    }

    fn parse_ty_atom(&self, _: &mut Parser<'_, Self>) -> Option<Result<NoExt, Diag>> {
        None
    }
}

/// Lexes and parses a whole program of plain VERAI.
///
/// Lexical errors are returned alone, since the parser would only repeat them; otherwise every
/// declaration that fails contributes its first error.
pub fn parse_source(file: FileId, src: &str) -> Result<Program, Vec<Diag>> {
    parse_source_with(file, src, &Plain)
}

/// Lexes `src` with the client's keywords and parses it as a program, calling the client's hooks.
pub fn parse_source_with<S>(file: FileId, src: &str, ext: &S) -> Result<Program<S::Ext>, Vec<Diag>>
where
    S: SyntaxExt + Sync,
    Program<S::Ext>: Send,
{
    on_deep_stack(|| {
        let lexed = lex_with_keywords(file, src, ext.keywords());
        if !lexed.diags.is_empty() {
            return Err(lexed.diags);
        }
        Parser::new(&lexed.tokens, ext).parse_program()
    })
}

/// Lexes `src` and parses it with `f`, which must consume the whole input.
///
/// For example `parse_fragment(file, "x + 1", |p| p.parse_expr())`.
pub fn parse_fragment<T: Nesting + Send>(
    file: FileId,
    src: &str,
    f: impl Fn(&mut Parser<'_, Plain>) -> Result<T, Diag> + Sync,
) -> Result<T, Vec<Diag>> {
    on_deep_stack(|| {
        let lexed = lex_with_keywords(file, src, &[]);
        if !lexed.diags.is_empty() {
            return Err(lexed.diags);
        }
        let mut p = Parser::new(&lexed.tokens, &Plain);
        let value = f(&mut p).map_err(|d| vec![d])?;
        if !matches!(p.peek().kind, TokenKind::Eof) {
            return Err(vec![p.unexpected("end of input")]);
        }
        Ok(value)
    })
}

/// A parser positioned in a token stream.
pub struct Parser<'a, S: SyntaxExt = Plain> {
    tokens: &'a [Token],
    pos: usize,
    ext: &'a S,
    /// Returned by [`Parser::peek`] past the end of `tokens`, so that a stream without its final
    /// [`TokenKind::Eof`] cannot make the parser index out of bounds.
    eof: Token,
    /// The span of the last token consumed.
    last: Span,
    /// The delimiters opened and not yet closed, innermost last, to tell E-104 from E-103.
    open: Vec<(Sym, Span)>,
    /// The levels of recursion of the `parse_*` entry points, a guard against exhausting the stack
    /// that the depth check makes redundant: it would fire only if that check missed a level.
    depth: usize,
    /// The nesting depth (A.6) above which a declaration is rejected.
    limit: usize,
    /// The phrases open around the current position: a phrase that starts here is at depth
    /// `nest + 1`.
    nest: usize,
    /// The deepest level reached since the last [`Parser::window`].
    peak: usize,
}

/// The parser of one suffix of `postfix`, given the expression it follows and that expression's
/// deepest level.
type Suffix<'a, S> = fn(
    &mut Parser<'a, S>,
    Expr<<S as SyntaxExt>::Ext>,
    usize,
) -> Result<Expr<<S as SyntaxExt>::Ext>, Diag>;

/// The type and row arguments of `postfix '[' tyargs ']'`.
type TyArgs<X> = (Vec<Ty<X>>, Vec<Row>);

/// One pending construct of an expression whose last part extends to the right (A.4).
enum Frame<X: Ext> {
    Let {
        start: Span,
        lhs: LetLhs<X>,
        rhs: Expr<X>,
    },
    If {
        start: Span,
        cond: Expr<X>,
        then: Expr<X>,
    },
    Fn {
        start: Span,
        params: Vec<Param<X>>,
        ret: Option<Box<Ty<X>>>,
        row: Option<Box<Row>>,
    },
    Handle {
        start: Span,
        body: Expr<X>,
    },
    Seq {
        lhs: Expr<X>,
    },
}

/// What one step of [`Parser::parse_expr`] read: a construct whose last part is still to come,
/// or the expression that ends the chain.
enum Step<X: Ext> {
    Push(Frame<X>),
    Done(Expr<X>),
}

/// What a type that starts with `(` turned out to be.
enum ParenTy<X: Ext> {
    /// A function type, complete.
    Fun(Ty<X>),
    /// A parenthesised or pair type: a `tyapp` that a unary arrow may still follow.
    Atom(Ty<X>),
}

/// Precedence of the comparison operators among the binary operators of A.4.
const PREC_CMP: u8 = 3;
/// Precedence of `+`, `-` (and in expressions `++`).
const PREC_ADD: u8 = 4;
/// Precedence of `*`, `/` and `%`.
const PREC_MUL: u8 = 5;

/// A binary operator of A.4 and its precedence: `||` 1, `&&` 2, comparisons 3, `+ - ++` 4,
/// `* / %` 5.
fn expr_binop(kind: &TokenKind) -> Option<(BinOp, u8)> {
    let TokenKind::Sym(s) = kind else { return None };
    Some(match s {
        Sym::OrOr => (BinOp::Or, 1),
        Sym::AndAnd => (BinOp::And, 2),
        Sym::Plus => (BinOp::Add, PREC_ADD),
        Sym::Minus => (BinOp::Sub, PREC_ADD),
        Sym::PlusPlus => (BinOp::Concat, PREC_ADD),
        Sym::Star => (BinOp::Mul, PREC_MUL),
        Sym::Slash => (BinOp::Div, PREC_MUL),
        Sym::Percent => (BinOp::Mod, PREC_MUL),
        _ => return cmp_op(kind).map(|op| (op, PREC_CMP)),
    })
}

fn join(a: Span, b: Span) -> Span {
    a.join(b).unwrap_or(a)
}

fn closer_of(open: Sym) -> Sym {
    match open {
        Sym::LParen => Sym::RParen,
        Sym::LBracket => Sym::RBracket,
        _ => Sym::RBrace,
    }
}

fn is_closer(kind: &TokenKind) -> Option<Sym> {
    match kind {
        TokenKind::Sym(s @ (Sym::RParen | Sym::RBracket | Sym::RBrace)) => Some(*s),
        _ => None,
    }
}

fn cmp_op(kind: &TokenKind) -> Option<BinOp> {
    match kind {
        TokenKind::Sym(Sym::Eq) => Some(BinOp::Eq),
        TokenKind::Sym(Sym::NotEq) => Some(BinOp::Ne),
        TokenKind::Sym(Sym::Lt) => Some(BinOp::Lt),
        TokenKind::Sym(Sym::Le) => Some(BinOp::Le),
        TokenKind::Sym(Sym::Gt) => Some(BinOp::Gt),
        TokenKind::Sym(Sym::Ge) => Some(BinOp::Ge),
        _ => None,
    }
}

fn base_ty(t: ReservedTy) -> Option<BaseTy> {
    match t {
        ReservedTy::Int => Some(BaseTy::Int),
        ReservedTy::Bool => Some(BaseTy::Bool),
        ReservedTy::Str => Some(BaseTy::Str),
        ReservedTy::Unit => Some(BaseTy::Unit),
        _ => None,
    }
}

impl<'a, S: SyntaxExt> Parser<'a, S> {
    /// A parser at the start of `tokens`, which should end with [`TokenKind::Eof`] as the lexer's
    /// output does.
    pub fn new(tokens: &'a [Token], ext: &'a S) -> Self {
        Self::at(tokens, 0, ext)
    }

    /// A parser at position `pos` of `tokens` (H.3: a token stream positioned by the caller).
    pub fn at(tokens: &'a [Token], pos: usize, ext: &'a S) -> Self {
        let end = tokens.last().map_or(Span::point(FileId(0), 0), |t| {
            Span::point(t.span.file(), t.span.end())
        });
        let eof = Token {
            kind: TokenKind::Eof,
            span: end,
        };
        let last = tokens.get(pos.saturating_sub(1)).map_or(end, |t| t.span);
        Parser {
            tokens,
            pos,
            ext,
            eof,
            last,
            open: Vec::new(),
            depth: 0,
            limit: MAX_NESTING,
            nest: 0,
            peak: 0,
        }
    }

    /// The same parser with another nesting limit, for tests of the rule of A.6 at small depths.
    #[doc(hidden)]
    pub fn with_nesting_limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }

    // ---- cursor ------------------------------------------------------------------------------

    /// The position of the next token in the stream.
    pub fn pos(&self) -> usize {
        self.pos
    }

    /// The next token. At or past the end of the stream, an end-of-input token.
    pub fn peek(&self) -> &Token {
        self.peek_nth(0)
    }

    /// The token `n` places after the next one.
    pub fn peek_nth(&self, n: usize) -> &Token {
        self.tokens.get(self.pos + n).unwrap_or(&self.eof)
    }

    /// The client extension this parser calls.
    pub fn ext(&self) -> &'a S {
        self.ext
    }

    /// Consumes the next token and returns it. At the end of input it stays there.
    pub fn bump(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
        self.last = tok.span;
        tok
    }

    /// The span from `start` to the end of the last token consumed.
    pub fn span_from(&self, start: Span) -> Span {
        join(start, self.last)
    }

    /// True if the next token is the symbol `s`.
    pub fn at_sym(&self, s: Sym) -> bool {
        self.peek().kind.is_sym(s)
    }

    /// True if the next token is the keyword `k`.
    pub fn at_keyword(&self, k: Keyword) -> bool {
        self.peek().kind.is_keyword(k)
    }

    /// Consumes the symbol `s` if it is next.
    pub fn eat_sym(&mut self, s: Sym) -> bool {
        let yes = self.at_sym(s);
        if yes {
            self.bump();
        }
        yes
    }

    /// Consumes the keyword `k` if it is next.
    pub fn eat_keyword(&mut self, k: Keyword) -> bool {
        let yes = self.at_keyword(k);
        if yes {
            self.bump();
        }
        yes
    }

    /// Consumes the symbol `s`, which must not be a bracket, or reports what was found instead.
    pub fn expect_sym(&mut self, s: Sym) -> Result<Span, Diag> {
        if self.at_sym(s) {
            Ok(self.bump().span)
        } else {
            Err(self.unexpected(&format!("`{s}`")))
        }
    }

    /// Consumes the keyword `k` or reports what was found instead.
    pub fn expect_keyword(&mut self, k: Keyword) -> Result<Span, Diag> {
        if self.at_keyword(k) {
            Ok(self.bump().span)
        } else {
            Err(self.unexpected(&format!("`{k}`")))
        }
    }

    /// Consumes an opening bracket `(`, `[` or `{` and remembers it until its closer.
    pub fn expect_open(&mut self, s: Sym) -> Result<Span, Diag> {
        let span = self.expect_sym(s)?;
        self.open.push((s, span));
        Ok(span)
    }

    /// Consumes the closer of the innermost bracket opened by [`Parser::expect_open`]. When it is
    /// missing, the error is E-104 if the brackets do not balance and E-103 otherwise.
    pub fn expect_close(&mut self, s: Sym) -> Result<Span, Diag> {
        if self.at_sym(s) {
            if self.open.last().is_some_and(|(o, _)| closer_of(*o) == s) {
                self.open.pop();
            }
            Ok(self.bump().span)
        } else {
            Err(self.unexpected(&format!("`{s}`")))
        }
    }

    /// Consumes an `ident`. A keyword, a client keyword or a reserved type name in its place is
    /// E-105; anything else is E-103.
    pub fn expect_ident(&mut self) -> Result<Name, Diag> {
        let tok = self.peek();
        match &tok.kind {
            TokenKind::Ident(s) => {
                let name = Name {
                    text: s.clone(),
                    span: tok.span,
                };
                self.bump();
                Ok(name)
            }
            TokenKind::Keyword(_) | TokenKind::ExtKeyword(_) | TokenKind::ReservedTy(_) => {
                Err(Diag::new(
                    Code::E105,
                    tok.span,
                    format!("{} cannot be used as an identifier", tok.kind),
                ))
            }
            _ => Err(self.unexpected("an identifier")),
        }
    }

    /// Consumes a `tyid`. A keyword, a client keyword or a reserved type name in its place is
    /// E-105; anything else is E-103.
    pub fn expect_tyid(&mut self) -> Result<Name, Diag> {
        let tok = self.peek();
        match &tok.kind {
            TokenKind::TyId(s) => {
                let name = Name {
                    text: s.clone(),
                    span: tok.span,
                };
                self.bump();
                Ok(name)
            }
            TokenKind::Keyword(_) | TokenKind::ExtKeyword(_) | TokenKind::ReservedTy(_) => {
                Err(Diag::new(
                    Code::E105,
                    tok.span,
                    format!("{} cannot be used as a type name", tok.kind),
                ))
            }
            _ => Err(self.unexpected("a type name")),
        }
    }

    /// The diagnostic for an unexpected next token, given what was expected there.
    ///
    /// E-104 when the brackets do not balance: the input ends inside a bracket, or the next token
    /// closes a bracket that is not the innermost one open. E-103 otherwise.
    pub fn unexpected(&self, expected: &str) -> Diag {
        let tok = self.peek();
        if matches!(tok.kind, TokenKind::Eof)
            && let Some(&(o, span)) = self.open.last()
        {
            return Diag::new(Code::E104, span, format!("unclosed `{o}`")).with_note(Note {
                span: Some(tok.span),
                msg: format!("expected {expected} before the end of input"),
            });
        }
        if let Some(c) = is_closer(&tok.kind) {
            match self.open.last() {
                Some(&(o, _)) if closer_of(o) == c => {}
                Some(&(o, span)) => {
                    return Diag::new(
                        Code::E104,
                        tok.span,
                        format!("`{c}` does not close the `{o}` that is open"),
                    )
                    .with_note(Note {
                        span: Some(span),
                        msg: format!("`{o}` opened here"),
                    });
                }
                None => {
                    return Diag::new(Code::E104, tok.span, format!("unmatched `{c}`"));
                }
            }
        }
        Diag::new(
            Code::E103,
            tok.span,
            format!("expected {expected}, found {}", tok.kind),
        )
    }

    /// Enters one of the `parse_*` entry points; returns the number of open phrases, which
    /// [`Parser::leave`] restores whatever happened inside.
    fn enter(&mut self) -> Result<usize, Diag> {
        // Each entry point is entered at most twice per level of nesting (a predicate and the term
        // it consists of), so within the limit this never fires.
        if self.depth >= 2 * self.limit + 64 {
            return Err(too_deep(self.peek().span, self.limit));
        }
        self.depth += 1;
        Ok(self.nest)
    }

    fn leave<T>(&mut self, nest: usize, r: Result<T, Diag>) -> Result<T, Diag> {
        self.depth -= 1;
        self.nest = nest;
        r
    }

    // ---- the nesting depth of A.6 ------------------------------------------------------------
    //
    // Each method below is called right after the token that makes a phrase certain has been
    // consumed, and checks the depth of that phrase: E-107 at that token if it is beyond the limit.

    /// The tokens read so far put a phrase at depth `d`.
    fn reach(&mut self, d: usize) -> Result<(), Diag> {
        if d > self.limit {
            return Err(too_deep(self.last, self.limit));
        }
        self.peak = self.peak.max(d);
        Ok(())
    }

    /// A phrase that contains no phrase, such as `x` or `Cap[E]`, starts here.
    fn leaf(&mut self) -> Result<(), Diag> {
        self.reach(self.nest + 1)
    }

    /// A phrase starts here and stays open until [`Parser::close`]. With `need`, every completion
    /// of it contains a phrase.
    fn open(&mut self, need: bool) -> Result<(), Diag> {
        self.reach(self.nest + 1 + usize::from(need))?;
        self.nest += 1;
        Ok(())
    }

    fn close(&mut self) {
        self.nest -= 1;
    }

    /// The phrase that just started with a leaf (a constructor or type name) goes on with phrases
    /// inside it, until [`Parser::close`].
    fn extend(&mut self) {
        self.nest += 1;
    }

    /// The open phrase must contain a phrase still to come.
    fn require(&mut self) -> Result<(), Diag> {
        self.reach(self.nest + 1)
    }

    /// An operator or suffix opens a phrase around the phrase just finished, whose deepest level
    /// was `peak`: that phrase moves one level down. Open until [`Parser::close`].
    fn wrap(&mut self, peak: usize) -> Result<(), Diag> {
        self.reach(peak + 1)?;
        self.nest += 1;
        Ok(())
    }

    /// Starts measuring the deepest level of the phrase about to be read; returns what
    /// [`Parser::end_window`] needs to go on measuring the enclosing one.
    fn window(&mut self) -> usize {
        std::mem::replace(&mut self.peak, 0)
    }

    /// The deepest level reached since [`Parser::window`] returned `outer`.
    fn end_window(&mut self, outer: usize) -> usize {
        let inner = self.peak;
        self.peak = inner.max(outer);
        inner
    }

    fn mult(&mut self) -> Option<MultAnn> {
        let tok = self.peek();
        let mult = match &tok.kind {
            TokenKind::Int(s) if s == "0" => Mult::Zero,
            TokenKind::Int(s) if s == "1" => Mult::One,
            TokenKind::Keyword(Keyword::W) => Mult::Many,
            _ => return None,
        };
        let span = tok.span;
        self.bump();
        Some(MultAnn { mult, span })
    }

    // ---- A.2 declarations --------------------------------------------------------------------

    /// `program ::= decl*`, to the end of the input.
    ///
    /// After an error the parser skips to the next token that can start a declaration and goes
    /// on, so the result holds the first fault of every declaration that failed (A.6).
    pub fn parse_program(&mut self) -> Result<Program<S::Ext>, Vec<Diag>> {
        let mut decls = Vec::new();
        let mut diags = Vec::new();
        while !matches!(self.peek().kind, TokenKind::Eof) {
            let start = self.pos;
            self.nest = 0;
            self.peak = 0;
            match self.parse_decl() {
                Ok(d) => decls.push(d),
                Err(d) => {
                    diags.push(d);
                    self.recover(start);
                }
            }
        }
        if diags.is_empty() {
            Ok(Program { decls })
        } else {
            Err(diags)
        }
    }

    fn starts_decl(&self) -> bool {
        match &self.peek().kind {
            TokenKind::Keyword(
                Keyword::Affine
                | Keyword::Type
                | Keyword::Alias
                | Keyword::Effect
                | Keyword::Permission
                | Keyword::Primitive
                | Keyword::Total
                | Keyword::Def,
            ) => true,
            TokenKind::Keyword(Keyword::Multishot) => {
                self.peek_nth(1).kind.is_keyword(Keyword::Effect)
            }
            _ => false,
        }
    }

    /// Skips to the next token after `start` (where the failed declaration began) that can start a
    /// declaration. The token of the error itself may be one, as in `def f() : Int = (1 def g...`.
    fn recover(&mut self, start: usize) {
        self.open.clear();
        self.depth = 0;
        self.nest = 0;
        while !matches!(self.peek().kind, TokenKind::Eof) {
            if self.pos > start && self.starts_decl() {
                return;
            }
            self.bump();
        }
    }

    /// `decl ::= typedecl | aliasdecl | effectdecl | permdecl | primdecl | defdecl`, or a client
    /// declaration through [`SyntaxExt::parse_decl`].
    pub fn parse_decl(&mut self) -> Result<Decl<S::Ext>, Diag> {
        let start = self.peek().span;
        let kind = match &self.peek().kind {
            TokenKind::Keyword(Keyword::Affine | Keyword::Type) => {
                DeclKind::Type(self.type_decl()?)
            }
            TokenKind::Keyword(Keyword::Alias) => DeclKind::Alias(self.alias_decl()?),
            TokenKind::Keyword(Keyword::Multishot | Keyword::Effect) => {
                DeclKind::Effect(self.effect_decl()?)
            }
            TokenKind::Keyword(Keyword::Permission) => {
                self.bump();
                DeclKind::Permission(self.expect_tyid()?)
            }
            TokenKind::Keyword(Keyword::Primitive) => DeclKind::Primitive(self.prim_decl()?),
            TokenKind::Keyword(Keyword::Total | Keyword::Def) => DeclKind::Def(self.def_decl()?),
            TokenKind::ExtKeyword(_) => {
                let ext = self.ext;
                match ext.parse_decl(self) {
                    Some(r) => DeclKind::Ext(r?),
                    None => return Err(self.unexpected("a declaration")),
                }
            }
            _ => return Err(self.unexpected("a declaration")),
        };
        Ok(Decl {
            kind,
            span: self.span_from(start),
        })
    }

    fn type_decl(&mut self) -> Result<TypeDecl<S::Ext>, Diag> {
        let affine = self.eat_keyword(Keyword::Affine);
        self.expect_keyword(Keyword::Type)?;
        let name = self.expect_tyid()?;
        let params = self.ident_params();
        let ctors = if self.eat_sym(Sym::Eq) {
            let mut ctors = vec![self.ctor()?];
            while self.eat_sym(Sym::Bar) {
                ctors.push(self.ctor()?);
            }
            Some(ctors)
        } else {
            None
        };
        Ok(TypeDecl {
            affine,
            name,
            params,
            ctors,
        })
    }

    fn ident_params(&mut self) -> Vec<Name> {
        let mut params = Vec::new();
        while let TokenKind::Ident(s) = &self.peek().kind {
            params.push(Name {
                text: s.clone(),
                span: self.peek().span,
            });
            self.bump();
        }
        params
    }

    fn ctor(&mut self) -> Result<Ctor<S::Ext>, Diag> {
        let name = self.expect_tyid()?;
        let start = name.span;
        let mut fields = Vec::new();
        if self.at_sym(Sym::LParen) {
            self.expect_open(Sym::LParen)?;
            fields.push(self.parse_type()?);
            while self.eat_sym(Sym::Comma) {
                fields.push(self.parse_type()?);
            }
            self.expect_close(Sym::RParen)?;
        }
        Ok(Ctor {
            name,
            fields,
            span: self.span_from(start),
        })
    }

    fn alias_decl(&mut self) -> Result<AliasDecl<S::Ext>, Diag> {
        self.expect_keyword(Keyword::Alias)?;
        let name = self.expect_tyid()?;
        let params = self.ident_params();
        self.expect_sym(Sym::Eq)?;
        let ty = self.parse_type()?;
        Ok(AliasDecl { name, params, ty })
    }

    fn effect_decl(&mut self) -> Result<EffectDecl<S::Ext>, Diag> {
        let multishot = self.eat_keyword(Keyword::Multishot);
        self.expect_keyword(Keyword::Effect)?;
        let name = self.expect_tyid()?;
        self.expect_open(Sym::LBrace)?;
        let mut ops = vec![self.op_sig()?];
        while self.eat_sym(Sym::Semi) {
            ops.push(self.op_sig()?);
        }
        self.expect_close(Sym::RBrace)?;
        Ok(EffectDecl {
            multishot,
            name,
            ops,
        })
    }

    fn op_sig(&mut self) -> Result<OpSig<S::Ext>, Diag> {
        let name = self.expect_ident()?;
        let start = name.span;
        self.expect_sym(Sym::Colon)?;
        let arg = self.ty_app()?;
        self.expect_sym(Sym::Arrow)?;
        let ret = self.parse_type()?;
        Ok(OpSig {
            name,
            arg,
            ret,
            span: self.span_from(start),
        })
    }

    fn prim_decl(&mut self) -> Result<PrimDecl<S::Ext>, Diag> {
        self.expect_keyword(Keyword::Primitive)?;
        let name = self.expect_ident()?;
        let tparams = self.tparams()?;
        let params = self.decl_params()?;
        self.expect_sym(Sym::Colon)?;
        let ret = self.parse_type()?;
        let row = self.opt_row()?;
        Ok(PrimDecl {
            name,
            tparams,
            params,
            ret,
            row,
        })
    }

    fn def_decl(&mut self) -> Result<DefDecl<S::Ext>, Diag> {
        let total = self.eat_keyword(Keyword::Total);
        self.expect_keyword(Keyword::Def)?;
        let name = self.expect_ident()?;
        let tparams = self.tparams()?;
        let params = self.decl_params()?;
        self.expect_sym(Sym::Colon)?;
        let ret = self.parse_type()?;
        let row = self.opt_row()?;
        let decreases = if self.eat_keyword(Keyword::Decreases) {
            Some(self.parse_pterm()?)
        } else {
            None
        };
        self.expect_sym(Sym::Eq)?;
        let body = self.parse_expr()?;
        Ok(DefDecl {
            total,
            name,
            tparams,
            params,
            ret,
            row,
            decreases,
            body,
        })
    }

    fn opt_row(&mut self) -> Result<Option<Row>, Diag> {
        if self.eat_sym(Sym::Bang) {
            Ok(Some(self.parse_row()?))
        } else {
            Ok(None)
        }
    }

    /// `tparams?`: empty when there is no bracketed list.
    fn tparams(&mut self) -> Result<Vec<TParam>, Diag> {
        let mut out = Vec::new();
        if self.at_sym(Sym::LBracket) {
            self.expect_open(Sym::LBracket)?;
            out.push(self.tparam()?);
            while self.eat_sym(Sym::Comma) {
                out.push(self.tparam()?);
            }
            self.expect_close(Sym::RBracket)?;
        }
        Ok(out)
    }

    fn tparam(&mut self) -> Result<TParam, Diag> {
        let start = self.peek().span;
        let kind = if self.eat_keyword(Keyword::Multishot) {
            self.expect_keyword(Keyword::Row)?;
            TParamKind::MultishotRow
        } else if self.eat_keyword(Keyword::Row) {
            TParamKind::Row
        } else {
            TParamKind::Type
        };
        let name = self.expect_ident()?;
        Ok(TParam {
            kind,
            name,
            span: self.span_from(start),
        })
    }

    /// `'(' params? ')'`
    fn decl_params(&mut self) -> Result<Vec<Param<S::Ext>>, Diag> {
        self.expect_open(Sym::LParen)?;
        let params = if self.at_sym(Sym::RParen) {
            Vec::new()
        } else {
            self.params()?
        };
        self.expect_close(Sym::RParen)?;
        Ok(params)
    }

    /// `params ::= param (',' param)*`
    fn params(&mut self) -> Result<Vec<Param<S::Ext>>, Diag> {
        let mut params = vec![self.param()?];
        while self.eat_sym(Sym::Comma) {
            params.push(self.param()?);
        }
        Ok(params)
    }

    /// `param ::= ident ':' mult? ty`
    fn param(&mut self) -> Result<Param<S::Ext>, Diag> {
        let name = self.expect_ident()?;
        let start = name.span;
        self.expect_sym(Sym::Colon)?;
        let mult = self.mult();
        let ty = self.parse_type()?;
        Ok(Param {
            name,
            mult,
            ty,
            span: self.span_from(start),
        })
    }

    // ---- A.3 types and rows ------------------------------------------------------------------
    //
    // Stack use. Every nesting level of the input goes through a fixed chain of functions, and a
    // build without optimisation gives each local of a function its own stack slot. So the
    // functions on that chain are kept small: a `match` with many arms picks a helper function
    // and calls it once, rather than doing each arm's work in place.

    /// `ty` (A.3).
    ///
    /// A `(` at the start of a type opens either the parameter list of a function type or a
    /// parenthesised or pair type, and only the token after the matching `)` tells which (A.3).
    /// The parser reads the list as `fparam`s, the cover of both, and decides at the `)`: `->`
    /// makes a function type; otherwise every element must be a plain type.
    pub fn parse_type(&mut self) -> Result<Ty<S::Ext>, Diag> {
        let nest = self.enter()?;
        let r = self.ty();
        self.leave(nest, r)
    }

    fn ty(&mut self) -> Result<Ty<S::Ext>, Diag> {
        let start = self.peek().span;
        let outer = self.window();
        let app = if self.at_sym(Sym::LParen) {
            match self.paren_ty()? {
                ParenTy::Fun(t) => {
                    self.end_window(outer);
                    return Ok(t);
                }
                ParenTy::Atom(t) => t,
            }
        } else {
            self.ty_app()?
        };
        let peak = self.end_window(outer);
        // `tyapp '-' mult '->' ty ('!' row)?`. No other production lets `-` follow a type, so the
        // `-` commits to the arrow.
        if self.at_sym(Sym::Minus) {
            return self.arrow_ty(start, app, peak);
        }
        Ok(app)
    }

    /// The cover form for `'(' fparams ')' '->' ty ('!' row)?` and the parenthesised and pair
    /// atoms.
    fn paren_ty(&mut self) -> Result<ParenTy<S::Ext>, Diag> {
        let start = self.expect_open(Sym::LParen)?;
        // Both readings hold a type: `()` is not a type.
        self.open(true)?;
        let mut fparams = vec![self.fparam()?];
        while self.eat_sym(Sym::Comma) {
            fparams.push(self.fparam()?);
        }
        self.expect_close(Sym::RParen)?;
        if self.eat_sym(Sym::Arrow) {
            let ret = self.parse_type()?;
            let row = self.opt_boxed_row()?;
            self.close();
            return Ok(ParenTy::Fun(Ty {
                kind: TyKind::Fun {
                    params: fparams,
                    ret: Box::new(ret),
                    row,
                },
                span: self.span_from(start),
            }));
        }
        let mut tys = Vec::with_capacity(fparams.len());
        for fp in fparams {
            if let Some(name) = fp.name {
                return Err(Diag::new(
                    Code::E103,
                    name.span,
                    format!(
                        "a named parameter `{}` is allowed only in the parameter list of a \
                         function type, which `->` must follow",
                        name.text
                    ),
                ));
            }
            tys.push(fp.ty);
        }
        let kind = if tys.len() == 1 {
            TyKind::Paren(Box::new(tys.remove(0)))
        } else {
            TyKind::Tuple(tys)
        };
        self.close();
        Ok(ParenTy::Atom(Ty {
            kind,
            span: self.span_from(start),
        }))
    }

    /// The rest of `tyapp '-' mult '->' ty ('!' row)?` after the `tyapp`, whose deepest level was
    /// `peak`.
    fn arrow_ty(&mut self, start: Span, arg: Ty<S::Ext>, peak: usize) -> Result<Ty<S::Ext>, Diag> {
        self.expect_sym(Sym::Minus)?;
        self.wrap(peak)?;
        let mult = self
            .mult()
            .ok_or_else(|| self.unexpected("a multiplicity"))?;
        self.expect_sym(Sym::Arrow)?;
        let ret = self.parse_type()?;
        let row = self.opt_boxed_row()?;
        self.close();
        Ok(Ty {
            kind: TyKind::Arrow {
                arg: Box::new(arg),
                mult,
                ret: Box::new(ret),
                row,
            },
            span: self.span_from(start),
        })
    }

    fn opt_boxed_row(&mut self) -> Result<Option<Box<Row>>, Diag> {
        if self.eat_sym(Sym::Bang) {
            Ok(Some(Box::new(self.parse_row()?)))
        } else {
            Ok(None)
        }
    }

    /// `fparam ::= ident ':' mult? ty | ty`
    fn fparam(&mut self) -> Result<FParam<S::Ext>, Diag> {
        let start = self.peek().span;
        let (name, mult) = if matches!(self.peek().kind, TokenKind::Ident(_))
            && self.peek_nth(1).kind.is_sym(Sym::Colon)
        {
            let name = self.expect_ident()?;
            self.bump();
            (Some(name), self.mult())
        } else {
            (None, None)
        };
        let ty = self.parse_type()?;
        Ok(FParam {
            name,
            mult,
            ty,
            span: self.span_from(start),
        })
    }

    fn starts_ty_atom(&self) -> bool {
        match &self.peek().kind {
            TokenKind::TyId(_) | TokenKind::Ident(_) => true,
            TokenKind::ReservedTy(t) => *t != ReservedTy::Ref,
            TokenKind::Sym(Sym::LParen | Sym::LBrace) => true,
            _ => false,
        }
    }

    /// `tyapp ::= tyid tyatom* | 'Ref' tyatom | tyatom`
    fn ty_app(&mut self) -> Result<Ty<S::Ext>, Diag> {
        match &self.peek().kind {
            TokenKind::TyId(_) => self.named_ty(),
            TokenKind::ReservedTy(ReservedTy::Ref) => {
                let start = self.bump().span;
                self.open(true)?;
                let inner = self.ty_atom()?;
                self.close();
                Ok(Ty {
                    kind: TyKind::Ref(Box::new(inner)),
                    span: self.span_from(start),
                })
            }
            _ => self.ty_atom(),
        }
    }

    /// `tyid tyatom*`. A client keyword continues the list if the client's type-atom hook takes
    /// it, and ends it otherwise.
    fn named_ty(&mut self) -> Result<Ty<S::Ext>, Diag> {
        let name = self.expect_tyid()?;
        self.leaf()?;
        let start = name.span;
        let mut args = Vec::new();
        // The arguments are phrases inside the `tyapp`; the name is not.
        self.extend();
        loop {
            if let TokenKind::ExtKeyword(_) = self.peek().kind {
                match self.ext_ty_atom() {
                    Some(r) => args.push(r?),
                    None => break,
                }
            } else if self.starts_ty_atom() {
                args.push(self.ty_atom()?);
            } else {
                break;
            }
        }
        self.close();
        Ok(Ty {
            kind: TyKind::Named { name, args },
            span: self.span_from(start),
        })
    }

    /// A client type atom: a phrase whose first token is the client keyword under the cursor.
    fn ext_ty_atom(&mut self) -> Option<Result<Ty<S::Ext>, Diag>> {
        let start = self.peek().span;
        let ext = self.ext;
        if self.nest + 1 > self.limit {
            // Too deep if the client takes the keyword; a syntax error if it does not.
            return ext
                .parse_ty_atom(self)
                .map(|_| Err(too_deep(start, self.limit)));
        }
        self.nest += 1;
        let r = ext.parse_ty_atom(self);
        self.nest -= 1;
        let r = r?.and_then(|node| {
            self.leaf()?;
            Ok(node)
        });
        Some(r.map(|node| Ty {
            kind: TyKind::Ext(node),
            span: self.span_from(start),
        }))
    }

    /// `tyatom` (A.3).
    fn ty_atom(&mut self) -> Result<Ty<S::Ext>, Diag> {
        let f: fn(&mut Self) -> Result<Ty<S::Ext>, Diag> = match &self.peek().kind {
            TokenKind::ReservedTy(ReservedTy::Cap) => Self::cap_ty,
            TokenKind::ReservedTy(ReservedTy::Hnd) => Self::hnd_ty,
            TokenKind::ReservedTy(ReservedTy::Cont) => Self::cont_ty,
            TokenKind::ReservedTy(ReservedTy::Ref) => return Err(self.unexpected("a type")),
            TokenKind::ReservedTy(_) | TokenKind::TyId(_) | TokenKind::Ident(_) => {
                Self::simple_ty_atom
            }
            TokenKind::Sym(Sym::LParen) => Self::paren_ty_atom,
            TokenKind::Sym(Sym::LBrace) => Self::brace_ty,
            TokenKind::ExtKeyword(_) => {
                return self
                    .ext_ty_atom()
                    .unwrap_or_else(|| Err(self.unexpected("a type")));
            }
            _ => return Err(self.unexpected("a type")),
        };
        f(self)
    }

    /// `'Int' | 'Bool' | 'Str' | 'Unit' | tyid | ident`
    fn simple_ty_atom(&mut self) -> Result<Ty<S::Ext>, Diag> {
        let tok = self.bump();
        let kind = match tok.kind {
            TokenKind::ReservedTy(t) => match base_ty(t) {
                Some(b) => TyKind::Base(b),
                None => return Err(Diag::new(Code::E103, tok.span, "expected a type")),
            },
            TokenKind::TyId(s) => TyKind::Named {
                name: Name {
                    text: s,
                    span: tok.span,
                },
                args: Vec::new(),
            },
            TokenKind::Ident(s) => TyKind::Var(Name {
                text: s,
                span: tok.span,
            }),
            _ => return Err(Diag::new(Code::E103, tok.span, "expected a type")),
        };
        self.leaf()?;
        Ok(Ty {
            kind,
            span: tok.span,
        })
    }

    /// `'(' ty ')'` or `'(' ty ',' ty (',' ty)* ')'` in the position of an atom.
    fn paren_ty_atom(&mut self) -> Result<Ty<S::Ext>, Diag> {
        let start = self.expect_open(Sym::LParen)?;
        self.open(true)?;
        let mut tys = vec![self.parse_type()?];
        while self.eat_sym(Sym::Comma) {
            tys.push(self.parse_type()?);
        }
        self.expect_close(Sym::RParen)?;
        self.close();
        let kind = if tys.len() == 1 {
            TyKind::Paren(Box::new(tys.remove(0)))
        } else {
            TyKind::Tuple(tys)
        };
        Ok(Ty {
            kind,
            span: self.span_from(start),
        })
    }

    /// `'Cap' '[' tyid ']'`
    fn cap_ty(&mut self) -> Result<Ty<S::Ext>, Diag> {
        let start = self.bump().span;
        // The permission is a name, not a phrase.
        self.leaf()?;
        self.expect_open(Sym::LBracket)?;
        let perm = self.expect_tyid()?;
        self.expect_close(Sym::RBracket)?;
        Ok(Ty {
            kind: TyKind::Cap(perm),
            span: self.span_from(start),
        })
    }

    /// `'Hnd' '(' tyid ',' ty ',' ty ',' row ')'`
    fn hnd_ty(&mut self) -> Result<Ty<S::Ext>, Diag> {
        let start = self.bump().span;
        self.open(true)?;
        self.expect_open(Sym::LParen)?;
        let effect = self.expect_tyid()?;
        self.expect_sym(Sym::Comma)?;
        let arg = self.parse_type()?;
        self.expect_sym(Sym::Comma)?;
        let ret = self.parse_type()?;
        self.expect_sym(Sym::Comma)?;
        let row = self.parse_row()?;
        self.expect_close(Sym::RParen)?;
        self.close();
        Ok(Ty {
            kind: TyKind::Hnd {
                effect,
                arg: Box::new(arg),
                ret: Box::new(ret),
                row: Box::new(row),
            },
            span: self.span_from(start),
        })
    }

    /// `'Cont' '[' mult ']' '(' ty ',' ty ',' row ')'`, where the multiplicity is `1` or `w`.
    fn cont_ty(&mut self) -> Result<Ty<S::Ext>, Diag> {
        let start = self.bump().span;
        self.open(true)?;
        self.expect_open(Sym::LBracket)?;
        // A.3: "mult is 1 or w".
        let one_or_w = match &self.peek().kind {
            TokenKind::Int(s) => s == "1",
            TokenKind::Keyword(Keyword::W) => true,
            _ => false,
        };
        let mult = if one_or_w { self.mult() } else { None }
            .ok_or_else(|| self.unexpected("`1` or `w`"))?;
        self.expect_close(Sym::RBracket)?;
        self.expect_open(Sym::LParen)?;
        let arg = self.parse_type()?;
        self.expect_sym(Sym::Comma)?;
        let ret = self.parse_type()?;
        self.expect_sym(Sym::Comma)?;
        let row = self.parse_row()?;
        self.expect_close(Sym::RParen)?;
        self.close();
        Ok(Ty {
            kind: TyKind::Cont {
                mult,
                arg: Box::new(arg),
                ret: Box::new(ret),
                row: Box::new(row),
            },
            span: self.span_from(start),
        })
    }

    /// `'{' ident ':' ty '|' pred '}'` or `'{' ident ':' ty (',' ident ':' ty)* '}'`: after the
    /// first `ident ':' ty`, `|` makes a refinement and `,` or `}` a record (A.3).
    fn brace_ty(&mut self) -> Result<Ty<S::Ext>, Diag> {
        let start = self.expect_open(Sym::LBrace)?;
        self.open(true)?;
        let first = self.expect_ident()?;
        self.expect_sym(Sym::Colon)?;
        let ty = self.parse_type()?;
        let kind = if self.eat_sym(Sym::Bar) {
            let pred = self.parse_pred()?;
            TyKind::Refine {
                var: first,
                base: Box::new(ty),
                pred: Box::new(pred),
            }
        } else {
            let mut fields = vec![FieldTy { name: first, ty }];
            while self.eat_sym(Sym::Comma) {
                let name = self.expect_ident()?;
                self.expect_sym(Sym::Colon)?;
                let ty = self.parse_type()?;
                fields.push(FieldTy { name, ty });
            }
            TyKind::Record(fields)
        };
        self.expect_close(Sym::RBrace)?;
        self.close();
        Ok(Ty {
            kind,
            span: self.span_from(start),
        })
    }

    /// `row ::= '<' '>' | '<' tyid (',' tyid)* ('|' ident)? '>' | ident`
    pub fn parse_row(&mut self) -> Result<Row, Diag> {
        let start = self.peek().span;
        if let TokenKind::Ident(s) = &self.peek().kind {
            let name = Name {
                text: s.clone(),
                span: start,
            };
            self.bump();
            return Ok(Row {
                kind: RowKind::Var(name),
                span: start,
            });
        }
        self.expect_sym(Sym::Lt)?;
        let mut labels = Vec::new();
        let mut tail = None;
        if !self.at_sym(Sym::Gt) {
            labels.push(self.expect_tyid()?);
            while self.eat_sym(Sym::Comma) {
                labels.push(self.expect_tyid()?);
            }
            if self.eat_sym(Sym::Bar) {
                tail = Some(self.expect_ident()?);
            }
        }
        self.expect_sym(Sym::Gt)?;
        Ok(Row {
            kind: RowKind::Labels { labels, tail },
            span: self.span_from(start),
        })
    }

    // ---- A.4 expressions ---------------------------------------------------------------------

    /// `expr` (A.4).
    ///
    /// `let`, `if`, `fn`, `handle` and `;` end in an expression that extends as far to the right
    /// as possible; a chain of them is read by iteration and folded from the right, so a long
    /// function body does not deepen the recursion.
    pub fn parse_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let nest = self.enter()?;
        let r = self.expr();
        self.leave(nest, r)
    }

    /// Each step that pushes a frame leaves its phrase open, so that the rest of the chain is
    /// inside it; [`Parser::leave`] closes them all.
    fn expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let mut frames = Vec::new();
        let mut tail = loop {
            match self.expr_step()? {
                Step::Push(f) => frames.push(f),
                Step::Done(e) => break e,
            }
        };
        while let Some(frame) = frames.pop() {
            tail = Self::fold(frame, tail);
        }
        Ok(tail)
    }

    fn expr_step(&mut self) -> Result<Step<S::Ext>, Diag> {
        let f: fn(&mut Self) -> Result<Step<S::Ext>, Diag> = match self.peek().kind {
            TokenKind::Keyword(Keyword::Let) => Self::let_step,
            TokenKind::Keyword(Keyword::If) => Self::if_step,
            TokenKind::Keyword(Keyword::Fn) => Self::fn_step,
            TokenKind::Keyword(Keyword::Handle) => Self::handle_step,
            TokenKind::Keyword(Keyword::Match) => Self::match_step,
            _ => Self::seq_step,
        };
        f(self)
    }

    fn fold(frame: Frame<S::Ext>, tail: Expr<S::Ext>) -> Expr<S::Ext> {
        match frame {
            Frame::Let { start, lhs, rhs } => Expr {
                span: join(start, tail.span),
                kind: ExprKind::Let {
                    lhs,
                    rhs: Box::new(rhs),
                    body: Box::new(tail),
                },
            },
            Frame::If { start, cond, then } => Expr {
                span: join(start, tail.span),
                kind: ExprKind::If {
                    cond: Box::new(cond),
                    then: Box::new(then),
                    els: Box::new(tail),
                },
            },
            Frame::Fn {
                start,
                params,
                ret,
                row,
            } => Expr {
                span: join(start, tail.span),
                kind: ExprKind::Fn {
                    params,
                    ret,
                    row,
                    body: Box::new(tail),
                },
            },
            Frame::Handle { start, body } => Expr {
                span: join(start, tail.span),
                kind: ExprKind::Handle {
                    body: Box::new(body),
                    handler: Box::new(tail),
                },
            },
            Frame::Seq { lhs } => Expr {
                span: join(lhs.span, tail.span),
                kind: ExprKind::Seq(Box::new(lhs), Box::new(tail)),
            },
        }
    }

    /// `'let' letlhs '=' expr 'in'`, the body to follow.
    fn let_step(&mut self) -> Result<Step<S::Ext>, Diag> {
        let start = self.expect_keyword(Keyword::Let)?;
        self.open(true)?;
        let lhs = self.let_lhs()?;
        self.expect_sym(Sym::Eq)?;
        let rhs = self.parse_expr()?;
        self.expect_keyword(Keyword::In)?;
        Ok(Step::Push(Frame::Let { start, lhs, rhs }))
    }

    /// `'if' expr 'then' expr 'else'`, the else branch to follow.
    fn if_step(&mut self) -> Result<Step<S::Ext>, Diag> {
        let start = self.expect_keyword(Keyword::If)?;
        self.open(true)?;
        let cond = self.parse_expr()?;
        self.expect_keyword(Keyword::Then)?;
        let then = self.parse_expr()?;
        self.expect_keyword(Keyword::Else)?;
        Ok(Step::Push(Frame::If { start, cond, then }))
    }

    /// `'fn' '(' params ')' (':' ty ('!' row)?)? '=>'`, the body to follow.
    fn fn_step(&mut self) -> Result<Step<S::Ext>, Diag> {
        let start = self.expect_keyword(Keyword::Fn)?;
        self.open(true)?;
        self.expect_open(Sym::LParen)?;
        let params = self.params()?;
        self.expect_close(Sym::RParen)?;
        let (ret, row) = if self.eat_sym(Sym::Colon) {
            (Some(Box::new(self.parse_type()?)), self.opt_boxed_row()?)
        } else {
            (None, None)
        };
        self.expect_sym(Sym::FatArrow)?;
        Ok(Step::Push(Frame::Fn {
            start,
            params,
            ret,
            row,
        }))
    }

    /// `'handle' expr 'with'`, the handler to follow.
    fn handle_step(&mut self) -> Result<Step<S::Ext>, Diag> {
        let start = self.expect_keyword(Keyword::Handle)?;
        self.open(true)?;
        let body = self.parse_expr()?;
        self.expect_keyword(Keyword::With)?;
        Ok(Step::Push(Frame::Handle { start, body }))
    }

    /// `seq ::= or (';' expr)?`
    fn seq_step(&mut self) -> Result<Step<S::Ext>, Diag> {
        let outer = self.window();
        let lhs = self.binary_expr(0)?;
        let peak = self.end_window(outer);
        if self.eat_sym(Sym::Semi) {
            self.wrap(peak)?;
            Ok(Step::Push(Frame::Seq { lhs }))
        } else {
            Ok(Step::Done(lhs))
        }
    }

    /// `letlhs ::= (ident | '_') (':' mult? ty?)? | '(' ident ',' ident ')'`, with at least one of
    /// mult and ty after a `:`.
    fn let_lhs(&mut self) -> Result<LetLhs<S::Ext>, Diag> {
        if self.at_sym(Sym::LParen) {
            self.expect_open(Sym::LParen)?;
            let a = self.expect_ident()?;
            self.expect_sym(Sym::Comma)?;
            let b = self.expect_ident()?;
            self.expect_close(Sym::RParen)?;
            return Ok(LetLhs::Pair(a, b));
        }
        let binder = if let TokenKind::Wildcard = self.peek().kind {
            Binder::Wildcard(self.bump().span)
        } else {
            Binder::Name(self.expect_ident()?)
        };
        let (mut mult, mut ty) = (None, None);
        if self.eat_sym(Sym::Colon) {
            mult = self.mult();
            if !self.at_sym(Sym::Eq) {
                ty = Some(Box::new(self.parse_type()?));
            }
            if mult.is_none() && ty.is_none() {
                return Err(self.unexpected("a multiplicity or a type after `:`"));
            }
        }
        Ok(LetLhs::Bind { binder, mult, ty })
    }

    /// `'match' expr 'with' ('|' pat '=>' expr)+ 'end'`. A missing `end` is E-104.
    fn match_step(&mut self) -> Result<Step<S::Ext>, Diag> {
        let start = self.expect_keyword(Keyword::Match)?;
        self.open(true)?;
        let scrut = self.parse_expr()?;
        self.expect_keyword(Keyword::With)?;
        let mut arms = Vec::new();
        loop {
            let arm_start = self.peek().span;
            if !self.eat_sym(Sym::Bar) {
                if arms.is_empty() {
                    return Err(self.unexpected("`|`"));
                }
                break;
            }
            let pat = self.parse_pattern()?;
            self.expect_sym(Sym::FatArrow)?;
            let body = self.parse_expr()?;
            arms.push(Arm {
                pat,
                body,
                span: self.span_from(arm_start),
            });
        }
        if !self.at_keyword(Keyword::End) {
            let found = self.peek();
            return Err(
                Diag::new(Code::E104, start, "`match` without `end`").with_note(Note {
                    span: Some(found.span),
                    msg: format!("expected `end` or `|`, found {}", found.kind),
                }),
            );
        }
        self.bump();
        self.close();
        Ok(Step::Done(Expr {
            kind: ExprKind::Match {
                scrut: Box::new(scrut),
                arms,
            },
            span: self.span_from(start),
        }))
    }

    /// The operator levels `or`, `and`, `cmp`, `add` and `mul` of A.4, by precedence climbing:
    /// the operators of precedence `min` or higher. All are left associative, and comparisons do
    /// not associate: after `||`, `&&` or a comparison has been read at this level, a comparison
    /// ends it (`cmp ::= add (op add)?`).
    fn binary_expr(&mut self, min: u8) -> Result<Expr<S::Ext>, Diag> {
        let outer = self.window();
        let mut lhs = self.operand()?;
        let mut peak = self.end_window(outer);
        let mut low_seen = false;
        loop {
            let Some((op, prec)) = expr_binop(&self.peek().kind) else {
                return Ok(lhs);
            };
            if prec < min || (prec == PREC_CMP && low_seen) {
                return Ok(lhs);
            }
            self.bump();
            low_seen |= prec <= PREC_CMP;
            let outer = self.window();
            self.wrap(peak)?;
            let rhs = self.binary_expr(prec + 1)?;
            self.close();
            peak = self.end_window(outer);
            lhs = Expr {
                span: join(lhs.span, rhs.span),
                kind: ExprKind::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
            };
        }
    }

    /// `unary ::= '!' unary | '-' unary | postfix`
    fn operand(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let nest = self.nest;
        let mut prefix = Vec::new();
        loop {
            let op = match self.peek().kind {
                TokenKind::Sym(Sym::Bang) => UnOp::Not,
                TokenKind::Sym(Sym::Minus) => UnOp::Neg,
                _ => break,
            };
            prefix.push((op, self.bump().span));
            self.open(true)?;
        }
        let mut e = self.postfix()?;
        self.nest = nest;
        while let Some((op, span)) = prefix.pop() {
            e = Expr {
                span: join(span, e.span),
                kind: ExprKind::Unary {
                    op,
                    operand: Box::new(e),
                },
            };
        }
        Ok(e)
    }

    /// `postfix ::= primary suffix*`, with
    /// `suffix ::= '(' args? ')' | '[' tyargs ']' | '.' ident`
    fn postfix(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let outer = self.window();
        let mut e = self.primary()?;
        let mut peak = self.end_window(outer);
        loop {
            let f: Suffix<'a, S> = match self.peek().kind {
                TokenKind::Sym(Sym::LParen) => Self::call_suffix,
                TokenKind::Sym(Sym::LBracket) => Self::tyapp_suffix,
                TokenKind::Sym(Sym::Dot) => Self::field_suffix,
                _ => return Ok(e),
            };
            // The suffix encloses `e`: the deepest level of the result is that of `e` one level
            // down, or of what the suffix holds.
            let outer = self.window();
            let r = f(self, e, peak);
            peak = self.end_window(outer);
            e = r?;
        }
    }

    /// `'(' args? ')'` after a postfix expression whose deepest level is `peak`.
    fn call_suffix(&mut self, callee: Expr<S::Ext>, peak: usize) -> Result<Expr<S::Ext>, Diag> {
        let start = callee.span;
        self.expect_open(Sym::LParen)?;
        self.wrap(peak)?;
        let args = if self.at_sym(Sym::RParen) {
            Vec::new()
        } else {
            self.args()?
        };
        self.expect_close(Sym::RParen)?;
        self.close();
        Ok(Expr {
            kind: ExprKind::Call {
                callee: Box::new(callee),
                args,
            },
            span: self.span_from(start),
        })
    }

    /// `'[' tyargs ']'` after a postfix expression whose deepest level is `peak`.
    fn tyapp_suffix(&mut self, callee: Expr<S::Ext>, peak: usize) -> Result<Expr<S::Ext>, Diag> {
        let start = callee.span;
        self.expect_open(Sym::LBracket)?;
        self.wrap(peak)?;
        let (tys, rows) = self.tyargs()?;
        self.expect_close(Sym::RBracket)?;
        self.close();
        Ok(Expr {
            kind: ExprKind::TyApp {
                callee: Box::new(callee),
                tys,
                rows,
            },
            span: self.span_from(start),
        })
    }

    /// `'.' ident` after a postfix expression whose deepest level is `peak`.
    fn field_suffix(&mut self, record: Expr<S::Ext>, peak: usize) -> Result<Expr<S::Ext>, Diag> {
        let start = record.span;
        self.expect_sym(Sym::Dot)?;
        self.wrap(peak)?;
        let field = self.expect_ident()?;
        self.close();
        Ok(Expr {
            kind: ExprKind::Field {
                record: Box::new(record),
                field,
            },
            span: self.span_from(start),
        })
    }

    /// `args ::= expr (',' expr)*`
    fn args(&mut self) -> Result<Vec<Expr<S::Ext>>, Diag> {
        let mut args = vec![self.parse_expr()?];
        while self.eat_sym(Sym::Comma) {
            args.push(self.parse_expr()?);
        }
        Ok(args)
    }

    /// `tyargs ::= ty (',' ty)* (';' row (',' row)*)? | ';' row (',' row)*`
    fn tyargs(&mut self) -> Result<TyArgs<S::Ext>, Diag> {
        let mut tys = Vec::new();
        if !self.at_sym(Sym::Semi) {
            tys.push(self.parse_type()?);
            while self.eat_sym(Sym::Comma) {
                tys.push(self.parse_type()?);
            }
        }
        let mut rows = Vec::new();
        if self.eat_sym(Sym::Semi) {
            rows.push(self.parse_row()?);
            while self.eat_sym(Sym::Comma) {
                rows.push(self.parse_row()?);
            }
        }
        Ok((tys, rows))
    }

    /// `primary` (A.4).
    fn primary(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let f: fn(&mut Self) -> Result<Expr<S::Ext>, Diag> = match &self.peek().kind {
            TokenKind::Ident(_)
            | TokenKind::Int(_)
            | TokenKind::Str(_)
            | TokenKind::Hole(_)
            | TokenKind::Keyword(Keyword::True | Keyword::False) => Self::literal_expr,
            TokenKind::TyId(_) => Self::ctor_expr,
            TokenKind::Sym(Sym::LParen) => Self::paren_expr,
            TokenKind::Sym(Sym::LBrace) => Self::record_expr,
            TokenKind::Keyword(Keyword::Do) => Self::do_expr,
            TokenKind::Keyword(Keyword::Resume) => Self::resume_expr,
            TokenKind::Keyword(Keyword::New | Keyword::Get) => Self::new_get_expr,
            TokenKind::Keyword(Keyword::Put) => Self::put_expr,
            TokenKind::Keyword(Keyword::Unfold) => Self::unfold_expr,
            TokenKind::Keyword(Keyword::Handler) => Self::handler_expr,
            TokenKind::ExtKeyword(_) => Self::ext_expr,
            _ => return Err(self.unexpected("an expression")),
        };
        f(self)
    }

    /// `ident | intlit | strlit | 'true' | 'false' | hole`
    fn literal_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let tok = self.bump();
        let kind = match tok.kind {
            TokenKind::Ident(s) => ExprKind::Var(Name {
                text: s,
                span: tok.span,
            }),
            TokenKind::Int(s) => ExprKind::Int(s),
            TokenKind::Str(s) => ExprKind::Str(s),
            TokenKind::Hole(s) => ExprKind::Hole(Name {
                text: s,
                span: tok.span,
            }),
            TokenKind::Keyword(Keyword::True) => ExprKind::Bool(true),
            TokenKind::Keyword(Keyword::False) => ExprKind::Bool(false),
            _ => return Err(Diag::new(Code::E103, tok.span, "expected an expression")),
        };
        self.leaf()?;
        Ok(Expr {
            kind,
            span: tok.span,
        })
    }

    /// `tyid ('(' args ')')?`
    fn ctor_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let name = self.expect_tyid()?;
        self.leaf()?;
        let start = name.span;
        let mut args = Vec::new();
        if self.at_sym(Sym::LParen) {
            self.expect_open(Sym::LParen)?;
            // `args` is not optional here: `C()` is not an expression.
            self.extend();
            self.require()?;
            args = self.args()?;
            self.expect_close(Sym::RParen)?;
            self.close();
        }
        Ok(Expr {
            kind: ExprKind::Ctor { name, args },
            span: self.span_from(start),
        })
    }

    /// `'(' ')'`, `'(' expr ')'` or `'(' expr ',' expr (',' expr)* ')'`
    fn paren_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let start = self.expect_open(Sym::LParen)?;
        // `()` is a phrase with nothing inside.
        self.open(false)?;
        let kind = if self.at_sym(Sym::RParen) {
            ExprKind::Unit
        } else {
            let mut items = self.args()?;
            if items.len() == 1 {
                ExprKind::Paren(Box::new(items.remove(0)))
            } else {
                ExprKind::Tuple(items)
            }
        };
        self.expect_close(Sym::RParen)?;
        self.close();
        Ok(Expr {
            kind,
            span: self.span_from(start),
        })
    }

    /// `'{' ident '=' expr (',' ident '=' expr)* '}'`
    fn record_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let start = self.expect_open(Sym::LBrace)?;
        self.open(true)?;
        let mut fields = Vec::new();
        loop {
            let name = self.expect_ident()?;
            self.expect_sym(Sym::Eq)?;
            let value = self.parse_expr()?;
            fields.push(FieldExpr { name, value });
            if !self.eat_sym(Sym::Comma) {
                break;
            }
        }
        self.expect_close(Sym::RBrace)?;
        self.close();
        Ok(Expr {
            kind: ExprKind::Record(fields),
            span: self.span_from(start),
        })
    }

    /// `'do' tyid '.' ident doarg`, with `doarg ::= ident suffix* | primary`
    fn do_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        // A chain `do E.a do E.b ...` does not go through `parse_expr`; it is read by iteration and
        // folded from the right.
        let nest = self.nest;
        let mut heads = Vec::new();
        while self.at_keyword(Keyword::Do) {
            let start = self.bump().span;
            self.open(true)?;
            let effect = self.expect_tyid()?;
            self.expect_sym(Sym::Dot)?;
            let op = self.expect_ident()?;
            heads.push((start, effect, op));
        }
        // An identifier takes the suffixes after it; after any other argument they belong to the
        // result of the operation.
        let mut e = if matches!(self.peek().kind, TokenKind::Ident(_)) {
            self.postfix()?
        } else {
            self.primary()?
        };
        self.nest = nest;
        while let Some((start, effect, op)) = heads.pop() {
            e = Expr {
                span: join(start, e.span),
                kind: ExprKind::Do {
                    effect,
                    op,
                    arg: Box::new(e),
                },
            };
        }
        Ok(e)
    }

    /// `'resume' ident '(' expr ')'`
    fn resume_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let start = self.expect_keyword(Keyword::Resume)?;
        self.open(true)?;
        let k = self.expect_ident()?;
        self.expect_open(Sym::LParen)?;
        let arg = self.parse_expr()?;
        self.expect_close(Sym::RParen)?;
        self.close();
        Ok(Expr {
            kind: ExprKind::Resume {
                k,
                arg: Box::new(arg),
            },
            span: self.span_from(start),
        })
    }

    /// `'new' '(' expr ')'` or `'get' '(' expr ')'`
    fn new_get_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let tok = self.bump();
        self.open(true)?;
        self.expect_open(Sym::LParen)?;
        let arg = Box::new(self.parse_expr()?);
        self.expect_close(Sym::RParen)?;
        self.close();
        let kind = if tok.kind.is_keyword(Keyword::New) {
            ExprKind::New(arg)
        } else {
            ExprKind::Get(arg)
        };
        Ok(Expr {
            kind,
            span: self.span_from(tok.span),
        })
    }

    /// `'put' '(' expr ',' expr ')'`
    fn put_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let start = self.expect_keyword(Keyword::Put)?;
        self.open(true)?;
        self.expect_open(Sym::LParen)?;
        let r = self.parse_expr()?;
        self.expect_sym(Sym::Comma)?;
        let v = self.parse_expr()?;
        self.expect_close(Sym::RParen)?;
        self.close();
        Ok(Expr {
            kind: ExprKind::Put(Box::new(r), Box::new(v)),
            span: self.span_from(start),
        })
    }

    /// `'unfold' ident '(' pterm (',' pterm)* ')'`
    fn unfold_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let start = self.expect_keyword(Keyword::Unfold)?;
        self.open(true)?;
        let def = self.expect_ident()?;
        let args = self.pterm_args()?;
        self.close();
        Ok(Expr {
            kind: ExprKind::Unfold { def, args },
            span: self.span_from(start),
        })
    }

    /// `'handler' tyid '{' '|' 'return' '(' ident ')' '=>' expr
    ///  ('|' ident '(' ident ',' ident ')' '=>' expr)* '}'`
    fn handler_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let start = self.expect_keyword(Keyword::Handler)?;
        self.open(true)?;
        let effect = self.expect_tyid()?;
        self.expect_open(Sym::LBrace)?;
        self.expect_sym(Sym::Bar)?;
        self.expect_keyword(Keyword::Return)?;
        self.expect_open(Sym::LParen)?;
        let ret_var = self.expect_ident()?;
        self.expect_close(Sym::RParen)?;
        self.expect_sym(Sym::FatArrow)?;
        let ret_body = Box::new(self.parse_expr()?);
        let mut clauses = Vec::new();
        loop {
            let clause_start = self.peek().span;
            if !self.eat_sym(Sym::Bar) {
                break;
            }
            let op = self.expect_ident()?;
            self.expect_open(Sym::LParen)?;
            let arg = self.expect_ident()?;
            self.expect_sym(Sym::Comma)?;
            let k = self.expect_ident()?;
            self.expect_close(Sym::RParen)?;
            self.expect_sym(Sym::FatArrow)?;
            let body = self.parse_expr()?;
            clauses.push(OpClause {
                op,
                arg,
                k,
                body,
                span: self.span_from(clause_start),
            });
        }
        self.expect_close(Sym::RBrace)?;
        self.close();
        Ok(Expr {
            kind: ExprKind::Handler {
                effect,
                ret_var,
                ret_body,
                clauses,
            },
            span: self.span_from(start),
        })
    }

    /// A client expression in the position of `primary`: a phrase whose first token is the client
    /// keyword under the cursor.
    fn ext_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let start = self.peek().span;
        let ext = self.ext;
        if self.nest + 1 > self.limit {
            // Too deep if the client takes the keyword; a syntax error if it does not.
            return match ext.parse_primary(self) {
                Some(_) => Err(too_deep(start, self.limit)),
                None => Err(self.unexpected("an expression")),
            };
        }
        self.nest += 1;
        let r = ext.parse_primary(self);
        self.nest -= 1;
        match r {
            Some(r) => {
                let node = r?;
                self.leaf()?;
                Ok(Expr {
                    kind: ExprKind::Ext(node),
                    span: self.span_from(start),
                })
            }
            None => Err(self.unexpected("an expression")),
        }
    }

    // ---- A.5 patterns ------------------------------------------------------------------------

    /// `pat` (A.5).
    pub fn parse_pattern(&mut self) -> Result<Pat, Diag> {
        let nest = self.enter()?;
        let r = self.pat();
        self.leave(nest, r)
    }

    fn pat(&mut self) -> Result<Pat, Diag> {
        match self.peek().kind {
            TokenKind::TyId(_) => self.ctor_pat(),
            TokenKind::Sym(Sym::LParen) => self.paren_pat(),
            _ => {
                let kind = match &self.peek().kind {
                    TokenKind::Ident(s) => PatKind::Var(Name {
                        text: s.clone(),
                        span: self.peek().span,
                    }),
                    TokenKind::Wildcard => PatKind::Wildcard,
                    TokenKind::Int(s) => PatKind::Int(s.clone()),
                    TokenKind::Str(s) => PatKind::Str(s.clone()),
                    TokenKind::Keyword(Keyword::True) => PatKind::Bool(true),
                    TokenKind::Keyword(Keyword::False) => PatKind::Bool(false),
                    _ => return Err(self.unexpected("a pattern")),
                };
                let span = self.bump().span;
                self.leaf()?;
                Ok(Pat { kind, span })
            }
        }
    }

    /// `tyid ('(' pat (',' pat)* ')')?`
    fn ctor_pat(&mut self) -> Result<Pat, Diag> {
        let name = self.expect_tyid()?;
        self.leaf()?;
        let start = name.span;
        let mut args = Vec::new();
        if self.at_sym(Sym::LParen) {
            self.expect_open(Sym::LParen)?;
            self.extend();
            self.require()?;
            args.push(self.parse_pattern()?);
            while self.eat_sym(Sym::Comma) {
                args.push(self.parse_pattern()?);
            }
            self.expect_close(Sym::RParen)?;
            self.close();
        }
        Ok(Pat {
            kind: PatKind::Ctor { name, args },
            span: self.span_from(start),
        })
    }

    /// `'(' ')'` or `'(' pat ',' pat (',' pat)* ')'`
    fn paren_pat(&mut self) -> Result<Pat, Diag> {
        let start = self.expect_open(Sym::LParen)?;
        self.open(false)?;
        let kind = if self.at_sym(Sym::RParen) {
            PatKind::Unit
        } else {
            let mut items = vec![self.parse_pattern()?];
            self.expect_sym(Sym::Comma)?;
            items.push(self.parse_pattern()?);
            while self.eat_sym(Sym::Comma) {
                items.push(self.parse_pattern()?);
            }
            PatKind::Tuple(items)
        };
        self.expect_close(Sym::RParen)?;
        self.close();
        Ok(Pat {
            kind,
            span: self.span_from(start),
        })
    }

    // ---- A.6 predicates ----------------------------------------------------------------------

    /// `pred` (A.6).
    ///
    /// A `(` at the start of a predicate atom opens either `'(' pred ')'` or a parenthesised or
    /// pair term followed by the rest of a term and a comparison. The parser reads a predicate
    /// inside, the cover of both: if it is a term alone, the parentheses belong to the term and
    /// parsing goes on as for a term; otherwise they enclose a predicate.
    pub fn parse_pred(&mut self) -> Result<Pred, Diag> {
        let nest = self.enter()?;
        let r = self.pred();
        self.leave(nest, r)
    }

    /// `pred ::= pimp`; `pimp ::= por ('==>' pimp)?`, right associative, read by iteration. Each
    /// `==>` opens a phrase around the `por` before it and everything after it.
    fn pred(&mut self) -> Result<Pred, Diag> {
        let mut chain = Vec::new();
        loop {
            let outer = self.window();
            let p = self.por()?;
            let peak = self.end_window(outer);
            chain.push(p);
            if !self.eat_sym(Sym::Implies) {
                break;
            }
            self.wrap(peak)?;
        }
        let mut rhs = chain.pop().ok_or_else(|| self.unexpected("a predicate"))?;
        while let Some(lhs) = chain.pop() {
            rhs = Pred {
                span: join(lhs.span, rhs.span),
                kind: PredKind::Implies(Box::new(lhs), Box::new(rhs)),
            };
        }
        Ok(rhs)
    }

    /// `por ::= pand ('||' pand)*` and `pand ::= pnot ('&&' pnot)*`
    fn por(&mut self) -> Result<Pred, Diag> {
        let outer = self.window();
        let mut lhs = self.pand()?;
        let mut peak = self.end_window(outer);
        while self.eat_sym(Sym::OrOr) {
            let outer = self.window();
            self.wrap(peak)?;
            let rhs = self.pand()?;
            self.close();
            peak = self.end_window(outer);
            lhs = Pred {
                span: join(lhs.span, rhs.span),
                kind: PredKind::Or(Box::new(lhs), Box::new(rhs)),
            };
        }
        Ok(lhs)
    }

    fn pand(&mut self) -> Result<Pred, Diag> {
        let outer = self.window();
        let mut lhs = self.pnot()?;
        let mut peak = self.end_window(outer);
        while self.eat_sym(Sym::AndAnd) {
            let outer = self.window();
            self.wrap(peak)?;
            let rhs = self.pnot()?;
            self.close();
            peak = self.end_window(outer);
            lhs = Pred {
                span: join(lhs.span, rhs.span),
                kind: PredKind::And(Box::new(lhs), Box::new(rhs)),
            };
        }
        Ok(lhs)
    }

    /// `pnot ::= '!' pnot | patom`
    fn pnot(&mut self) -> Result<Pred, Diag> {
        let nest = self.nest;
        let mut bangs = Vec::new();
        while self.at_sym(Sym::Bang) {
            bangs.push(self.bump().span);
            self.open(true)?;
        }
        let f: fn(&mut Self) -> Result<Pred, Diag> = match self.peek().kind {
            TokenKind::Keyword(Keyword::Forall) => Self::forall_pred,
            TokenKind::Sym(Sym::LParen) => Self::paren_patom,
            _ => Self::term_patom,
        };
        let mut p = f(self)?;
        self.nest = nest;
        while let Some(span) = bangs.pop() {
            p = Pred {
                span: join(span, p.span),
                kind: PredKind::Not(Box::new(p)),
            };
        }
        Ok(p)
    }

    /// `'forall' ident 'in' '[' intlit ',' intlit ')' '.' pred`
    fn forall_pred(&mut self) -> Result<Pred, Diag> {
        let start = self.expect_keyword(Keyword::Forall)?;
        self.open(true)?;
        let var = self.expect_ident()?;
        self.expect_keyword(Keyword::In)?;
        // `'[' intlit ',' intlit ')'` is a half-open interval, not a pair of brackets.
        self.expect_sym(Sym::LBracket)?;
        let lo = self.int_lit()?;
        self.expect_sym(Sym::Comma)?;
        let hi = self.int_lit()?;
        self.expect_sym(Sym::RParen)?;
        self.expect_sym(Sym::Dot)?;
        let body = self.parse_pred()?;
        self.close();
        Ok(Pred {
            kind: PredKind::Forall {
                var,
                lo,
                hi,
                body: Box::new(body),
            },
            span: self.span_from(start),
        })
    }

    /// `pterm (op pterm)?` at the start of a predicate atom.
    fn term_patom(&mut self) -> Result<Pred, Diag> {
        let outer = self.window();
        let t = self.parse_pterm()?;
        let peak = self.end_window(outer);
        self.cmp_tail(t, peak)
    }

    /// The cover form for a predicate atom that starts with `(`, described at
    /// [`Parser::parse_pred`].
    fn paren_patom(&mut self) -> Result<Pred, Diag> {
        let outer = self.window();
        let start = self.expect_open(Sym::LParen)?;
        // Either reading is one phrase; as a term, `()` holds nothing.
        self.open(false)?;
        let term = if self.at_sym(Sym::RParen) {
            PTermKind::Unit
        } else {
            let inner = self.parse_pred()?;
            match inner.kind {
                PredKind::Term(first) if self.eat_sym(Sym::Comma) => {
                    let second = self.parse_pterm()?;
                    PTermKind::Pair(Box::new(first), Box::new(second))
                }
                PredKind::Term(first) => PTermKind::Paren(Box::new(first)),
                kind => {
                    self.expect_close(Sym::RParen)?;
                    self.close();
                    self.end_window(outer);
                    let inner = Pred {
                        kind,
                        span: inner.span,
                    };
                    return Ok(Pred {
                        kind: PredKind::Paren(Box::new(inner)),
                        span: self.span_from(start),
                    });
                }
            }
        };
        self.expect_close(Sym::RParen)?;
        self.close();
        let peak = self.end_window(outer);
        let first = PTerm {
            kind: term,
            span: self.span_from(start),
        };
        let (t, peak) = self.pterm_rest(first, peak, PREC_MUL)?;
        let (t, peak) = self.pterm_rest(t, peak, PREC_ADD)?;
        self.cmp_tail(t, peak)
    }

    /// The comparison after a term whose deepest level is `peak`, if there is one; the term alone
    /// otherwise.
    fn cmp_tail(&mut self, lhs: PTerm, peak: usize) -> Result<Pred, Diag> {
        if let Some(op) = cmp_op(&self.peek().kind) {
            self.bump();
            self.wrap(peak)?;
            let rhs = self.parse_pterm()?;
            self.close();
            return Ok(Pred {
                span: join(lhs.span, rhs.span),
                kind: PredKind::Cmp {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
            });
        }
        Ok(Pred {
            span: lhs.span,
            kind: PredKind::Term(lhs),
        })
    }

    fn int_lit(&mut self) -> Result<String, Diag> {
        if let TokenKind::Int(s) = &self.peek().kind {
            let s = s.clone();
            self.bump();
            Ok(s)
        } else {
            Err(self.unexpected("an integer literal"))
        }
    }

    /// `pterm ::= pmul (('+' | '-') pmul)*` and `pmul ::= punary (('*' | '/' | '%') punary)*`.
    pub fn parse_pterm(&mut self) -> Result<PTerm, Diag> {
        let nest = self.enter()?;
        let r = self.pterm();
        self.leave(nest, r)
    }

    fn pterm(&mut self) -> Result<PTerm, Diag> {
        let outer = self.window();
        let first = self.punary()?;
        let peak = self.end_window(outer);
        let (t, peak) = self.pterm_rest(first, peak, PREC_MUL)?;
        Ok(self.pterm_rest(t, peak, PREC_ADD)?.0)
    }

    /// Continues a term whose left operand is `lhs`, of deepest level `peak`, with the operators of
    /// precedence `prec` (`PREC_ADD`: `+` and `-`; `PREC_MUL`: `*`, `/` and `%`), left
    /// associative. Returns the term and its deepest level.
    fn pterm_rest(
        &mut self,
        mut lhs: PTerm,
        mut peak: usize,
        prec: u8,
    ) -> Result<(PTerm, usize), Diag> {
        loop {
            let op = match (prec, &self.peek().kind) {
                (PREC_ADD, TokenKind::Sym(Sym::Plus)) => BinOp::Add,
                (PREC_ADD, TokenKind::Sym(Sym::Minus)) => BinOp::Sub,
                (PREC_MUL, TokenKind::Sym(Sym::Star)) => BinOp::Mul,
                (PREC_MUL, TokenKind::Sym(Sym::Slash)) => BinOp::Div,
                (PREC_MUL, TokenKind::Sym(Sym::Percent)) => BinOp::Mod,
                _ => return Ok((lhs, peak)),
            };
            self.bump();
            let outer = self.window();
            self.wrap(peak)?;
            let inner = self.window();
            let first = self.punary()?;
            let first_peak = self.end_window(inner);
            let rhs = if prec == PREC_ADD {
                self.pterm_rest(first, first_peak, PREC_MUL)?.0
            } else {
                first
            };
            self.close();
            peak = self.end_window(outer);
            lhs = PTerm {
                span: join(lhs.span, rhs.span),
                kind: PTermKind::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
            };
        }
    }

    /// `punary ::= '-' punary | pprim`
    fn punary(&mut self) -> Result<PTerm, Diag> {
        let nest = self.nest;
        let mut minuses = Vec::new();
        while self.at_sym(Sym::Minus) {
            minuses.push(self.bump().span);
            self.open(true)?;
        }
        let mut t = self.pprim()?;
        self.nest = nest;
        while let Some(span) = minuses.pop() {
            t = PTerm {
                span: join(span, t.span),
                kind: PTermKind::Neg(Box::new(t)),
            };
        }
        Ok(t)
    }

    /// `'(' pterm (',' pterm)* ')'`, inside the open phrase of a call, a constructor or `unfold`.
    fn pterm_args(&mut self) -> Result<Vec<PTerm>, Diag> {
        self.expect_open(Sym::LParen)?;
        self.require()?;
        let mut args = vec![self.parse_pterm()?];
        while self.eat_sym(Sym::Comma) {
            args.push(self.parse_pterm()?);
        }
        self.expect_close(Sym::RParen)?;
        Ok(args)
    }

    /// `pprim` (A.6).
    fn pprim(&mut self) -> Result<PTerm, Diag> {
        let f: fn(&mut Self) -> Result<PTerm, Diag> = match &self.peek().kind {
            TokenKind::Ident(_) | TokenKind::TyId(_) => Self::named_pterm,
            TokenKind::Int(_)
            | TokenKind::Str(_)
            | TokenKind::Keyword(Keyword::True | Keyword::False) => Self::literal_pterm,
            TokenKind::Sym(Sym::LParen) => Self::paren_pterm,
            TokenKind::Keyword(Keyword::If) => Self::if_pterm,
            _ => return Err(self.unexpected("a predicate term")),
        };
        f(self)
    }

    /// `ident`, `ident '(' pterm (',' pterm)* ')'` or `tyid ('(' pterm (',' pterm)* ')')?`
    fn named_pterm(&mut self) -> Result<PTerm, Diag> {
        let tok = self.bump();
        self.leaf()?;
        let args = if self.at_sym(Sym::LParen) {
            self.extend();
            let args = self.pterm_args()?;
            self.close();
            Some(args)
        } else {
            None
        };
        let kind = match (tok.kind, args) {
            (TokenKind::Ident(s), None) => PTermKind::Var(Name {
                text: s,
                span: tok.span,
            }),
            (TokenKind::Ident(s), Some(args)) => PTermKind::Call {
                func: Name {
                    text: s,
                    span: tok.span,
                },
                args,
            },
            (TokenKind::TyId(s), args) => PTermKind::Ctor {
                name: Name {
                    text: s,
                    span: tok.span,
                },
                args: args.unwrap_or_default(),
            },
            _ => return Err(Diag::new(Code::E103, tok.span, "expected a predicate term")),
        };
        Ok(PTerm {
            kind,
            span: self.span_from(tok.span),
        })
    }

    /// `intlit | strlit | 'true' | 'false'`
    fn literal_pterm(&mut self) -> Result<PTerm, Diag> {
        let tok = self.bump();
        let kind = match tok.kind {
            TokenKind::Int(s) => PTermKind::Int(s),
            TokenKind::Str(s) => PTermKind::Str(s),
            TokenKind::Keyword(Keyword::True) => PTermKind::Bool(true),
            TokenKind::Keyword(Keyword::False) => PTermKind::Bool(false),
            _ => return Err(Diag::new(Code::E103, tok.span, "expected a predicate term")),
        };
        self.leaf()?;
        Ok(PTerm {
            kind,
            span: tok.span,
        })
    }

    /// `'(' ')'`, `'(' pterm ')'` or `'(' pterm ',' pterm ')'`
    fn paren_pterm(&mut self) -> Result<PTerm, Diag> {
        let start = self.expect_open(Sym::LParen)?;
        self.open(false)?;
        let kind = if self.at_sym(Sym::RParen) {
            PTermKind::Unit
        } else {
            let first = self.parse_pterm()?;
            if self.eat_sym(Sym::Comma) {
                PTermKind::Pair(Box::new(first), Box::new(self.parse_pterm()?))
            } else {
                PTermKind::Paren(Box::new(first))
            }
        };
        self.expect_close(Sym::RParen)?;
        self.close();
        Ok(PTerm {
            kind,
            span: self.span_from(start),
        })
    }

    /// `'if' pred 'then' pterm 'else' pterm`
    fn if_pterm(&mut self) -> Result<PTerm, Diag> {
        let start = self.expect_keyword(Keyword::If)?;
        self.open(true)?;
        let cond = self.parse_pred()?;
        self.expect_keyword(Keyword::Then)?;
        let then = self.parse_pterm()?;
        self.expect_keyword(Keyword::Else)?;
        let els = self.parse_pterm()?;
        self.close();
        Ok(PTerm {
            kind: PTermKind::If {
                cond: Box::new(cond),
                then: Box::new(then),
                els: Box::new(els),
            },
            span: self.span_from(start),
        })
    }
}
