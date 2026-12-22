//! The host interface (H.5): how a program that embeds the interpreter extends it.

use crate::kont::Kont;
use crate::machine::Store;
use crate::value::{Tag, Tags, Value};
use verai_core::Id;
use verai_syntax::{Code, Span};

/// The one way to extend the interpreter. What a host adds is in its trusted base.
pub trait Host {
    /// Declarations that are parsed with the prelude (P.1): abstract types, permissions, primitives,
    /// and the effects that the host handles itself.
    fn prelude_extension(&self) -> &str;

    /// Runs a primitive that the extension declares. It must respect the types that it declares, and
    /// for a parameter of an affine type consume its tag and make a new one (B.4).
    fn prim(&mut self, id: &Id, args: &[Value], st: &mut Store, tags: &mut Tags) -> PrimResult;

    /// Handles an operation of an effect that the extension declares, when no handler of the program
    /// does. `k` is the rest of the run, which can go on at most once.
    fn handle(&mut self, effect: &Id, op: &Id, arg: Value, k: Suspended) -> HostAction;
}

/// What a primitive of a host gives.
#[derive(Debug)]
pub enum PrimResult {
    /// Its result.
    Value(Value),
    /// A trap.
    Trap(Code),
}

/// What a host does with an operation.
#[derive(Debug)]
pub enum HostAction {
    /// Goes on now, with this result of the operation.
    Resume(Value),
    /// Leaves the run as it is. `Machine::resume` goes on with it later.
    Park(Suspended),
    /// Ends the run with a trap.
    Trap(Code),
}

/// A run stopped at an operation that the host handles.
#[derive(Debug)]
pub struct Suspended {
    pub(crate) kont: Kont,
    /// Consumed when the run goes on.
    pub(crate) tag: Tag,
    pub(crate) span: Span,
}

/// The host of the `veraic` command, which adds nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoHost;

impl Host for NoHost {
    fn prelude_extension(&self) -> &str {
        ""
    }

    /// Not reached: there is no primitive to call.
    fn prim(&mut self, _: &Id, _: &[Value], _: &mut Store, _: &mut Tags) -> PrimResult {
        PrimResult::Trap(Code::E903)
    }

    /// Not reached: there is no effect to handle.
    fn handle(&mut self, _: &Id, _: &Id, _: Value, _: Suspended) -> HostAction {
        HostAction::Trap(Code::E903)
    }
}
