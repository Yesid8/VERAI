//! Diagnostics of AURA: the codes of Appendix D, and the [`Diag`] type of every AURA crate.
//!
//! A diagnostic of AURA carries a code of Appendix D or a code that AURA inherits from VERAI
//! (VERAI 5.1 F.5). [`UiCode`] mirrors the table of Appendix D exactly, in its order and with its
//! text; a missing row is added to the specification first (H.0). `aurac doc-check` compares the two.

use std::fmt;
use verai_syntax::{Code as CoreCode, Diag as CoreDiag, Note, Span};

/// How serious a diagnostic is. Appendix D: "Severity is error unless stated."
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// The program is rejected.
    Error,
    /// The program is accepted, and something in it is probably not what was meant.
    Warning,
    /// The program is accepted; the diagnostic says something that is worth knowing.
    Note,
}

impl Severity {
    /// `"error"`, `"warning"` or `"note"`.
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Note => "note",
        }
    }
}

macro_rules! ui_codes {
    ($( $variant:ident = $text:literal, $meaning:literal; )*) => {
        /// A diagnostic code of AURA 3.3 Appendix D. One variant per row of the table.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum UiCode {
            $(
                #[doc = concat!("`", $text, "`: ", $meaning)]
                $variant,
            )*
        }

        impl UiCode {
            /// Every code, in the order of the rows of Appendix D.
            pub const ALL: &'static [UiCode] = &[$(UiCode::$variant),*];

            /// The code as written in Appendix D, for example `"UI-402"`.
            pub fn as_str(self) -> &'static str {
                match self { $(UiCode::$variant => $text,)* }
            }

            /// The "Meaning" cell of the code's row, verbatim.
            pub fn meaning(self) -> &'static str {
                match self { $(UiCode::$variant => $meaning,)* }
            }

            /// The code written `s`, or `None` if Appendix D has no such row.
            pub fn lookup(s: &str) -> Option<UiCode> {
                match s { $($text => Some(UiCode::$variant),)* _ => None }
            }
        }
    };
}

