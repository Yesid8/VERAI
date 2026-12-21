//! The pretty-printer of VERAI 5.1: the inverse of the parser up to layout (H.3).
//!
//! Printing a tree that the parser built and parsing the result gives the same tree, spans aside
//! (the stage 0 fixpoint, regression RV-06). The printer writes exactly the tokens of the tree, in
//! the order the parser read them: the tree keeps every token that the grammar lets a program
//! choose (parentheses, a written multiplicity, `total`, an empty `()`), and a string literal is
//! written with the escapes it needs, which may differ from those of the source but denotes the
//! same value.
//!
//! [`format_source`] also keeps the comments of the source (DECISIONS.md D-010). Each comment
//! stays between the same two tokens as in the source, with its text unchanged. A comment that
//! follows a token on the same line stays at the end of that token's line; any other comment is
//! written on a line of its own, indented as the line that follows. Formatting the result again
//! gives the same text.
//!
//! The layout is fixed and does not depend on the line width: declarations are separated by a
//! blank line; the body of a definition, the arms of a `match`, the clauses of a handler, a chain
//! of `let`s and `;`, and the branches of an `if` that holds any of these are laid out on lines of
//! their own; everything else is written on one line.
//!
//! A client prints its own nodes through [`PrintExt`], the printing counterpart of
//! [`SyntaxExt`](crate::parser::SyntaxExt).

use crate::ast::*;
use crate::diag::Diag;
use crate::lexer::lex_with_keywords;
use crate::parser::{Parser, Plain, SyntaxExt, on_deep_stack};
use crate::span::FileId;
use crate::token::TokenKind;

