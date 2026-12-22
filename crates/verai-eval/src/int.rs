//! Integers of any size (P.3). One that fits in 64 bits is kept in them.

use crate::memory::{claim, node, release};
use std::cmp::Ordering;
use std::fmt;
use std::rc::Rc;
use verai_core::BigInt;

/// An integer.
#[derive(Clone, Debug)]
pub struct Int(Repr);

/// `Big` holds only what does not fit in `Small`, so each integer has one representation.
#[derive(Clone, Debug)]
enum Repr {
    Small(i64),
    Big(Rc<Big>),
}

#[derive(Debug)]
struct Big(BigInt);

fn size(n: &BigInt) -> usize {
    node::<Big>() + usize::try_from(n.bits() / 8).unwrap_or(usize::MAX / 2)
}

impl Drop for Big {
    fn drop(&mut self) {
        release(size(&self.0), []);
    }
}

impl From<i64> for Int {
    fn from(n: i64) -> Int {
        Int(Repr::Small(n))
    }
}

impl Int {
    /// The integer `n`.
    pub fn from_big(n: BigInt) -> Int {
        match i64::try_from(&n) {
            Ok(n) => Int(Repr::Small(n)),
            Err(_) => {
                claim(size(&n));
                Int(Repr::Big(Rc::new(Big(n))))
            }
        }
    }

    /// The integer as a big integer.
    pub fn to_big(&self) -> BigInt {
        match &self.0 {
            Repr::Small(n) => BigInt::from(*n),
            Repr::Big(n) => n.0.clone(),
        }
    }

    /// How many bits it takes, sign aside.
    pub fn bits(&self) -> u64 {
        match &self.0 {
            Repr::Small(n) => u64::from(64 - n.unsigned_abs().leading_zeros()),
            Repr::Big(n) => n.0.bits(),
        }
    }

    fn op(
        &self,
        o: &Int,
        small: fn(i64, i64) -> Option<i64>,
        big: fn(BigInt, BigInt) -> BigInt,
    ) -> Int {
        if let (Repr::Small(a), Repr::Small(b)) = (&self.0, &o.0)
            && let Some(n) = small(*a, *b)
        {
            return Int(Repr::Small(n));
        }
        Int::from_big(big(self.to_big(), o.to_big()))
    }

    /// `x + y`
    pub fn plus(&self, o: &Int) -> Int {
        self.op(o, i64::checked_add, |a, b| a + b)
    }

    /// `x - y`
    pub fn minus(&self, o: &Int) -> Int {
        self.op(o, i64::checked_sub, |a, b| a - b)
    }

    /// `x * y`
    pub fn times(&self, o: &Int) -> Int {
        self.op(o, i64::checked_mul, |a, b| a * b)
    }

    /// `x / y`, the division of SMT-LIB: `x = y * (x / y) + x % y` and `0 <= x % y < |y|`. `None`
    /// when y is 0.
    pub fn divided_by(&self, o: &Int) -> Option<Int> {
        (!o.is_zero()).then(|| {
            self.op(o, i64::checked_div_euclid, |a, b| {
                let r = euclid(&a, &b);
                (a - r) / b
            })
        })
    }

    /// `x % y`, never negative. `None` when y is 0.
    pub fn modulo(&self, o: &Int) -> Option<Int> {
        (!o.is_zero()).then(|| self.op(o, i64::checked_rem_euclid, |a, b| euclid(&a, &b)))
    }

    /// True for 0.
    pub fn is_zero(&self) -> bool {
        matches!(self.0, Repr::Small(0))
    }
}

/// The remainder of `a` by `b` that is not negative.
fn euclid(a: &BigInt, b: &BigInt) -> BigInt {
    let zero = BigInt::from(0);
    let r = a % b;
    if r >= zero {
        r
    } else if *b > zero {
        r + b
    } else {
        r - b
    }
}

impl PartialEq for Int {
    fn eq(&self, o: &Int) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}

impl Eq for Int {}

impl PartialOrd for Int {
    fn partial_cmp(&self, o: &Int) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Int {
    fn cmp(&self, o: &Int) -> Ordering {
        match (&self.0, &o.0) {
            (Repr::Small(a), Repr::Small(b)) => a.cmp(b),
            (Repr::Big(a), Repr::Big(b)) => a.0.cmp(&b.0),
            _ => self.to_big().cmp(&o.to_big()),
        }
    }
}

impl fmt::Display for Int {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Repr::Small(n) => write!(f, "{n}"),
            Repr::Big(n) => write!(f, "{}", n.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers on both sides of 64 bits, checked against the big integers and against the equations
    /// of P.3.
    #[test]
    fn the_operations_agree_with_big_integers_and_with_p3() {
        let big = BigInt::from(i64::MAX);
        let mut ns: Vec<BigInt> = [0, 1, -1, 2, -2, 3, -3, 7, -7, 10, i64::MAX, i64::MIN]
            .map(BigInt::from)
            .to_vec();
        ns.extend([
            &big + 1,
            &big * 3,
            -&big - 1,
            -&big - 2,
            &big * &big,
            -&big * &big,
        ]);
        for a in &ns {
            for b in &ns {
                let (x, y) = (Int::from_big(a.clone()), Int::from_big(b.clone()));
                assert_eq!(x.plus(&y).to_big(), a + b);
                assert_eq!(x.minus(&y).to_big(), a - b);
                assert_eq!(x.times(&y).to_big(), a * b);
                assert_eq!(x.cmp(&y), a.cmp(b));
                assert_eq!(x == y, a == b);
                match (x.divided_by(&y), x.modulo(&y)) {
                    (Some(q), Some(r)) => {
                        let (q, r) = (q.to_big(), r.to_big());
                        assert_eq!(b * &q + &r, *a, "{a} / {b}");
                        let size = if *b < BigInt::from(0) { -b } else { b.clone() };
                        assert!(r >= BigInt::from(0) && r < size, "{a} % {b} = {r}");
                    }
                    (None, None) => assert!(y.is_zero()),
                    other => panic!("{a} and {b}: {other:?}"),
                }
            }
        }
    }
}
