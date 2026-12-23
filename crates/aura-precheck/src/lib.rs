//! aura-precheck: the structural pre-checker of Stage S (H.1.1): names, simple types and effect rows.
//!
//! It is **non-normative for typing**: at Stage E its verdict is superseded by elaboration and VERAI's
//! checker, and every program that Stage S accepts has to pass there (DT-A5). It uses the codes of
//! VERAI for VERAI's rules. [`check`] gives
//!
//! - the diagnostics: names, types, rows, matches, totality, the keys and the payloads of AURA's
//!   constructs, and the gate of the S-profile (UI-190);
//! - the [`Region`]s of the program with their effects, reads and calls, and the [`Use`]s of its names:
//!   what the surface analyses of aura-elab (UI-402 to UI-408) and aura-fsm (UI-604) judge.
//!
//! No refinement is decided here and no once-only value is counted: what needs that is UI-190.

#![deny(missing_docs)]

mod component;
pub mod env;
mod expr;
pub mod literal;
pub mod matching;
mod profile;
mod total;
pub mod types;

pub use profile::profile;

use aura_syntax::ast::{Name, Program};
use aura_syntax::{Diag, UiCode};
use env::{Env, Mode};
use types::{Row, Type};
use verai_syntax::Span;

/// What was found in a program.
#[derive(Clone, Debug)]
pub struct Checked<'a> {
    /// The declarations.
    pub env: Env<'a>,
    /// The diagnostics, UI-190 included.
    pub diags: Vec<Diag>,
    /// The regions, each after those inside it.
    pub regions: Vec<Region<'a>>,
    /// The occurrences of names that a surface analysis judges.
    pub uses: Vec<Use>,
}

/// The kinds of place in which an expression is evaluated.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RegionKind {
    /// The first value of a signal.
    Signal,
    /// The body of a derived signal.
    Derive,
    /// The body of a definition.
    Def,
    /// The expressions of a render clause, without its handlers.
    Render,
    /// The key of a `for`.
    Key,
    /// The value of an event attribute.
    Handler,
    /// The body of an entry reaction.
    Enter,
    /// The expression after `mount`.
    Mount,
    /// The expression after `unmount`.
    Unmount,
    /// The first value of a context field.
    Context,
    /// The guard of a transition.
    Guard,
    /// The value that an action writes.
    Action,
}

/// Something that performs effects.
#[derive(Clone, Debug)]
pub struct Performed {
    /// Its row.
    pub row: Row,
    /// Where it is.
    pub span: Span,
    /// What it is, for a message.
    pub what: String,
}

/// A place in which an expression is evaluated, with what it does.
#[derive(Clone, Debug)]
pub struct Region<'a> {
    /// What it is.
    pub kind: RegionKind,
    /// The component it is in.
    pub component: Option<&'a str>,
    /// The name of the signal, the definition, the attribute or the context field.
    pub name: Option<&'a Name>,
    /// Where it is.
    pub span: Span,
    /// What evaluating it performs. What a function written in it would do, when called, is not here.
    pub effects: Vec<Performed>,
    /// Every signal it reads or binds, inside functions too, with the type of its content (3.3).
    pub reads: Vec<(String, Span, Type)>,
    /// Every definition and primitive it names.
    pub calls: Vec<(String, Span)>,
    /// Every ordinary prop it names, with its type.
    pub props: Vec<(String, Span, Type)>,
}

/// An occurrence of a name that a surface analysis judges.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Use {
    /// What occurs.
    pub kind: UseKind,
    /// Where it is.
    pub span: Span,
}

/// The kinds of occurrence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UseKind {
    /// The name of a signal as an expression (UI-404).
    SignalAsValue(String),
    /// The name of a machine as an expression (UI-404).
    MachineAsValue(String),
    /// `x := e`, with what may be done with x (UI-406).
    Write(String, Mode),
    /// A signal bound to a signal prop (UI-406).
    Bind {
        /// The signal.
        signal: String,
        /// What may be done with it.
        from: Mode,
        /// The mode of the prop.
        to: Mode,
    },
    /// Something of the core that source may not write, in words (UI-408).
    Raw(String),
}

/// Checks a program: every file of it, as one list of declarations.
pub fn check(program: &Program) -> Checked<'_> {
    // The passes recurse on trees of the depth that A.6 accepts.
    verai_syntax::parser::on_deep_stack(|| {
        let (env, mut diags) = Env::new(program);
        let mut c = expr::Checker::new(env);
        component::program(&mut c, program);
        total::check(&mut c, program);
        diags.append(&mut c.diags);
        diags.extend(profile(program));
        diags.sort_by_key(|d| (d.span().file(), d.span().start(), d.code().as_str()));
        diags.dedup();
        Checked {
            env: c.env,
            diags,
            regions: c.regions,
            uses: c.uses,
        }
    })
}
