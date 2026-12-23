//! The parser of AURA's additions (Appendix A.2 to A.6).
//!
//! The declarations and the render syntax are read here, and the VERAI phrases inside them by
//! [`verai_syntax::Parser`], which in turn calls [`Front`] where A.6 adds an expression. Three
//! productions of A.6 do not begin with a word of their own (`x := e`, `m is S`) or do not end where
//! VERAI's do (the right-hand side of a write), and VERAI's parser has no hook for them:
//!
//! - the lexer puts an empty token before the identifier that begins a write or a state test, so that
//!   both are read as primary expressions; [`check_positions`] then rejects them where A.6 has no
//!   place for them, for example `1 + x := 2` or `!m is S`;
//! - the right-hand side of a write is read as an expression, whose `;` at the top belongs to the
//!   write and not to the right-hand side.
//!
//! As in VERAI, an error ends the declaration it is in, the parser goes on with the next one, and the
//! result holds the first error of each. The nodes and the blocks of children of the render syntax nest
//! as deep as the phrases of VERAI may (E-107).

use crate::ast::*;
use crate::diag::{Diag, UiCode};
use crate::lexer::{KEYWORDS, NEXT_ACTION, lex, name_text};
use crate::visit::walk;
use verai_syntax::ast::{BinOp, NoExt};
use verai_syntax::{
    Code, Diag as CoreDiag, FileId, Keyword, MAX_NESTING, Parser, Span, Sym, SyntaxExt, Token,
    TokenKind, on_deep_stack,
};

/// AURA as a client of VERAI's parser and printer (H.3).
#[derive(Clone, Copy, Debug, Default)]
pub struct Front;

type P<'a> = Parser<'a, Front>;
type Res<T> = Result<T, Diag>;
type CoreRes<T> = Result<T, CoreDiag>;

/// Lexes and parses a program.
///
/// Lexical errors are returned alone; otherwise every declaration that fails gives its first error.
pub fn parse(file: FileId, src: &str) -> Result<Program, Vec<Diag>> {
    on_deep_stack(|| {
        let tokens = lex(file, src)?;
        program(&tokens)
    })
}

impl SyntaxExt for Front {
    type Ext = Aura;

    fn keywords(&self) -> &[&str] {
        KEYWORDS
    }

    /// Never called: [`program`] reads AURA's declarations itself, because they have errors that
    /// VERAI's [`verai_syntax::Diag`] cannot carry.
    fn parse_decl(&self, _: &mut P<'_>) -> Option<CoreRes<AuraDecl>> {
        None
    }

    fn parse_primary(&self, p: &mut P<'_>) -> Option<CoreRes<AuraExpr>> {
        let TokenKind::ExtKeyword(word) = &p.peek().kind else {
            return None;
        };
        if at_mark(p) {
            return Some(write_or_test(p));
        }
        let read: fn(&mut P<'_>) -> CoreRes<AuraExpr> = match word.as_str() {
            "read" => |p| Ok(AuraExpr::Read(p.expect_ident()?)),
            "@" => |p| Ok(AuraExpr::NodeRef(p.expect_ident()?)),
            "it" => |_| Ok(AuraExpr::It),
            "send" => send,
            "emit" => emit,
            _ => return None,
        };
        p.bump();
        Some(read(p))
    }

    fn parse_ty_atom(&self, _: &mut P<'_>) -> Option<CoreRes<NoExt>> {
        None
    }
}

// ---- tokens -----------------------------------------------------------------------------------

fn ext_word(kind: &TokenKind) -> Option<&str> {
    match kind {
        TokenKind::ExtKeyword(w) => Some(w),
        _ => None,
    }
}

fn at_ext(p: &P<'_>, word: &str) -> bool {
    !at_mark(p) && ext_word(&p.peek().kind) == Some(word)
}

fn eat_ext(p: &mut P<'_>, word: &str) -> bool {
    let yes = at_ext(p, word);
    if yes {
        p.bump();
    }
    yes
}

fn expect_ext(p: &mut P<'_>, word: &str) -> Res<()> {
    if eat_ext(p, word) {
        Ok(())
    } else {
        Err(p.unexpected(&format!("`{word}`")).into())
    }
}

/// True at the empty token that the lexer puts before a write or a state test.
fn at_mark(p: &P<'_>) -> bool {
    let t = p.peek();
    t.span.start() == t.span.end() && ext_word(&t.kind).is_some()
}

/// True if the next token is the contextual keyword `word` (A.1).
fn at_word(p: &P<'_>, word: &str) -> bool {
    matches!(&p.peek().kind, TokenKind::Ident(s) if s == word)
}

fn eat_word(p: &mut P<'_>, word: &str) -> bool {
    let yes = at_word(p, word);
    if yes {
        p.bump();
    }
    yes
}

fn expect_word(p: &mut P<'_>, word: &str) -> Res<()> {
    if eat_word(p, word) {
        Ok(())
    } else {
        Err(p.unexpected(&format!("`{word}`")).into())
    }
}

/// `name`: an identifier or a keyword of either language.
fn name(p: &mut P<'_>, what: &str) -> Res<Name> {
    if at_mark(p) {
        p.bump();
    }
    match name_text(&p.peek().kind) {
        Some(text) => Ok(Name {
            text,
            span: p.bump().span,
        }),
        None => Err(p.unexpected(what).into()),
    }
}

/// One of `words`, which are identifiers here and not keywords; its place in the list.
fn one_of(p: &mut P<'_>, words: &[&str]) -> Res<usize> {
    if at_mark(p) {
        p.bump();
    }
    let text = name_text(&p.peek().kind);
    match words.iter().position(|w| text.as_deref() == Some(w)) {
        Some(i) => {
            p.bump();
            Ok(i)
        }
        None => {
            let list: Vec<String> = words.iter().map(|w| format!("`{w}`")).collect();
            Err(p.unexpected(&list.join(" or ")).into())
        }
    }
}

fn string(p: &mut P<'_>) -> Option<Str> {
    let TokenKind::Str(value) = &p.peek().kind else {
        return None;
    };
    let value = value.clone();
    Some(Str {
        value,
        span: p.bump().span,
    })
}

