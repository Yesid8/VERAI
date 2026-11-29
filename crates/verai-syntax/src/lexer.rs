//! The lexer (VERAI 5.1 Appendix A.1).
//!
//! [`lex`] turns source text into tokens with spans. It never panics and never stops at an error:
//! every lexical error becomes a [`Diag`] and lexing goes on, so one run reports them all. The
//! codes it raises are E-101 (unexpected character), E-102 (unterminated string literal or invalid
//! escape) and, for a hole named by a keyword, E-105.
//!
//! Details that A.1 leaves open are fixed by DECISIONS.md D-006: a string literal does not span
//! lines; characters outside ASCII may appear in comments and string literals only; a carriage
//! return is whitespace; a `\u{...}` escape must name a Unicode scalar value.

use crate::diag::{Code, Diag};
use crate::span::{FileId, Span};
use crate::token::{Keyword, ReservedTy, Sym, Token, TokenKind};

/// The result of lexing one source file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lexed {
    /// The tokens in source order, ending with exactly one [`TokenKind::Eof`].
    pub tokens: Vec<Token>,
    /// The span of every comment, from its `--` to the end of its line, in source order.
    /// Comments are not tokens (A.1); the spans are kept for tools that must preserve them.
    pub comments: Vec<Span>,
    /// The lexical errors, in source order. Empty when the text is lexically well formed.
    pub diags: Vec<Diag>,
}

impl Lexed {
    /// The tokens if there was no lexical error, the diagnostics otherwise.
    pub fn into_result(self) -> Result<Vec<Token>, Vec<Diag>> {
        if self.diags.is_empty() {
            Ok(self.tokens)
        } else {
            Err(self.diags)
        }
    }
}

/// Lexes `src`, the text of the file `file`, by A.1.
pub fn lex(file: FileId, src: &str) -> Lexed {
    lex_with_keywords(file, src, &[])
}

/// Lexes `src` with the extra keywords of a client front end (H.3).
///
/// A word that A.1 would read as an `ident` or a `tyid` and that is listed in `extra` becomes a
/// [`TokenKind::ExtKeyword`]. The keywords and reserved type names of A.1 keep their meaning: an
/// entry of `extra` that repeats one of them has no effect.
pub fn lex_with_keywords(file: FileId, src: &str, extra: &[&str]) -> Lexed {
    let mut lx = Lexer {
        file,
        src,
        bytes: src.as_bytes(),
        pos: 0,
        extra,
        out: Lexed {
            tokens: Vec::new(),
            comments: Vec::new(),
            diags: Vec::new(),
        },
    };
    lx.run();
    lx.out
}

struct Lexer<'a> {
    file: FileId,
    src: &'a str,
    bytes: &'a [u8],
    /// Byte offset of the next unread byte. Always on a character boundary of `src`.
    pos: usize,
    extra: &'a [&'a str],
    out: Lexed,
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_lowercase() || b == b'_'
}

fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'\''
}

fn is_tyid_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

