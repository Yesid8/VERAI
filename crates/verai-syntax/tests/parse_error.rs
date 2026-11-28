//! The exit condition of S0-01: a parse error can be returned as a `Diag` without a panic.
//!
//! `scan` is a stand-in for the lexer of S0-02, not part of the crate. It shows the intended
//! shape: a front-end function returns `Result<_, Diag>`, and the caller reads the code and span.

use verai_syntax::{Code, Diag, FileId, Severity, Span};

const FILE: FileId = FileId(3);

/// Accepts lower-case letters, digits and spaces; reports anything else as E-101 at its bytes.
fn scan(src: &str) -> Result<usize, Diag> {
    for (i, ch) in src.char_indices() {
        if !(ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == ' ') {
            let span = Span::new(FILE, i, i + ch.len_utf8());
            return Err(Diag::new(
                Code::E101,
                span,
                format!("unexpected character `{ch}`"),
            ));
        }
    }
    Ok(src.len())
}

/// Reports an unterminated string as E-102 at the end of input, an empty span.
fn scan_string(src: &str) -> Result<&str, Diag> {
    let body = src.strip_prefix('"').ok_or_else(|| {
        Diag::new(
            Code::E103,
            Span::point(FILE, 0),
            "expected a string literal",
        )
    })?;
    match body.find('"') {
        Some(i) => Ok(&body[..i]),
        None => Err(Diag::new(
            Code::E102,
            Span::point(FILE, src.len()),
            "unterminated string literal",
        )),
    }
}

#[test]
fn a_clean_input_is_ok() {
    assert_eq!(scan("let x1 in y").ok(), Some(11));
}

#[test]
fn an_unexpected_character_is_an_e101_diag_with_its_span() {
    let err = scan("let x $ y").unwrap_err();
    assert_eq!(err.code(), Code::E101);
    assert_eq!(err.severity(), Severity::Error);
    assert_eq!(err.span(), Span::new(FILE, 6, 7));
    assert_eq!(err.span().file(), FILE);
    assert_eq!(err.msg(), "unexpected character `$`");
}

#[test]
fn a_multibyte_character_is_spanned_by_its_bytes() {
    let err = scan("ab λ").unwrap_err();
    assert_eq!(err.span(), Span::new(FILE, 3, 5));
}

#[test]
fn an_error_at_end_of_input_uses_an_empty_span() {
    let err = scan_string("\"abc").unwrap_err();
    assert_eq!(err.code(), Code::E102);
    assert!(err.span().is_empty());
    assert_eq!(err.span().start(), 4);
    assert_eq!(scan_string("\"abc\" rest").ok(), Some("abc"));
}

#[test]
fn diag_is_a_std_error() {
    fn boxed() -> Result<(), Box<dyn std::error::Error>> {
        scan("?")?;
        Ok(())
    }
    let e = boxed().unwrap_err();
    assert_eq!(
        e.to_string(),
        "error E-101: unexpected character `?` (file 3, bytes 0..1)"
    );
}