fn expect_string(p: &mut P<'_>) -> CoreRes<Str> {
    match string(p) {
        Some(s) => Ok(s),
        None => Err(p.unexpected("a string literal")),
    }
}

fn expect_int(p: &mut P<'_>) -> Res<Num> {
    let TokenKind::Int(digits) = &p.peek().kind else {
        return Err(p.unexpected("an integer literal").into());
    };
    let digits = digits.clone();
    Ok(Num {
        digits,
        span: p.bump().span,
    })
}

/// `digit+ unit`, if it is next.
fn quantity(p: &mut P<'_>, unit: &str) -> Option<Num> {
    let digits = ext_word(&p.peek().kind)?.strip_suffix(unit)?;
    if at_mark(p) || !digits.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let digits = digits.to_string();
    Some(Num {
        digits,
        span: p.bump().span,
    })
}

fn expect_length(p: &mut P<'_>) -> Res<Num> {
    quantity(p, "px").ok_or_else(|| p.unexpected("a length such as `44px`").into())
}

/// The bound of an `after` or of an invariant. Anything else that could stand for a time is UI-606.
fn duration(p: &mut P<'_>) -> Res<Num> {
    if let Some(n) = quantity(p, "ms") {
        let t = p.peek();
        let computed = matches!(t.kind, TokenKind::Sym(s) if "+-*/%".contains(s.as_str()));
        if computed {
            let msg = "a timed bound is one duration, such as `180ms`, and is not computed";
            return Err(Diag::new(UiCode::Ui606, t.span, msg));
        }
        return Ok(n);
    }
    let t = p.peek();
    if matches!(
        t.kind,
        TokenKind::Int(_) | TokenKind::Ident(_) | TokenKind::ExtKeyword(_)
    ) {
        return Err(Diag::new(
            UiCode::Ui606,
            t.span,
            format!(
                "a timed bound is written with digits and `ms`, such as `180ms`; found {}",
                plain(&t.kind)
            ),
        ));
    }
    Err(p.unexpected("a duration such as `180ms`").into())
}

/// A token as a message names it.
fn plain(kind: &TokenKind) -> String {
    match kind {
        TokenKind::ExtKeyword(w) => format!("`{w}`"),
        k => k.to_string(),
    }
}

/// `open item,* close`, with an optional comma after the last item.
fn list<T>(
    p: &mut P<'_>,
    at_least_one: bool,
    mut item: impl FnMut(&mut P<'_>) -> Res<T>,
) -> Res<Vec<T>> {
    p.expect_open(Sym::LBrace)?;
    let mut items = Vec::new();
    while (at_least_one && items.is_empty()) || !p.at_sym(Sym::RBrace) {
        items.push(item(p)?);
        if !p.eat_sym(Sym::Comma) {
            break;
        }
    }
    p.expect_close(Sym::RBrace)?;
    Ok(items)
}

/// `'{' item* '}'`, the items without separators.
fn block<T>(p: &mut P<'_>, mut item: impl FnMut(&mut P<'_>) -> Res<T>) -> Res<Vec<T>> {
    p.expect_open(Sym::LBrace)?;
    let mut items = Vec::new();
    while !p.at_sym(Sym::RBrace) {
        items.push(item(p)?);
    }
    p.expect_close(Sym::RBrace)?;
    Ok(items)
}

// ---- programs and declarations (A.2) ------------------------------------------------------------

fn program(tokens: &[Token]) -> Result<Program, Vec<Diag>> {
    let mut decls = Vec::new();
    let mut diags = Vec::new();
    let mut p = Parser::new(tokens, &Front);
    while !matches!(p.peek().kind, TokenKind::Eof) {
        let start = p.pos();
        match decl(&mut p) {
            Ok(d) => decls.push(d),
            Err(d) => {
                diags.push(d);
                p = Parser::at(tokens, next_decl(tokens, start), &Front);
            }
        }
    }
    if diags.is_empty() {
        Ok(Program { decls })
    } else {
        Err(diags)
    }
}

/// The first token after `start`, where a declaration that failed begins, at which the next one can
/// begin. A word that is also used inside a component counts only outside every bracket.
fn next_decl(tokens: &[Token], start: usize) -> usize {
    let mut depth = 0_usize;
    for (i, t) in tokens.iter().enumerate().skip(start) {
        let begins = match &t.kind {
            TokenKind::Keyword(k) => match k {
                Keyword::Def
                | Keyword::Total
                | Keyword::Alias
                | Keyword::Effect
                | Keyword::Permission
                | Keyword::Primitive
                | Keyword::Affine
                | Keyword::Multishot => true,
                Keyword::Type => depth == 0,
                _ => false,
            },
            TokenKind::ExtKeyword(w) => match w.as_str() {
                "component" | "export" | "fsm" | "theme" | "breakpoints" => true,
                "extern" | "telemetry" | "signal" | "derive" => depth == 0,
                _ => false,
            },
            TokenKind::Sym(Sym::LParen | Sym::LBracket | Sym::LBrace) => {
                depth += 1;
                false
            }
            TokenKind::Sym(Sym::RParen | Sym::RBracket | Sym::RBrace) => {
                depth = depth.saturating_sub(1);
                false
            }
            _ => false,
        };
        // `export component` and `extern component` are one beginning, and so are `total def` and
        // `multishot effect`.
        let second = i > start
            && matches!(
                &tokens[i - 1].kind,
                TokenKind::Keyword(Keyword::Total | Keyword::Affine | Keyword::Multishot)
            )
            || i > start && matches!(ext_word(&tokens[i - 1].kind), Some("export" | "extern"));
        if begins && i > start && !second {
            return i;
        }
    }
    tokens.len()
}