/// How a client prints its nodes (H.3): the printing counterpart of [`SyntaxExt`]. A hook writes
/// the node's tokens with [`Printer::token`] and the layout methods, and the VERAI phrases inside
/// it with [`Printer::expr`], [`Printer::ty`] and the like, so that what it writes parses back with
/// the parsing hooks to the same node.
pub trait PrintExt: SyntaxExt {
    /// Prints a client declaration.
    fn print_decl(&self, decl: &<Self::Ext as Ext>::Decl, p: &mut Printer<'_, Self>);
    /// Prints a client expression.
    fn print_expr(&self, expr: &<Self::Ext as Ext>::Expr, p: &mut Printer<'_, Self>);
    /// Prints a client type.
    fn print_ty(&self, ty: &<Self::Ext as Ext>::Ty, p: &mut Printer<'_, Self>);
}

impl PrintExt for Plain {
    fn print_decl(&self, decl: &NoExt, _: &mut Printer<'_, Self>) {
        match *decl {}
    }

    fn print_expr(&self, expr: &NoExt, _: &mut Printer<'_, Self>) {
        match *expr {}
    }

    fn print_ty(&self, ty: &NoExt, _: &mut Printer<'_, Self>) {
        match *ty {}
    }
}

/// Prints a program of plain VERAI, without comments.
///
/// The printer recurses once per level of nesting; [`format_source`] runs on a thread with a stack
/// large enough for the deepest program the parser accepts.
pub fn print_program(program: &Program) -> String {
    print_program_with(program, &Plain)
}

/// Prints a program, calling the client's hooks for its nodes.
pub fn print_program_with<S: PrintExt>(program: &Program<S::Ext>, ext: &S) -> String {
    let mut p = Printer::new(ext);
    p.program(program);
    render(&p.items, &[])
}

/// Prints an expression of plain VERAI on one or more lines, without comments.
pub fn print_expr(expr: &Expr) -> String {
    let mut p = Printer::new(&Plain);
    p.expr(expr);
    render(&p.items, &[])
}

/// Lexes, parses and prints `src`, keeping its comments: what `veraic fmt` writes.
pub fn format_source(file: FileId, src: &str) -> Result<String, Vec<Diag>> {
    format_source_with(file, src, &Plain)
}

/// Lexes `src` with the client's keywords, parses it and prints it, keeping its comments.
pub fn format_source_with<S: PrintExt + Sync>(
    file: FileId,
    src: &str,
    ext: &S,
) -> Result<String, Vec<Diag>> {
    on_deep_stack(|| {
        let lexed = lex_with_keywords(file, src, ext.keywords());
        if !lexed.diags.is_empty() {
            return Err(lexed.diags);
        }
        let program = Parser::new(&lexed.tokens, ext).parse_program()?;
        let comments = attach_comments(src, &lexed.tokens, &lexed.comments);
        let mut p = Printer::new(ext);
        p.program(&program);
        Ok(render(&p.items, &comments))
    })
}

// ---- comments ---------------------------------------------------------------------------------

/// A comment of the source and where it goes.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Comment {
    /// From `--` to the end of the line, the line break excluded.
    text: String,
    /// The number of tokens before it.
    before: usize,
    /// It follows a token on the same line.
    trailing: bool,
    /// On a line of its own, with an empty line before it.
    blank_before: bool,
    /// On a line of its own, with an empty line after it.
    blank_after: bool,
}

fn attach_comments(
    src: &str,
    tokens: &[crate::token::Token],
    spans: &[crate::span::Span],
) -> Vec<Comment> {
    let tokens: Vec<_> = tokens
        .iter()
        .filter(|t| !matches!(t.kind, TokenKind::Eof))
        .collect();
    let mut next = 0;
    let mut prev_comment_end = 0;
    spans
        .iter()
        .map(|span| {
            while next < tokens.len() && tokens[next].span.end() <= span.start() {
                next += 1;
            }
            let prev_token_end = if next > 0 {
                tokens[next - 1].span.end()
            } else {
                0
            };
            // What precedes the comment: a token, another comment, or the start of the text.
            let prev_end = prev_token_end.max(prev_comment_end);
            let gap = &src[prev_end..span.start()];
            let trailing = next > 0 && prev_end == prev_token_end && !gap.contains('\n');
            let blank_before = !trailing && prev_end > 0 && gap.matches('\n').count() >= 2;
            prev_comment_end = span.end();
            Comment {
                text: src[span.start()..span.end()]
                    .trim_end_matches('\r')
                    .to_string(),
                before: next,
                trailing,
                blank_before,
                blank_after: false,
            }
        })
        .collect::<Vec<_>>()
        .into_iter()
        .enumerate()
        .map(|(i, mut c)| {
            // What follows the comment: the next comment or the next token.
            let end = spans[i].end();
            let next_start = spans
                .get(i + 1)
                .map(|s| s.start())
                .into_iter()
                .chain(tokens.get(c.before).map(|t| t.span.start()))
                .min();
            c.blank_after =
                !c.trailing && next_start.is_some_and(|n| src[end..n].matches('\n').count() >= 2);
            c
        })
        .collect()
}

// ---- the first pass: tokens and layout ---------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
enum Item {
    Tok(String),
    /// One space before the next token, unless it starts a line.
    Space,
    /// The next token starts a line.
    Newline,
    /// A blank line before the next token.
    Blank,
    Indent,
    Dedent,
}

/// Builds the printed form of a tree. A [`PrintExt`] hook receives one to print a client node.
pub struct Printer<'a, S: PrintExt> {
    ext: &'a S,
    items: Vec<Item>,
}

impl<'a, S: PrintExt> Printer<'a, S> {
    fn new(ext: &'a S) -> Self {
        Printer {
            ext,
            items: Vec::new(),
        }
    }

    /// Writes one token, spelled as the lexer reads it.
    pub fn token(&mut self, text: &str) {
        self.items.push(Item::Tok(text.to_string()));
    }

    /// A space before the next token (nothing at the start of a line).
    pub fn space(&mut self) {
        self.items.push(Item::Space);
    }

    /// The next token starts a new line.
    pub fn newline(&mut self) {
        self.items.push(Item::Newline);
    }

    /// Lines started after this are indented one step more, until [`Printer::dedent`].
    pub fn indent(&mut self) {
        self.items.push(Item::Indent);
    }

    /// Ends one [`Printer::indent`].
    pub fn dedent(&mut self) {
        self.items.push(Item::Dedent);
    }

