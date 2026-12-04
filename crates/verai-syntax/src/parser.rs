//! The parser of VERAI 5.1 (Appendix A.2 to A.6, and the contract of H.3).
//!
//! A recursive-descent parser over the tokens of [`crate::lexer`]. The entry points of H.3 are the
//! methods [`Parser::parse_program`], [`Parser::parse_decl`], [`Parser::parse_expr`],
//! [`Parser::parse_type`], [`Parser::parse_pattern`] and [`Parser::parse_pred`], each usable on a
//! token stream positioned by the caller. A client front end registers extra keywords and three
//! hooks through [`SyntaxExt`]; [`parse_source`] and [`parse_fragment`] lex and parse text.
//!
//! The parser never panics and never backtracks. Errors are [`Diag`]s: E-103 (unexpected token),
//! E-104 (unbalanced delimiter, or `match` without `end`) and E-105 (keyword or reserved type name
//! where an identifier is required). Two places of A.3 and A.6 where a production cannot be chosen
//! from the next token are parsed through a cover form (see [`Parser::parse_type`] and the
//! predicate atoms), and chains of `let`, `if`, `fn`, `handle` and `;` are parsed by iteration, so
//! that a long function body does not deepen the recursion. Nesting deeper than [`MAX_NESTING`] is
//! rejected with E-103 (DECISIONS.md D-007).

use crate::ast::*;
use crate::diag::{Code, Diag, Note};
use crate::lexer::lex_with_keywords;
use crate::span::{FileId, Span};
use crate::token::{Keyword, ReservedTy, Sym, Token, TokenKind};

/// How deeply expressions, types, patterns and predicates may nest (DECISIONS.md D-007, A.1).
///
/// Each nested expression, type, pattern, predicate or predicate term counts one level; a chain of
/// `let`, `if`, `fn`, `handle`, `;` or operators does not deepen the nesting.
pub const MAX_NESTING: usize = 256;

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
pub fn parse_source_with<S: SyntaxExt>(
    file: FileId,
    src: &str,
    ext: &S,
) -> Result<Program<S::Ext>, Vec<Diag>> {
    let lexed = lex_with_keywords(file, src, ext.keywords());
    if !lexed.diags.is_empty() {
        return Err(lexed.diags);
    }
    Parser::new(&lexed.tokens, ext).parse_program()
}

