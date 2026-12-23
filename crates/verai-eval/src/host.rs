//! The host interface (H.5): how a program that embeds the interpreter extends it.

use crate::kont::Kont;
use crate::machine::Store;
use crate::value::{Tag, Tags, Value};
use std::rc::Rc;
use verai_core::Id;
use verai_syntax::{Code, Span};

/// The one way to extend the interpreter. What a host adds is in its trusted base.
///
/// After each thing that a host does, the configuration is still well typed (C.10) and satisfies the
/// invariant of D.6: every value that it gives has the type declared for it, with its refinements; each tag
/// in it, at any depth, is new or is one that the host received, and is given once; and by itself the host
/// does only what the labels say. H.5 says what follows from this, and which part the machine checks: it
/// stops with E-903 where that part does not hold.
pub trait Host {
    /// Declarations that are parsed with the prelude (P.1): abstract types, permissions, primitives,
    /// and the effects that the host handles itself.
    fn prelude_extension(&self) -> &str;

    /// Runs a primitive that the extension declares. For each tag in a parameter it consumes the tag,
    /// keeps it, or gives it back (B.4). It does not read an argument of multiplicity 0.
    fn prim(&mut self, id: &Id, args: &[Value], st: &mut Store, tags: &mut Tags) -> PrimResult;

    /// Handles an operation of an effect that the extension declares, when no handler of the program
    /// does. `k` is the rest of the run, which can go on at most once, in the machine that it is from.
    fn handle(
        &mut self,
        effect: &Id,
        op: &Id,
        arg: Value,
        k: Suspended,
        tags: &mut Tags,
    ) -> HostAction;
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
    /// Leaves the run that it received as it is. `Machine::resume` goes on with it later.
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
    /// The machine that it is from.
    pub(crate) machine: Rc<()>,
    /// The effect and the operation that wait for a result.
    pub(crate) op: (Id, Id),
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
    fn handle(&mut self, _: &Id, _: &Id, _: Value, _: Suspended, _: &mut Tags) -> HostAction {
        HostAction::Trap(Code::E903)
    }
}