fn decl(p: &mut P<'_>) -> Res<Decl> {
    let start = p.peek().span;
    let read: fn(&mut P<'_>) -> Res<AuraDecl> = match ext_word(&p.peek().kind) {
        Some("theme") => theme,
        Some("breakpoints") => breakpoints,
        Some("export" | "component") => component,
        Some("extern") => extern_component,
        Some("fsm") => fsm,
        Some("telemetry") => telemetry,
        Some("signal") => |p| {
            p.bump();
            Ok(AuraDecl::Signal(signal_rest(p)?))
        },
        Some("derive") => |p| {
            p.bump();
            Ok(AuraDecl::Derive(signal_rest(p)?))
        },
        _ => {
            let d = p.parse_decl()?;
            if let DeclKind::Def(def) = &d.kind {
                check_positions(&def.body)?;
            }
            return Ok(d);
        }
    };
    let kind = DeclKind::Ext(read(p)?);
    Ok(Decl {
        kind,
        span: p.span_from(start),
    })
}

fn theme(p: &mut P<'_>) -> Res<AuraDecl> {
    p.bump();
    let name = p.expect_tyid()?;
    let tokens = block(p, |p| {
        let name = p.expect_ident()?;
        p.expect_sym(Sym::Colon)?;
        let value = token_lit(p)?;
        Ok(TokenDef {
            span: p.span_from(name.span),
            name,
            value,
        })
    })?;
    Ok(AuraDecl::Theme(ThemeDecl { name, tokens }))
}

fn token_lit(p: &mut P<'_>) -> Res<TokenLit> {
    if let Some(value) = ext_word(&p.peek().kind).filter(|w| w.starts_with('#')) {
        let value = value.to_string();
        let span = p.bump().span;
        return Ok(TokenLit::Color(Str { value, span }));
    }
    if let Some(n) = quantity(p, "px") {
        return Ok(TokenLit::Length(n));
    }
    let start = p.peek().span;
    if !eat_word(p, "text") {
        return Err(p
            .unexpected("a colour such as `#1a1a1a`, a length such as `44px`, or `text(..)`")
            .into());
    }
    p.expect_open(Sym::LParen)?;
    let size = expect_length(p)?;
    p.expect_sym(Sym::Comma)?;
    let bold = one_of(p, &["regular", "bold"])? == 1;
    p.expect_close(Sym::RParen)?;
    Ok(TokenLit::Text {
        size,
        bold,
        span: p.span_from(start),
    })
}

fn breakpoints(p: &mut P<'_>) -> Res<AuraDecl> {
    p.bump();
    let one = |p: &mut P<'_>| -> Res<Breakpoint> {
        let name = p.expect_ident()?;
        p.expect_sym(Sym::Colon)?;
        let bound = expect_length(p)?;
        Ok(Breakpoint { name, bound })
    };
    p.expect_open(Sym::LBrace)?;
    let mut all = vec![one(p)?];
    while !p.at_sym(Sym::RBrace) {
        all.push(one(p)?);
    }
    p.expect_close(Sym::RBrace)?;
    Ok(AuraDecl::Breakpoints(all))
}

/// `ident ':' ty '=' expr`.
fn signal_rest(p: &mut P<'_>) -> Res<SignalDecl> {
    let name = p.expect_ident()?;
    p.expect_sym(Sym::Colon)?;
    let ty = p.parse_type()?;
    p.expect_sym(Sym::Eq)?;
    let body = expr(p)?;
    Ok(SignalDecl { name, ty, body })
}

const ORDER: &str = "the blocks of a component have this order: props, then signals, derived \
                     signals, machines and entry reactions, then mount and unmount, a11y, style, \
                     degradation, and the render clauses";

fn component(p: &mut P<'_>) -> Res<AuraDecl> {
    let export = eat_ext(p, "export");
    expect_ext(p, "component")?;
    let name = p.expect_tyid()?;
    p.expect_open(Sym::LBrace)?;
    let props = props(p)?;
    let mut state = Vec::new();
    while let Some(s) = state_decl(p)? {
        state.push(s);
    }
    let lifecycle = lifecycle(p)?;
    let a11y = if at_ext(p, "a11y") {
        Some(a11y_block(p)?)
    } else {
        None
    };
    let style = if at_ext(p, "style") {
        Some(style_block(p)?)
    } else {
        None
    };
    let degradation = if at_ext(p, "degradation") {
        Some(degradation(p)?)
    } else {
        None
    };
    let mut renders = Vec::new();
    while renders.is_empty() || at_ext(p, "render") {
        let start = p.peek().span;
        if !eat_ext(p, "render") {
            let block = matches!(
                ext_word(&p.peek().kind),
                Some("props" | "signal" | "derive" | "machine" | "mount" | "a11y" | "style")
            ) || at_word(p, "on");
            let d = Diag::from(p.unexpected("`render`"));
            return Err(if block { d.with_note(None, ORDER) } else { d });
        }
        renders.push(render_clause(p, start)?);
    }
    p.expect_close(Sym::RBrace)?;
    Ok(AuraDecl::Component(Box::new(Component {
        export,
        name,
        props,
        state,
        lifecycle,
        a11y,
        style,
        degradation,
        renders,
    })))
}

fn props(p: &mut P<'_>) -> Res<Vec<Prop>> {
    expect_ext(p, "props")?;
    list(p, false, |p| {
        let start = p.peek().span;
        if eat_ext(p, "signal") {
            let name = p.expect_ident()?;
            p.expect_sym(Sym::Colon)?;
            let write = one_of(p, &["read", "write"])? == 1;
            let ty = p.parse_type()?;
            return Ok(Prop {
                name,
                kind: PropKind::Signal { write, ty },
                span: p.span_from(start),
            });
        }
        let name = p.expect_ident()?;
        let optional = eat_ext(p, "?");
        p.expect_sym(Sym::Colon)?;
        let ty = p.parse_type()?;
        let tag = if eat_ext(p, "tagged") {
            Some(match one_of(p, &["security", "a11y"])? {
                0 => Tag::Security,
                _ => Tag::A11y,
            })
        } else {
            None
        };
        Ok(Prop {
            name,
            kind: PropKind::Value { optional, ty, tag },
            span: p.span_from(start),
        })
    })
}

