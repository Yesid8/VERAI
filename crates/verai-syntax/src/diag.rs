//! Diagnostics: the single `Diag` type of VERAI 5.1 Annex H.2 and the codes of Appendix F.5.
//!
//! Every error of every crate is a [`Diag`] whose [`Code`] is a row of F.5 (H.9). [`Code`] mirrors
//! that table exactly, in its order and with its text; it is never extended in code. A missing row
//! is added to the specification first (H.0, D23). The test `tests/f5_mirror.rs` compares this
//! mirror with the document.

use crate::span::Span;
use std::fmt;

/// The groups of F.5, in the order the table lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    /// "Lexical and syntactic." (E-1xx)
    LexicalAndSyntactic,
    /// "Names and declarations." (E-2xx, W-208)
    NamesAndDeclarations,
    /// "Usage." (E-3xx)
    Usage,
    /// "Types and effects." (E-4xx)
    TypesAndEffects,
    /// "Refinements and totality." (E-5xx)
    RefinementsAndTotality,
    /// "Protocol." (E-7xx)
    Protocol,
    /// "Runtime." (E-9xx): trap codes of B.6, not checker diagnostics.
    Runtime,
}

impl Group {
    /// The heading of the group in F.5, without its final full stop.
    pub fn heading(self) -> &'static str {
        match self {
            Group::LexicalAndSyntactic => "Lexical and syntactic",
            Group::NamesAndDeclarations => "Names and declarations",
            Group::Usage => "Usage",
            Group::TypesAndEffects => "Types and effects",
            Group::RefinementsAndTotality => "Refinements and totality",
            Group::Protocol => "Protocol",
            Group::Runtime => "Runtime",
        }
    }
}

/// How serious a diagnostic is. F.5: "Severity is error unless stated."
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Severity {
    /// The program is rejected (or, for a runtime code, execution traps).
    Error,
    /// The program is accepted; the diagnostic is reported.
    Warning,
}

impl Severity {
    /// The spelling used by TCLP (F.1): `"error"` or `"warning"`.
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

macro_rules! codes {
    ($( $variant:ident = $text:literal, $group:ident, $meaning:literal; )*) => {
        /// A diagnostic code of VERAI 5.1 Appendix F.5. One variant per row of the table.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Code {
            $(
                #[doc = concat!("`", $text, "`: ", $meaning)]
                $variant,
            )*
        }

        impl Code {
            /// Every code, in the order of the rows of F.5.
            pub const ALL: &'static [Code] = &[$(Code::$variant),*];

            /// The code as written in F.5 and on the wire, e.g. `"E-101"`.
            pub fn as_str(self) -> &'static str {
                match self { $(Code::$variant => $text,)* }
            }

            /// The group of F.5 the code belongs to.
            pub fn group(self) -> Group {
                match self { $(Code::$variant => Group::$group,)* }
            }

            /// The "Meaning" cell of the code's row in F.5, verbatim (Markdown, backticks included).
            pub fn meaning(self) -> &'static str {
                match self { $(Code::$variant => $meaning,)* }
            }

            /// The code written `s` (e.g. `"E-101"`), or `None` if F.5 has no such row.
            pub fn lookup(s: &str) -> Option<Code> {
                match s { $($text => Some(Code::$variant),)* _ => None }
            }
        }
    };
}