    fn sp_tok(&mut self, text: &str) {
        self.space();
        self.token(text);
    }

    fn tok_sp(&mut self, text: &str) {
        self.token(text);
        self.space();
    }

    fn name(&mut self, n: &Name) {
        self.token(&n.text);
    }

    fn comma_list<T>(&mut self, items: &[T], mut each: impl FnMut(&mut Self, &T)) {
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                self.tok_sp(",");
            }
            each(self, item);
        }
    }

    /// A phrase that is a block goes on lines of its own, one step in; any other after a space.
    fn body(&mut self, e: &Expr<S::Ext>) {
        if is_block(e) {
            self.indent();
            self.newline();
            self.expr(e);
            self.dedent();
        } else {
            self.space();
            self.expr(e);
        }
    }

    // ---- A.2

    fn program(&mut self, program: &Program<S::Ext>) {
        for (i, d) in program.decls.iter().enumerate() {
            if i > 0 {
                self.items.push(Item::Blank);
            }
            self.decl(d);
        }
    }

    /// Prints a declaration.
    pub fn decl(&mut self, d: &Decl<S::Ext>) {
        match &d.kind {
            DeclKind::Type(t) => {
                if t.affine {
                    self.tok_sp("affine");
                }
                self.tok_sp("type");
                self.name(&t.name);
                for p in &t.params {
                    self.space();
                    self.name(p);
                }
                if let Some(ctors) = &t.ctors {
                    self.sp_tok("=");
                    for (i, c) in ctors.iter().enumerate() {
                        if i > 0 {
                            self.sp_tok("|");
                        }
                        self.space();
                        self.name(&c.name);
                        if !c.fields.is_empty() {
                            self.token("(");
                            self.comma_list(&c.fields, |p, t| p.ty(t));
                            self.token(")");
                        }
                    }
                }
            }
            DeclKind::Alias(a) => {
                self.tok_sp("alias");
                self.name(&a.name);
                for p in &a.params {
                    self.space();
                    self.name(p);
                }
                self.sp_tok("=");
                self.space();
                self.ty(&a.ty);
            }
            DeclKind::Effect(e) => {
                if e.multishot {
                    self.tok_sp("multishot");
                }
                self.tok_sp("effect");
                self.name(&e.name);
                self.sp_tok("{");
                for (i, op) in e.ops.iter().enumerate() {
                    if i > 0 {
                        self.sp_tok(";");
                    }
                    self.space();
                    self.name(&op.name);
                    self.sp_tok(":");
                    self.space();
                    self.ty(&op.arg);
                    self.sp_tok("->");
                    self.space();
                    self.ty(&op.ret);
                }
                self.sp_tok("}");
            }
            DeclKind::Permission(n) => {
                self.tok_sp("permission");
                self.name(n);
            }
            DeclKind::Primitive(p) => {
                self.tok_sp("primitive");
                self.name(&p.name);
                self.tparams(&p.tparams);
                self.params(&p.params);
                self.sp_tok(":");
                self.space();
                self.ty(&p.ret);
                self.opt_row(p.row.as_ref());
            }
            DeclKind::Def(def) => {
                if def.total {
                    self.tok_sp("total");
                }
                self.tok_sp("def");
                self.name(&def.name);
                self.tparams(&def.tparams);
                self.params(&def.params);
                self.sp_tok(":");
                self.space();
                self.ty(&def.ret);
                self.opt_row(def.row.as_ref());
                if let Some(t) = &def.decreases {
                    self.sp_tok("decreases");
                    self.space();
                    self.pterm(t);
                }
                self.sp_tok("=");
                self.body(&def.body);
            }
            DeclKind::Ext(x) => {
                let ext = self.ext;
                ext.print_decl(x, self);
            }
        }
    }

    fn tparams(&mut self, tparams: &[TParam]) {
        if tparams.is_empty() {
            return;
        }
        self.token("[");
        self.comma_list(tparams, |p, t| {
            match t.kind {
                TParamKind::Type => {}
                TParamKind::Row => p.tok_sp("row"),
                TParamKind::MultishotRow => {
                    p.tok_sp("multishot");
                    p.tok_sp("row");
                }
            }
            p.name(&t.name);
        });
        self.token("]");
    }

    fn params(&mut self, params: &[Param<S::Ext>]) {
        self.token("(");
        self.comma_list(params, |p, param| p.param(param));
        self.token(")");
    }

    fn param(&mut self, param: &Param<S::Ext>) {
        self.name(&param.name);
        self.token(":");
        if let Some(m) = &param.mult {
            self.mult(m.mult);
        }
        self.space();
        self.ty(&param.ty);
    }

    fn mult(&mut self, m: Mult) {
        self.token(match m {
            Mult::Zero => "0",
            Mult::One => "1",
            Mult::Many => "w",
        });
    }

    fn opt_row(&mut self, row: Option<&Row>) {
        if let Some(r) = row {
            self.sp_tok("!");
            self.space();
            self.row(r);
        }
    }

    // ---- A.3

    /// Prints a type.
    pub fn ty(&mut self, t: &Ty<S::Ext>) {
        match &t.kind {
            TyKind::Fun { params, ret, row } => {
                self.token("(");
                self.comma_list(params, |p, fp| {
                    if let Some(n) = &fp.name {
                        p.name(n);
                        p.token(":");
                        if let Some(m) = &fp.mult {
                            p.mult(m.mult);
                        }
                        p.space();
                    }
                    p.ty(&fp.ty);
                });
                self.token(")");
                self.sp_tok("->");
                self.space();
                self.ty(ret);
                self.opt_row(row.as_deref());
            }
            TyKind::Arrow {
                arg,
                mult,
                ret,
                row,
            } => {
                self.ty(arg);
                self.sp_tok("-");
                self.mult(mult.mult);
                self.tok_sp("->");
                self.ty(ret);
                self.opt_row(row.as_deref());
            }
            TyKind::Named { name, args } => {
                self.name(name);
                for a in args {
                    self.space();
                    self.ty(a);
                }
            }
            TyKind::Ref(inner) => {
                self.tok_sp("Ref");
                self.ty(inner);
            }
            TyKind::Base(b) => self.token(match b {
                BaseTy::Int => "Int",
                BaseTy::Bool => "Bool",
                BaseTy::Str => "Str",
                BaseTy::Unit => "Unit",
            }),
            TyKind::Var(n) => self.name(n),
            TyKind::Cap(n) => {
                self.token("Cap");
                self.token("[");
                self.name(n);
                self.token("]");
            }
            TyKind::Hnd {
                effect,
                arg,
                ret,
                row,
            } => {
                self.token("Hnd");
                self.token("(");
                self.name(effect);
                self.tok_sp(",");
                self.ty(arg);
                self.tok_sp(",");
                self.ty(ret);
                self.tok_sp(",");
                self.row(row);
                self.token(")");
            }
            TyKind::Cont {
                mult,
                arg,
                ret,
                row,
            } => {
                self.token("Cont");
                self.token("[");
                self.mult(mult.mult);
                self.token("]");
                self.token("(");
                self.ty(arg);
                self.tok_sp(",");
                self.ty(ret);
                self.tok_sp(",");
                self.row(row);
                self.token(")");
            }
            TyKind::Paren(inner) => {
                self.token("(");
                self.ty(inner);
                self.token(")");
            }
            TyKind::Tuple(tys) => {
                self.token("(");
                self.comma_list(tys, |p, t| p.ty(t));
                self.token(")");
            }
            TyKind::Refine { var, base, pred } => {
                self.token("{");
                self.name(var);
                self.tok_sp(":");
                self.ty(base);
                self.sp_tok("|");
                self.space();
                self.pred(pred);
                self.token("}");
            }
            TyKind::Record(fields) => {
                self.token("{");
                self.comma_list(fields, |p, f| {
                    p.name(&f.name);
                    p.tok_sp(":");
                    p.ty(&f.ty);
                });
                self.token("}");
            }
            TyKind::Ext(x) => {
                let ext = self.ext;
                ext.print_ty(x, self);
            }
        }
    }

    /// Prints a row.
    pub fn row(&mut self, r: &Row) {
        match &r.kind {
            RowKind::Var(n) => self.name(n),
            RowKind::Labels { labels, tail } => {
                self.token("<");
                self.comma_list(labels, |p, l| p.name(l));
                if let Some(t) = tail {
                    self.sp_tok("|");
                    self.space();
                    self.name(t);
                }
                self.token(">");
            }
        }
    }

    // ---- A.4

    /// Prints an expression.
    pub fn expr(&mut self, e: &Expr<S::Ext>) {
        match &e.kind {
            ExprKind::Let { lhs, rhs, body } => {
                self.tok_sp("let");
                self.let_lhs(lhs);
                self.sp_tok("=");
                self.space();
                self.inner(rhs);
                self.sp_tok("in");
                self.newline();
                self.expr(body);
            }
            ExprKind::Seq(a, b) => {
                self.expr(a);
                self.token(";");
                self.newline();
                self.expr(b);
            }
            ExprKind::If { cond, then, els } => {
                self.tok_sp("if");
                self.inner(cond);
                self.sp_tok("then");
                if is_block(then) || is_block(els) {
                    self.indent();
                    self.newline();
                    self.expr(then);
                    self.dedent();
                    self.newline();
                    self.token("else");
                    if matches!(els.kind, ExprKind::If { .. }) {
                        self.space();
                        self.expr(els);
                    } else {
                        self.body_on_new_line(els);
                    }
                } else {
                    self.space();
                    self.expr(then);
                    self.sp_tok("else");
                    self.space();
                    self.expr(els);
                }
            }
            ExprKind::Match { scrut, arms } => {
                self.tok_sp("match");
                self.inner(scrut);
                self.sp_tok("with");
                for arm in arms {
                    self.newline();
                    self.tok_sp("|");
                    self.pat(&arm.pat);
                    self.sp_tok("=>");
                    self.body(&arm.body);
                }
                self.newline();
                self.token("end");
            }
            ExprKind::Fn {
                params,
                ret,
                row,
                body,
            } => {
                self.token("fn");
                self.params(params);
                if let Some(t) = ret {
                    self.sp_tok(":");
                    self.space();
                    self.ty(t);
                    self.opt_row(row.as_deref());
                }
                self.sp_tok("=>");
                self.body(body);
            }
            ExprKind::Handle { body, handler } => {
                self.tok_sp("handle");
                self.inner(body);
                self.sp_tok("with");
                self.space();
                self.expr(handler);
            }
            ExprKind::Handler {
                effect,
                ret_var,
                ret_body,
                clauses,
            } => {
                self.tok_sp("handler");
                self.name(effect);
                self.sp_tok("{");
                self.indent();
                self.newline();
                self.tok_sp("|");
                self.token("return");
                self.token("(");
                self.name(ret_var);
                self.token(")");
                self.sp_tok("=>");
                self.body(ret_body);
                for c in clauses {
                    self.newline();
                    self.tok_sp("|");
                    self.name(&c.op);
                    self.token("(");
                    self.name(&c.arg);
                    self.tok_sp(",");
                    self.name(&c.k);
                    self.token(")");
                    self.sp_tok("=>");
                    self.body(&c.body);
                }
                self.dedent();
                self.newline();
                self.token("}");
            }
            ExprKind::Binary { op, lhs, rhs } => {
                self.expr(lhs);
                self.sp_tok(op.as_str());
                self.space();
                self.expr(rhs);
            }
            ExprKind::Unary { op, operand } => {
                self.token(match op {
                    UnOp::Not => "!",
                    UnOp::Neg => "-",
                });
                self.expr(operand);
            }
            ExprKind::Call { callee, args } => {
                self.expr(callee);
                self.token("(");
                self.inner_list(args);
                self.token(")");
            }
            ExprKind::TyApp { callee, tys, rows } => {
                self.expr(callee);
                self.token("[");
                self.comma_list(tys, |p, t| p.ty(t));
                if !rows.is_empty() {
                    self.token(";");
                    self.space();
                    self.comma_list(rows, |p, r| p.row(r));
                }
                self.token("]");
            }
            ExprKind::Field { record, field } => {
                self.expr(record);
                self.token(".");
                self.name(field);
            }
            ExprKind::Var(n) => self.name(n),
            ExprKind::Int(s) => self.token(s),
            ExprKind::Str(s) => self.token(&quote(s)),
            ExprKind::Bool(b) => self.token(if *b { "true" } else { "false" }),
            ExprKind::Ctor { name, args } => {
                self.name(name);
                if !args.is_empty() {
                    self.token("(");
                    self.inner_list(args);
                    self.token(")");
                }
            }
            ExprKind::Unit => {
                self.token("(");
                self.token(")");
            }
            ExprKind::Paren(inner) => {
                self.token("(");
                self.inner(inner);
                self.token(")");
            }
            ExprKind::Tuple(items) => {
                self.token("(");
                self.inner_list(items);
                self.token(")");
            }
            ExprKind::Record(fields) => {
                self.token("{");
                self.comma_list(fields, |p, f| {
                    p.name(&f.name);
                    p.sp_tok("=");
                    p.space();
                    p.inner(&f.value);
                });
                self.token("}");
            }
            ExprKind::Do { effect, op, arg } => {
                self.tok_sp("do");
                self.name(effect);
                self.token(".");
                self.name(op);
                self.space();
                self.expr(arg);
            }
            ExprKind::Resume { k, arg } => {
                self.tok_sp("resume");
                self.name(k);
                self.token("(");
                self.inner(arg);
                self.token(")");
            }
            ExprKind::New(a) | ExprKind::Get(a) => {
                self.token(if matches!(e.kind, ExprKind::New(_)) {
                    "new"
                } else {
                    "get"
                });
                self.token("(");
                self.inner(a);
                self.token(")");
            }
            ExprKind::Put(r, v) => {
                self.token("put");
                self.token("(");
                self.inner(r);
                self.tok_sp(",");
                self.inner(v);
                self.token(")");
            }
            ExprKind::Unfold { def, args } => {
                self.tok_sp("unfold");
                self.name(def);
                self.token("(");
                self.comma_list(args, |p, t| p.pterm(t));
                self.token(")");
            }
            ExprKind::Hole(n) => self.token(&format!("?{}", n.text)),
            ExprKind::Ext(x) => {
                let ext = self.ext;
                ext.print_expr(x, self);
            }
        }
    }

    /// A phrase written where the line goes on after it: a block in it is indented one step.
    fn inner(&mut self, e: &Expr<S::Ext>) {
        if is_block(e) {
            self.indent();
            self.expr(e);
            self.dedent();
        } else {
            self.expr(e);
        }
    }

    fn inner_list(&mut self, items: &[Expr<S::Ext>]) {
        self.comma_list(items, |p, a| p.inner(a));
    }

    fn body_on_new_line(&mut self, e: &Expr<S::Ext>) {
        self.indent();
        self.newline();
        self.expr(e);
        self.dedent();
    }

    fn let_lhs(&mut self, lhs: &LetLhs<S::Ext>) {
        match lhs {
            LetLhs::Pair(a, b) => {
                self.token("(");
                self.name(a);
                self.tok_sp(",");
                self.name(b);
                self.token(")");
            }
            LetLhs::Bind { binder, mult, ty } => {
                match binder {
                    Binder::Name(n) => self.name(n),
                    Binder::Wildcard(_) => self.token("_"),
                }
                if mult.is_some() || ty.is_some() {
                    self.token(":");
                    if let Some(m) = mult {
                        self.mult(m.mult);
                    }
                    if let Some(t) = ty {
                        self.space();
                        self.ty(t);
                    }
                }
            }
        }
    }

    // ---- A.5

    /// Prints a pattern.
    pub fn pat(&mut self, p: &Pat) {
        match &p.kind {
            PatKind::Var(n) => self.name(n),
            PatKind::Wildcard => self.token("_"),
            PatKind::Int(s) => self.token(s),
            PatKind::Str(s) => self.token(&quote(s)),
            PatKind::Bool(b) => self.token(if *b { "true" } else { "false" }),
            PatKind::Ctor { name, args } => {
                self.name(name);
                if !args.is_empty() {
                    self.token("(");
                    self.comma_list(args, |q, a| q.pat(a));
                    self.token(")");
                }
            }
            PatKind::Unit => {
                self.token("(");
                self.token(")");
            }
            PatKind::Tuple(items) => {
                self.token("(");
                self.comma_list(items, |q, a| q.pat(a));
                self.token(")");
            }
        }
    }

    // ---- A.6

    /// Prints a predicate.
    pub fn pred(&mut self, p: &Pred) {
        match &p.kind {
            PredKind::Implies(a, b) => self.pred_op(a, "==>", b),
            PredKind::Or(a, b) => self.pred_op(a, "||", b),
            PredKind::And(a, b) => self.pred_op(a, "&&", b),
            PredKind::Not(q) => {
                self.token("!");
                self.pred(q);
            }
            PredKind::Cmp { op, lhs, rhs } => {
                self.pterm(lhs);
                self.sp_tok(op.as_str());
                self.space();
                self.pterm(rhs);
            }
            PredKind::Term(t) => self.pterm(t),
            PredKind::Forall { var, lo, hi, body } => {
                self.tok_sp("forall");
                self.name(var);
                self.sp_tok("in");
                self.space();
                self.token("[");
                self.token(lo);
                self.tok_sp(",");
                self.token(hi);
                self.token(")");
                self.tok_sp(".");
                self.pred(body);
            }
            PredKind::Paren(q) => {
                self.token("(");
                self.pred(q);
                self.token(")");
            }
        }
    }

    fn pred_op(&mut self, a: &Pred, op: &str, b: &Pred) {
        self.pred(a);
        self.sp_tok(op);
        self.space();
        self.pred(b);
    }

    /// Prints a predicate term.
    pub fn pterm(&mut self, t: &PTerm) {
        match &t.kind {
            PTermKind::Binary { op, lhs, rhs } => {
                self.pterm(lhs);
                self.sp_tok(op.as_str());
                self.space();
                self.pterm(rhs);
            }
            PTermKind::Neg(inner) => {
                self.token("-");
                self.pterm(inner);
            }
            PTermKind::Var(n) => self.name(n),
            PTermKind::Int(s) => self.token(s),
            PTermKind::Str(s) => self.token(&quote(s)),
            PTermKind::Bool(b) => self.token(if *b { "true" } else { "false" }),
            PTermKind::Unit => {
                self.token("(");
                self.token(")");
            }
            PTermKind::Call { func: name, args } | PTermKind::Ctor { name, args } => {
                self.name(name);
                if !args.is_empty() {
                    self.token("(");
                    self.comma_list(args, |p, a| p.pterm(a));
                    self.token(")");
                }
            }
            PTermKind::Paren(inner) => {
                self.token("(");
                self.pterm(inner);
                self.token(")");
            }
            PTermKind::Pair(a, b) => {
                self.token("(");
                self.pterm(a);
                self.tok_sp(",");
                self.pterm(b);
                self.token(")");
            }
            PTermKind::If { cond, then, els } => {
                self.tok_sp("if");
                self.pred(cond);
                self.sp_tok("then");
                self.space();
                self.pterm(then);
                self.sp_tok("else");
                self.space();
                self.pterm(els);
            }
        }
    }
}