fn state_decl(p: &mut P<'_>) -> Res<Option<StateDecl>> {
    let start = p.peek().span;
    let kind = if eat_ext(p, "signal") {
        StateKind::Signal(signal_rest(p)?)
    } else if eat_ext(p, "derive") {
        StateKind::Derive(signal_rest(p)?)
    } else if eat_ext(p, "machine") {
        let name = p.expect_ident()?;
        p.expect_sym(Sym::Colon)?;
        let fsm = p.expect_tyid()?;
        StateKind::Machine { name, fsm }
    } else if eat_word(p, "on") {
        let machine = p.expect_ident()?;
        expect_word(p, "enter")?;
        let pat = spat(p, 0)?;
        p.expect_sym(Sym::FatArrow)?;
        let body = expr(p)?;
        StateKind::Enter { machine, pat, body }
    } else {
        return Ok(None);
    };
    Ok(Some(StateDecl {
        kind,
        span: p.span_from(start),
    }))
}

fn lifecycle(p: &mut P<'_>) -> Res<Option<Lifecycle>> {
    let start = p.peek().span;
    if !eat_ext(p, "mount") {
        return Ok(None);
    }
    p.expect_sym(Sym::FatArrow)?;
    let mount = expr(p)?;
    expect_ext(p, "unmount")?;
    p.expect_open(Sym::LParen)?;
    let param = p.expect_ident()?;
    p.expect_close(Sym::RParen)?;
    p.expect_sym(Sym::FatArrow)?;
    let unmount = expr(p)?;
    Ok(Some(Lifecycle {
        mount,
        param,
        unmount,
        span: p.span_from(start),
    }))
}

fn extern_component(p: &mut P<'_>) -> Res<AuraDecl> {
    p.bump();
    expect_ext(p, "component")?;
    let name = p.expect_tyid()?;
    expect_word(p, "from")?;
    let module = expect_string(p)?;
    p.expect_open(Sym::LBrace)?;
    let missing = |what: &str| {
        Diag::new(
            UiCode::Ui106,
            name.span,
            format!(
                "the extern component `{}` has no {what} block: nothing can check it, so it has to \
                 state its props and its accessibility",
                name.text
            ),
        )
    };
    if !at_ext(p, "props") && (at_ext(p, "a11y") || p.at_sym(Sym::RBrace)) {
        return Err(missing("props"));
    }
    let props = props(p)?;
    if p.at_sym(Sym::RBrace) {
        return Err(missing("a11y"));
    }
    let a11y = a11y_block(p)?;
    p.expect_close(Sym::RBrace)?;
    Ok(AuraDecl::Extern(ExternDecl {
        name,
        module,
        props,
        a11y,
    }))
}

// ---- signature, style and degradation blocks (A.3) ------------------------------------------------

fn ctx_role(p: &mut P<'_>) -> Res<CtxRole> {
    let role = name(p, "a role")?;
    let within = if p.eat_keyword(Keyword::In) {
        Some(name(p, "a role")?)
    } else {
        None
    };
    Ok(CtxRole { role, within })
}

fn a11y_block(p: &mut P<'_>) -> Res<A11yBlock> {
    let start = p.peek().span;
    expect_ext(p, "a11y")?;
    let items = block(p, |p| {
        let start = p.peek().span;
        let kind = a11y_item(p)?;
        Ok(A11yItem {
            kind,
            span: p.span_from(start),
        })
    })?;
    Ok(A11yBlock {
        items,
        span: p.span_from(start),
    })
}

fn a11y_item(p: &mut P<'_>) -> Res<A11yKind> {
    if eat_ext(p, "requires") {
        let what = one_of(p, &["surface", "context", "heading"])?;
        if what == 2 {
            p.expect_sym(Sym::Ge)?;
            return Ok(A11yKind::Heading(expect_int(p)?));
        }
        p.expect_keyword(Keyword::In)?;
        return Ok(if what == 0 {
            A11yKind::Surface(list(p, true, |p| Ok(p.expect_ident()?))?)
        } else {
            A11yKind::Context(list(p, true, ctx_role)?)
        });
    }
    if eat_ext(p, "provides") {
        return Ok(
            match one_of(p, &["roots", "headings", "interactive", "tabstop"])? {
                0 => A11yKind::Roots(list(p, false, |p| name(p, "a role"))?),
                1 => A11yKind::Headings {
                    levels: list(p, false, expect_int)?,
                    passthrough: eat_word(p, "passthrough"),
                },
                2 => A11yKind::Interactive,
                _ => A11yKind::Tabstop,
            },
        );
    }
    if eat_ext(p, "slot") {
        return Ok(A11yKind::Slot(block(p, |p| {
            let start = p.peek().span;
            let kind = slot_field(p)?;
            Ok(SlotField {
                kind,
                span: p.span_from(start),
            })
        })?));
    }
    Err(p.unexpected("`requires`, `provides` or `slot`").into())
}

fn slot_field(p: &mut P<'_>) -> Res<SlotKind> {
    const FIELDS: [&str; 6] = ["surface", "context", "within", "needs", "hidden", "root"];
    let field = one_of(p, &FIELDS)?;
    match field {
        4 => return Ok(SlotKind::Hidden),
        5 => return Ok(SlotKind::Root),
        _ => p.expect_sym(Sym::Colon)?,
    };
    Ok(match field {
        0 if p.at_sym(Sym::LBrace) => {
            SlotKind::Surface(Some(list(p, true, |p| Ok(p.expect_ident()?))?))
        }
        0 => {
            one_of(p, &["inherit"])?;
            SlotKind::Surface(None)
        }
        1 if at_word(p, "inherit") && !p.peek_nth(1).kind.is_keyword(Keyword::In) => {
            p.bump();
            SlotKind::Context(None)
        }
        1 => SlotKind::Context(Some(ctx_role(p)?)),
        2 => SlotKind::Within(one_of(p, &["presentational", "inherit"])? == 0),
        _ => match one_of(p, &["item", "tabstop"])? {
            0 => SlotKind::NeedsItem,
            _ => SlotKind::NeedsTabstop,
        },
    })
}