// The rows of Appendix D, in order. Edit only together with
// docs/spec/aura-3.3/06-a11y-tables-and-diagnostics.md.
ui_codes! {
    Ui102 = "UI-102", "`for` without a key, or key not of type Int or Str, or key not pure in the item";
    Ui103 = "UI-103", "Form control not controlled: value/checked without its handler, or the handler without the value";
    Ui104 = "UI-104", "Event handler payload type does not match the event attribute";
    Ui105 = "UI-105", "Event attribute on an element that does not support it";
    Ui106 = "UI-106", "Extern component without a props block or a11y block";
    Ui190 = "UI-190", "Construct requires the Stage E toolchain (refined props, tokens, telemetry, degradation, TCLP) in a Stage S build";
    Ui191 = "UI-191", "An escape --- extern component, extern style or `fail_open` --- that the project file does not allow (2.5)";
    Ui301 = "UI-301", "Resource token consumed twice (framing of core E-301)";
    Ui302 = "UI-302", "Warning: resource token dropped without being consumed (framing of core W-310)";
    Ui303 = "UI-303", "Not used since 3.3. A trap token carries its layer (2.7), so it cannot be released in another one. The number is not given again";
    Ui304 = "UI-304", "Token type in a position where it could be copied: content of a signal, machine context or telemetry field, list or option, reference, or prop (framing of core E-308)";
    Ui305 = "UI-305", "Mount expression whose type is not Unit, a token type or a pair of these";
    Ui306 = "UI-306", "Token captured by an event handler, an entry reaction or another function value (framing of core E-307)";
    Ui402 = "UI-402", "Static dependency cycle among derived signals; cycle path and split hint";
    Ui403 = "UI-403", "Derive body performs an effect other than sig.read";
    Ui404 = "UI-404", "Signal or machine name used as a value";
    Ui405 = "UI-405", "Render expression performs an effect other than sig.read or fsm.read";
    Ui406 = "UI-406", "Signal prop mode violation: write through a read-mode prop, or a derived or read-mode signal bound to a write-mode prop";
    Ui407 = "UI-407", "In a derive body, or in a def that one reaches: a signal read, or a prop mentioned, whose type contains a function type with a non-empty effect row";
    Ui408 = "UI-408", "Raw reference operation (new, get, put), direct `do` on a reactive label or on Telemetry, a handler or a type `Hnd` for one of them, or a name that B.2 marks \"elaborator only\", in AURA source";
    Ui501 = "UI-501", "Runtime: second write to one signal in one tick. Trap in dev and test; last write wins plus telemetry in production";
    Ui502 = "UI-502", "Runtime report: invariant bound expired with no exit taken, or a timed transition outside the declared tolerance (tests)";
    Ui503 = "UI-503", "Runtime: chain budget exceeded (2.7). Trap in dev and test; chain cut plus telemetry in production";
    Ui601 = "UI-601", "Unreachable state: a declared state of a base machine that is not graph-reachable, or a render clause, state test or entry reaction that matches only dead pairs or unreachable states";
    Ui602 = "UI-602", "Graph-reachable state without a render clause, or `when` clauses that test two machines";
    Ui603 = "UI-603", "Unknown state, event, context field or clock in a transition, pattern, send or reaction";
    Ui604 = "UI-604", "Guard or action expression not pure and total, or guard not Bool";
    Ui605 = "UI-605", "Timed progress failure: invariant state with no exit satisfiable within the bound";
    Ui606 = "UI-606", "Non-literal timed bound";
    Ui607 = "UI-607", "Composite state budget exceeded";
    Ui608 = "UI-608", "Synchronised event not declared in both machines, or with different payload types";
    Ui609 = "UI-609", "Event name declared in both machines of a composition but not listed in sync";
    Ui610 = "UI-610", "Note: dead pairs of a composite machine";
    Ui611 = "UI-611", "Warning: transition can never be selected (shadowed by an earlier unguarded transition, or `after` beyond the invariant bound)";
    Ui612 = "UI-612", "Transition into a timed state does not reset the clock; or timed construct without a declared clock";
    Ui613 = "UI-613", "Warning: invariant enforceable only by event exits";
    Ui614 = "UI-614", "Context field or clock name declared in both machines of a composition";
    Ui615 = "UI-615", "Note: graph-reachable states that no clause pattern and no `is` test tells apart (4.2)";
    Ui616 = "UI-616", "Note: a control of a state sends an event that this state may drop (4.1)";
    Ui617 = "UI-617", "Warning: a transition removes the focusable nodes of its clause and nothing moves the focus (4.2)";
    Ui701 = "UI-701", "Colour literal with an alpha channel";
    Ui702 = "UI-702", "Overlay node without its own surface, or focusable or interactive itself";
    Ui703 = "UI-703", "Text contrast failure (R1); computed ratio shown";
    Ui704 = "UI-704", "Heading level skipped (R4, best practice)";
    Ui705 = "UI-705", "Required context role missing (R5)";
    Ui706 = "UI-706", "Accessible name missing or not provably non-empty (R7)";
    Ui707 = "UI-707", "Focus indicator missing or below threshold (R3)";
    Ui708 = "UI-708", "Ink or text style unresolved for a node that shows text; ink unresolved for a mark";
    Ui709 = "UI-709", "Non-text contrast failure or missing boundary (R2)";
    Ui710 = "UI-710", "Target size below minimum (R12)";
    Ui711 = "UI-711", "Call site: context surface not admitted by the callee; or component admits no surface";
    Ui712 = "UI-712", "Call site: role parent not admitted by the callee, because of R5 or of R6(a); or component admits no context";
    Ui713 = "UI-713", "Focusable content inside presentational children or a link (R9)";
    Ui714 = "UI-714", "Call site: heading level not admitted by the callee";
    Ui715 = "UI-715", "Declared a11y signature not satisfied by the component body";
    Ui716 = "UI-716", "Keyboard structure failure (R11)";
    Ui717 = "UI-717", "Required owned elements missing or disallowed child (R6)";
    Ui718 = "UI-718", "Element, role, attribute, attribute value or content outside what C.4 allows; expression where C.4 asks for a literal (R10)";
    Ui719 = "UI-719", "Form control without a label (R8)";
    Ui720 = "UI-720", "Themes disagree on token names or kinds";
    Ui721 = "UI-721", "class, className or style attribute";
    Ui722 = "UI-722", "Warning: extern style; colour and size rules not evaluated for the subtree";
    Ui723 = "UI-723", "Interpolation of a non-text value; VNode outside render syntax";
    Ui724 = "UI-724", "More than one slot; children passed to a component without a slot";
    Ui725 = "UI-725", "Property not allowed in this variant: a state variant may set only surface, ink, border and focus, a breakpoint variant only layout, pad and gap; or the variant names an undeclared breakpoint";
    Ui726 = "UI-726", "Ill-formed breakpoints declaration: more than one, bounds not strictly increasing, or a name declared twice or equal to a state name";
    Ui727 = "UI-727", "Warning: handler that does nothing, or key handler that ignores the key (C.6)";
    Ui728 = "UI-728", "Warning: every item of a list has a control with the same name (C.6)";
    Ui729 = "UI-729", "Warning: `aria-label` does not contain the visible text (C.6)";
    Ui730 = "UI-730", "Focusable content at or under `aria-hidden` (R9)";
    Ui731 = "UI-731", "Warning: composite whose items the keyboard cannot reach (C.6)";
    Ui732 = "UI-732", "Label referred to by `@n` that two nodes of one tree can carry, or that is inside a `for` which does not contain the reference (2.6)";
    Ui733 = "UI-733", "`Dom.focus` or `Dom.restoreFocus` on a node that is not focusable (2.7)";
    Ui801 = "UI-801", "Undeclared telemetry event";
    Ui802 = "UI-802", "Missing required telemetry field";
    Ui803 = "UI-803", "Telemetry field type mismatch, or a declared field type that telemetry cannot carry (B.2)";
    Ui804 = "UI-804", "PII field emitted without exactly one Cap[Consent] in scope";
    Ui805 = "UI-805", "Telemetry schema rename or removal (append-only; see D11)";
    Ui901 = "UI-901", "Guarded prop without a degradation clause";
    Ui902 = "UI-902", "fail_open on a refinement that is security- or accessibility-bearing, by its type, its tag or its use (6.1)";
    Ui903 = "UI-903", "Fallback ill-formed: value not of the refined type, a name of the component other than `it`, or fallback rendering rejected by the rules";
    Ui904 = "UI-904", "fail_closed with `fallback value`, or a fail_closed rendering that contains handlers or component calls";
    Ui905 = "UI-905", "Exported component with a prop that cannot cross the host boundary, or extern component with a prop type that B.3 does not list";
    Ui906 = "UI-906", "Warning: a failure is shown as a value that nobody supplied (6.1)";
    IceA1 = "ICE-A1", "Internal compiler error: the core checker rejected an elaborated program with a code of the name, type or effect groups (2.4, D26, D40)";
}