/// An expression laid out on lines of its own: a chain of `let`s or `;`, a `match`, a `handle` or a
/// handler, an `if` that holds one of these, or a function whose body is one.
fn is_block<X: Ext>(e: &Expr<X>) -> bool {
    match &e.kind {
        ExprKind::Let { .. }
        | ExprKind::Seq(..)
        | ExprKind::Match { .. }
        | ExprKind::Handle { .. }
        | ExprKind::Handler { .. } => true,
        ExprKind::If { then, els, .. } => is_block(then) || is_block(els),
        ExprKind::Fn { body, .. } => is_block(body),
        _ => false,
    }
}

/// A string literal that denotes `s`: `"` and `\` escaped, a line break or a tab as `\n` or `\t`,
/// any other control character as `\u{...}`, everything else as itself (A.1, D-006).
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// ---- the second pass: layout and comments ------------------------------------------------------

/// Two spaces per step of indentation.
const INDENT: &str = "  ";

struct Out {
    text: String,
    indent: usize,
    /// A space was asked for before the next token.
    space: bool,
    /// The next token or comment starts a line (after `Newline`, or a comment at a line's end).
    newline: bool,
    /// The next token or comment is preceded by a blank line.
    blank: bool,
    /// The next line is started by a comment, not by the layout: it is indented one step more.
    cont: bool,
}