fn style_block(p: &mut P<'_>) -> Res<StyleBlock> {
    let start = p.peek().span;
    expect_ext(p, "style")?;
    let rules = block(p, |p| {
        let start = p.peek().span;
        if eat_ext(p, "extern") {
            expect_ext(p, "style")?;
            expect_ext(p, "@")?;
            let label = p.expect_ident()?;
            let class = expect_string(p)?;
            return Ok(StyleRule {
                label,
                kind: StyleKind::Extern(class),
                span: p.span_from(start),
            });
        }
        expect_ext(p, "@")?;
        let label = p.expect_ident()?;
        p.expect_open(Sym::LBrace)?;
        let props = style_props(p, "`on` or a style property")?;
        let mut variants = Vec::new();
        while !p.at_sym(Sym::RBrace) {
            let start = p.peek().span;
            expect_word(p, "on")?;
            let name = p.expect_ident()?;
            p.expect_open(Sym::LBrace)?;
            let props = style_props(p, "a style property")?;
            p.expect_close(Sym::RBrace)?;
            variants.push(Variant {
                name,
                props,
                span: p.span_from(start),
            });
        }
        p.expect_close(Sym::RBrace)?;
        Ok(StyleRule {
            label,
            kind: StyleKind::Rule { props, variants },
            span: p.span_from(start),
        })
    })?;
    Ok(StyleBlock {
        rules,
        span: p.span_from(start),
    })
}

/// `styleProp*`, up to an `on` or the end of the block. A property after a variant is an error, which
/// the caller finds.
fn style_props(p: &mut P<'_>, expected: &str) -> Res<Vec<StyleProp>> {
    let mut props = Vec::new();
    while !p.at_sym(Sym::RBrace) && !at_word(p, "on") {
        let start = p.peek().span;
        let word = name_text(&p.peek().kind).filter(|_| !at_mark(p));
        let Some(name) = StyleName::ALL
            .into_iter()
            .find(|n| word.as_deref() == Some(n.as_str()))
        else {
            let all: Vec<&str> = StyleName::ALL.iter().map(|n| n.as_str()).collect();
            return Err(Diag::from(p.unexpected(expected)).with_note(
                None,
                format!("the style properties are {} (A.3)", all.join(", ")),
            ));
        };
        p.bump();
        p.expect_sym(Sym::Colon)?;
        let values = match name {
            StyleName::Layout => vec![choice(p, &["row", "column"])?],
            StyleName::Layer => vec![choice(p, &["flow", "overlay"])?],
            StyleName::Size => vec![p.expect_ident()?, p.expect_ident()?],
            _ => vec![p.expect_ident()?],
        };
        props.push(StyleProp {
            name,
            values,
            span: p.span_from(start),
        });
    }
    Ok(props)
}

fn choice(p: &mut P<'_>, words: &[&str]) -> Res<Name> {
    let span = p.peek().span;
    let i = one_of(p, words)?;
    Ok(Name {
        text: words[i].to_string(),
        span,
    })
}

fn degradation(p: &mut P<'_>) -> Res<Degradation> {
    let start = p.peek().span;
    expect_ext(p, "degradation")?;
    let clauses = block(p, |p| {
        let start = p.peek().span;
        expect_word(p, "on")?;
        expect_word(p, "refinement_failure")?;
        p.expect_open(Sym::LParen)?;
        let prop = p.expect_ident()?;
        p.expect_close(Sym::RParen)?;
        p.expect_sym(Sym::FatArrow)?;
        expect_ext(p, "fallback")?;
        let fallback = if eat_word(p, "value") {
            Fallback::Value(expr(p)?)
        } else if eat_ext(p, "render") {
            Fallback::Render(vnode(p, 1)?)
        } else {
            return Err(p.unexpected("`value` or `render`").into());
        };
        let open = one_of(p, &["fail_open", "fail_closed"])? == 0;
        Ok(DegClause {
            prop,
            fallback,
            open,
            span: p.span_from(start),
        })
    })?;
    Ok(Degradation {
        clauses,
        span: p.span_from(start),
    })
}

// ---- render syntax (A.4) --------------------------------------------------------------------------

fn render_clause(p: &mut P<'_>, start: Span) -> Res<RenderClause> {
    let when = if eat_ext(p, "when") {
        let machine = p.expect_ident()?;
        p.expect_keyword(Keyword::In)?;
        Some((machine, spat(p, 0)?))
    } else {
        None
    };
    p.expect_sym(Sym::FatArrow)?;
    let node = vnode(p, 1)?;
    Ok(RenderClause {
        when,
        node,
        span: p.span_from(start),
    })
}

fn too_deep(span: Span) -> CoreDiag {
    CoreDiag::new(
        Code::E107,
        span,
        format!("nesting deeper than {MAX_NESTING} levels (A.4)"),
    )
}

fn spat(p: &mut P<'_>, depth: usize) -> CoreRes<SPat> {
    let span = p.peek().span;
    let kind = match &p.peek().kind {
        TokenKind::TyId(_) => SPatKind::State(p.expect_tyid()?),
        TokenKind::Wildcard => {
            p.bump();
            SPatKind::Any
        }
        TokenKind::Sym(Sym::LParen) => {
            if depth >= MAX_NESTING {
                return Err(too_deep(span));
            }
            p.expect_open(Sym::LParen)?;
            let a = spat(p, depth + 1)?;
            p.expect_sym(Sym::Comma)?;
            let b = spat(p, depth + 1)?;
            p.expect_close(Sym::RParen)?;
            SPatKind::Pair(Box::new(a), Box::new(b))
        }
        _ => return Err(p.unexpected("a state, `_` or a pair of state patterns")),
    };
    Ok(SPat {
        kind,
        span: p.span_from(span),
    })
}

