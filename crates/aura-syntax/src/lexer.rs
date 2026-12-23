//! The lexical additions of A.1, over the lexer of VERAI.
//!
//! The text is lexed by [`verai_syntax::lex_with_keywords`] with AURA's reserved words, and what A.1
//! adds is put together from its result: nothing of VERAI's lexical grammar is repeated here.
//!
//! - `@` and the `?` of an optional field, which VERAI rejects as unexpected characters (E-101), become
//!   tokens, and so does a colour, `#` with six or eight hexadecimal digits (eight are read so that
//!   aura-theme can answer with UI-701);
//! - an integer with `px` or `ms` right after it is a length or a duration;
//! - `:` with `=` right after it is `:=`.
//!
//! All of them are [`TokenKind::ExtKeyword`]s, the kind of token that VERAI's parser gives to its
//! client. Three more steps let AURA's grammar in where VERAI's parser has no hook:
//!
//! - an effect label written as a name (`sig.read`, `clock`; A.1 `label`) becomes one type name with
//!   that text, which is what a label is in VERAI's grammar of rows. A row begins at a `<` after `!`,
//!   `,` or `;`, where no other phrase of the two languages has one;
//! - an identifier that begins a write (`x := e`) or a state test (`m is S`) is preceded by an empty
//!   token, so that VERAI's parser calls its client there (see [`crate::parser`]);
//! - the `;` before a `set x =` or a `reset c` separates two actions of a transition (A.5) and is no
//!   sequencing, which it would be for VERAI's parser. No expression has either after a `;`.

use crate::diag::Diag;
use verai_syntax::{Code, FileId, Span, Sym, Token, TokenKind, lex_with_keywords};

/// The reserved words that A.1 adds to those of VERAI, in its order.
pub const KEYWORDS: &[&str] = &[
    "component",
    "props",
    "signal",
    "derive",
    "machine",
    "mount",
    "unmount",
    "a11y",
    "requires",
    "provides",
    "slot",
    "style",
    "extern",
    "degradation",
    "fallback",
    "render",
    "when",
    "for",
    "key",
    "fsm",
    "states",
    "events",
    "context",
    "clock",
    "transitions",
    "invariants",
    "after",
    "reset",
    "sync",
    "telemetry",
    "event",
    "pii",
    "theme",
    "breakpoints",
    "read",
    "send",
    "emit",
    "is",
    "it",
    "tagged",
    "export",
];

/// The tokens of the text of a file, or its lexical errors.
pub fn lex(file: FileId, src: &str) -> Result<Vec<Token>, Vec<Diag>> {
    let lexed = lex_with_keywords(file, src, KEYWORDS);
    let mut tokens = lexed.tokens;
    let mut diags = Vec::new();
    for d in lexed.diags {
        let (start, end) = (d.span().start(), d.span().end());
        let text = src.get(start..end).unwrap_or("");
        let added = match text {
            "@" | "?" if d.code() == Code::E101 => Some(end),
            "#" if d.code() == Code::E101 => colour_end(src, end),
            _ => None,
        };
        match added {
            Some(end) => {
                // The digits of a colour were read as numbers and names: this token replaces them.
                tokens.retain(|t| {
                    t.span.start() < start || t.span.start() >= end || t.kind == TokenKind::Eof
                });
                let at = tokens.partition_point(|t| t.span.start() < start);
                tokens.insert(at, ext(&src[start..end], Span::new(file, start, end)));
            }
            None => diags.push(Diag::from(d)),
        }
    }
    if !diags.is_empty() {
        return Err(diags);
    }
    Ok(mark(actions(labels(join(tokens)))))
}

fn ext(text: &str, span: Span) -> Token {
    Token {
        kind: TokenKind::ExtKeyword(text.to_string()),
        span,
    }
}