impl Out {
    fn at_line_start(&self) -> bool {
        self.text.is_empty() || self.text.ends_with('\n')
    }

    /// Ends the current line so that `n` line breaks (1 or 2) precede what comes next, except at
    /// the start of the text.
    fn breaks(&mut self, n: usize) {
        if self.text.is_empty() {
            return;
        }
        let have = self.text.chars().rev().take_while(|&c| c == '\n').count();
        for _ in have..n {
            self.text.push('\n');
        }
    }

    /// Starts something at the beginning of a line or after a space, as asked for.
    fn start(&mut self, at_line_start: bool) {
        if self.blank {
            self.breaks(2);
        } else if self.newline || at_line_start {
            self.breaks(1);
        }
        if self.at_line_start() {
            for _ in 0..self.indent + usize::from(self.cont) {
                self.text.push_str(INDENT);
            }
        } else if self.space {
            self.text.push(' ');
        }
        self.space = false;
        self.newline = false;
        self.blank = false;
    }

    fn token(&mut self, t: &str) {
        self.start(false);
        self.cont = false;
        // `-` followed by `-` would start a comment.
        if self.text.ends_with('-') && t.starts_with('-') {
            self.text.push(' ');
        }
        self.text.push_str(t);
    }

    fn own_line_comment(&mut self, c: &Comment) {
        // A comment that the layout would put in the middle of a line breaks it.
        if !(self.at_line_start() || self.newline || self.blank) {
            self.cont = true;
        }
        self.blank |= c.blank_before;
        self.start(true);
        self.text.push_str(&c.text);
        self.newline = true;
        self.blank = c.blank_after;
    }