impl UiCode {
    /// The severity that Appendix D gives the code: its meaning begins with `Warning:` or `Note:`,
    /// and it is an error otherwise.
    pub fn severity(self) -> Severity {
        if self.meaning().starts_with("Warning:") {
            Severity::Warning
        } else if self.meaning().starts_with("Note:") {
            Severity::Note
        } else {
            Severity::Error
        }
    }

    /// True for the codes that the runtime reports and the compiler does not (UI-501 to UI-503).
    pub fn is_runtime(self) -> bool {
        self.meaning().starts_with("Runtime")
    }

    /// True for a number that Appendix D keeps and no longer uses.
    pub fn is_retired(self) -> bool {
        self.meaning().starts_with("Not used")
    }
}

impl fmt::Display for UiCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The code of a diagnostic of AURA.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Code {
    /// A code of Appendix D.
    Ui(UiCode),
    /// A code inherited from VERAI (VERAI 5.1 F.5).
    Core(CoreCode),
}

impl Code {
    /// The code as written, for example `"UI-402"` or `"E-103"`.
    pub fn as_str(self) -> &'static str {
        match self {
            Code::Ui(c) => c.as_str(),
            Code::Core(c) => c.as_str(),
        }
    }

    /// The code written `s` in Appendix D or in VERAI's F.5.
    pub fn lookup(s: &str) -> Option<Code> {
        UiCode::lookup(s)
            .map(Code::Ui)
            .or_else(|| CoreCode::lookup(s).map(Code::Core))
    }

    /// The severity that the table of the code gives it.
    pub fn severity(self) -> Severity {
        match self {
            Code::Ui(c) => c.severity(),
            Code::Core(c) => match c.severity() {
                verai_syntax::Severity::Error => Severity::Error,
                verai_syntax::Severity::Warning => Severity::Warning,
            },
        }
    }
}

impl From<UiCode> for Code {
    fn from(c: UiCode) -> Code {
        Code::Ui(c)
    }
}

