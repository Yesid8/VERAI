//! The frame stack (B.1): `K ::= [] | LetBody(x, e) :: K | HandleFrame(v) :: K`.
//!
//! The stack is kept in pieces: the `LetBody` frames above the innermost handler, that handler, the
//! frames between it and the next one, and so on. An operation captures whole pieces, so its cost
//! depends on how many handlers it crosses and not on how deep the computation is. Pieces are
//! shared and never changed, so a continuation can be resumed any number of times.

use crate::memory::{Garbage, claim, node, release};
use crate::value::{Env, HandlerValue};
use std::rc::Rc;
use std::sync::Arc;
use verai_core::{Id, Term};

/// The `LetBody` frames between two handlers, innermost first.
#[derive(Clone, Debug, Default)]
pub(crate) struct Frames(Option<Rc<Frame>>);

#[derive(Debug)]
struct Frame {
    x: Id,
    body: Arc<Term>,
    env: Env,
    next: Frames,
}

impl Drop for Frame {
    fn drop(&mut self) {
        let env = Garbage::Env(std::mem::take(&mut self.env));
        release(
            node::<Frame>(),
            [env, Garbage::Frames(std::mem::take(&mut self.next))],
        );
    }
}

impl Frames {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    fn push(self, x: Id, body: Arc<Term>, env: Env) -> Frames {
        claim(node::<Frame>());
        let next = self;
        Frames(Some(Rc::new(Frame { x, body, env, next })))
    }
}

/// The handlers of a stack, innermost first, each with the frames outside it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Handlers(Option<Rc<Installed>>);

#[derive(Debug)]
struct Installed {
    handler: Rc<HandlerValue>,
    frames: Frames,
    next: Handlers,
}

impl Drop for Installed {
    fn drop(&mut self) {
        let frames = Garbage::Frames(std::mem::take(&mut self.frames));
        let next = Garbage::Handlers(std::mem::take(&mut self.next));
        release(node::<Installed>(), [frames, next]);
    }
}

impl Handlers {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_none()
    }
}

/// `K1 ++ [HandleFrame(h)]`: the pieces from an operation to the handler that handles it, innermost
/// first. The last handler is `h`.
#[derive(Debug)]
pub(crate) struct Captured(Vec<(Frames, Rc<HandlerValue>)>);

impl Captured {
    fn size(&self) -> usize {
        node::<Captured>() + self.0.len() * size_of::<(Frames, Rc<HandlerValue>)>()
    }
}

impl Drop for Captured {
    fn drop(&mut self) {
        let n = self.size();
        release(n, self.0.drain(..).map(|(k, _)| Garbage::Frames(k)));
    }
}

/// A whole frame stack.
#[derive(Clone, Debug, Default)]
pub(crate) struct Kont {
    frames: Frames,
    handlers: Handlers,
}

/// What is on top of a stack.
pub(crate) enum Top {
    Empty,
    LetBody(Id, Arc<Term>, Env),
    Handle(Rc<HandlerValue>),
}

impl Kont {
    pub(crate) fn push_let(&mut self, x: Id, body: Arc<Term>, env: Env) {
        self.frames = std::mem::take(&mut self.frames).push(x, body, env);
    }

    pub(crate) fn push_handler(&mut self, handler: Rc<HandlerValue>) {
        claim(node::<Installed>());
        let frames = std::mem::take(&mut self.frames);
        let next = std::mem::take(&mut self.handlers);
        self.handlers = Handlers(Some(Rc::new(Installed {
            handler,
            frames,
            next,
        })));
    }

    pub(crate) fn pop(&mut self) -> Top {
        if let Some(f) = self.frames.0.take() {
            let top = Top::LetBody(f.x.clone(), f.body.clone(), f.env.clone());
            self.frames = f.next.clone();
            return top;
        }
        let Some(i) = self.handlers.0.take() else {
            return Top::Empty;
        };
        self.frames = i.frames.clone();
        self.handlers = i.next.clone();
        Top::Handle(i.handler.clone())
    }

    /// Takes off the stack everything up to and including the innermost handler for `effect`, and
    /// returns it with that handler. The stack does not change if there is none.
    pub(crate) fn capture(&mut self, effect: &Id) -> Option<(Captured, Rc<HandlerValue>)> {
        let mut pieces = Vec::new();
        let mut frames = self.frames.clone();
        let mut handlers = self.handlers.clone();
        loop {
            let i = handlers.0.clone()?;
            pieces.push((frames, i.handler.clone()));
            frames = i.frames.clone();
            handlers = i.next.clone();
            if i.handler.effect == *effect {
                self.frames = frames;
                self.handlers = handlers;
                let captured = Captured(pieces);
                claim(captured.size());
                return Some((captured, i.handler.clone()));
            }
        }
    }

    /// `K' ++ K`: puts a captured piece back on the stack.
    pub(crate) fn reinstall(&mut self, captured: &Captured) {
        for (frames, handler) in captured.0.iter().rev() {
            self.push_handler(handler.clone());
            self.frames = frames.clone();
        }
    }
}