/// The end of the colour whose digits start at `from`: six or eight hexadecimal digits that no
/// letter, digit, `_` or `'` follows.
fn colour_end(src: &str, from: usize) -> Option<usize> {
    let rest = src.get(from..)?;
    let n = rest.bytes().take_while(u8::is_ascii_hexdigit).count();
    let next = rest[n..].chars().next();
    let ends = !next.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '\'');
    (ends && (n == 6 || n == 8)).then_some(from + n)
}

fn is_word(kind: &TokenKind, word: &str) -> bool {
    matches!(kind, TokenKind::Ident(s) if s == word)
}

/// Puts together the tokens that A.1 reads as one: lengths, durations and `:=`.
fn join(tokens: Vec<Token>) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::with_capacity(tokens.len());
    for t in tokens {
        let joined = out.last().and_then(|last| {
            if last.span.end() != t.span.start() {
                return None;
            }
            let text = match (&last.kind, &t.kind) {
                (TokenKind::Int(n), k) if is_word(k, "px") => format!("{n}px"),
                (TokenKind::Int(n), k) if is_word(k, "ms") => format!("{n}ms"),
                (TokenKind::Sym(Sym::Colon), TokenKind::Sym(Sym::Eq)) => ":=".to_string(),
                _ => return None,
            };
            Some(ext(&text, last.span.join(t.span)?))
        });
        match joined {
            Some(j) => {
                out.pop();
                out.push(j);
            }
            None => out.push(t),
        }
    }
    out
}

/// The word of a token that A.1 lets stand as a `name`: an identifier or a keyword of either language.
pub(crate) fn name_text(kind: &TokenKind) -> Option<String> {
    match kind {
        TokenKind::Ident(s) => Some(s.clone()),
        TokenKind::Keyword(k) => Some(k.as_str().to_string()),
        TokenKind::ExtKeyword(s) if KEYWORDS.contains(&s.as_str()) => Some(s.clone()),
        _ => None,
    }
}

/// Reads the labels of every row that has one written as a name.
fn labels(tokens: Vec<Token>) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let opens = tokens[i].kind.is_sym(Sym::Lt)
            && out.last().is_some_and(|t| {
                matches!(t.kind, TokenKind::Sym(Sym::Bang | Sym::Comma | Sym::Semi))
            });
        out.push(tokens[i].clone());
        i += 1;
        if !opens {
            continue;
        }
        loop {
            match label(&tokens[i..]) {
                Some((token, n)) => {
                    out.push(token);
                    i += n;
                }
                // A label of VERAI, or something that its parser will report.
                None if matches!(tokens.get(i), Some(t) if matches!(t.kind, TokenKind::TyId(_))) => {
                    out.push(tokens[i].clone());
                    i += 1;
                }
                None => break,
            }
            match tokens.get(i) {
                Some(t) if t.kind.is_sym(Sym::Comma) => {
                    out.push(t.clone());
                    i += 1;
                }
                _ => break,
            }
        }
    }
    out
}

/// `name ('.' name)?` at the start of `tokens`, as one type name, and the number of tokens it takes.
fn label(tokens: &[Token]) -> Option<(Token, usize)> {
    let first = tokens.first()?;
    let mut text = name_text(&first.kind)?;
    let mut span = first.span;
    let mut n = 1;
    if tokens.get(1).is_some_and(|t| t.kind.is_sym(Sym::Dot)) {
        let second = tokens.get(2)?;
        text = format!("{text}.{}", name_text(&second.kind)?);
        span = span.join(second.span)?;
        n = 3;
    }
    let kind = TokenKind::TyId(text);
    Some((Token { kind, span }, n))
}

/// The text of the token that separates two actions.
pub(crate) const NEXT_ACTION: &str = ";";

/// Tells the `;` between two actions from the one of a sequence.
fn actions(mut tokens: Vec<Token>) -> Vec<Token> {
    for i in 0..tokens.len() {
        let kind = |n: usize| tokens.get(i + n).map(|t| &t.kind);
        let ident = |n: usize| matches!(kind(n), Some(TokenKind::Ident(_)));
        let action = match kind(1) {
            Some(TokenKind::ExtKeyword(w)) => w == "reset" && ident(2),
            Some(k) => is_word(k, "set") && ident(2) && kind(3).is_some_and(|k| k.is_sym(Sym::Eq)),
            None => false,
        };
        if action && tokens[i].kind.is_sym(Sym::Semi) {
            tokens[i].kind = TokenKind::ExtKeyword(NEXT_ACTION.to_string());
        }
    }
    tokens
}

