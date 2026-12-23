//! Literals of the guarded types, decided by evaluation (B.3, B.4).

use aura_syntax::{Diag, UiCode};
use verai_syntax::Span;

/// True if `s` is **non-empty** in the one sense of the specification: it contains a character that is
/// not white space (B.4).
pub fn non_empty(s: &str) -> bool {
    s.chars().any(|c| !c.is_whitespace() && c != '\u{feff}')
}

/// True if `s` is an absolute URL whose scheme is https, http, mailto or tel (B.4).
pub fn url(s: &str) -> bool {
    let Some((scheme, rest)) = s.split_once(':') else {
        return false;
    };
    if s.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    match scheme.to_ascii_lowercase().as_str() {
        "http" | "https" => rest.strip_prefix("//").is_some_and(|r| {
            let end = r.find(['/', '?', '#']).unwrap_or(r.len());
            let host = r[..end].rsplit('@').next().unwrap_or("");
            !host.is_empty() && !host.starts_with(':')
        }),
        "mailto" | "tel" => !rest.is_empty(),
        _ => false,
    }
}

/// What is wrong with a literal where the guarded type `ty` is expected.
pub(crate) fn check(ty: &str, s: &str, at: Span) -> Option<Diag> {
    if ty == "Url" {
        let msg =
            format!("{s:?} is not an absolute URL with the scheme https, http, mailto or tel");
        return (!url(s)).then(|| Diag::new(UiCode::Ui718, at, msg));
    }
    let msg = "a NonEmptyStr contains a character that is not white space";
    (!non_empty(s)).then(|| Diag::new(UiCode::Ui706, at, msg))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guards_of_b4() {
        assert!(non_empty(" x") && !non_empty(" \t\u{a0}") && !non_empty(""));
        for ok in [
            "https://a.example/x?y=1",
            "HTTP://a",
            "mailto:a@b.c",
            "tel:+57",
        ] {
            assert!(url(ok), "{ok}");
        }
        for bad in [
            "",
            "/a",
            "a.example",
            "https:a",
            "https://",
            "https:///x",
            "https://a b",
            "javascript:alert(1)",
            "data:text/html,x",
            "mailto:",
        ] {
            assert!(!url(bad), "{bad}");
        }
    }
}