impl From<CoreCode> for Code {
    fn from(c: CoreCode) -> Code {
        Code::Core(c)
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Something that can be written to remove a diagnostic, verified by the checker (Appendix D, "What a
/// diagnostic carries").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repair {
    /// The text to write.
    pub text: String,
    /// Why it passes.
    pub why: String,
}

/// A diagnostic: the one error type of every AURA crate (H.0).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diag {
    code: Code,
    span: Span,
    msg: String,
    notes: Vec<Note>,
    repairs: Vec<Repair>,
}

impl Diag {
    /// A diagnostic with code `code` at `span`.
    pub fn new(code: impl Into<Code>, span: Span, msg: impl Into<String>) -> Diag {
        Diag {
            code: code.into(),
            span,
            msg: msg.into(),
            notes: Vec::new(),
            repairs: Vec::new(),
        }
    }

    /// Adds a note, at a place or without one.
    pub fn with_note(mut self, span: Option<Span>, msg: impl Into<String>) -> Diag {
        self.notes.push(Note {
            span,
            msg: msg.into(),
        });
        self
    }

    /// Adds something that can be written instead.
    pub fn with_repair(mut self, text: impl Into<String>, why: impl Into<String>) -> Diag {
        self.repairs.push(Repair {
            text: text.into(),
            why: why.into(),
        });
        self
    }

    /// The code.
    pub fn code(&self) -> Code {
        self.code
    }

    /// The severity, as the table of the code gives it.
    pub fn severity(&self) -> Severity {
        self.code.severity()
    }

    /// Where the diagnostic points.
    pub fn span(&self) -> Span {
        self.span
    }

    /// The message.
    pub fn msg(&self) -> &str {
        &self.msg
    }

    /// The notes, in the order they were added.
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// What can be written instead, the nearest first.
    pub fn repairs(&self) -> &[Repair] {
        &self.repairs
    }

    /// True if the diagnostic rejects the program.
    pub fn is_error(&self) -> bool {
        self.severity() == Severity::Error
    }
}

/// A diagnostic of VERAI's lexer or parser. A token that AURA adds is not one of VERAI's keywords, so
/// a message that calls `44px`, `:=` or `@` a keyword is corrected.
impl From<CoreDiag> for Diag {
    fn from(d: CoreDiag) -> Diag {
        Diag {
            code: Code::Core(d.code()),
            span: d.span(),
            msg: plain_tokens(d.msg()),
            notes: d
                .notes()
                .iter()
                .map(|n| Note {
                    span: n.span,
                    msg: plain_tokens(&n.msg),
                })
                .collect(),
            repairs: Vec::new(),
        }
    }
}

fn plain_tokens(msg: &str) -> String {
    const MARK: &str = "keyword `";
    let mut out = String::with_capacity(msg.len());
    let mut rest = msg;
    while let Some(at) = rest.find(MARK) {
        out.push_str(&rest[..at]);
        let word = &rest[at + MARK.len()..];
        if word.starts_with(|c: char| c.is_ascii_lowercase()) {
            out.push_str(MARK);
        } else {
            out.push('`');
        }
        rest = word;
    }
    out.push_str(rest);
    out
}

impl fmt::Display for Diag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {}: {} ({})",
            self.severity().as_str(),
            self.code,
            self.msg,
            self.span
        )
    }
}

impl std::error::Error for Diag {}

#[cfg(test)]
mod tests {
    use super::*;
    use verai_syntax::FileId;

    #[test]
    fn codes_look_up_to_themselves_and_know_their_severity() {
        for &c in UiCode::ALL {
            assert_eq!(Code::lookup(c.as_str()), Some(Code::Ui(c)));
        }
        assert_eq!(Code::lookup("E-103"), Some(Code::Core(CoreCode::E103)));
        assert_eq!(Code::lookup("UI-999"), None);
        assert_eq!(UiCode::Ui402.severity(), Severity::Error);
        assert_eq!(UiCode::Ui617.severity(), Severity::Warning);
        assert_eq!(UiCode::Ui610.severity(), Severity::Note);
        assert!(UiCode::Ui501.is_runtime() && UiCode::Ui303.is_retired());
    }

    #[test]
    fn a_message_of_the_parser_does_not_call_a_length_a_keyword() {
        let at = Span::new(FileId(0), 0, 1);
        let d = CoreDiag::new(CoreCode::E103, at, "expected `;`, found keyword `44px`");
        assert_eq!(Diag::from(d).msg(), "expected `;`, found `44px`");
        let d = CoreDiag::new(CoreCode::E105, at, "keyword `props` cannot be used");
        assert_eq!(Diag::from(d).msg(), "keyword `props` cannot be used");
    }
}
