//! aura-theme: the token tables of the themes of a program, and its breakpoints (5.2).
//!
//! [`tables`] reads the `theme` and `breakpoints` declarations, and checks what 5.1 and 5.2 ask of the
//! declarations themselves: every theme has the same tokens with the same kinds (UI-720), no colour has
//! an alpha channel (UI-701), and there is at most one list of breakpoints, with increasing bounds and
//! names of its own (UI-726). [`check_styles`] resolves the tokens that the style rules name.

#![deny(missing_docs)]

use aura_syntax::ast::{
    AuraDecl, Component, DeclKind, Name, Program, StyleKind, StyleName, StyleProp, ThemeDecl,
    TokenLit,
};
use aura_syntax::{Diag, UiCode};
use std::collections::BTreeMap;
use std::fmt;
use verai_syntax::Code;

/// The states that a style variant may name (A.3); a breakpoint has another name (UI-726).
pub const STATES: [&str; 5] = ["hover", "focus", "active", "selected", "disabled"];

/// The three kinds of token (5.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// `#1a1a1a`.
    Color,
    /// `44px`.
    Length,
    /// `text(16px, regular)`.
    Text,
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Kind::Color => "colour",
            Kind::Length => "length",
            Kind::Text => "text style",
        })
    }
}

/// The value of a token in one theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    /// An opaque sRGB colour: red, green and blue.
    Color([u8; 3]),
    /// A length in pixels.
    Length(u64),
    /// A text style.
    Text {
        /// The size in pixels.
        size: u64,
        /// Bold and not regular.
        bold: bool,
    },
}

impl Token {
    /// The kind of the token.
    pub fn kind(self) -> Kind {
        match self {
            Token::Color(_) => Kind::Color,
            Token::Length(_) => Kind::Length,
            Token::Text { .. } => Kind::Text,
        }
    }
}

/// A theme: its name, and its tokens by name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theme {
    /// The theme's name.
    pub name: String,
    /// Its tokens.
    pub tokens: BTreeMap<String, Token>,
}

/// The themes and the breakpoints of a program, in source order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tables {
    /// The themes.
    pub themes: Vec<Theme>,
    /// The breakpoints and their bounds in pixels, in increasing order.
    pub breakpoints: Vec<(String, u64)>,
}

impl Tables {
    /// The kind that the themes give to a token. When they disagree, which is UI-720, the first says.
    pub fn kind(&self, token: &str) -> Option<Kind> {
        self.themes
            .iter()
            .find_map(|t| t.tokens.get(token))
            .map(|t| t.kind())
    }
}

/// The tables of a program, and what is wrong with its themes and breakpoints.
pub fn tables(program: &Program) -> (Tables, Vec<Diag>) {
    let mut diags = Vec::new();
    let mut tables = Tables::default();
    let mut decls: Vec<&ThemeDecl> = Vec::new();
    let mut breakpoints = false;
    for d in &program.decls {
        match &d.kind {
            DeclKind::Ext(AuraDecl::Theme(t)) => {
                if let Some(first) = decls.iter().find(|x| x.name.text == t.name.text) {
                    diags.push(twice("theme", &t.name, &first.name));
                    continue;
                }
                tables.themes.push(theme(t, &mut diags));
                decls.push(t);
            }
            DeclKind::Ext(AuraDecl::Breakpoints(all)) => {
                if breakpoints {
                    diags.push(Diag::new(
                        UiCode::Ui726,
                        d.span,
                        "a program has at most one `breakpoints` declaration",
                    ));
                    continue;
                }
                breakpoints = true;
                for b in all {
                    let (name, bound) = (&b.name.text, b.bound.value());
                    if STATES.contains(&name.as_str()) {
                        diags.push(Diag::new(
                            UiCode::Ui726,
                            b.name.span,
                            format!(
                                "`{name}` is the name of a state, and `on {name}` would mean both"
                            ),
                        ));
                    }
                    if tables.breakpoints.iter().any(|(n, _)| n == name) {
                        diags.push(Diag::new(
                            UiCode::Ui726,
                            b.name.span,
                            format!("the breakpoint `{name}` is declared twice"),
                        ));
                    }
                    if let Some((last, below)) = tables.breakpoints.last()
                        && *below >= bound
                    {
                        diags.push(Diag::new(
                            UiCode::Ui726,
                            b.bound.span,
                            format!(
                                "the bounds must increase: `{name}` is {bound}px and `{last}`, \
                                 before it, {below}px"
                            ),
                        ));
                    }
                    tables.breakpoints.push((name.clone(), bound));
                }
            }
            _ => {}
        }
    }
    agreement(&tables, &decls, &mut diags);
    (tables, diags)
}