// The rows of F.5, in order. Edit only together with docs/spec/verai-5.1/08-protocol-and-diagnostics.md.
codes! {
    E101 = "E-101", LexicalAndSyntactic, "Unexpected character";
    E102 = "E-102", LexicalAndSyntactic, "Unterminated string literal or invalid escape";
    E103 = "E-103", LexicalAndSyntactic, "Unexpected token; the message lists what was expected";
    E104 = "E-104", LexicalAndSyntactic, "Unbalanced delimiter, or `match` without `end`";
    E105 = "E-105", LexicalAndSyntactic, "Keyword or reserved type name used as an identifier";
    E106 = "E-106", LexicalAndSyntactic, "Hole in a program checked outside a TCLP session";
    E107 = "E-107", LexicalAndSyntactic, "Nesting depth exceeds the limit";

    E201 = "E-201", NamesAndDeclarations, "Unbound variable";
    E202 = "E-202", NamesAndDeclarations, "Unbound type, constructor, effect, operation or permission";
    E203 = "E-203", NamesAndDeclarations, "Duplicate declaration; a variable bound twice in one pattern, or, in the core, while it is in scope";
    E204 = "E-204", NamesAndDeclarations, "Wrong number of arguments to a type or constructor; record field missing, extra or duplicated";
    E205 = "E-205", NamesAndDeclarations, "Type annotation required here";
    E206 = "E-206", NamesAndDeclarations, "Refinement of a type that is not refinable";
    E207 = "E-207", NamesAndDeclarations, "Non-exhaustive match; the message gives a missing case";
    W208 = "W-208", NamesAndDeclarations, "Warning: unreachable match arm";
    E209 = "E-209", NamesAndDeclarations, "Invalid `main`: missing, wrong parameter or result type, undeclared or repeated permission, or a row not contained in `<IO, ST>`";
    E210 = "E-210", NamesAndDeclarations, "The binder of a refinement or of a `forall` repeats the name of a variable in scope";

    E301 = "E-301", Usage, "Variable used more often than its multiplicity allows";
    E302 = "E-302", Usage, "Multiplicity-0 variable used at runtime";
    E305 = "E-305", Usage, "A binder of multiplicity 1 is used after an operation that may be multishot (the gate of rule (Let)); the message names the operation or call and the variable";
    E306 = "E-306", Usage, "Multiplicity of a binder that does not fit its type: above the ceiling of the type, or 0 at a once-only type";
    E307 = "E-307", Usage, "A function value or handler captures a binder of multiplicity 1";
    E308 = "E-308", Usage, "Once-only type where an unrestricted type is required: type argument, content of `Ref`, or field of a datatype not declared `affine`";
    E309 = "E-309", Usage, "Multiplicity-0 `let` whose bound computation is not erasable, that is, may have an effect or may not end (C.3), or has a free variable of a once-only type";
    W310 = "W-310", Usage, "Warning: a value of a once-only type, other than a continuation, is never consumed: its binder has no use, or it is the result of `e1` in `e1; e2`";

    E401 = "E-401", TypesAndEffects, "Type mismatch: the synthesised type is not a subtype of the expected type";
    E402 = "E-402", TypesAndEffects, "Application of something that is not a function, or with the wrong number of arguments";
    E403 = "E-403", TypesAndEffects, "Effect not permitted: the row of the expression is not contained in the expected row";
    E404 = "E-404", TypesAndEffects, "Row unification failed the occurs check";
    E405 = "E-405", TypesAndEffects, "Ill-formed handler: missing, duplicated or unknown clause, a handler for a different effect than the one required, or a handler for a native effect (C.1)";
    E406 = "E-406", TypesAndEffects, "Type or row arguments of a polymorphic name cannot be inferred; write them explicitly";
    E407 = "E-407", TypesAndEffects, "Row kind violation: a one-shot row variable instantiated with a row that contains a multishot label or variable";
    E408 = "E-408", TypesAndEffects, "`=` or `!=` at a type that is not an equality type (P.2)";
    E409 = "E-409", TypesAndEffects, "`resume` applied to something that is not a continuation";

    E501 = "E-501", RefinementsAndTotality, "Ill-sorted predicate or predicate term; variable of a predicate not in scope or not of refinable type";
    E502 = "E-502", RefinementsAndTotality, "Solver returned unknown, timed out or crashed. Never treated as acceptance";
    E503 = "E-503", RefinementsAndTotality, "Predicate outside phi-0: non-linear arithmetic, division by a non-literal, application of a function that is not total";
    E504 = "E-504", RefinementsAndTotality, "`unfold` of a definition that is not total or not reflectable";
    E505 = "E-505", RefinementsAndTotality, "Obligation refuted; a counter-model is attached";
    E506 = "E-506", RefinementsAndTotality, "Bounded quantifier whose bounds are not integer literals or exceed the expansion limit";
    E507 = "E-507", RefinementsAndTotality, "Totality check failed: effectful, higher-order, calls a non-total definition, a cycle of calls and `unfold`s (4.4), or no structural descent and no `decreases`";
    E508 = "E-508", RefinementsAndTotality, "`decreases` measure not proved to decrease and stay non-negative at a recursive call";

    E701 = "E-701", Protocol, "Unknown or ended session";
    E702 = "E-702", Protocol, "Message not allowed in the current state";
    E703 = "E-703", Protocol, "Candidate for a hole that is not the focus";
    E704 = "E-704", Protocol, "Initial program is ill-typed or contains no hole";
    E705 = "E-705", Protocol, "Commit refused: nothing checked for this hole, or alternative index out of range";
    E706 = "E-706", Protocol, "Cost budget exceeded";

    E901 = "E-901", Runtime, "A primitive's external action failed";
    E902 = "E-902", Runtime, "A consumed once-only value was consumed again. Unreachable for accepted programs (Theorem 3.6); tested by running hand-built core terms that bypass the checker";
    E903 = "E-903", Runtime, "Internal error: an invariant of the implementation failed. Always a bug";
    E904 = "E-904", Runtime, "A primitive's precondition failed at runtime, in unchecked mode";
}