/// A node at nesting depth `depth`.
fn vnode(p: &mut P<'_>, depth: usize) -> Res<VNode> {
    let start = p.expect_sym(Sym::Lt)?;
    if depth > MAX_NESTING {
        return Err(too_deep(start).into());
    }
    if eat_ext(p, "slot") {
        p.expect_sym(Sym::Slash)?;
        p.expect_sym(Sym::Gt)?;
        return Ok(VNode::Slot(p.span_from(start)));
    }
    let tag = tag(p)?;
    let label = if eat_ext(p, "@") {
        Some(p.expect_ident()?)
    } else {
        None
    };
    let mut attrs = Vec::new();
    while !p.at_sym(Sym::Gt) && !p.at_sym(Sym::Slash) {
        attrs.push(attr(p)?);
    }
    let closed = p.eat_sym(Sym::Slash);
    p.expect_sym(Sym::Gt)?;
    let mut kids = Vec::new();
    if !closed {
        kids = children(p, depth)?;
        close_tag(p, &tag)?;
    }
    Ok(VNode::Node(Box::new(Element {
        tag,
        label,
        attrs,
        children: kids,
        closed,
        span: p.span_from(start),
    })))
}

fn tag(p: &mut P<'_>) -> Res<Name> {
    Ok(match p.peek().kind {
        TokenKind::TyId(_) => p.expect_tyid()?,
        TokenKind::Ident(_) => p.expect_ident()?,
        _ => return Err(p.unexpected("an element or a component").into()),
    })
}

fn close_tag(p: &mut P<'_>, open: &Name) -> Res<()> {
    let unclosed = |span: Span, found: String| {
        Diag::new(
            Code::E104,
            span,
            format!("`<{}>` is not closed: found {found}", open.text),
        )
        .with_note(Some(open.span), format!("`<{}>` opened here", open.text))
    };
    if !p.at_sym(Sym::Lt) {
        let t = p.peek();
        if matches!(t.kind, TokenKind::Eof | TokenKind::Sym(Sym::RBrace)) {
            return Err(unclosed(t.span, t.kind.to_string()));
        }
        return Err(
            Diag::from(p.unexpected("a child or a closing tag")).with_note(
                None,
                "a child is a node, a text in quotes, `{e}`, `if`, `match` or `for` (A.4)",
            ),
        );
    }
    p.expect_sym(Sym::Lt)?;
    p.expect_sym(Sym::Slash)?;
    let close = tag(p)?;
    if close.text != open.text {
        return Err(unclosed(close.span, format!("`</{}>`", close.text)));
    }
    p.expect_sym(Sym::Gt)?;
    Ok(())
}

fn attr(p: &mut P<'_>) -> Res<Attr> {
    let start = p.peek().span;
    // `signal p = x` binds a signal; an attribute called `signal` has its `=` at once.
    if at_ext(p, "signal") && !p.peek_nth(1).kind.is_sym(Sym::Eq) {
        p.bump();
        let name = p.expect_ident()?;
        p.expect_sym(Sym::Eq)?;
        let signal = p.expect_ident()?;
        return Ok(Attr {
            name,
            value: AttrValue::Signal(signal),
            span: p.span_from(start),
        });
    }
    let mut full = name(p, "an attribute, `/>` or `>`")?;
    while p.eat_sym(Sym::Minus) {
        let part = name(p, "the rest of an attribute name")?;
        full = Name {
            text: format!("{}-{}", full.text, part.text),
            span: p.span_from(full.span),
        };
    }
    p.expect_sym(Sym::Eq)?;
    let value = if let Some(s) = string(p) {
        AttrValue::Str(s)
    } else if p.at_sym(Sym::LBrace) {
        p.expect_open(Sym::LBrace)?;
        let e = expr(p)?;
        p.expect_close(Sym::RBrace)?;
        AttrValue::Expr(e)
    } else {
        return Err(p.unexpected("a string literal or `{`").into());
    };
    Ok(Attr {
        name: full,
        value,
        span: p.span_from(start),
    })
}

/// `child*`, for a node or a block at nesting depth `depth`.
fn children(p: &mut P<'_>, depth: usize) -> Res<Vec<Child>> {
    let mut all = Vec::new();
    loop {
        let start = p.peek().span;
        let kind = match &p.peek().kind {
            TokenKind::Sym(Sym::Lt) if !p.peek_nth(1).kind.is_sym(Sym::Slash) => {
                ChildKind::Node(vnode(p, depth + 1)?)
            }
            TokenKind::Str(s) => {
                let s = s.clone();
                p.bump();
                ChildKind::Text(s)
            }
            TokenKind::Sym(Sym::LBrace) => {
                p.expect_open(Sym::LBrace)?;
                let e = expr(p)?;
                p.expect_close(Sym::RBrace)?;
                ChildKind::Interp(e)
            }
            TokenKind::Keyword(Keyword::If) => {
                p.bump();
                let cond = expr(p)?;
                let then = child_block(p, depth + 1)?;
                let els = if p.eat_keyword(Keyword::Else) {
                    Some(child_block(p, depth + 1)?)
                } else {
                    None
                };
                ChildKind::If { cond, then, els }
            }
            TokenKind::Keyword(Keyword::Match) => {
                p.bump();
                child_match(p, depth)?
            }
            TokenKind::ExtKeyword(w) if w == "for" => {
                p.bump();
                child_for(p, start, depth)?
            }
            _ => return Ok(all),
        };
        all.push(Child {
            kind,
            span: p.span_from(start),
        });
    }
}

/// `'{' child* '}'`.
fn child_block(p: &mut P<'_>, depth: usize) -> Res<Vec<Child>> {
    let open = p.expect_open(Sym::LBrace)?;
    if depth > MAX_NESTING {
        return Err(too_deep(open).into());
    }
    let kids = children(p, depth)?;
    p.expect_close(Sym::RBrace)?;
    Ok(kids)
}

fn child_match(p: &mut P<'_>, depth: usize) -> Res<ChildKind> {
    let scrut = expr(p)?;
    p.expect_open(Sym::LBrace)?;
    let mut arms = Vec::new();
    while arms.is_empty() || p.at_sym(Sym::Bar) {
        let start = p.expect_sym(Sym::Bar)?;
        let pat = p.parse_pattern()?;
        p.expect_sym(Sym::FatArrow)?;
        let body = child_block(p, depth + 1)?;
        arms.push(ChildArm {
            pat,
            body,
            span: p.span_from(start),
        });
    }
    p.expect_close(Sym::RBrace)?;
    Ok(ChildKind::Match { scrut, arms })
}

