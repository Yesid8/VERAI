//! Multiplicities and their relatives (2.2, H.2).

use std::fmt;

/// A multiplicity: how many times a binder may be used at run time (Definition 2.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mult {
    /// `0`: never.
    Zero,
    /// `1`: at most once.
    One,
    /// `w`: any number of times.
    Many,
}

impl Mult {
    /// The three multiplicities, in the usage order.
    pub const ALL: [Mult; 3] = [Mult::Zero, Mult::One, Mult::Many];

    /// `m + n`: used in both places. `1 + 1 = w`.
    // The names are those of H.2.
    #[allow(clippy::should_implement_trait)]
    pub fn add(self, o: Mult) -> Mult {
        match (self, o) {
            (Mult::Zero, m) | (m, Mult::Zero) => m,
            _ => Mult::Many,
        }
    }

    /// `m * n`: used `n` times under something used `m` times.
    #[allow(clippy::should_implement_trait)]
    pub fn mul(self, o: Mult) -> Mult {
        match (self, o) {
            (Mult::Zero, _) | (_, Mult::Zero) => Mult::Zero,
            (Mult::One, m) | (m, Mult::One) => m,
            _ => Mult::Many,
        }
    }

    /// The join: used on one of two alternative paths.
    pub fn max(self, o: Mult) -> Mult {
        if self.leq(o) { o } else { self }
    }

    /// The usage order `0 <= 1 <= w`.
    pub fn leq(self, o: Mult) -> bool {
        self as u8 <= o as u8
    }
}

impl fmt::Display for Mult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Mult::Zero => "0",
            Mult::One => "1",
            Mult::Many => "w",
        })
    }
}

/// The discipline of a continuation (2.6): resumed at most once, or any number of times.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kappa {
    /// `1`: the continuation of a one-shot effect.
    One,
    /// `w`: the continuation of a multishot effect.
    Many,
}

/// The kind of a row variable (B.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RowKind {
    /// `row r`
    OneShot,
    /// `multishot row r`
    MultiShot,
}

#[cfg(test)]
mod tests {
    use super::Mult::{self, *};

    /// The semiring laws of H.2, by exhaustive enumeration.
    #[test]
    fn mult_is_a_commutative_semiring() {
        for a in Mult::ALL {
            assert_eq!(Zero.add(a), a);
            assert_eq!(One.mul(a), a);
            assert_eq!(Zero.mul(a), Zero);
            for b in Mult::ALL {
                assert_eq!(a.add(b), b.add(a));
                assert_eq!(a.mul(b), b.mul(a));
                for c in Mult::ALL {
                    assert_eq!(a.add(b).add(c), a.add(b.add(c)));
                    assert_eq!(a.mul(b).mul(c), a.mul(b.mul(c)));
                    assert_eq!(a.mul(b.add(c)), a.mul(b).add(a.mul(c)));
                }
            }
        }
        // The values of 2.2 that the laws alone do not fix.
        assert_eq!(One.add(One), Many);
        assert_eq!(Many.add(One), Many);
        assert_eq!(Many.mul(Many), Many);
    }

    /// The lattice laws of H.2, and that the operations are monotone in the order.
    #[test]
    fn max_and_leq_are_a_total_order_with_its_join() {
        for a in Mult::ALL {
            assert!(a.leq(a) && Zero.leq(a) && a.leq(Many));
            assert_eq!(a.max(a), a);
            for b in Mult::ALL {
                assert!(a.leq(b) || b.leq(a));
                assert_eq!(a.leq(b) && b.leq(a), a == b);
                assert_eq!(a.max(b), b.max(a));
                assert_eq!(a.leq(b), a.max(b) == b);
                for c in Mult::ALL {
                    assert_eq!(a.max(b).max(c), a.max(b.max(c)));
                    if a.leq(b) {
                        assert!(!b.leq(c) || a.leq(c));
                        assert!(a.add(c).leq(b.add(c)) && a.mul(c).leq(b.mul(c)));
                    }
                }
            }
        }
    }
}
