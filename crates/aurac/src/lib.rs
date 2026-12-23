//! aurac: the driver of the AURA compiler (AURA 3.3, Annex H).
//!
//! [`check`] runs the passes that exist, in the order of H.2, on the files of one program, and gives
//! every diagnostic. [`render`] writes one as text. The commands are in `main.rs`, and `aurac
//! doc-check` is [`doc_check`].

#![deny(missing_docs)]

pub mod doc_check;

use aura_syntax::ast::{AuraDecl, DeclKind, Program};
use aura_syntax::{Diag, parse};
use verai_syntax::{FileId, Span};

/// What `aurac check` does not check yet, for the message on acceptance. A milestone of Annex I that
/// closes one of these removes it.
pub const NOT_YET: &str = "the rules of accessibility and style (S-M2)";

/// A file of a program: its path and its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    /// The path, for messages.
    pub path: String,
    /// The text.
    pub text: String,
}

/// The program that the files make together, or the syntax errors of all of them.
pub fn program(files: &[Source]) -> Result<Program, Vec<Diag>> {
    let mut decls = Vec::new();
    let mut errors = Vec::new();
    for (i, f) in files.iter().enumerate() {
        let id = FileId(u32::try_from(i).unwrap_or(u32::MAX - 1));
        match parse(id, &f.text) {
            Ok(p) => decls.extend(p.decls),
            Err(e) => errors.extend(e),
        }
    }
    if errors.is_empty() {
        Ok(Program { decls })
    } else {
        Err(errors)
    }
}

/// Checks the program that the files make, with the profile of Stage S (H.1.1). The program is accepted
/// if no diagnostic is an error.
pub fn check(files: &[Source]) -> Vec<Diag> {
    let program = match program(files) {
        Ok(p) => p,
        Err(errors) => return errors,
    };
    let (tables, mut diags) = aura_theme::tables(&program);
    for d in &program.decls {
        if let DeclKind::Ext(AuraDecl::Component(c)) = &d.kind {
            diags.extend(aura_theme::check_styles(c, &tables));
        }
    }
    let checked = aura_precheck::check(&program);
    diags.extend(checked.diags.iter().cloned());
    diags.extend(aura_elab::analyse(&program, &checked).diags);
    diags.extend(aura_fsm::analyse(&program, &checked, aura_fsm::BUDGET).diags);
    diags.sort_by_key(|d| (d.span().file(), d.span().start(), d.code().as_str()));
    diags
}

/// `path:line:column: severity code: message`, then one line for each note and each repair. Lines and
/// columns count from 1; a column counts characters.
pub fn render(files: &[Source], d: &Diag) -> String {
    let mut out = format!(
        "{}: {} {}: {}",
        position(files, d.span()),
        d.severity().as_str(),
        d.code(),
        d.msg()
    );
    for note in d.notes() {
        match note.span {
            Some(span) => {
                out.push_str(&format!(
                    "\n  note: {}: {}",
                    position(files, span),
                    note.msg
                ));
            }
            None => out.push_str(&format!("\n  note: {}", note.msg)),
        }
    }
    for r in d.repairs() {
        out.push_str(&format!("\n  repair: {} ({})", r.text, r.why));
    }
    out
}

fn position(files: &[Source], span: Span) -> String {
    let file = usize::try_from(span.file().0)
        .ok()
        .and_then(|i| files.get(i));
    let Some(f) = file else {
        return "prelude.aura".to_string();
    };
    let before = f.text.get(..span.start()).unwrap_or(&f.text);
    let line = before.matches('\n').count() + 1;
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    let column = before[start..].chars().count() + 1;
    format!("{}:{line}:{column}", f.path)
}
