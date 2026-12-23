//! aura-fsm: the analysis of state machines (Part IV).
//!
//! - [`model`]: a machine as a graph that can be explored, a composite included, with the budget of 4.3;
//! - [`declared`]: what is wrong with a declaration (UI-601, UI-604, UI-605, UI-607 to UI-614);
//! - [`bound`]: what a component does with its machines (UI-601, UI-602, UI-615 to UI-617).
//!
//! Reachable means graph-reachable everywhere: guards count as possibly true, and `after` transitions as
//! always enabled (4.1, 4.3).

#![deny(missing_docs)]

pub mod bound;
pub mod declared;
pub mod model;

use aura_precheck::Checked;
use aura_syntax::ast::{AuraDecl, DeclKind, Program};
use aura_syntax::{Diag, UiCode};
use model::Model;
use std::collections::BTreeMap;

/// The number of states that a composite may have (4.3), unless the project says another.
pub const BUDGET: usize = 4096;

/// How many states or signals a message lists before it only counts them.
const SHOWN: usize = 12;

/// What the analysis found.
#[derive(Clone, Debug, Default)]
pub struct Analysed<'a> {
    /// Each machine whose declaration is sound enough to be explored.
    pub models: BTreeMap<&'a str, Model<'a>>,
    /// The diagnostics.
    pub diags: Vec<Diag>,
}

/// Checks every machine of a program, and what each component does with its machines. `budget` is the
/// number of states that a composite may have, [`BUDGET`] unless the project says another.
pub fn analyse<'a>(program: &'a Program, checked: &Checked<'a>, budget: usize) -> Analysed<'a> {
    verai_syntax::parser::on_deep_stack(|| {
        let mut out = Analysed::default();
        // The machines of the program, and those of the prelude that it uses.
        for (name, m) in &checked.env.machines {
            let found = declared::check(m, checked, budget);
            // The prelude has nothing to tell; the tests check it.
            let ours = program.decls.iter().any(|d| match &d.kind {
                DeclKind::Ext(AuraDecl::Fsm(f)) => f.name.text == *name,
                DeclKind::Ext(AuraDecl::Compose(c)) => c.name.text == *name,
                _ => false,
            });
            // What a composite does is not known when its events do not agree.
            let composed = |d: &Diag| {
                [UiCode::Ui608, UiCode::Ui609]
                    .map(Into::into)
                    .contains(&d.code())
            };
            if !found.iter().any(composed)
                && let Some((name, m)) = model::explore(name, checked, budget)
            {
                out.models.insert(name, m);
            }
            if ours {
                out.diags.extend(found);
            }
        }
        out.diags.extend(declared::pure(checked));
        for d in &program.decls {
            if let DeclKind::Ext(AuraDecl::Component(c)) = &d.kind {
                out.diags
                    .extend(bound::check(c, program, checked, &out.models));
            }
        }
        out
    })
}

/// `a, b and c`, or the first [`SHOWN`] and how many more.
fn list(items: &[String]) -> String {
    let more = items.len().saturating_sub(SHOWN);
    if more > 0 {
        return format!("{} and {more} more", items[..SHOWN].join(", "));
    }
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}