impl Code {
    /// The severity F.5 gives the code: warning for the codes written `W-`, error for all others.
    pub fn severity(self) -> Severity {
        if self.as_str().starts_with("W-") {
            Severity::Warning
        } else {
            Severity::Error
        }
    }

    /// True for the trap codes of B.6 (the "Runtime" group), which the checker never reports.
    pub fn is_trap(self) -> bool {
        self.group() == Group::Runtime
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A secondary message attached to a diagnostic, optionally pointing at another place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// Where the note points, if anywhere.
    pub span: Option<Span>,
    /// The text of the note.
    pub msg: String,
}

/// One assignment of a counter-model (F.1: `{ name, value }`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelEntry {
    /// The source-level name of the variable.
    pub name: String,
    /// Its value, printed as the solver reported it.
    pub value: String,
}

/// A counter-model attached to a refuted obligation (E-505; F.1 `countermodel`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Model {
    /// The assignments, in the order the solver gave them.
    pub entries: Vec<ModelEntry>,
}

/// A diagnostic: the one error type of every VERAI crate (H.2, H.9).
///
/// The severity is the one F.5 gives the code ([`Code::severity`]); it cannot be set apart from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diag {
    code: Code,
    severity: Severity,
    span: Span,
    msg: String,
    rule: Option<&'static str>,
    notes: Vec<Note>,
    countermodel: Option<Model>,
}

impl Diag {
    /// A diagnostic with code `code` at `span`, with message `msg` and no rule, notes or model.
    pub fn new(code: Code, span: Span, msg: impl Into<String>) -> Diag {
        Diag {
            code,
            severity: code.severity(),
            span,
            msg: msg.into(),
            rule: None,
            notes: Vec::new(),
            countermodel: None,
        }
    }

    /// Names the typing rule of Appendix C whose premise failed (F.1 `rule`).
    pub fn with_rule(mut self, rule: &'static str) -> Diag {
        self.rule = Some(rule);
        self
    }

    /// Adds a note.
    pub fn with_note(mut self, note: Note) -> Diag {
        self.notes.push(note);
        self
    }

    /// Attaches a counter-model (for E-505).
    pub fn with_countermodel(mut self, model: Model) -> Diag {
        self.countermodel = Some(model);
        self
    }

    /// The code of F.5.
    pub fn code(&self) -> Code {
        self.code
    }

    /// The severity, as F.5 gives it for the code.
    pub fn severity(&self) -> Severity {
        self.severity
    }

    /// Where the diagnostic points.
    pub fn span(&self) -> Span {
        self.span
    }

    /// The message.
    pub fn msg(&self) -> &str {
        &self.msg
    }

    /// The typing rule whose premise failed, if one was named.
    pub fn rule(&self) -> Option<&'static str> {
        self.rule
    }

    /// The notes, in the order they were added.
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// The counter-model, if one is attached.
    pub fn countermodel(&self) -> Option<&Model> {
        self.countermodel.as_ref()
    }

    /// True if the diagnostic rejects the program (severity error).
    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}

impl fmt::Display for Diag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {}: {} ({})",
            self.severity.as_str(),
            self.code,
            self.msg,
            self.span
        )?;
        if let Some(rule) = self.rule {
            write!(f, " [rule {rule}]")?;
        }
        Ok(())
    }
}

