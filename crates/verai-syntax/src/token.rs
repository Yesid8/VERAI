//! Tokens of the surface syntax (VERAI 5.1 Appendix A.1).
//!
//! [`Keyword`] and [`ReservedTy`] mirror the two lists of A.1, and [`Sym`] the punctuation and
//! operator terminals that the productions of A.2 to A.6 write in quotes. The mirrors never extend
//! the specification; `tests/a1_mirror.rs` compares them with the document.

use std::fmt;

use crate::span::Span;

/// Defines a field-less enum whose variants each have one spelling, with `ALL`, `as_str` and
/// `lookup`.
macro_rules! spelled {
    (
        $(#[$meta:meta])*
        $name:ident { $($variant:ident => $text:literal),+ $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $name {
            $(
                #[doc = concat!("`", $text, "`")]
                $variant,
            )+
        }

        impl $name {
            /// Every variant, in the order of the specification.
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            /// The spelling in source text.
            pub fn as_str(self) -> &'static str {
                match self { $($name::$variant => $text),+ }
            }

            /// The variant spelled `s`, if there is one.
            pub fn lookup(s: &str) -> Option<$name> {
                match s { $($text => Some($name::$variant),)+ _ => None }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

spelled! {
    /// A keyword of A.1. A keyword can never be an identifier (E-105).
    Keyword {
        Affine => "affine",
        Alias => "alias",
        Decreases => "decreases",
        Def => "def",
        Do => "do",
        Effect => "effect",
        Else => "else",
        End => "end",
        False => "false",
        Fn => "fn",
        Forall => "forall",
        Get => "get",
        Handle => "handle",
        Handler => "handler",
        If => "if",
        In => "in",
        Let => "let",
        Match => "match",
        Multishot => "multishot",
        New => "new",
        Permission => "permission",
        Primitive => "primitive",
        Put => "put",
        Resume => "resume",
        Return => "return",
        Row => "row",
        Then => "then",
        Total => "total",
        True => "true",
        Type => "type",
        Unfold => "unfold",
        W => "w",
        With => "with",
    }
}

spelled! {
    /// A reserved type name of A.1. A reserved type name can never be a `tyid` (E-105).
    ReservedTy {
        Int => "Int",
        Bool => "Bool",
        Str => "Str",
        Unit => "Unit",
        Ref => "Ref",
        Cap => "Cap",
        Hnd => "Hnd",
        Cont => "Cont",
    }
}

spelled! {
    /// A punctuation or operator terminal of A.2 to A.6.
    ///
    /// `ALL` lists longer spellings before their prefixes, so that trying the entries in order
    /// gives the longest match.
    Sym {
        Implies => "==>",
        FatArrow => "=>",
        Arrow => "->",
        NotEq => "!=",
        Le => "<=",
        Ge => ">=",
        OrOr => "||",
        AndAnd => "&&",
        PlusPlus => "++",
        LParen => "(",
        RParen => ")",
        LBracket => "[",
        RBracket => "]",
        LBrace => "{",
        RBrace => "}",
        Comma => ",",
        Semi => ";",
        Colon => ":",
        Bar => "|",
        Eq => "=",
        Lt => "<",
        Gt => ">",
        Plus => "+",
        Minus => "-",
        Star => "*",
        Slash => "/",
        Percent => "%",
        Bang => "!",
        Dot => ".",
    }
}

/// What a token is (A.1).
///
/// The multiplicities `0`, `1` and `w` are not token kinds: `0` and `1` are multiplicities only
/// directly after the `:` of a binder (A.1), which is the parser's knowledge, so they arrive as
/// [`TokenKind::Int`] and as the keyword [`Keyword::W`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TokenKind {
    /// `ident`: starts with a lower-case letter or `_`, and is neither a keyword nor `_` alone.
    Ident(String),
    /// `tyid`: starts with an upper-case letter and is not a reserved type name.
    TyId(String),
    /// `_` alone, the wildcard.
    Wildcard,
    /// A keyword of A.1.
    Keyword(Keyword),
    /// A reserved type name of A.1.
    ReservedTy(ReservedTy),
    /// A keyword registered by a client front end (H.3), spelled as given.
    ExtKeyword(String),
    /// `intlit`: its decimal digits as written. Arbitrary precision, no sign.
    Int(String),
    /// `strlit`: its value, with the escapes decoded.
    Str(String),
    /// `hole`: the name after the `?`. Legal in TCLP sessions only (Part V; E-106 otherwise).
    Hole(String),
    /// A punctuation or operator terminal.
    Sym(Sym),
    /// End of input. Every token stream ends with exactly one.
    Eof,
}

impl TokenKind {
    /// True for the keyword `kw`.
    pub fn is_keyword(&self, kw: Keyword) -> bool {
        matches!(self, TokenKind::Keyword(k) if *k == kw)
    }

    /// True for the symbol `sym`.
    pub fn is_sym(&self, sym: Sym) -> bool {
        matches!(self, TokenKind::Sym(s) if *s == sym)
    }
}

/// How a token is named in a diagnostic, for example ``identifier `x` `` or `end of input`.
impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenKind::Ident(s) => write!(f, "identifier `{s}`"),
            TokenKind::TyId(s) => write!(f, "type name `{s}`"),
            TokenKind::Wildcard => f.write_str("`_`"),
            TokenKind::Keyword(k) => write!(f, "keyword `{k}`"),
            TokenKind::ReservedTy(t) => write!(f, "reserved type name `{t}`"),
            TokenKind::ExtKeyword(s) => write!(f, "keyword `{s}`"),
            TokenKind::Int(s) => write!(f, "integer literal `{s}`"),
            TokenKind::Str(_) => f.write_str("string literal"),
            TokenKind::Hole(s) => write!(f, "hole `?{s}`"),
            TokenKind::Sym(s) => write!(f, "`{s}`"),
            TokenKind::Eof => f.write_str("end of input"),
        }
    }
}

/// A token and the bytes of the source it was read from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Token {
    /// What the token is.
    pub kind: TokenKind,
    /// Where it is. The span of [`TokenKind::Eof`] is the empty span at the end of the input.
    pub span: Span,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_spelling_looks_up_to_itself() {
        for &k in Keyword::ALL {
            assert_eq!(Keyword::lookup(k.as_str()), Some(k));
        }
        for &t in ReservedTy::ALL {
            assert_eq!(ReservedTy::lookup(t.as_str()), Some(t));
        }
        for &s in Sym::ALL {
            assert_eq!(Sym::lookup(s.as_str()), Some(s));
        }
        assert_eq!(Keyword::lookup("Let"), None);
        assert_eq!(ReservedTy::lookup("int"), None);
        assert_eq!(Sym::lookup("&"), None);
    }

    #[test]
    fn no_symbol_hides_a_longer_one() {
        // Trying `Sym::ALL` in order must give the longest match: no entry may be a proper prefix
        // of a later one.
        for (i, a) in Sym::ALL.iter().enumerate() {
            for b in &Sym::ALL[i + 1..] {
                assert!(
                    !b.as_str().starts_with(a.as_str()),
                    "`{a}` comes before `{b}` and would hide it"
                );
            }
        }
    }

    #[test]
    fn tokens_are_named_for_diagnostics() {
        assert_eq!(TokenKind::Ident("x".into()).to_string(), "identifier `x`");
        assert_eq!(
            TokenKind::Keyword(Keyword::Let).to_string(),
            "keyword `let`"
        );
        assert_eq!(TokenKind::Sym(Sym::Implies).to_string(), "`==>`");
        assert_eq!(TokenKind::Hole("h".into()).to_string(), "hole `?h`");
        assert_eq!(TokenKind::Eof.to_string(), "end of input");
        assert!(TokenKind::Keyword(Keyword::W).is_keyword(Keyword::W));
        assert!(TokenKind::Sym(Sym::Arrow).is_sym(Sym::Arrow));
        assert!(!TokenKind::Sym(Sym::Arrow).is_sym(Sym::FatArrow));
    }
}
