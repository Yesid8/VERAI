//! The laws of rows (B.5), on random rows with repeated labels, and F-06 for the unifier.

use std::collections::{BTreeMap, HashSet};
use verai_core::{Id, Row, RowKind};
use verai_types::rows::{RowSubst, join, leq, row_leq, row_unify};

/// A generator of random numbers that is the same everywhere (xorshift).
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % n as u64).expect("small")
    }
}

const LABELS: [&str; 3] = ["A", "B", "M"];

fn labels(r: &mut Random) -> Vec<Id> {
    (0..r.below(4))
        .map(|_| Id::new(LABELS[r.below(3)]))
        .collect()
}

/// A row that ends in one of `tails` or in none.
fn row(r: &mut Random, tails: &[Id]) -> Row {
    let i = r.below(tails.len() + 1);
    Row {
        labels: labels(r),
        tail: tails.get(i).cloned(),
    }
}

/// How often each label occurs, and the tail.
fn count(r: &Row) -> (BTreeMap<Id, usize>, Option<Id>) {
    let mut out = BTreeMap::new();
    for l in &r.labels {
        *out.entry(l.clone()).or_insert(0) += 1;
    }
    (out, r.tail.clone())
}

/// The definition of `eps1 <= eps2`, on the counts: the labels of `eps1` map injectively into those of
/// `eps2`, and what `eps1` ends in, `eps2` ends in.
fn below(a: &Row, b: &Row) -> bool {
    let ((a, ta), (b, tb)) = (count(a), count(b));
    a.iter().all(|(l, n)| b.get(l).is_some_and(|m| n <= m)) && (ta.is_none() || ta == tb)
}

fn fixed() -> [Id; 2] {
    [Id::new("r"), Id::new("s")]
}

#[test]
fn subsumption_is_that_of_the_definition_and_an_order() {
    let mut r = Random(20261222);
    let mut held = 0;
    for _ in 0..20_000 {
        let [a, b, c] = [(); 3].map(|()| row(&mut r, &fixed()));
        assert_eq!(leq(&a, &b).is_ok(), below(&a, &b), "{a:?} <= {b:?}");
        assert!(leq(&a, &a).is_ok());
        if leq(&a, &b).is_ok() {
            held += 1;
            assert!(
                leq(&b, &c).is_err() || leq(&a, &c).is_ok(),
                "{a:?} {b:?} {c:?}"
            );
            assert_eq!(leq(&b, &a).is_ok(), a.same(&b));
        }
        // `join` is the least row above both, when there is one.
        match join(&a, &b) {
            Ok(j) => {
                assert!(leq(&a, &j).is_ok() && leq(&b, &j).is_ok());
                if leq(&a, &c).is_ok() && leq(&b, &c).is_ok() {
                    assert!(leq(&j, &c).is_ok(), "{a:?} {b:?} {c:?}");
                }
            }
            Err(_) => assert!(a.tail.is_some() && b.tail.is_some() && a.tail != b.tail),
        }
    }
    assert!(held > 500, "{held}");
}

/// A substitution where `M` is multishot, `r` is one-shot, `s` is multishot, and there are two
/// variables of each kind to bind.
fn solver() -> (RowSubst, Vec<Id>) {
    let [one, many] = fixed();
    let kinds = [(one, RowKind::OneShot), (many, RowKind::MultiShot)];
    let mut s = RowSubst::new(HashSet::from([Id::new("M")]), &kinds);
    let mut open = Vec::new();
    for kind in [
        RowKind::OneShot,
        RowKind::OneShot,
        RowKind::MultiShot,
        RowKind::MultiShot,
    ] {
        open.push(s.fresh(kind));
    }
    open.extend(fixed());
    (s, open)
}

/// What is bound to a one-shot variable is not multishot (E-407).
fn kinds_hold(s: &RowSubst, open: &[Id]) -> bool {
    open[..2].iter().all(|v| {
        let r = s.apply(&Row {
            labels: Vec::new(),
            tail: Some(v.clone()),
        });
        !s.ms(&r)
    })
}