    fn trailing_comment(&mut self, c: &Comment) {
        self.text.push(' ');
        self.text.push_str(&c.text);
        self.newline = true;
        self.cont = true;
        self.space = false;
    }
}

fn render(items: &[Item], comments: &[Comment]) -> String {
    let mut out = Out {
        text: String::new(),
        indent: 0,
        space: false,
        newline: false,
        blank: false,
        cont: false,
    };
    let mut next_comment = 0;
    let mut tokens = 0;
    for item in items {
        match item {
            Item::Tok(t) => {
                while let Some(c) = comments.get(next_comment) {
                    if c.before != tokens || c.trailing {
                        break;
                    }
                    out.own_line_comment(c);
                    next_comment += 1;
                }
                out.token(t);
                tokens += 1;
                while let Some(c) = comments.get(next_comment) {
                    if c.before != tokens || !c.trailing {
                        break;
                    }
                    out.trailing_comment(c);
                    next_comment += 1;
                }
            }
            Item::Space => out.space = true,
            Item::Newline => {
                out.newline = true;
                out.cont = false;
            }
            Item::Blank => {
                out.blank = true;
                out.cont = false;
            }
            Item::Indent => out.indent += 1,
            Item::Dedent => out.indent = out.indent.saturating_sub(1),
        }
    }
    // The comments after the last token (those that follow it on its line were written with it)
    // start lines of their own, without indentation.
    out.indent = 0;
    out.cont = false;
    out.newline = true;
    for c in &comments[next_comment..] {
        out.own_line_comment(c);
    }
    if !out.text.is_empty() && !out.text.ends_with('\n') {
        out.text.push('\n');
    }
    out.text
}