fn child_for(p: &mut P<'_>, start: Span, depth: usize) -> Res<ChildKind> {
    let var = p.expect_ident()?;
    p.expect_keyword(Keyword::In)?;
    let list = expr(p)?;
    if p.at_sym(Sym::LBrace) {
        return Err(Diag::new(
            UiCode::Ui102,
            p.span_from(start),
            format!(
                "`for {0} in ..` has no key: write `key` and what tells the items apart, such as \
                 `key {0}.id`",
                var.text
            ),
        ));
    }
    expect_ext(p, "key")?;
    let key = expr(p)?;
    let body = child_block(p, depth + 1)?;
    Ok(ChildKind::For {
        var,
        list,
        key,
        body,
    })
}

// ---- machines and telemetry (A.5) ---------------------------------------------------------------

fn fsm(p: &mut P<'_>) -> Res<AuraDecl> {
    p.bump();
    let name = p.expect_tyid()?;
    if p.eat_sym(Sym::Eq) {
        let left = p.expect_tyid()?;
        p.expect_sym(Sym::OrOr)?;
        let right = p.expect_tyid()?;
        expect_ext(p, "sync")?;
        let sync = list(p, false, |p| Ok(p.expect_tyid()?))?;
        return Ok(AuraDecl::Compose(ComposeDecl {
            name,
            left,
            right,
            sync,
        }));
    }
    p.expect_open(Sym::LBrace)?;
    expect_ext(p, "states")?;
    let states = list(p, true, |p| Ok(p.expect_tyid()?))?;
    expect_ext(p, "events")?;
    let events = list(p, true, |p| {
        let name = p.expect_tyid()?;
        let payload = if p.at_sym(Sym::LParen) {
            p.expect_open(Sym::LParen)?;
            let t = p.parse_type()?;
            p.expect_close(Sym::RParen)?;
            Some(t)
        } else {
            None
        };
        Ok(EventDef { name, payload })
    })?;
    let context = if eat_ext(p, "context") {
        Some(list(p, false, |p| {
            let SignalDecl { name, ty, body } = signal_rest(p)?;
            Ok(CtxField {
                name,
                ty,
                init: body,
            })
        })?)
    } else {
        None
    };
    let clock = if eat_ext(p, "clock") {
        Some(p.expect_ident()?)
    } else {
        None
    };
    expect_ext(p, "transitions")?;
    let transitions = block(p, transition)?;
    let mut invariants = Vec::new();
    if eat_ext(p, "invariants") {
        p.expect_open(Sym::LBrace)?;
        invariants.push(invariant(p)?);
        while p.eat_sym(Sym::Semi) {
            invariants.push(invariant(p)?);
        }
        p.expect_close(Sym::RBrace)?;
    }
    p.expect_close(Sym::RBrace)?;
    Ok(AuraDecl::Fsm(FsmDecl {
        name,
        states,
        events,
        context,
        clock,
        transitions,
        invariants,
    }))
}

fn invariant(p: &mut P<'_>) -> Res<Invariant> {
    let state = p.expect_tyid()?;
    p.expect_sym(Sym::Colon)?;
    let clock = p.expect_ident()?;
    p.expect_sym(Sym::Le)?;
    let bound = duration(p)?;
    Ok(Invariant {
        span: p.span_from(state.span),
        state,
        clock,
        bound,
    })
}

fn transition(p: &mut P<'_>) -> Res<Transition> {
    let from = p.expect_tyid()?;
    p.expect_sym(Sym::Minus)?;
    let trigger = if eat_ext(p, "after") {
        p.expect_open(Sym::LParen)?;
        let n = duration(p)?;
        p.expect_close(Sym::RParen)?;
        Trigger::After(n)
    } else {
        let name = p.expect_tyid()?;
        let binder = if p.at_sym(Sym::LParen) {
            p.expect_open(Sym::LParen)?;
            let x = p.expect_ident()?;
            p.expect_close(Sym::RParen)?;
            Some(x)
        } else {
            None
        };
        Trigger::Event { name, binder }
    };
    p.expect_sym(Sym::Arrow)?;
    let to = p.expect_tyid()?;
    let guard = if eat_ext(p, "when") {
        Some(expr(p)?)
    } else {
        None
    };
    let mut actions = Vec::new();
    if p.at_sym(Sym::LBrace) {
        p.expect_open(Sym::LBrace)?;
        actions.push(action(p)?);
        while eat_ext(p, NEXT_ACTION) || p.eat_sym(Sym::Semi) {
            actions.push(action(p)?);
        }
        p.expect_close(Sym::RBrace)?;
    }
    Ok(Transition {
        span: p.span_from(from.span),
        from,
        trigger,
        to,
        guard,
        actions,
    })
}

/// `action`. The lexer has told the `;` between two actions from that of a sequence, so a value that
/// extends to the right stops there too, and is told to take parentheses, as A.5 says.
fn action(p: &mut P<'_>) -> Res<Action> {
    let start = p.peek().span;
    if eat_ext(p, "reset") {
        let c = p.expect_ident()?;
        return Ok(Action {
            kind: ActionKind::Reset(c),
            span: p.span_from(start),
        });
    }
    if !eat_word(p, "set") {
        return Err(p.unexpected("`set` or `reset`").into());
    }
    let field = p.expect_ident()?;
    p.expect_sym(Sym::Eq)?;
    let value = expr(p)?;
    let word = match &value.kind {
        ExprKind::Let { .. } => Some("let"),
        ExprKind::If { .. } => Some("if"),
        ExprKind::Fn { .. } => Some("fn"),
        ExprKind::Handle { .. } => Some("handle"),
        _ => None,
    };
    if let Some(word) = word
        && at_ext(p, NEXT_ACTION)
    {
        return Err(Diag::new(
            Code::E103,
            p.peek_nth(1).span,
            format!(
                "this action is read as part of the `{word}` before it, which extends to the right; \
                 put the `{word}` in parentheses: `set {} = ({word} ..); ..`",
                field.text
            ),
        )
        .with_note(Some(value.span), format!("the `{word}` begins here")));
    }
    // What follows a `;` in the value is no action.
    let rest = match &value.kind {
        ExprKind::Seq(_, rest) => Some(&**rest),
        ExprKind::Ext(AuraExpr::Write { then, .. }) => then.as_deref(),
        _ => None,
    };
    if let Some(rest) = rest {
        return Err(Diag::new(
            Code::E103,
            rest.span,
            "expected `set` or `reset`: a `;` ends the value of a `set` (A.5)",
        ));
    }
    Ok(Action {
        kind: ActionKind::Set { field, value },
        span: p.span_from(start),
    })
}