fn twice(what: &str, second: &Name, first: &Name) -> Diag {
    Diag::new(
        Code::E203,
        second.span,
        format!("the {what} `{}` is declared twice", second.text),
    )
    .with_note(Some(first.span), "declared here first")
}

fn theme(t: &ThemeDecl, diags: &mut Vec<Diag>) -> Theme {
    let mut tokens = BTreeMap::new();
    for (i, d) in t.tokens.iter().enumerate() {
        if let Some(first) = t.tokens[..i].iter().find(|x| x.name.text == d.name.text) {
            diags.push(twice("token", &d.name, &first.name));
            continue;
        }
        let value = match &d.value {
            TokenLit::Color(c) => {
                if c.value.len() != 7 {
                    diags.push(
                        Diag::new(
                            UiCode::Ui701,
                            c.span,
                            format!(
                                "`{}` has an alpha channel: a colour is opaque, because the contrast \
                                 of a translucent one depends on what is behind it (A-2)",
                                c.value
                            ),
                        )
                        .with_note(None, "write the six digits of the colour that is seen"),
                    );
                }
                Token::Color([1, 3, 5].map(|i| {
                    let two = c.value.get(i..i + 2).unwrap_or("0");
                    u8::from_str_radix(two, 16).unwrap_or(0)
                }))
            }
            TokenLit::Length(n) => Token::Length(n.value()),
            TokenLit::Text { size, bold, .. } => Token::Text {
                size: size.value(),
                bold: *bold,
            },
        };
        tokens.insert(d.name.text.clone(), value);
    }
    Theme {
        name: t.name.text.clone(),
        tokens,
    }
}

/// How many differences between two themes one message lists.
const SHOWN: usize = 8;

/// UI-720: each theme is compared with the first.
fn agreement(tables: &Tables, decls: &[&ThemeDecl], diags: &mut Vec<Diag>) {
    let Some(first) = tables.themes.first() else {
        return;
    };
    for (t, d) in tables.themes.iter().zip(decls).skip(1) {
        let mut differ = Vec::new();
        for (name, token) in &first.tokens {
            match t.tokens.get(name) {
                None => differ.push(format!("`{name}` is missing")),
                Some(other) if other.kind() != token.kind() => differ.push(format!(
                    "`{name}` is a {} here and a {} there",
                    other.kind(),
                    token.kind()
                )),
                Some(_) => {}
            }
        }
        let more = t.tokens.keys().filter(|n| !first.tokens.contains_key(*n));
        differ.extend(more.map(|n| format!("`{n}` is not in `{}`", first.name)));
        if differ.len() > SHOWN {
            let rest = differ.split_off(SHOWN).len();
            differ.push(format!("and {rest} more"));
        }
        if !differ.is_empty() {
            diags.push(
                Diag::new(
                    UiCode::Ui720,
                    d.name.span,
                    format!(
                        "the themes `{}` and `{}` do not declare the same tokens: {}",
                        d.name.text,
                        first.name,
                        differ.join("; ")
                    ),
                )
                .with_note(decls.first().map(|d| d.name.span), "the first theme"),
            );
        }
    }
}

/// Resolves the tokens that the style rules of a component name: E-201 for a token that no theme
/// declares and E-401 for one of another kind than the property takes.
pub fn check_styles(c: &Component, tables: &Tables) -> Vec<Diag> {
    let mut diags = Vec::new();
    for rule in c.style.iter().flat_map(|s| &s.rules) {
        let StyleKind::Rule { props, variants } = &rule.kind else {
            continue;
        };
        for p in props.iter().chain(variants.iter().flat_map(|v| &v.props)) {
            property(p, tables, &mut diags);
        }
    }
    diags
}