/// Every way to put a small closed row, or a fixed variable, in place of the open variables of `rows`.
fn has_unifier(a: &Row, b: &Row, open: &[Id]) -> bool {
    let mut small: Vec<Vec<Id>> = vec![Vec::new()];
    for n in 0..3 {
        let longer: Vec<Vec<Id>> = small.iter().filter(|l| l.len() == n).cloned().collect();
        for l in longer {
            for x in LABELS {
                let mut l = l.clone();
                l.push(Id::new(x));
                small.push(l);
            }
        }
    }
    let mut rows: Vec<Row> = Vec::new();
    for labels in small {
        for tail in [None, Some(Id::new("r")), Some(Id::new("s"))] {
            let labels = labels.clone();
            rows.push(Row { labels, tail });
        }
    }
    let ms = |r: &Row| r.tail == Some(Id::new("s")) || r.labels.contains(&Id::new("M"));
    let choices = |r: &Row| -> Vec<Row> {
        match r
            .tail
            .as_ref()
            .and_then(|v| open[..4].iter().position(|w| w == v))
        {
            None => vec![r.clone()],
            Some(i) => {
                let fits = rows.iter().filter(|q| i >= 2 || !ms(q));
                let put = |q: &Row| Row {
                    labels: r.labels.iter().chain(&q.labels).cloned().collect(),
                    tail: q.tail.clone(),
                };
                fits.map(put).collect()
            }
        }
    };
    let (left, right) = (choices(a), choices(b));
    if a.tail == b.tail && left.len() > 1 {
        return left.iter().zip(&right).any(|(x, y)| x.same(y));
    }
    let right: HashSet<_> = right.iter().map(count).collect();
    left.iter().any(|x| right.contains(&count(x)))
}

#[test]
fn unification_is_symmetric_and_finds_a_unifier_exactly_when_there_is_one() {
    let mut r = Random(20261223);
    let (mut solved, mut refused) = (0, 0);
    for _ in 0..3_000 {
        let (s, open) = solver();
        let (a, b) = (row(&mut r, &open), row(&mut r, &open));
        let (mut s1, mut s2) = (s.clone(), s);
        let (x, y) = (row_unify(&a, &b, &mut s1), row_unify(&b, &a, &mut s2));
        assert_eq!(x.is_ok(), y.is_ok(), "{a:?} {b:?}: {x:?} {y:?}");
        assert_eq!(x.is_ok(), has_unifier(&a, &b, &open), "{a:?} {b:?}: {x:?}");
        if x.is_ok() {
            solved += 1;
            for s in [&s1, &s2] {
                assert!(s.apply(&a).same(&s.apply(&b)), "{a:?} {b:?}");
                assert!(kinds_hold(s, &open), "{a:?} {b:?}");
            }
        } else {
            refused += 1;
        }
    }
    assert!(solved > 500 && refused > 500, "{solved} {refused}");
}

/// Solved for `eps1 <= eps2`, the rows are so related, and nothing is refused that has a solution where
/// each unknown stands for a closed row.
#[test]
fn row_subsumption_with_unknowns_gives_rows_that_are_related() {
    let mut r = Random(20261224);
    let (mut solved, mut refused) = (0, 0);
    for _ in 0..20_000 {
        let (mut s, open) = solver();
        let (a, b) = (row(&mut r, &open), row(&mut r, &open));
        match row_leq(&a, &b, &mut s) {
            Ok(()) => {
                solved += 1;
                s.close(0);
                let (a2, b2) = (s.apply(&a), s.apply(&b));
                assert!(leq(&a2, &b2).is_ok(), "{a:?} {b:?}: {a2:?} {b2:?}");
                assert!(kinds_hold(&s, &open), "{a:?} {b:?}");
            }
            Err(d) => {
                refused += 1;
                let known = |r: &Row| r.tail.as_ref().is_none_or(|v| open[4..].contains(v));
                if known(&a) && known(&b) {
                    assert!(!below(&a, &b), "{a:?} {b:?}: {d}");
                }
            }
        }
    }
    assert!(solved > 2_000 && refused > 2_000, "{solved} {refused}");
}

/// F-06: the unifier agrees with B.5 on repeated labels.
#[test]
fn f06_repeated_labels_count() {
    let row = |ls: &[&str], tail: Option<&Id>| Row {
        labels: ls.iter().map(|l| Id::new(l)).collect(),
        tail: tail.cloned(),
    };
    let (s, open) = solver();
    let v = Some(&open[0]);
    // <A, A | v> = <A, B, A, A>  gives  v = <B, A>
    let mut t = s.clone();
    row_unify(
        &row(&["A", "A"], v),
        &row(&["A", "B", "A", "A"], None),
        &mut t,
    )
    .expect("a unifier");
    assert!(t.apply(&row(&[], v)).same(&row(&["B", "A"], None)));
    for (a, b, code) in [
        (row(&["A", "A"], None), row(&["A"], None), "E-403"),
        (row(&["A"], v), row(&["A", "A"], v), "E-404"),
        (row(&["A"], v), row(&["A", "M"], None), "E-407"),
        (row(&[], v), row(&[], Some(&Id::new("s"))), "E-407"),
        (
            row(&["A"], Some(&Id::new("r"))),
            row(&["A"], Some(&Id::new("s"))),
            "E-403",
        ),
    ] {
        for (a, b) in [(&a, &b), (&b, &a)] {
            let d = row_unify(a, b, &mut s.clone()).expect_err("no unifier");
            assert_eq!(d.code().as_str(), code, "{a:?} {b:?}");
        }
    }
}
