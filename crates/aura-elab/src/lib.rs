//! aura-elab: the surface analyses of AURA (H.1). What they judge was recorded by aura-precheck; the
//! elaboration of table B.3 is Stage E's.
//!
//! - [`uses`]: signals and machines are not values, the modes of signal props, and what of the core a
//!   source program may not name (UI-404, UI-406, UI-408);
//! - [`rows`]: what a derived signal and a render expression may do (UI-403, UI-405);
//! - [`graph`]: what each derived signal reads, the graph of each component and of the module, and its
//!   order of evaluation (UI-402, UI-407);
//! - [`constructs`]: the constructs of 2.6 that are neither names nor types (UI-103, UI-105, UI-724).
//!
//! The analyses run on the surface program, never on the core term (H.2).

#![deny(missing_docs)]

pub mod constructs;
pub mod graph;

use aura_precheck::env::Mode;
use aura_precheck::{Checked, RegionKind, UseKind};
use aura_syntax::ast::Program;
use aura_syntax::{Diag, UiCode};
use graph::Graph;

/// What the analyses found.
#[derive(Clone, Debug, Default)]
pub struct Analysed {
    /// The graph of the module, and then that of each component in source order.
    pub graphs: Vec<Graph>,
    /// The diagnostics.
    pub diags: Vec<Diag>,
}

/// Runs every surface analysis.
pub fn analyse(program: &Program, checked: &Checked<'_>) -> Analysed {
    verai_syntax::parser::on_deep_stack(|| {
        let mut diags = uses(checked);
        diags.extend(rows(checked));
        let graphs = graph::graphs(program, checked);
        for g in &graphs {
            diags.extend(g.cycles());
        }
        diags.extend(graph::functions(checked));
        diags.extend(constructs::check(program));
        Analysed { graphs, diags }
    })
}

/// Signals and machines as values, writes through what cannot be written, and names of the core.
pub fn uses(checked: &Checked<'_>) -> Vec<Diag> {
    let mut out = Vec::new();
    for u in &checked.uses {
        let d = match &u.kind {
            UseKind::SignalAsValue(n) => Diag::new(
                UiCode::Ui404,
                u.span,
                format!("`{n}` is a signal, and a signal is not a value"),
            )
            .with_note(None, format!("write `read {n}` for its content (3.1)")),
            UseKind::MachineAsValue(n) => Diag::new(
                UiCode::Ui404,
                u.span,
                format!("`{n}` is a machine, and a machine is not a value"),
            )
            .with_note(
                None,
                format!("what may be written is `send {n}.E`, `{n} is S` and `{n}.ctx.f` (4.2)"),
            ),
            UseKind::Write(n, mode) => match refused(*mode) {
                Some(what) => {
                    let msg = format!("`{n}` is {what}, and cannot be written");
                    Diag::new(UiCode::Ui406, u.span, msg)
                }
                None => continue,
            },
            UseKind::Bind { signal, from, to } => match refused(*from) {
                Some(what) if *to == Mode::WriteProp => {
                    let msg =
                        format!("`{signal}` is {what}, and the prop here may write its signal");
                    Diag::new(UiCode::Ui406, u.span, msg)
                }
                _ => continue,
            },
            UseKind::Raw(what) => Diag::new(
                UiCode::Ui408,
                u.span,
                format!("{what} is not available in a source program (3.2)"),
            ),
        };
        out.push(d);
    }
    for (name, span) in &checked.env.forbidden {
        let msg = format!("only the elaborator uses the name `{name}` (B.2)");
        out.push(Diag::new(UiCode::Ui408, *span, msg));
    }
    out
}

/// Why a signal of this mode cannot be written.
fn refused(mode: Mode) -> Option<&'static str> {
    match mode {
        Mode::Plain | Mode::WriteProp => None,
        Mode::Derived => Some("a derived signal"),
        Mode::ReadProp => Some("a signal prop of mode `read`"),
    }
}

/// The effects of the bodies of derived signals and of render expressions.
pub fn rows(checked: &Checked<'_>) -> Vec<Diag> {
    let mut out = Vec::new();
    for r in &checked.regions {
        let (code, allowed, place): (_, &[&str], _) = match r.kind {
            RegionKind::Derive => (
                UiCode::Ui403,
                &["sig.read"],
                "the body of a derived signal may only read signals (3.2)",
            ),
            RegionKind::Render => (
                UiCode::Ui405,
                &["sig.read", "fsm.read"],
                "a render expression may only read signals and machines (2.2)",
            ),
            _ => continue,
        };
        for p in &r.effects {
            let labels = p.row.labels.iter().chain(&p.row.params);
            let extra: Vec<&str> = labels
                .map(String::as_str)
                .filter(|l| !allowed.contains(l))
                .collect();
            if !extra.is_empty() {
                let msg = format!("{} has the effect {}", p.what, extra.join(", "));
                out.push(Diag::new(code, p.span, msg).with_note(None, place));
            }
        }
    }
    out
}