fn telemetry(p: &mut P<'_>) -> Res<AuraDecl> {
    p.bump();
    let name = p.expect_tyid()?;
    let events = block(p, |p| {
        expect_ext(p, "event")?;
        let name = expect_string(p)?;
        let fields = list(p, false, |p| {
            let name = p.expect_ident()?;
            let optional = eat_ext(p, "?");
            p.expect_sym(Sym::Colon)?;
            let pii = eat_ext(p, "pii");
            let ty = p.parse_type()?;
            Ok(FieldDecl {
                name,
                optional,
                pii,
                ty,
            })
        })?;
        Ok(TelemetryEvent { name, fields })
    })?;
    Ok(AuraDecl::Telemetry(TelemetryDecl { name, events }))
}

// ---- expressions (A.6) ----------------------------------------------------------------------------

/// An expression, with its writes and its state tests where A.6 has them.
fn expr(p: &mut P<'_>) -> Res<Expr> {
    let e = p.parse_expr()?;
    check_positions(&e)?;
    Ok(e)
}

fn send(p: &mut P<'_>) -> CoreRes<AuraExpr> {
    let machine = p.expect_ident()?;
    p.expect_sym(Sym::Dot)?;
    let event = p.expect_tyid()?;
    let arg = if p.at_sym(Sym::LParen) {
        p.expect_open(Sym::LParen)?;
        let e = p.parse_expr()?;
        p.expect_close(Sym::RParen)?;
        Some(Box::new(e))
    } else {
        None
    };
    Ok(AuraExpr::Send {
        machine,
        event,
        arg,
    })
}

fn emit(p: &mut P<'_>) -> CoreRes<AuraExpr> {
    let schema = p.expect_tyid()?;
    p.expect_sym(Sym::Dot)?;
    let event = expect_string(p)?;
    p.expect_open(Sym::LBrace)?;
    let mut fields = Vec::new();
    while !p.at_sym(Sym::RBrace) {
        let name = p.expect_ident()?;
        p.expect_sym(Sym::Eq)?;
        fields.push((name, p.parse_expr()?));
        if !p.eat_sym(Sym::Comma) {
            break;
        }
    }
    p.expect_close(Sym::RBrace)?;
    Ok(AuraExpr::Emit {
        schema,
        event,
        fields,
    })
}

/// `write (';' expr)?` or `ident 'is' spat`, at the empty token before its identifier.
fn write_or_test(p: &mut P<'_>) -> CoreRes<AuraExpr> {
    p.bump();
    let name = p.expect_ident()?;
    if ext_word(&p.bump().kind) == Some("is") {
        return Ok(AuraExpr::Is {
            machine: name,
            pat: spat(p, 0)?,
        });
    }
    let is_match = p.at_keyword(Keyword::Match);
    // A `let`, an `if`, an `fn` or a `handle` takes the `;` that follows it, as A.6 says.
    let extends = [Keyword::Let, Keyword::If, Keyword::Fn, Keyword::Handle]
        .iter()
        .any(|&k| p.at_keyword(k));
    let e = p.parse_expr()?;
    let (rhs, then) = if extends {
        (e, None)
    } else if is_match && p.eat_sym(Sym::Semi) {
        (e, Some(Box::new(p.parse_expr()?)))
    } else {
        split(e)
    };
    Ok(AuraExpr::Write {
        target: name,
        rhs: Box::new(rhs),
        then,
    })
}

/// The right-hand side of a write, and what follows its `;`. When the right-hand side is itself a
/// write, the `;` ends both.
fn split(e: Expr) -> (Expr, Option<Box<Expr>>) {
    let span = e.span;
    match e.kind {
        ExprKind::Seq(a, b) => (*a, Some(b)),
        ExprKind::Ext(AuraExpr::Write { target, rhs, then }) => {
            let span = target.span.join(rhs.span).unwrap_or(span);
            let inner = AuraExpr::Write {
                target,
                rhs,
                then: None,
            };
            let kind = ExprKind::Ext(inner);
            (Expr { kind, span }, then)
        }
        kind => (Expr { kind, span }, None),
    }
}

/// Rejects a write or a state test in a place where A.6 has none. A write is an `expr`, so it is no
/// operand; a state test is at the level of a comparison, so only `&&` and `||` take it.
fn check_positions(e: &Expr) -> Res<()> {
    let mut first: Option<Diag> = None;
    walk(e, &mut |e| {
        let (operands, tests): ([Option<&Expr>; 2], bool) = match &e.kind {
            ExprKind::Binary { op, lhs, rhs } => (
                [Some(&**lhs), Some(&**rhs)],
                matches!(op, BinOp::And | BinOp::Or),
            ),
            ExprKind::Unary { operand: a, .. }
            | ExprKind::Field { record: a, .. }
            | ExprKind::Call { callee: a, .. }
            | ExprKind::TyApp { callee: a, .. }
            | ExprKind::Do { arg: a, .. } => ([Some(&**a), None], false),
            _ => return,
        };
        for o in operands.into_iter().flatten() {
            let what = match &o.kind {
                ExprKind::Ext(AuraExpr::Write { .. }) => {
                    "a write `x := e` is no operand; put it in parentheses"
                }
                ExprKind::Ext(AuraExpr::Is { .. }) if !tests => {
                    "a state test `m is S` binds like a comparison; put it in parentheses"
                }
                _ => continue,
            };
            if first
                .as_ref()
                .is_none_or(|d| d.span().start() > o.span.start())
            {
                first = Some(Diag::new(Code::E103, o.span, what));
            }
        }
    });
    first.map_or(Ok(()), Err)
}
