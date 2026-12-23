//! What a run keeps in memory: how much of it there is, and how it is let go.
//!
//! The values, environments and frames of a run are linked nodes, and a program decides how long
//! the links are: a list of a million elements is a million nodes, one inside another. Dropping such
//! a chain the usual way would recurse once per node and exhaust the stack of the interpreter. So a
//! node hands its links to a queue when it is dropped, and the queue is emptied by a loop.
//!
//! The same place counts the bytes that the nodes take, so that a recursion without end stops with a
//! message instead of taking all the memory of the machine.

use crate::kont::{Frames, Handlers};
use crate::value::{Env, Value};
use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;

/// A link that a dropped node had.
pub(crate) enum Garbage {
    Value(Value),
    Env(Env),
    Frames(Frames),
    Handlers(Handlers),
}

thread_local! {
    // It is never dropped, so it is there to the end of the thread, when a host may still let go of a value
    // that it kept in a variable of the thread. What is lost is a small buffer for each thread.
    static QUEUE: RefCell<ManuallyDrop<Vec<Garbage>>> =
        const { RefCell::new(ManuallyDrop::new(Vec::new())) };
    static DRAINING: Cell<bool> = const { Cell::new(false) };
    static LIVE: Cell<usize> = const { Cell::new(0) };
}

/// How many links the queue has room for between two uses.
const KEPT: usize = 64;

/// The bytes of a node that holds a `T`: with the counters of its `Rc`, and what an allocator adds.
pub(crate) const fn node<T>() -> usize {
    size_of::<T>() + 32
}

/// The bytes that the nodes of this thread take, more or less.
pub(crate) fn live() -> usize {
    LIVE.with(Cell::get)
}

/// Counts `n` more bytes. They are taken back by [`release`].
pub(crate) fn claim(n: usize) {
    LIVE.with(|l| l.set(l.get().saturating_add(n)));
}

/// Lets go of a node of `n` bytes, with the links that it had.
pub(crate) fn release(n: usize, links: impl IntoIterator<Item = Garbage>) {
    LIVE.with(|l| l.set(l.get().saturating_sub(n)));
    for g in links {
        // What is not a link is dropped here, outside of the borrow: a string releases itself.
        if g.is_link() {
            QUEUE.with(|q| q.borrow_mut().push(g));
        }
    }
    if DRAINING.with(Cell::get) {
        return;
    }
    DRAINING.with(|d| d.set(true));
    while let Some(g) = QUEUE.with(|q| q.borrow_mut().pop()) {
        drop(g);
    }
    QUEUE.with(|q| q.borrow_mut().shrink_to(KEPT));
    DRAINING.with(|d| d.set(false));
}

impl Garbage {
    /// False for what holds no node, which needs no queue.
    fn is_link(&self) -> bool {
        match self {
            Garbage::Value(v) => v.is_node(),
            Garbage::Env(e) => !e.is_empty(),
            Garbage::Frames(k) => !k.is_empty(),
            Garbage::Handlers(k) => !k.is_empty(),
        }
    }
}