impl std::error::Error for Diag {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::span::FileId;
    use std::collections::HashSet;

    fn at(a: usize, b: usize) -> Span {
        Span::new(FileId(0), a, b)
    }

    #[test]
    fn codes_are_unique_and_round_trip() {
        let mut seen = HashSet::new();
        for &c in Code::ALL {
            assert!(seen.insert(c.as_str()), "duplicate {c}");
            assert_eq!(Code::lookup(c.as_str()), Some(c));
        }
        assert_eq!(seen.len(), Code::ALL.len());
    }

    #[test]
    fn codes_are_spelled_letter_dash_three_digits() {
        for &c in Code::ALL {
            let s = c.as_str().as_bytes();
            assert_eq!(s.len(), 5, "{c}");
            assert!(matches!(s[0], b'E' | b'W') && s[1] == b'-', "{c}");
            assert!(s[2..].iter().all(u8::is_ascii_digit), "{c}");
        }
    }

    #[test]
    fn retired_and_unknown_codes_are_absent() {
        // F.5: "E-303 and E-304 are not used (E-304 was retired by 5.0)."
        for s in [
            "E-303", "E-304", "E-208", "W-101", "E-100", "e-101", "E101", "",
        ] {
            assert_eq!(Code::lookup(s), None, "{s}");
        }
    }

    #[test]
    fn only_w208_and_w310_are_warnings() {
        let warnings: Vec<Code> = Code::ALL
            .iter()
            .copied()
            .filter(|c| c.severity() == Severity::Warning)
            .collect();
        assert_eq!(warnings, vec![Code::W208, Code::W310]);
    }

    #[test]
    fn group_follows_the_hundreds_digit() {
        for &c in Code::ALL {
            let expected = match c.as_str().as_bytes()[2] {
                b'1' => Group::LexicalAndSyntactic,
                b'2' => Group::NamesAndDeclarations,
                b'3' => Group::Usage,
                b'4' => Group::TypesAndEffects,
                b'5' => Group::RefinementsAndTotality,
                b'7' => Group::Protocol,
                b'9' => Group::Runtime,
                _ => panic!("unexpected hundreds digit in {c}"),
            };
            assert_eq!(c.group(), expected, "{c}");
        }
        assert!(Code::E902.is_trap() && !Code::E301.is_trap());
    }

    #[test]
    fn diag_takes_severity_from_its_code() {
        assert_eq!(
            Diag::new(Code::E101, at(0, 1), "x").severity(),
            Severity::Error
        );
        let w = Diag::new(Code::W208, at(0, 1), "arm 2 is unreachable");
        assert_eq!(w.severity(), Severity::Warning);
        assert!(!w.is_error());
    }

    #[test]
    fn builders_fill_the_optional_fields() {
        let model = Model {
            entries: vec![ModelEntry {
                name: "y".into(),
                value: "0".into(),
            }],
        };
        let note = Note {
            span: Some(at(4, 5)),
            msg: "y is bound here".into(),
        };
        let d = Diag::new(Code::E505, at(10, 22), "obligation refuted: y != 0")
            .with_rule("App")
            .with_note(note.clone())
            .with_countermodel(model.clone());
        assert_eq!(d.code(), Code::E505);
        assert_eq!(d.span(), at(10, 22));
        assert_eq!(d.msg(), "obligation refuted: y != 0");
        assert_eq!(d.rule(), Some("App"));
        assert_eq!(d.notes(), &[note]);
        assert_eq!(d.countermodel(), Some(&model));

        let bare = Diag::new(Code::E201, at(0, 3), "unbound variable `foo`");
        assert_eq!(
            (bare.rule(), bare.notes().len(), bare.countermodel()),
            (None, 0, None)
        );
    }

    #[test]
    fn display_shows_severity_code_message_and_place() {
        let d = Diag::new(Code::E101, at(3, 4), "unexpected character `$`");
        assert_eq!(
            d.to_string(),
            "error E-101: unexpected character `$` (file 0, bytes 3..4)"
        );
        assert_eq!(
            d.with_rule("Var").to_string(),
            "error E-101: unexpected character `$` (file 0, bytes 3..4) [rule Var]"
        );
    }
}