impl Lexer<'_> {
    fn peek(&self, ahead: usize) -> Option<u8> {
        self.bytes.get(self.pos + ahead).copied()
    }

    fn span(&self, start: usize, end: usize) -> Span {
        Span::new(self.file, start, end)
    }

    fn push(&mut self, kind: TokenKind, start: usize) {
        let span = self.span(start, self.pos);
        self.out.tokens.push(Token { kind, span });
    }

    fn error(&mut self, code: Code, start: usize, end: usize, msg: impl Into<String>) {
        let span = self.span(start, end);
        self.out.diags.push(Diag::new(code, span, msg));
    }

    /// The character at `pos` and its length in bytes. `pos` must be before the end of input.
    fn char_here(&self) -> (char, usize) {
        match self.src.get(self.pos..).and_then(|s| s.chars().next()) {
            Some(ch) => (ch, ch.len_utf8()),
            // Unreachable while `pos` stays on a character boundary; one byte keeps the lexer
            // moving rather than panicking if that invariant were ever broken.
            None => (char::REPLACEMENT_CHARACTER, 1),
        }
    }

    /// Advances while `pred` holds and returns the text passed over. `pred` must accept ASCII
    /// bytes only, which keeps `pos` on a character boundary.
    fn take_while(&mut self, pred: fn(u8) -> bool) -> &str {
        let start = self.pos;
        while self.peek(0).is_some_and(pred) {
            self.pos += 1;
        }
        self.src.get(start..self.pos).unwrap_or("")
    }

    fn run(&mut self) {
        while let Some(b) = self.peek(0) {
            let start = self.pos;
            match b {
                b' ' | b'\t' | b'\n' | b'\r' => self.pos += 1,
                b'-' if self.peek(1) == Some(b'-') => self.comment(),
                b'"' => self.string(),
                b'0'..=b'9' => {
                    let digits = self.take_while(|b| b.is_ascii_digit()).to_owned();
                    self.push(TokenKind::Int(digits), start);
                }
                b'?' => self.hole(),
                _ if is_ident_start(b) => {
                    let word = self.take_while(is_ident_continue).to_owned();
                    let kind = self.classify_lower(word);
                    self.push(kind, start);
                }
                _ if b.is_ascii_uppercase() => {
                    let word = self.take_while(is_tyid_continue).to_owned();
                    let kind = self.classify_upper(word);
                    self.push(kind, start);
                }
                _ => self.symbol_or_error(),
            }
        }
        self.push(TokenKind::Eof, self.pos);
    }

    fn is_extra(&self, word: &str) -> bool {
        self.extra.contains(&word)
    }

    fn classify_lower(&self, word: String) -> TokenKind {
        if let Some(kw) = Keyword::lookup(&word) {
            TokenKind::Keyword(kw)
        } else if word == "_" {
            TokenKind::Wildcard
        } else if self.is_extra(&word) {
            TokenKind::ExtKeyword(word)
        } else {
            TokenKind::Ident(word)
        }
    }

    fn classify_upper(&self, word: String) -> TokenKind {
        if let Some(ty) = ReservedTy::lookup(&word) {
            TokenKind::ReservedTy(ty)
        } else if self.is_extra(&word) {
            TokenKind::ExtKeyword(word)
        } else {
            TokenKind::TyId(word)
        }
    }

    /// `'--' to end of line`. The line break is not part of the comment.
    fn comment(&mut self) {
        let start = self.pos;
        while let Some(b) = self.peek(0) {
            if b == b'\n' || b == b'\r' {
                break;
            }
            self.pos += self.char_here().1;
        }
        let span = self.span(start, self.pos);
        self.out.comments.push(span);
    }

    /// `'?' ident`. A `?` that no identifier follows is an unexpected character.
    fn hole(&mut self) {
        let start = self.pos;
        if !self.peek(1).is_some_and(is_ident_start) {
            self.pos += 1;
            self.error(Code::E101, start, self.pos, "unexpected character `?`");
            return;
        }
        self.pos += 1;
        let name = self.take_while(is_ident_continue).to_owned();
        if name == "_" {
            // `_` alone is the wildcard, not an identifier (A.1), so `?_` is not a hole.
            self.pos = start + 1;
            self.error(Code::E101, start, self.pos, "unexpected character `?`");
            return;
        }
        if Keyword::lookup(&name).is_some() || self.is_extra(&name) {
            self.error(
                Code::E105,
                start,
                self.pos,
                format!("keyword `{name}` used as the name of a hole"),
            );
        }
        self.push(TokenKind::Hole(name), start);
    }

    fn symbol_or_error(&mut self) {
        let start = self.pos;
        let rest = self.src.get(start..).unwrap_or("");
        if let Some(&sym) = Sym::ALL.iter().find(|s| rest.starts_with(s.as_str())) {
            self.pos += sym.as_str().len();
            self.push(TokenKind::Sym(sym), start);
            return;
        }
        let (ch, len) = self.char_here();
        self.pos += len;
        self.error(
            Code::E101,
            start,
            self.pos,
            format!("unexpected character `{}`", ch.escape_debug()),
        );
    }

    /// `'"' (char | escape)* '"'`. A token is produced even when the literal is malformed, so
    /// that the parser can go on.
    fn string(&mut self) {
        let start = self.pos;
        self.pos += 1;
        let mut value = String::new();
        loop {
            match self.peek(0) {
                None | Some(b'\n') | Some(b'\r') => {
                    self.error(Code::E102, start, self.pos, "unterminated string literal");
                    break;
                }
                Some(b'"') => {
                    self.pos += 1;
                    break;
                }
                Some(b'\\') => self.escape(&mut value),
                Some(_) => {
                    let (ch, len) = self.char_here();
                    value.push(ch);
                    self.pos += len;
                }
            }
        }
        self.push(TokenKind::Str(value), start);
    }

    /// One escape of A.1, starting at its backslash: `\"`, `\\`, `\n`, `\t` or `\u{hex+}`.
    fn escape(&mut self, value: &mut String) {
        let start = self.pos;
        self.pos += 1;
        let decoded = match self.peek(0) {
            // The backslash is the last character of the line: the caller reports the literal
            // as unterminated, which is the error the reader needs.
            None | Some(b'\n') | Some(b'\r') => return,
            Some(b'"') => '"',
            Some(b'\\') => '\\',
            Some(b'n') => '\n',
            Some(b't') => '\t',
            Some(b'u') => {
                self.pos += 1;
                self.unicode_escape(start, value);
                return;
            }
            Some(_) => {
                let (ch, len) = self.char_here();
                self.pos += len;
                self.error(
                    Code::E102,
                    start,
                    self.pos,
                    format!("invalid escape `\\{}`", ch.escape_debug()),
                );
                return;
            }
        };
        self.pos += 1;
        value.push(decoded);
    }

    /// The rest of a `\u{hex+}` escape, after the `u`. `start` is the offset of the backslash.
    fn unicode_escape(&mut self, start: usize, value: &mut String) {
        if self.peek(0) != Some(b'{') {
            self.error(
                Code::E102,
                start,
                self.pos,
                "invalid escape: `\\u` must be followed by `{`",
            );
            return;
        }
        self.pos += 1;
        let digits = self.take_while(|b| b.is_ascii_hexdigit()).to_owned();
        if self.peek(0) != Some(b'}') {
            self.error(
                Code::E102,
                start,
                self.pos,
                "invalid escape: `\\u{` must be followed by hexadecimal digits and `}`",
            );
            return;
        }
        self.pos += 1;
        if digits.is_empty() {
            self.error(
                Code::E102,
                start,
                self.pos,
                "invalid escape: `\\u{}` has no digits",
            );
            return;
        }
        // More than eight digits cannot be parsed into a `u32`; they are out of range anyway.
        let scalar = u32::from_str_radix(&digits, 16)
            .ok()
            .and_then(char::from_u32);
        match scalar {
            Some(ch) => value.push(ch),
            None => self.error(
                Code::E102,
                start,
                self.pos,
                format!("invalid escape: `{digits}` is not a Unicode scalar value"),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: FileId = FileId(7);

    fn kinds(src: &str) -> Vec<TokenKind> {
        let lexed = lex(FILE, src);
        assert_eq!(
            lexed.diags,
            Vec::new(),
            "unexpected diagnostics for {src:?}"
        );
        lexed.tokens.into_iter().map(|t| t.kind).collect()
    }

    /// The kinds without the final `Eof`.
    fn body(src: &str) -> Vec<TokenKind> {
        let mut ks = kinds(src);
        assert_eq!(ks.pop(), Some(TokenKind::Eof));
        ks
    }

    /// The code, start, end and message of every diagnostic.
    fn errors(src: &str) -> Vec<(Code, usize, usize, String)> {
        lex(FILE, src)
            .diags
            .iter()
            .map(|d| {
                (
                    d.code(),
                    d.span().start(),
                    d.span().end(),
                    d.msg().to_owned(),
                )
            })
            .collect()
    }

    fn ident(s: &str) -> TokenKind {
        TokenKind::Ident(s.into())
    }
    fn tyid(s: &str) -> TokenKind {
        TokenKind::TyId(s.into())
    }
    fn int(s: &str) -> TokenKind {
        TokenKind::Int(s.into())
    }
    fn string(s: &str) -> TokenKind {
        TokenKind::Str(s.into())
    }
    fn hole(s: &str) -> TokenKind {
        TokenKind::Hole(s.into())
    }
    fn kw(k: Keyword) -> TokenKind {
        TokenKind::Keyword(k)
    }
    fn sym(s: Sym) -> TokenKind {
        TokenKind::Sym(s)
    }

    // ---- whitespace and comments

    #[test]
    fn empty_input_is_a_single_eof_at_offset_zero() {
        let lexed = lex(FILE, "");
        assert_eq!(lexed.tokens.len(), 1);
        assert_eq!(lexed.tokens[0].kind, TokenKind::Eof);
        assert_eq!(lexed.tokens[0].span, Span::point(FILE, 0));
        assert!(lexed.comments.is_empty() && lexed.diags.is_empty());
    }

    #[test]
    fn whitespace_only_separates() {
        assert_eq!(body(" \t\n\r\n  "), vec![]);
        assert_eq!(body("a\tb\nc\r\nd"), ["a", "b", "c", "d"].map(ident));
    }

    #[test]
    fn a_comment_runs_to_the_end_of_its_line_and_is_not_a_token() {
        let src = "x -- a comment ? $ \"\ny";
        let lexed = lex(FILE, src);
        assert_eq!(lexed.diags, Vec::new());
        let ks: Vec<_> = lexed.tokens.iter().map(|t| t.kind.clone()).collect();
        assert_eq!(ks, vec![ident("x"), ident("y"), TokenKind::Eof]);
        assert_eq!(lexed.comments, vec![Span::new(FILE, 2, 20)]);
        assert_eq!(&src[2..20], "-- a comment ? $ \"");
    }

    #[test]
    fn a_comment_may_end_the_input_and_may_hold_any_character() {
        let src = "-- año ñ 日本";
        let lexed = lex(FILE, src);
        assert_eq!(lexed.diags, Vec::new());
        assert_eq!(lexed.comments, vec![Span::new(FILE, 0, src.len())]);
        assert_eq!(lexed.tokens.len(), 1);
    }

    #[test]
    fn two_minus_signs_always_start_a_comment() {
        assert_eq!(body("x--1"), vec![ident("x")]);
        assert_eq!(
            body("x - -1"),
            vec![ident("x"), sym(Sym::Minus), sym(Sym::Minus), int("1")]
        );
    }

    // ---- ident, tyid, wildcard, keywords, reserved type names

    #[test]
    fn identifiers() {
        for s in [
            "x", "_x", "x'", "x1_y''", "__", "_1", "fooBar", "letx", "w'",
        ] {
            assert_eq!(body(s), vec![ident(s)], "{s}");
        }
    }

    #[test]
    fn underscore_alone_is_the_wildcard() {
        assert_eq!(body("_"), vec![TokenKind::Wildcard]);
        assert_eq!(body("_ _x"), vec![TokenKind::Wildcard, ident("_x")]);
    }

    #[test]
    fn type_identifiers() {
        for s in ["T", "Foo", "Foo_1", "HTTPError", "Intx", "Unit2"] {
            assert_eq!(body(s), vec![tyid(s)], "{s}");
        }
    }

    #[test]
    fn a_type_identifier_has_no_apostrophe() {
        // tyid ::= upper (letter | digit | '_')*, so the apostrophe is not part of the name, and
        // no token of A.1 starts with one.
        let lexed = lex(FILE, "Foo'");
        assert_eq!(lexed.tokens[0].kind, tyid("Foo"));
        assert_eq!(
            errors("Foo'"),
            vec![(Code::E101, 3, 4, "unexpected character `\\'`".to_owned())]
        );
    }

    #[test]
    fn every_keyword_is_a_keyword_token() {
        for &k in Keyword::ALL {
            assert_eq!(body(k.as_str()), vec![kw(k)], "{k}");
        }
    }

    #[test]
    fn every_reserved_type_name_is_its_own_token() {
        for &t in ReservedTy::ALL {
            assert_eq!(body(t.as_str()), vec![TokenKind::ReservedTy(t)], "{t}");
        }
    }

    #[test]
    fn keywords_are_case_sensitive_and_whole_words() {
        assert_eq!(body("Let"), vec![tyid("Let")]);
        assert_eq!(body("int"), vec![ident("int")]);
        assert_eq!(body("lets"), vec![ident("lets")]);
        assert_eq!(body("in'"), vec![ident("in'")]);
    }

    // ---- intlit and mult

    #[test]
    fn integer_literals_keep_their_digits() {
        for s in [
            "0",
            "1",
            "007",
            "42",
            "123456789012345678901234567890123456789",
        ] {
            assert_eq!(body(s), vec![int(s)], "{s}");
        }
    }

    #[test]
    fn digits_then_letters_are_two_tokens() {
        assert_eq!(body("12ab"), vec![int("12"), ident("ab")]);
        assert_eq!(body("1T"), vec![int("1"), tyid("T")]);
    }

    #[test]
    fn multiplicities_arrive_as_integers_and_the_keyword_w() {
        assert_eq!(
            body("x: 1 Int"),
            vec![
                ident("x"),
                sym(Sym::Colon),
                int("1"),
                TokenKind::ReservedTy(ReservedTy::Int)
            ]
        );
        assert_eq!(
            body("a -1-> b"),
            vec![
                ident("a"),
                sym(Sym::Minus),
                int("1"),
                sym(Sym::Arrow),
                ident("b")
            ]
        );
        assert_eq!(
            body("a -w-> b"),
            vec![
                ident("a"),
                sym(Sym::Minus),
                kw(Keyword::W),
                sym(Sym::Arrow),
                ident("b")
            ]
        );
        assert_eq!(
            body("a -0-> b"),
            vec![
                ident("a"),
                sym(Sym::Minus),
                int("0"),
                sym(Sym::Arrow),
                ident("b")
            ]
        );
    }

    // ---- strlit

    #[test]
    fn string_literals() {
        assert_eq!(body(r#""""#), vec![string("")]);
        assert_eq!(body(r#""hello, world""#), vec![string("hello, world")]);
        assert_eq!(
            body(r#""-- not a comment""#),
            vec![string("-- not a comment")]
        );
        assert_eq!(body(r#""a" "b""#), vec![string("a"), string("b")]);
    }

    #[test]
    fn every_escape_of_a1_is_decoded() {
        assert_eq!(body(r#""\"""#), vec![string("\"")]);
        assert_eq!(body(r#""\\""#), vec![string("\\")]);
        assert_eq!(body(r#""\n""#), vec![string("\n")]);
        assert_eq!(body(r#""\t""#), vec![string("\t")]);
        assert_eq!(body(r#""\u{41}""#), vec![string("A")]);
        assert_eq!(body(r#""\u{f1}\u{F1}\u{d1}""#), vec![string("ññÑ")]);
        assert_eq!(body(r#""\u{0000041}""#), vec![string("A")]);
        assert_eq!(body(r#""\u{10FFFF}""#), vec![string("\u{10FFFF}")]);
        assert_eq!(body(r#""a\tb\\n\"c\"\n""#), vec![string("a\tb\\n\"c\"\n")]);
    }

    #[test]
    fn a_string_may_hold_characters_outside_ascii() {
        let src = "\"año 日本\"";
        let lexed = lex(FILE, src);
        assert_eq!(lexed.diags, Vec::new());
        assert_eq!(lexed.tokens[0].kind, string("año 日本"));
        assert_eq!(lexed.tokens[0].span, Span::new(FILE, 0, src.len()));
    }

    // ---- hole

    #[test]
    fn holes() {
        assert_eq!(body("?h"), vec![hole("h")]);
        assert_eq!(body("?_h1'"), vec![hole("_h1'")]);
        assert_eq!(
            body("f(?body)"),
            vec![ident("f"), sym(Sym::LParen), hole("body"), sym(Sym::RParen)]
        );
    }

    #[test]
    fn a_question_mark_without_an_identifier_is_e101() {
        let unexpected = "unexpected character `?`".to_owned();
        assert_eq!(errors("?"), vec![(Code::E101, 0, 1, unexpected.clone())]);
        assert_eq!(errors("? x"), vec![(Code::E101, 0, 1, unexpected.clone())]);
        assert_eq!(errors("?X"), vec![(Code::E101, 0, 1, unexpected.clone())]);
        assert_eq!(errors("?1"), vec![(Code::E101, 0, 1, unexpected.clone())]);
        // `_` alone is the wildcard, so `?_` is not a hole; the wildcard is still read.
        let lexed = lex(FILE, "?_");
        assert_eq!(lexed.tokens[0].kind, TokenKind::Wildcard);
        assert_eq!(errors("?_"), vec![(Code::E101, 0, 1, unexpected)]);
    }

    #[test]
    fn a_hole_named_by_a_keyword_is_e105() {
        assert_eq!(
            errors("?let"),
            vec![(
                Code::E105,
                0,
                4,
                "keyword `let` used as the name of a hole".to_owned()
            )]
        );
        // The token is still produced, so that the parser can go on.
        assert_eq!(lex(FILE, "?let").tokens[0].kind, hole("let"));
        assert_eq!(errors("?lets"), vec![]);
    }

    // ---- symbols

    #[test]
    fn every_symbol_is_its_own_token() {
        for &s in Sym::ALL {
            assert_eq!(body(s.as_str()), vec![sym(s)], "{s}");
        }
    }

    #[test]
    fn symbols_take_the_longest_match() {
        assert_eq!(body("==>"), vec![sym(Sym::Implies)]);
        assert_eq!(body("=>"), vec![sym(Sym::FatArrow)]);
        assert_eq!(body("=="), vec![sym(Sym::Eq), sym(Sym::Eq)]);
        assert_eq!(body("==>>"), vec![sym(Sym::Implies), sym(Sym::Gt)]);
        assert_eq!(body("<>"), vec![sym(Sym::Lt), sym(Sym::Gt)]);
        assert_eq!(body("a<=b"), vec![ident("a"), sym(Sym::Le), ident("b")]);
        assert_eq!(body("!="), vec![sym(Sym::NotEq)]);
        assert_eq!(body("!x"), vec![sym(Sym::Bang), ident("x")]);
        assert_eq!(body("+++"), vec![sym(Sym::PlusPlus), sym(Sym::Plus)]);
        assert_eq!(body("|||"), vec![sym(Sym::OrOr), sym(Sym::Bar)]);
        assert_eq!(body("->"), vec![sym(Sym::Arrow)]);
        assert_eq!(body("- >"), vec![sym(Sym::Minus), sym(Sym::Gt)]);
    }

    // ---- E-101

    #[test]
    fn an_unexpected_character_is_e101_and_lexing_goes_on() {
        let lexed = lex(FILE, "let x $ y @ z");
        let ks: Vec<_> = lexed.tokens.iter().map(|t| t.kind.clone()).collect();
        assert_eq!(
            ks,
            vec![
                kw(Keyword::Let),
                ident("x"),
                ident("y"),
                ident("z"),
                TokenKind::Eof
            ]
        );
        assert_eq!(
            errors("let x $ y @ z"),
            vec![
                (Code::E101, 6, 7, "unexpected character `$`".to_owned()),
                (Code::E101, 10, 11, "unexpected character `@`".to_owned()),
            ]
        );
    }

    #[test]
    fn half_of_a_two_character_symbol_is_e101() {
        assert_eq!(
            errors("a & b"),
            vec![(Code::E101, 2, 3, "unexpected character `&`".to_owned())]
        );
    }

    #[test]
    fn a_character_outside_ascii_is_e101_spanned_by_its_bytes() {
        assert_eq!(
            errors("x é y"),
            vec![(Code::E101, 2, 4, "unexpected character `é`".to_owned())]
        );
        assert_eq!(
            errors("año"),
            vec![(Code::E101, 1, 3, "unexpected character `ñ`".to_owned())]
        );
        assert_eq!(
            errors("日"),
            vec![(Code::E101, 0, 3, "unexpected character `日`".to_owned())]
        );
    }

    #[test]
    fn control_characters_other_than_whitespace_are_e101() {
        assert_eq!(
            errors("a\u{c}b"),
            vec![(Code::E101, 1, 2, "unexpected character `\\u{c}`".to_owned())]
        );
        assert_eq!(
            errors("\0"),
            vec![(Code::E101, 0, 1, "unexpected character `\\0`".to_owned())]
        );
    }

    // ---- E-102

    #[test]
    fn a_string_open_at_the_end_of_input_is_e102() {
        assert_eq!(
            errors("x \"abc"),
            vec![(Code::E102, 2, 6, "unterminated string literal".to_owned())]
        );
        assert_eq!(
            errors("\""),
            vec![(Code::E102, 0, 1, "unterminated string literal".to_owned())]
        );
        // The token is still produced.
        assert_eq!(lex(FILE, "\"abc").tokens[0].kind, string("abc"));
    }

    #[test]
    fn a_string_does_not_span_lines() {
        let src = "\"abc\nx";
        assert_eq!(
            errors(src),
            vec![(Code::E102, 0, 4, "unterminated string literal".to_owned())]
        );
        let ks: Vec<_> = lex(FILE, src).tokens.into_iter().map(|t| t.kind).collect();
        assert_eq!(ks, vec![string("abc"), ident("x"), TokenKind::Eof]);
        assert_eq!(
            errors("\"abc\r\nx"),
            vec![(Code::E102, 0, 4, "unterminated string literal".to_owned())]
        );
    }

    #[test]
    fn a_backslash_at_the_end_of_a_line_leaves_the_string_unterminated() {
        assert_eq!(
            errors("\"abc\\"),
            vec![(Code::E102, 0, 5, "unterminated string literal".to_owned())]
        );
        assert_eq!(
            errors("\"abc\\\nx"),
            vec![(Code::E102, 0, 5, "unterminated string literal".to_owned())]
        );
    }

    #[test]
    fn an_unknown_escape_is_e102_and_the_string_goes_on() {
        let src = r#""a\qb" x"#;
        assert_eq!(
            errors(src),
            vec![(Code::E102, 2, 4, "invalid escape `\\q`".to_owned())]
        );
        let ks: Vec<_> = lex(FILE, src).tokens.into_iter().map(|t| t.kind).collect();
        assert_eq!(ks, vec![string("ab"), ident("x"), TokenKind::Eof]);
        assert_eq!(
            errors(r#""\r""#),
            vec![(Code::E102, 1, 3, "invalid escape `\\r`".to_owned())]
        );
        assert_eq!(
            errors(r#""\0""#),
            vec![(Code::E102, 1, 3, "invalid escape `\\0`".to_owned())]
        );
        assert_eq!(
            errors("\"\\é\""),
            vec![(Code::E102, 1, 4, "invalid escape `\\é`".to_owned())]
        );
    }

    #[test]
    fn malformed_unicode_escapes_are_e102() {
        let no_brace = "invalid escape: `\\u` must be followed by `{`".to_owned();
        let no_close =
            "invalid escape: `\\u{` must be followed by hexadecimal digits and `}`".to_owned();
        assert_eq!(errors(r#""\u41""#), vec![(Code::E102, 1, 3, no_brace)]);
        assert_eq!(
            errors(r#""\u{41""#),
            vec![(Code::E102, 1, 6, no_close.clone())]
        );
        assert_eq!(errors(r#""\u{4g}""#), vec![(Code::E102, 1, 5, no_close)]);
        assert_eq!(
            errors(r#""\u{}""#),
            vec![(
                Code::E102,
                1,
                5,
                "invalid escape: `\\u{}` has no digits".to_owned()
            )]
        );
    }

    #[test]
    fn a_unicode_escape_must_name_a_scalar_value() {
        for digits in [
            "110000",
            "D800",
            "DFFF",
            "FFFFFFFF",
            "100000000",
            "FFFFFFFFFFFFFFFFFFFF",
        ] {
            let src = format!("\"\\u{{{digits}}}\"");
            assert_eq!(
                errors(&src),
                vec![(
                    Code::E102,
                    1,
                    src.len() - 1,
                    format!("invalid escape: `{digits}` is not a Unicode scalar value")
                )],
                "{src}"
            );
        }
        assert_eq!(errors(r#""\u{D7FF}\u{E000}""#), vec![]);
    }

    // ---- spans, results, extra keywords

    #[test]
    fn spans_are_the_bytes_of_each_token() {
        let src = "let x1 = \"añ\" ++ ?h -- c\n  Foo";
        let lexed = lex(FILE, src);
        assert_eq!(lexed.diags, Vec::new());
        let texts: Vec<&str> = lexed
            .tokens
            .iter()
            .map(|t| &src[t.span.start()..t.span.end()])
            .collect();
        assert_eq!(
            texts,
            vec!["let", "x1", "=", "\"añ\"", "++", "?h", "Foo", ""]
        );
        assert!(lexed.tokens.iter().all(|t| t.span.file() == FILE));
        let eof = lexed.tokens.last().map(|t| t.span);
        assert_eq!(eof, Some(Span::point(FILE, src.len())));
    }

    #[test]
    fn into_result_separates_clean_text_from_errors() {
        assert_eq!(lex(FILE, "x").into_result().map(|ts| ts.len()), Ok(2));
        let errs = lex(FILE, "x $ \"").into_result().unwrap_err();
        let codes: Vec<Code> = errs.iter().map(Diag::code).collect();
        assert_eq!(codes, vec![Code::E101, Code::E102]);
    }

    #[test]
    fn a_client_registers_extra_keywords() {
        let ext = |s: &str| TokenKind::ExtKeyword(s.into());
        let lexed = lex_with_keywords(
            FILE,
            "component Button let x View Int",
            &["component", "View"],
        );
        assert_eq!(lexed.diags, Vec::new());
        let ks: Vec<_> = lexed.tokens.into_iter().map(|t| t.kind).collect();
        assert_eq!(
            ks,
            vec![
                ext("component"),
                tyid("Button"),
                kw(Keyword::Let),
                ident("x"),
                ext("View"),
                TokenKind::ReservedTy(ReservedTy::Int),
                TokenKind::Eof
            ]
        );
        // Without the registration the same words are plain names.
        assert_eq!(
            body("component View"),
            vec![ident("component"), tyid("View")]
        );
        // A.1 wins over the client's list, and a client keyword cannot name a hole.
        let lexed = lex_with_keywords(FILE, "let ?slot", &["let", "slot"]);
        assert_eq!(lexed.tokens[0].kind, kw(Keyword::Let));
        assert_eq!(lexed.diags.len(), 1);
        assert_eq!(lexed.diags[0].code(), Code::E105);
    }

    // ---- robustness

    /// A small deterministic generator, so that the test needs no dependency.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) as usize
        }
    }

    #[test]
    fn lexing_never_panics_and_its_spans_are_ordered_and_in_bounds() {
        const PIECES: &[&str] = &[
            " ", "\n", "\r", "\t", "--", "-", "\"", "\\", "\\u", "{", "}", "?", "_", "'", "x",
            "let", "w", "Int", "Foo", "0", "17", "==>", "=", ">", "<", "|", "&", "!", "$", "é",
            "日", "\0", "u", "D800", "(", ")", ".", ";",
        ];
        let mut rng = Rng(0x5eed);
        for _ in 0..4000 {
            let len = rng.next() % 24;
            let src: String = (0..len)
                .map(|_| PIECES[rng.next() % PIECES.len()])
                .collect();
            let lexed = lex(FILE, &src);

            let last = lexed.tokens.last().map(|t| t.kind.clone());
            assert_eq!(last, Some(TokenKind::Eof), "{src:?}");
            let eofs = lexed
                .tokens
                .iter()
                .filter(|t| t.kind == TokenKind::Eof)
                .count();
            assert_eq!(eofs, 1, "{src:?}");

            let mut at = 0;
            for t in &lexed.tokens {
                assert!(t.span.start() >= at, "tokens overlap in {src:?}");
                assert!(t.span.end() <= src.len(), "span out of bounds in {src:?}");
                assert!(src.is_char_boundary(t.span.start()), "{src:?}");
                assert!(src.is_char_boundary(t.span.end()), "{src:?}");
                at = t.span.end();
            }
            for s in lexed.comments.iter().chain(
                lexed
                    .diags
                    .iter()
                    .map(|d| d.span())
                    .collect::<Vec<_>>()
                    .iter(),
            ) {
                assert!(s.end() <= src.len(), "span out of bounds in {src:?}");
                assert!(src.is_char_boundary(s.start()) && src.is_char_boundary(s.end()));
            }
            for d in &lexed.diags {
                assert!(
                    matches!(d.code(), Code::E101 | Code::E102 | Code::E105),
                    "{:?} in {src:?}",
                    d.code()
                );
            }
        }
    }
}