/// Lexes `src` and parses it with `f`, which must consume the whole input.
///
/// For example `parse_fragment(file, "x + 1", |p| p.parse_expr())`.
pub fn parse_fragment<T>(
    file: FileId,
    src: &str,
    f: impl FnOnce(&mut Parser<'_, Plain>) -> Result<T, Diag>,
) -> Result<T, Vec<Diag>> {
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
    depth: usize,
}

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
        ret: Option<Ty<X>>,
        row: Option<Row>,
    },
    Handle {
        start: Span,
        body: Expr<X>,
    },
    Seq {
        lhs: Expr<X>,
    },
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
        }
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

    fn enter(&mut self) -> Result<(), Diag> {
        if self.depth >= MAX_NESTING {
            return Err(Diag::new(
                Code::E103,
                self.peek().span,
                format!("nesting deeper than {MAX_NESTING} levels"),
            ));
        }
        self.depth += 1;
        Ok(())
    }

    fn leave<T>(&mut self, r: Result<T, Diag>) -> Result<T, Diag> {
        self.depth -= 1;
        r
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

    fn is_mult_at(&self, n: usize) -> bool {
        match &self.peek_nth(n).kind {
            TokenKind::Int(s) => s == "0" || s == "1",
            TokenKind::Keyword(Keyword::W) => true,
            _ => false,
        }
    }

    // ---- A.2 declarations --------------------------------------------------------------------

    /// `program ::= decl*`, to the end of the input.
    ///
    /// After an error the parser skips to the next token that can start a declaration and goes
    /// on, so the result holds the first error of every declaration that failed.
    pub fn parse_program(&mut self) -> Result<Program<S::Ext>, Vec<Diag>> {
        let mut decls = Vec::new();
        let mut diags = Vec::new();
        while !matches!(self.peek().kind, TokenKind::Eof) {
            match self.parse_decl() {
                Ok(d) => decls.push(d),
                Err(d) => {
                    diags.push(d);
                    self.recover();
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

    fn recover(&mut self) {
        self.open.clear();
        self.depth = 0;
        let before = self.pos;
        while !matches!(self.peek().kind, TokenKind::Eof) {
            if self.pos > before && self.starts_decl() {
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
        let arg = self.nested(Self::ty_app)?;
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

    fn nested<T>(&mut self, f: fn(&mut Self) -> Result<T, Diag>) -> Result<T, Diag> {
        self.enter()?;
        let r = f(self);
        self.leave(r)
    }

    /// `ty` (A.3).
    ///
    /// A `(` at the start of a type opens either the parameter list of a function type or a
    /// parenthesised or pair type, and only the token after the matching `)` tells which (A.3).
    /// The parser reads the list as `fparam`s, the cover of both, and decides at the `)`: `->`
    /// makes a function type; otherwise every element must be a plain type.
    pub fn parse_type(&mut self) -> Result<Ty<S::Ext>, Diag> {
        self.nested(Self::ty)
    }

    fn ty(&mut self) -> Result<Ty<S::Ext>, Diag> {
        let start = self.peek().span;
        let app = if self.at_sym(Sym::LParen) {
            self.expect_open(Sym::LParen)?;
            let mut fparams = vec![self.fparam()?];
            while self.eat_sym(Sym::Comma) {
                fparams.push(self.fparam()?);
            }
            self.expect_close(Sym::RParen)?;
            if self.eat_sym(Sym::Arrow) {
                let ret = self.parse_type()?;
                let row = self.opt_row()?;
                return Ok(Ty {
                    kind: TyKind::Fun {
                        params: fparams,
                        ret: Box::new(ret),
                        row,
                    },
                    span: self.span_from(start),
                });
            }
            let mut tys = Vec::with_capacity(fparams.len());
            for fp in fparams {
                match fp.name {
                    Some(name) => {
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
                    None => tys.push(fp.ty),
                }
            }
            let kind = if tys.len() == 1 {
                TyKind::Paren(Box::new(tys.remove(0)))
            } else {
                TyKind::Tuple(tys)
            };
            Ty {
                kind,
                span: self.span_from(start),
            }
        } else {
            self.ty_app()?
        };
        // `tyapp '-' mult '->' ty ('!' row)?`
        if self.at_sym(Sym::Minus) && self.is_mult_at(1) && self.peek_nth(2).kind.is_sym(Sym::Arrow)
        {
            self.bump();
            let mult = self
                .mult()
                .ok_or_else(|| self.unexpected("a multiplicity"))?;
            self.bump();
            let ret = self.parse_type()?;
            let row = self.opt_row()?;
            return Ok(Ty {
                kind: TyKind::Arrow {
                    arg: Box::new(app),
                    mult,
                    ret: Box::new(ret),
                    row,
                },
                span: self.span_from(start),
            });
        }
        Ok(app)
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
        let start = self.peek().span;
        match &self.peek().kind {
            TokenKind::TyId(s) => {
                let name = Name {
                    text: s.clone(),
                    span: start,
                };
                self.bump();
                let mut args = Vec::new();
                loop {
                    if let TokenKind::ExtKeyword(_) = self.peek().kind {
                        let at = self.peek().span;
                        let ext = self.ext;
                        match ext.parse_ty_atom(self) {
                            Some(r) => {
                                let node = r?;
                                args.push(Ty {
                                    kind: TyKind::Ext(node),
                                    span: self.span_from(at),
                                });
                            }
                            None => break,
                        }
                    } else if self.starts_ty_atom() {
                        args.push(self.nested(Self::ty_atom)?);
                    } else {
                        break;
                    }
                }
                Ok(Ty {
                    kind: TyKind::Named { name, args },
                    span: self.span_from(start),
                })
            }
            TokenKind::ReservedTy(ReservedTy::Ref) => {
                self.bump();
                let inner = self.nested(Self::ty_atom)?;
                Ok(Ty {
                    kind: TyKind::Ref(Box::new(inner)),
                    span: self.span_from(start),
                })
            }
            _ => self.ty_atom(),
        }
    }

    /// `tyatom` (A.3).
    fn ty_atom(&mut self) -> Result<Ty<S::Ext>, Diag> {
        let start = self.peek().span;
        let kind = match self.peek().kind.clone() {
            TokenKind::ReservedTy(t) => match base_ty(t) {
                Some(b) => {
                    self.bump();
                    TyKind::Base(b)
                }
                None => self.reserved_ty_atom(t)?,
            },
            TokenKind::TyId(s) => {
                self.bump();
                TyKind::Named {
                    name: Name {
                        text: s,
                        span: start,
                    },
                    args: Vec::new(),
                }
            }
            TokenKind::Ident(s) => {
                self.bump();
                TyKind::Var(Name {
                    text: s,
                    span: start,
                })
            }
            TokenKind::Sym(Sym::LParen) => {
                self.expect_open(Sym::LParen)?;
                let mut tys = vec![self.parse_type()?];
                while self.eat_sym(Sym::Comma) {
                    tys.push(self.parse_type()?);
                }
                self.expect_close(Sym::RParen)?;
                if tys.len() == 1 {
                    TyKind::Paren(Box::new(tys.remove(0)))
                } else {
                    TyKind::Tuple(tys)
                }
            }
            TokenKind::Sym(Sym::LBrace) => self.brace_ty()?,
            TokenKind::ExtKeyword(_) => {
                let ext = self.ext;
                match ext.parse_ty_atom(self) {
                    Some(r) => TyKind::Ext(r?),
                    None => return Err(self.unexpected("a type")),
                }
            }
            _ => return Err(self.unexpected("a type")),
        };
        Ok(Ty {
            kind,
            span: self.span_from(start),
        })
    }

    /// `'Cap' '[' tyid ']'`, `'Hnd' '(' ... ')'` or `'Cont' '[' mult ']' '(' ... ')'`.
    fn reserved_ty_atom(&mut self, t: ReservedTy) -> Result<TyKind<S::Ext>, Diag> {
        match t {
            ReservedTy::Cap => {
                self.bump();
                self.expect_open(Sym::LBracket)?;
                let perm = self.expect_tyid()?;
                self.expect_close(Sym::RBracket)?;
                Ok(TyKind::Cap(perm))
            }
            ReservedTy::Hnd => {
                self.bump();
                self.expect_open(Sym::LParen)?;
                let effect = self.expect_tyid()?;
                self.expect_sym(Sym::Comma)?;
                let arg = self.parse_type()?;
                self.expect_sym(Sym::Comma)?;
                let ret = self.parse_type()?;
                self.expect_sym(Sym::Comma)?;
                let row = self.parse_row()?;
                self.expect_close(Sym::RParen)?;
                Ok(TyKind::Hnd {
                    effect,
                    arg: Box::new(arg),
                    ret: Box::new(ret),
                    row,
                })
            }
            ReservedTy::Cont => {
                self.bump();
                self.expect_open(Sym::LBracket)?;
                // A.3: "mult is 1 or w".
                let mult = match self.peek().kind {
                    TokenKind::Int(ref s) if s == "1" => self.mult(),
                    TokenKind::Keyword(Keyword::W) => self.mult(),
                    _ => None,
                }
                .ok_or_else(|| self.unexpected("`1` or `w`"))?;
                self.expect_close(Sym::RBracket)?;
                self.expect_open(Sym::LParen)?;
                let arg = self.parse_type()?;
                self.expect_sym(Sym::Comma)?;
                let ret = self.parse_type()?;
                self.expect_sym(Sym::Comma)?;
                let row = self.parse_row()?;
                self.expect_close(Sym::RParen)?;
                Ok(TyKind::Cont {
                    mult,
                    arg: Box::new(arg),
                    ret: Box::new(ret),
                    row,
                })
            }
            _ => Err(self.unexpected("a type")),
        }
    }

    /// `'{' ident ':' ty '|' pred '}'` or `'{' ident ':' ty (',' ident ':' ty)* '}'`.
    fn brace_ty(&mut self) -> Result<TyKind<S::Ext>, Diag> {
        self.expect_open(Sym::LBrace)?;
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
        Ok(kind)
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
    /// as possible; a chain of them is read by iteration and folded from the right.
    pub fn parse_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        self.nested(Self::expr)
    }

    fn expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let mut frames: Vec<Frame<S::Ext>> = Vec::new();
        let mut tail = loop {
            let start = self.peek().span;
            match self.peek().kind {
                TokenKind::Keyword(Keyword::Let) => {
                    self.bump();
                    let lhs = self.let_lhs()?;
                    self.expect_sym(Sym::Eq)?;
                    let rhs = self.parse_expr()?;
                    self.expect_keyword(Keyword::In)?;
                    frames.push(Frame::Let { start, lhs, rhs });
                }
                TokenKind::Keyword(Keyword::If) => {
                    self.bump();
                    let cond = self.parse_expr()?;
                    self.expect_keyword(Keyword::Then)?;
                    let then = self.parse_expr()?;
                    self.expect_keyword(Keyword::Else)?;
                    frames.push(Frame::If { start, cond, then });
                }
                TokenKind::Keyword(Keyword::Fn) => {
                    self.bump();
                    self.expect_open(Sym::LParen)?;
                    let params = self.params()?;
                    self.expect_close(Sym::RParen)?;
                    let (ret, row) = if self.eat_sym(Sym::Colon) {
                        (Some(self.parse_type()?), self.opt_row()?)
                    } else {
                        (None, None)
                    };
                    self.expect_sym(Sym::FatArrow)?;
                    frames.push(Frame::Fn {
                        start,
                        params,
                        ret,
                        row,
                    });
                }
                TokenKind::Keyword(Keyword::Handle) => {
                    self.bump();
                    let body = self.parse_expr()?;
                    self.expect_keyword(Keyword::With)?;
                    frames.push(Frame::Handle { start, body });
                }
                TokenKind::Keyword(Keyword::Match) => break self.match_expr()?,
                _ => {
                    let lhs = self.or_expr()?;
                    if self.eat_sym(Sym::Semi) {
                        frames.push(Frame::Seq { lhs });
                    } else {
                        break lhs;
                    }
                }
            }
        };
        while let Some(frame) = frames.pop() {
            tail = match frame {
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
            };
        }
        Ok(tail)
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
                ty = Some(self.parse_type()?);
            }
            if mult.is_none() && ty.is_none() {
                return Err(self.unexpected("a multiplicity or a type after `:`"));
            }
        }
        Ok(LetLhs::Bind { binder, mult, ty })
    }

    /// `'match' expr 'with' ('|' pat '=>' expr)+ 'end'`. A missing `end` is E-104.
    fn match_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let start = self.expect_keyword(Keyword::Match)?;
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
        Ok(Expr {
            kind: ExprKind::Match {
                scrut: Box::new(scrut),
                arms,
            },
            span: self.span_from(start),
        })
    }

    fn binary(lhs: Expr<S::Ext>, op: BinOp, rhs: Expr<S::Ext>) -> Expr<S::Ext> {
        Expr {
            span: join(lhs.span, rhs.span),
            kind: ExprKind::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
        }
    }

    /// `or ::= and ('||' and)*`
    fn or_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let mut lhs = self.and_expr()?;
        while self.eat_sym(Sym::OrOr) {
            let rhs = self.and_expr()?;
            lhs = Self::binary(lhs, BinOp::Or, rhs);
        }
        Ok(lhs)
    }

    /// `and ::= cmp ('&&' cmp)*`
    fn and_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let mut lhs = self.cmp_expr()?;
        while self.eat_sym(Sym::AndAnd) {
            let rhs = self.cmp_expr()?;
            lhs = Self::binary(lhs, BinOp::And, rhs);
        }
        Ok(lhs)
    }

    /// `cmp ::= add (op add)?`: comparisons do not associate.
    fn cmp_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let lhs = self.add_expr()?;
        if let Some(op) = cmp_op(&self.peek().kind) {
            self.bump();
            let rhs = self.add_expr()?;
            return Ok(Self::binary(lhs, op, rhs));
        }
        Ok(lhs)
    }

    /// `add ::= mul (('+' | '-' | '++') mul)*`, left associative.
    fn add_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let mut lhs = self.mul_expr()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Sym(Sym::Plus) => BinOp::Add,
                TokenKind::Sym(Sym::Minus) => BinOp::Sub,
                TokenKind::Sym(Sym::PlusPlus) => BinOp::Concat,
                _ => return Ok(lhs),
            };
            self.bump();
            let rhs = self.mul_expr()?;
            lhs = Self::binary(lhs, op, rhs);
        }
    }

    /// `mul ::= unary (('*' | '/' | '%') unary)*`, left associative.
    fn mul_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let mut lhs = self.unary_expr()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Sym(Sym::Star) => BinOp::Mul,
                TokenKind::Sym(Sym::Slash) => BinOp::Div,
                TokenKind::Sym(Sym::Percent) => BinOp::Mod,
                _ => return Ok(lhs),
            };
            self.bump();
            let rhs = self.unary_expr()?;
            lhs = Self::binary(lhs, op, rhs);
        }
    }

    /// `unary ::= '!' unary | '-' unary | postfix`
    fn unary_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let mut ops = Vec::new();
        loop {
            let op = match self.peek().kind {
                TokenKind::Sym(Sym::Bang) => UnOp::Not,
                TokenKind::Sym(Sym::Minus) => UnOp::Neg,
                _ => break,
            };
            ops.push((op, self.bump().span));
        }
        let mut e = self.postfix_expr()?;
        while let Some((op, span)) = ops.pop() {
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

    /// `postfix ::= primary ( '(' args? ')' | '[' tyargs ']' | '.' ident )*`
    fn postfix_expr(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let start = self.peek().span;
        let mut e = self.primary()?;
        loop {
            if self.at_sym(Sym::LParen) {
                self.expect_open(Sym::LParen)?;
                let args = if self.at_sym(Sym::RParen) {
                    Vec::new()
                } else {
                    self.args()?
                };
                self.expect_close(Sym::RParen)?;
                e = Expr {
                    kind: ExprKind::Call {
                        callee: Box::new(e),
                        args,
                    },
                    span: self.span_from(start),
                };
            } else if self.at_sym(Sym::LBracket) {
                self.expect_open(Sym::LBracket)?;
                let (tys, rows) = self.tyargs()?;
                self.expect_close(Sym::RBracket)?;
                e = Expr {
                    kind: ExprKind::TyApp {
                        callee: Box::new(e),
                        tys,
                        rows,
                    },
                    span: self.span_from(start),
                };
            } else if self.eat_sym(Sym::Dot) {
                let field = self.expect_ident()?;
                e = Expr {
                    kind: ExprKind::Field {
                        record: Box::new(e),
                        field,
                    },
                    span: self.span_from(start),
                };
            } else {
                return Ok(e);
            }
        }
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

    /// `'(' expr ')'`, the argument form of `resume`, `new` and `get`.
    fn paren_arg(&mut self) -> Result<Expr<S::Ext>, Diag> {
        self.expect_open(Sym::LParen)?;
        let e = self.parse_expr()?;
        self.expect_close(Sym::RParen)?;
        Ok(e)
    }

    /// `primary` (A.4).
    fn primary(&mut self) -> Result<Expr<S::Ext>, Diag> {
        let start = self.peek().span;
        let kind = match self.peek().kind.clone() {
            TokenKind::Ident(s) => {
                self.bump();
                ExprKind::Var(Name {
                    text: s,
                    span: start,
                })
            }
            TokenKind::Int(s) => {
                self.bump();
                ExprKind::Int(s)
            }
            TokenKind::Str(s) => {
                self.bump();
                ExprKind::Str(s)
            }
            TokenKind::Keyword(Keyword::True) => {
                self.bump();
                ExprKind::Bool(true)
            }
            TokenKind::Keyword(Keyword::False) => {
                self.bump();
                ExprKind::Bool(false)
            }
            TokenKind::Hole(s) => {
                self.bump();
                ExprKind::Hole(Name {
                    text: s,
                    span: start,
                })
            }
            TokenKind::TyId(s) => {
                self.bump();
                let name = Name {
                    text: s,
                    span: start,
                };
                let mut args = Vec::new();
                if self.at_sym(Sym::LParen) {
                    self.expect_open(Sym::LParen)?;
                    args = self.args()?;
                    self.expect_close(Sym::RParen)?;
                }
                ExprKind::Ctor { name, args }
            }
            TokenKind::Sym(Sym::LParen) => {
                self.expect_open(Sym::LParen)?;
                if self.at_sym(Sym::RParen) {
                    self.expect_close(Sym::RParen)?;
                    ExprKind::Unit
                } else {
                    let mut items = self.args()?;
                    self.expect_close(Sym::RParen)?;
                    if items.len() == 1 {
                        ExprKind::Paren(Box::new(items.remove(0)))
                    } else {
                        ExprKind::Tuple(items)
                    }
                }
            }
            TokenKind::Sym(Sym::LBrace) => {
                self.expect_open(Sym::LBrace)?;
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
                ExprKind::Record(fields)
            }
            TokenKind::Keyword(Keyword::Do) => {
                self.bump();
                let effect = self.expect_tyid()?;
                self.expect_sym(Sym::Dot)?;
                let op = self.expect_ident()?;
                let arg = self.nested(Self::primary)?;
                ExprKind::Do {
                    effect,
                    op,
                    arg: Box::new(arg),
                }
            }
            TokenKind::Keyword(Keyword::Resume) => {
                self.bump();
                let k = self.expect_ident()?;
                let arg = self.paren_arg()?;
                ExprKind::Resume {
                    k,
                    arg: Box::new(arg),
                }
            }
            TokenKind::Keyword(Keyword::New) => {
                self.bump();
                ExprKind::New(Box::new(self.paren_arg()?))
            }
            TokenKind::Keyword(Keyword::Get) => {
                self.bump();
                ExprKind::Get(Box::new(self.paren_arg()?))
            }
            TokenKind::Keyword(Keyword::Put) => {
                self.bump();
                self.expect_open(Sym::LParen)?;
                let r = self.parse_expr()?;
                self.expect_sym(Sym::Comma)?;
                let v = self.parse_expr()?;
                self.expect_close(Sym::RParen)?;
                ExprKind::Put(Box::new(r), Box::new(v))
            }
            TokenKind::Keyword(Keyword::Unfold) => {
                self.bump();
                let def = self.expect_ident()?;
                self.expect_open(Sym::LParen)?;
                let mut args = vec![self.parse_pterm()?];
                while self.eat_sym(Sym::Comma) {
                    args.push(self.parse_pterm()?);
                }
                self.expect_close(Sym::RParen)?;
                ExprKind::Unfold { def, args }
            }
            TokenKind::Keyword(Keyword::Handler) => self.handler()?,
            TokenKind::ExtKeyword(_) => {
                let ext = self.ext;
                match ext.parse_primary(self) {
                    Some(r) => ExprKind::Ext(r?),
                    None => return Err(self.unexpected("an expression")),
                }
            }
            _ => return Err(self.unexpected("an expression")),
        };
        Ok(Expr {
            kind,
            span: self.span_from(start),
        })
    }

    /// `'handler' tyid '{' '|' 'return' '(' ident ')' '=>' expr
    ///  ('|' ident '(' ident ',' ident ')' '=>' expr)* '}'`
    fn handler(&mut self) -> Result<ExprKind<S::Ext>, Diag> {
        self.expect_keyword(Keyword::Handler)?;
        let effect = self.expect_tyid()?;
        self.expect_open(Sym::LBrace)?;
        self.expect_sym(Sym::Bar)?;
        self.expect_keyword(Keyword::Return)?;
        self.expect_open(Sym::LParen)?;
        let ret_var = self.expect_ident()?;
        self.expect_close(Sym::RParen)?;
        self.expect_sym(Sym::FatArrow)?;
        let ret_body = self.parse_expr()?;
        let mut clauses = Vec::new();
        loop {
            let start = self.peek().span;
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
                span: self.span_from(start),
            });
        }
        self.expect_close(Sym::RBrace)?;
        Ok(ExprKind::Handler {
            effect,
            ret_var,
            ret_body: Box::new(ret_body),
            clauses,
        })
    }

    // ---- A.5 patterns ------------------------------------------------------------------------

    /// `pat` (A.5).
    pub fn parse_pattern(&mut self) -> Result<Pat, Diag> {
        self.nested(Self::pat)
    }

    fn pat(&mut self) -> Result<Pat, Diag> {
        let start = self.peek().span;
        let kind = match self.peek().kind.clone() {
            TokenKind::Ident(s) => {
                self.bump();
                PatKind::Var(Name {
                    text: s,
                    span: start,
                })
            }
            TokenKind::Wildcard => {
                self.bump();
                PatKind::Wildcard
            }
            TokenKind::Int(s) => {
                self.bump();
                PatKind::Int(s)
            }
            TokenKind::Str(s) => {
                self.bump();
                PatKind::Str(s)
            }
            TokenKind::Keyword(Keyword::True) => {
                self.bump();
                PatKind::Bool(true)
            }
            TokenKind::Keyword(Keyword::False) => {
                self.bump();
                PatKind::Bool(false)
            }
            TokenKind::TyId(s) => {
                self.bump();
                let name = Name {
                    text: s,
                    span: start,
                };
                let mut args = Vec::new();
                if self.at_sym(Sym::LParen) {
                    self.expect_open(Sym::LParen)?;
                    args.push(self.parse_pattern()?);
                    while self.eat_sym(Sym::Comma) {
                        args.push(self.parse_pattern()?);
                    }
                    self.expect_close(Sym::RParen)?;
                }
                PatKind::Ctor { name, args }
            }
            TokenKind::Sym(Sym::LParen) => {
                self.expect_open(Sym::LParen)?;
                if self.at_sym(Sym::RParen) {
                    self.expect_close(Sym::RParen)?;
                    PatKind::Unit
                } else {
                    let mut items = vec![self.parse_pattern()?];
                    self.expect_sym(Sym::Comma)?;
                    items.push(self.parse_pattern()?);
                    while self.eat_sym(Sym::Comma) {
                        items.push(self.parse_pattern()?);
                    }
                    self.expect_close(Sym::RParen)?;
                    PatKind::Tuple(items)
                }
            }
            _ => return Err(self.unexpected("a pattern")),
        };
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
        self.nested(Self::pred)
    }

    /// `pred ::= pimp`; `pimp ::= por ('==>' pimp)?`, right associative.
    fn pred(&mut self) -> Result<Pred, Diag> {
        let mut chain = vec![self.por()?];
        while self.eat_sym(Sym::Implies) {
            chain.push(self.por()?);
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

    /// `por ::= pand ('||' pand)*`
    fn por(&mut self) -> Result<Pred, Diag> {
        let mut lhs = self.pand()?;
        while self.eat_sym(Sym::OrOr) {
            let rhs = self.pand()?;
            lhs = Pred {
                span: join(lhs.span, rhs.span),
                kind: PredKind::Or(Box::new(lhs), Box::new(rhs)),
            };
        }
        Ok(lhs)
    }

    /// `pand ::= pnot ('&&' pnot)*`
    fn pand(&mut self) -> Result<Pred, Diag> {
        let mut lhs = self.pnot()?;
        while self.eat_sym(Sym::AndAnd) {
            let rhs = self.pnot()?;
            lhs = Pred {
                span: join(lhs.span, rhs.span),
                kind: PredKind::And(Box::new(lhs), Box::new(rhs)),
            };
        }
        Ok(lhs)
    }

    /// `pnot ::= '!' pnot | patom`
    fn pnot(&mut self) -> Result<Pred, Diag> {
        let mut bangs = Vec::new();
        while self.at_sym(Sym::Bang) {
            bangs.push(self.bump().span);
        }
        let mut p = self.patom()?;
        while let Some(span) = bangs.pop() {
            p = Pred {
                span: join(span, p.span),
                kind: PredKind::Not(Box::new(p)),
            };
        }
        Ok(p)
    }

    /// `patom` (A.6), with the cover form for a leading `(` described at [`Parser::parse_pred`].
    fn patom(&mut self) -> Result<Pred, Diag> {
        let start = self.peek().span;
        if self.eat_keyword(Keyword::Forall) {
            let var = self.expect_ident()?;
            self.expect_keyword(Keyword::In)?;
            // `'[' intlit ',' intlit ')'` is a half-open interval, not a bracket pair.
            self.expect_sym(Sym::LBracket)?;
            let lo = self.int_lit()?;
            self.expect_sym(Sym::Comma)?;
            let hi = self.int_lit()?;
            self.expect_sym(Sym::RParen)?;
            self.expect_sym(Sym::Dot)?;
            let body = self.parse_pred()?;
            return Ok(Pred {
                kind: PredKind::Forall {
                    var,
                    lo,
                    hi,
                    body: Box::new(body),
                },
                span: self.span_from(start),
            });
        }
        if self.at_sym(Sym::LParen) {
            self.expect_open(Sym::LParen)?;
            if self.at_sym(Sym::RParen) {
                self.expect_close(Sym::RParen)?;
                let unit = PTerm {
                    kind: PTermKind::Unit,
                    span: self.span_from(start),
                };
                return self.term_then_cmp(unit);
            }
            let inner = self.parse_pred()?;
            let term = match inner.kind {
                PredKind::Term(first) => {
                    if self.eat_sym(Sym::Comma) {
                        let second = self.parse_pterm()?;
                        self.expect_close(Sym::RParen)?;
                        PTermKind::Pair(Box::new(first), Box::new(second))
                    } else {
                        self.expect_close(Sym::RParen)?;
                        PTermKind::Paren(Box::new(first))
                    }
                }
                kind => {
                    self.expect_close(Sym::RParen)?;
                    let inner = Pred {
                        kind,
                        span: inner.span,
                    };
                    return Ok(Pred {
                        kind: PredKind::Paren(Box::new(inner)),
                        span: self.span_from(start),
                    });
                }
            };
            let first = PTerm {
                kind: term,
                span: self.span_from(start),
            };
            let pmul = self.pmul_rest(first)?;
            let pterm = self.pterm_rest(pmul)?;
            return self.cmp_tail(pterm);
        }
        let t = self.parse_pterm()?;
        self.cmp_tail(t)
    }

    fn term_then_cmp(&mut self, first: PTerm) -> Result<Pred, Diag> {
        let pmul = self.pmul_rest(first)?;
        let pterm = self.pterm_rest(pmul)?;
        self.cmp_tail(pterm)
    }

    /// `pterm (op pterm)?` with a comparison operator, or the term alone.
    fn cmp_tail(&mut self, lhs: PTerm) -> Result<Pred, Diag> {
        if let Some(op) = cmp_op(&self.peek().kind) {
            self.bump();
            let rhs = self.parse_pterm()?;
            return Ok(Pred {
                span: join(lhs.span, rhs.span),
                kind: PredKind::Cmp { op, lhs, rhs },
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

    /// `pterm ::= pmul (('+' | '-') pmul)*`
    pub fn parse_pterm(&mut self) -> Result<PTerm, Diag> {
        self.nested(Self::pterm)
    }

    fn pterm(&mut self) -> Result<PTerm, Diag> {
        let first = self.pmul()?;
        self.pterm_rest(first)
    }

    fn pbinary(lhs: PTerm, op: BinOp, rhs: PTerm) -> PTerm {
        PTerm {
            span: join(lhs.span, rhs.span),
            kind: PTermKind::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
        }
    }

    fn pterm_rest(&mut self, mut lhs: PTerm) -> Result<PTerm, Diag> {
        loop {
            let op = match self.peek().kind {
                TokenKind::Sym(Sym::Plus) => BinOp::Add,
                TokenKind::Sym(Sym::Minus) => BinOp::Sub,
                _ => return Ok(lhs),
            };
            self.bump();
            let rhs = self.pmul()?;
            lhs = Self::pbinary(lhs, op, rhs);
        }
    }

    /// `pmul ::= punary (('*' | '/' | '%') punary)*`
    fn pmul(&mut self) -> Result<PTerm, Diag> {
        let first = self.punary()?;
        self.pmul_rest(first)
    }

    fn pmul_rest(&mut self, mut lhs: PTerm) -> Result<PTerm, Diag> {
        loop {
            let op = match self.peek().kind {
                TokenKind::Sym(Sym::Star) => BinOp::Mul,
                TokenKind::Sym(Sym::Slash) => BinOp::Div,
                TokenKind::Sym(Sym::Percent) => BinOp::Mod,
                _ => return Ok(lhs),
            };
            self.bump();
            let rhs = self.punary()?;
            lhs = Self::pbinary(lhs, op, rhs);
        }
    }

    /// `punary ::= '-' punary | pprim`
    fn punary(&mut self) -> Result<PTerm, Diag> {
        let mut minuses = Vec::new();
        while self.at_sym(Sym::Minus) {
            minuses.push(self.bump().span);
        }
        let mut t = self.pprim()?;
        while let Some(span) = minuses.pop() {
            t = PTerm {
                span: join(span, t.span),
                kind: PTermKind::Neg(Box::new(t)),
            };
        }
        Ok(t)
    }

    /// `'(' pterm (',' pterm)* ')'`
    fn pterm_args(&mut self) -> Result<Vec<PTerm>, Diag> {
        self.expect_open(Sym::LParen)?;
        let mut args = vec![self.parse_pterm()?];
        while self.eat_sym(Sym::Comma) {
            args.push(self.parse_pterm()?);
        }
        self.expect_close(Sym::RParen)?;
        Ok(args)
    }

    /// `pprim` (A.6).
    fn pprim(&mut self) -> Result<PTerm, Diag> {
        let start = self.peek().span;
        let kind = match self.peek().kind.clone() {
            TokenKind::Ident(s) => {
                self.bump();
                let name = Name {
                    text: s,
                    span: start,
                };
                if self.at_sym(Sym::LParen) {
                    PTermKind::Call {
                        func: name,
                        args: self.pterm_args()?,
                    }
                } else {
                    PTermKind::Var(name)
                }
            }
            TokenKind::Int(s) => {
                self.bump();
                PTermKind::Int(s)
            }
            TokenKind::Str(s) => {
                self.bump();
                PTermKind::Str(s)
            }
            TokenKind::Keyword(Keyword::True) => {
                self.bump();
                PTermKind::Bool(true)
            }
            TokenKind::Keyword(Keyword::False) => {
                self.bump();
                PTermKind::Bool(false)
            }
            TokenKind::TyId(s) => {
                self.bump();
                let name = Name {
                    text: s,
                    span: start,
                };
                let args = if self.at_sym(Sym::LParen) {
                    self.pterm_args()?
                } else {
                    Vec::new()
                };
                PTermKind::Ctor { name, args }
            }
            TokenKind::Sym(Sym::LParen) => {
                self.expect_open(Sym::LParen)?;
                if self.at_sym(Sym::RParen) {
                    self.expect_close(Sym::RParen)?;
                    PTermKind::Unit
                } else {
                    let first = self.parse_pterm()?;
                    if self.eat_sym(Sym::Comma) {
                        let second = self.parse_pterm()?;
                        self.expect_close(Sym::RParen)?;
                        PTermKind::Pair(Box::new(first), Box::new(second))
                    } else {
                        self.expect_close(Sym::RParen)?;
                        PTermKind::Paren(Box::new(first))
                    }
                }
            }
            TokenKind::Keyword(Keyword::If) => {
                self.bump();
                let cond = self.parse_pred()?;
                self.expect_keyword(Keyword::Then)?;
                let then = self.parse_pterm()?;
                self.expect_keyword(Keyword::Else)?;
                let els = self.parse_pterm()?;
                PTermKind::If {
                    cond: Box::new(cond),
                    then: Box::new(then),
                    els: Box::new(els),
                }
            }
            _ => return Err(self.unexpected("a predicate term")),
        };
        Ok(PTerm {
            kind,
            span: self.span_from(start),
        })
    }
}
