//! Usage maps (C.9, H.2): how often a term uses each variable, and what made it so often.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::sync::Arc;
use verai_core::{Atom, Id, Mult};
use verai_syntax::Span;

/// What made a variable count as used many times. The code of the error depends on it (C.9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// It occurs more than once.
    Plain,
    /// It is the argument of a parameter that may be used many times.
    Argument,
    /// The gate of (Let): it is used after `what`, at the place given, which may go on many times.
    Gate(Arc<str>, Span),
    /// (Abs) or (Handler): `what` captures it.
    Capture(&'static str),
}

/// How a variable is used.
#[derive(Clone, Debug)]
pub(crate) struct Use {
    pub(crate) m: Mult,
    /// Where: for a use that is one too many, that one.
    pub(crate) at: Span,
    pub(crate) why: Why,
}

impl Use {
    /// One after the other.
    fn add(self, o: Use) -> Use {
        match (self.m, o.m) {
            (_, Mult::Zero) | (Mult::Many, _) => self,
            (Mult::Zero, _) | (_, Mult::Many) => o,
            (Mult::One, Mult::One) => Use {
                m: self.m.add(o.m),
                at: o.at,
                why: Why::Plain,
            },
        }
    }

    /// One or the other.
    fn max(self, o: Use) -> Use {
        if o.m.leq(self.m) { self } else { o }
    }
}

/// The usage map of a term. A variable that occurs only where nothing uses it at runtime, as in an
/// argument of multiplicity 0, is in the map with multiplicity 0; the condition of (Let) on erased
/// bindings needs to know of it.
#[derive(Clone, Debug, Default)]
pub struct Usage(BTreeMap<Id, Use>);

impl Usage {
    /// The usage of an atom: a variable once.
    pub fn of(a: &Atom, at: Span) -> Usage {
        let mut u = Usage::default();
        if let Atom::Var(x) = a {
            let (m, why) = (Mult::One, Why::Plain);
            u.0.insert(x.clone(), Use { m, at, why });
        }
        u
    }

    /// How often `x` is used.
    pub fn get(&self, x: &Id) -> Mult {
        self.0.get(x).map_or(Mult::Zero, |u| u.m)
    }

    /// The variables that occur, with how often each is used.
    pub fn iter(&self) -> impl Iterator<Item = (&Id, Mult)> {
        self.0.iter().map(|(x, u)| (x, u.m))
    }

    /// `U1 + U2`: `self` is used first.
    // The name is that of H.2.
    #[allow(clippy::should_implement_trait)]
    #[must_use]
    pub fn add(self, o: Usage) -> Usage {
        self.merge(o, Use::add)
    }

    /// The pointwise maximum, for alternatives.
    #[must_use]
    pub fn max(self, o: Usage) -> Usage {
        self.merge(o, Use::max)
    }

    /// `m * U`.
    #[must_use]
    pub fn scale(self, m: Mult) -> Usage {
        self.scale_for(m, &Why::Argument)
    }

    /// `m * U`, where `why` is what the factor stands for.
    #[must_use]
    pub(crate) fn scale_for(mut self, m: Mult, why: &Why) -> Usage {
        if m != Mult::One {
            for u in self.0.values_mut() {
                let scaled = m.mul(u.m);
                if scaled == Mult::Many && u.m == Mult::One {
                    u.why = why.clone();
                }
                u.m = scaled;
            }
        }
        self
    }

    /// Takes `x` out of the map, at its binder.
    pub(crate) fn remove(&mut self, x: &Id) -> Option<Use> {
        self.0.remove(x)
    }

    /// The variables that occur, with their uses.
    pub(crate) fn uses(&self) -> impl Iterator<Item = (&Id, &Use)> {
        self.0.iter()
    }

    /// The smaller map goes into the larger one, so that a long chain of `let`s is not quadratic.
    fn merge(self, o: Usage, f: fn(Use, Use) -> Use) -> Usage {
        let swapped = self.0.len() < o.0.len();
        let (mut all, few) = if swapped {
            (o.0, self.0)
        } else {
            (self.0, o.0)
        };
        for (x, u) in few {
            match all.entry(x) {
                Entry::Vacant(e) => {
                    e.insert(u);
                }
                Entry::Occupied(mut e) => {
                    let v = e.get().clone();
                    e.insert(if swapped { f(u, v) } else { f(v, u) });
                }
            }
        }
        Usage(all)
    }
}