/// Puts an empty token before each identifier that begins a write or a state test. After a `.`, a
/// `let` or a word that a name must follow, the identifier is something else.
fn mark(tokens: Vec<Token>) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::with_capacity(tokens.len());
    for (i, t) in tokens.iter().enumerate() {
        if let TokenKind::Ident(name) = &t.kind
            && let Some(Token {
                kind: TokenKind::ExtKeyword(next),
                ..
            }) = tokens.get(i + 1)
            && (next == ":=" || next == "is")
            && !out.last().is_some_and(|p| {
                matches!(
                    &p.kind,
                    TokenKind::Sym(Sym::Dot | Sym::Lt)
                        | TokenKind::Keyword(verai_syntax::Keyword::Let)
                        | TokenKind::ExtKeyword(_)
                ) && !matches!(&p.kind, TokenKind::ExtKeyword(w) if w == ":=" || w == "key" || w == "when")
            })
        {
            out.push(ext(name, Span::point(t.span.file(), t.span.start())));
        }
        out.push(t.clone());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<String> {
        lex(FileId(0), src)
            .unwrap_or_else(|d| panic!("{src}: {}", d[0]))
            .into_iter()
            .map(|t| t.kind.to_string())
            .collect()
    }

    fn errors(src: &str) -> Vec<String> {
        lex(FileId(0), src)
            .expect_err(src)
            .iter()
            .map(|d| format!("{} {}", d.code(), d.span().start()))
            .collect()
    }

    #[test]
    fn colours_lengths_and_durations_are_one_token() {
        assert_eq!(
            kinds("#1a1a1a #0b5fff #66708580 44px 180ms 1 px"),
            [
                "keyword `#1a1a1a`",
                "keyword `#0b5fff`",
                "keyword `#66708580`",
                "keyword `44px`",
                "keyword `180ms`",
                "integer literal `1`",
                "identifier `px`",
                "end of input"
            ]
        );
        assert_eq!(errors("#fff"), ["E-101 0"]);
        assert_eq!(errors("#1234567"), ["E-101 0"]);
        assert_eq!(errors("#1a1a1ag"), ["E-101 0"]);
    }

    #[test]
    fn a_label_is_one_name_in_a_row_and_only_there() {
        assert_eq!(
            kinds("! <sig.read, Dom, clock | e>")[2],
            "type name `sig.read`"
        );
        assert_eq!(
            kinds("! <sig.read, Dom, clock | e>")[6],
            "type name `clock`"
        );
        assert_eq!(kinds("a < sig.read").len(), 6);
    }

    #[test]
    fn a_write_and_a_state_test_are_marked() {
        assert_eq!(kinds("(x := 1)")[1], "keyword `x`");
        assert_eq!(kinds("a && m is S")[2], "keyword `m`");
        assert_eq!(kinds("r.x := 1")[2], "identifier `x`");
        assert_eq!(kinds("read x := 1")[1], "identifier `x`");
    }

    #[test]
    fn a_semicolon_between_actions_is_not_a_sequence() {
        assert_eq!(kinds("set x = 1; set y = 2")[4], "keyword `;`");
        assert_eq!(kinds("set x = 1; reset c")[4], "keyword `;`");
        assert_eq!(kinds("x := 1; y := 2")[4], "`;`");
        assert_eq!(kinds("a; set(1)")[1], "`;`");
    }

    #[test]
    fn other_characters_stay_errors_and_every_one_is_reported() {
        assert_eq!(errors("x $ @y ~"), ["E-101 2", "E-101 7"]);
        assert_eq!(kinds("x?: Int")[1], "keyword `?`");
    }
}