fn property(p: &StyleProp, tables: &Tables, diags: &mut Vec<Diag>) {
    let takes = match p.name {
        StyleName::Surface
        | StyleName::Ink
        | StyleName::Border
        | StyleName::Focus
        | StyleName::Fill => Kind::Color,
        StyleName::Text => Kind::Text,
        StyleName::Size | StyleName::Pad | StyleName::Gap => Kind::Length,
        StyleName::Layout | StyleName::Layer => return,
    };
    for v in &p.values {
        let has: Vec<&str> = tables
            .themes
            .first()
            .into_iter()
            .flat_map(|t| &t.tokens)
            .filter(|(_, t)| t.kind() == takes)
            .map(|(n, _)| n.as_str())
            .collect();
        let has = if has.is_empty() {
            format!("the program declares no {takes}")
        } else {
            format!("the tokens that are a {takes}: {}", has.join(", "))
        };
        match tables.kind(&v.text) {
            None => diags.push(
                Diag::new(
                    Code::E201,
                    v.span,
                    format!("no theme declares the token `{}`", v.text),
                )
                .with_note(None, has),
            ),
            Some(k) if k != takes => diags.push(
                Diag::new(
                    Code::E401,
                    v.span,
                    format!(
                        "`{}` takes a {takes}, and `{}` is a {k}",
                        p.name.as_str(),
                        v.text
                    ),
                )
                .with_note(None, has),
            ),
            Some(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aura_syntax::parse;
    use verai_syntax::FileId;

    fn codes(src: &str) -> Vec<String> {
        let p = parse(FileId(0), src).unwrap_or_else(|d| panic!("{src}: {}", d[0]));
        let (t, mut diags) = tables(&p);
        for d in &p.decls {
            if let DeclKind::Ext(AuraDecl::Component(c)) = &d.kind {
                diags.extend(check_styles(c, &t));
            }
        }
        diags.iter().map(|d| d.code().to_string()).collect()
    }

    #[test]
    fn a_theme_gives_each_token_its_value() {
        let p = parse(
            FileId(0),
            "theme T { a: #0b5fff b: 44px c: text(16px, bold) }",
        )
        .expect("a theme");
        let (t, diags) = tables(&p);
        assert!(diags.is_empty());
        let tokens = &t.themes[0].tokens;
        assert_eq!(tokens["a"], Token::Color([0x0b, 0x5f, 0xff]));
        assert_eq!(tokens["b"], Token::Length(44));
        let text = Token::Text {
            size: 16,
            bold: true,
        };
        assert_eq!(tokens["c"], text);
    }

    #[test]
    fn themes_agree_on_names_and_kinds() {
        assert!(codes("theme A { a: 1px } theme B { a: 2px }").is_empty());
        assert_eq!(codes("theme A { a: 1px } theme B { }"), ["UI-720"]);
        assert_eq!(codes("theme A { } theme B { a: 1px }"), ["UI-720"]);
        assert_eq!(
            codes("theme A { a: 1px } theme B { a: #000000 }"),
            ["UI-720"]
        );
        assert_eq!(codes("theme A { a: 1px a: 2px }"), ["E-203"]);
        assert_eq!(codes("theme A { } theme A { }"), ["E-203"]);
        assert_eq!(codes("theme A { a: #00000080 }"), ["UI-701"]);
    }

    #[test]
    fn breakpoints_increase_and_have_names_of_their_own() {
        assert!(codes("breakpoints { a: 1px b: 2px }").is_empty());
        assert_eq!(codes("breakpoints { a: 2px b: 2px }"), ["UI-726"]);
        assert_eq!(codes("breakpoints { a: 1px a: 2px }"), ["UI-726"]);
        assert_eq!(codes("breakpoints { hover: 1px }"), ["UI-726"]);
        assert_eq!(
            codes("breakpoints { a: 1px } breakpoints { b: 1px }"),
            ["UI-726"]
        );
    }

    #[test]
    fn a_style_rule_names_tokens_of_the_right_kind() {
        let with = |rule: &str| {
            codes(&format!(
                "theme T {{ a: #000000 l: 1px t: text(1px, bold) }} \
                 component C {{ props {{ }} style {{ @n {{ {rule} }} }} render => <p/> }}"
            ))
        };
        assert!(with("ink: a size: l l text: t layout: row on hover { ink: a }").is_empty());
        assert_eq!(with("ink: b"), ["E-201"]);
        assert_eq!(with("ink: l"), ["E-401"]);
        assert_eq!(with("size: l a"), ["E-401"]);
        assert_eq!(with("on hover { ink: t }"), ["E-401"]);
    }
}
