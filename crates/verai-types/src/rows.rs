//! Rows: subsumption, kinds and unification (B.5).
//!
//! The checker needs only [`leq`]: the core writes every instantiation. Unification finds them, so it
//! is the elaborator that calls [`row_unify`] and [`row_leq`].

use std::collections::{HashMap, HashSet};
use verai_core::{Id, Row, RowKind, print};
use verai_syntax::{Code, Diag, FileId, Span};

/// The row of `eps` without the labels of `less`, and the labels of `less` that `eps` does not have.
fn difference(eps: &Row, less: &Row) -> (Vec<Id>, Vec<Id>) {
    let mut rest = eps.labels.clone();
    let mut absent = Vec::new();
    for l in &less.labels {
        match rest.iter().position(|m| m == l) {
            Some(i) => {
                rest.remove(i);
            }
            None => absent.push(l.clone()),
        }
    }
    (rest, absent)
}

/// `eps1 <= eps2` (B.5), for rows whose variables stand for themselves. The error is what `eps1` has
/// and `eps2` does not permit: a label or a variable.
pub fn leq(r1: &Row, r2: &Row) -> Result<(), Id> {
    let (_, mut absent) = difference(r2, r1);
    if !absent.is_empty() {
        return Err(absent.swap_remove(0));
    }
    match &r1.tail {
        Some(v) if r2.tail.as_ref() != Some(v) => Err(v.clone()),
        _ => Ok(()),
    }
}

/// The least row that contains both. The error is the variable of the second row, when each ends in a
/// variable of its own.
pub fn join(r1: &Row, r2: &Row) -> Result<Row, Id> {
    let (_, absent) = difference(r1, r2);
    let mut labels = r1.labels.clone();
    labels.extend(absent);
    let tail = match (&r1.tail, &r2.tail) {
        (Some(a), Some(b)) if a != b => return Err(b.clone()),
        (a, b) => a.clone().or_else(|| b.clone()),
    };
    Ok(Row { labels, tail })
}

/// `r` without its first label `l`, which is what a handler of `l` removes (B.5).
pub fn without(r: &Row, l: &Id) -> Row {
    let mut out = r.clone();
    if let Some(i) = r.labels.iter().position(|m| m == l) {
        out.labels.remove(i);
    }
    out
}

/// `<l | r>`
pub fn with(l: &Id, r: &Row) -> Row {
    let mut out = r.clone();
    out.labels.insert(0, l.clone());
    out
}

/// The E-403 for something at `at` that performs `what`, which the row `expected` does not permit.
pub fn not_permitted(what: &Id, expected: &Row, at: Span) -> Diag {
    let msg = format!(
        "this performs `{what}`, which the row `{}` expected here does not permit",
        print::row(expected)
    );
    Diag::new(Code::E403, at, msg)
}

/// The row variables that unification can bind, and what it has bound them to.
#[derive(Clone, Debug)]
pub struct RowSubst {
    kinds: HashMap<Id, RowKind>,
    bound: HashMap<Id, Row>,
    multishot: HashSet<Id>,
    /// The variables that split off another one, in order, until [`RowSubst::close`].
    pub split: Vec<Id>,
    next: usize,
    /// The place of the diagnostics.
    pub at: Span,
}

impl RowSubst {
    /// Nothing is bound yet. `multishot` has the labels declared so, and `fixed` the variables that
    /// stand for themselves, with their kinds.
    pub fn new(multishot: HashSet<Id>, fixed: &[(Id, RowKind)]) -> RowSubst {
        RowSubst {
            kinds: fixed.iter().cloned().collect(),
            bound: HashMap::new(),
            multishot,
            split: Vec::new(),
            next: 0,
            at: Span::point(FileId(0), 0),
        }
    }

    /// A new variable that can be bound. No source name begins with `?`.
    pub fn fresh(&mut self, kind: RowKind) -> Id {
        self.next += 1;
        let v = Id::new(&format!("?r{}", self.next));
        self.kinds.insert(v.clone(), kind);
        v
    }

    /// `r` with every bound variable replaced.
    pub fn apply(&self, r: &Row) -> Row {
        let mut out = r.clone();
        while let Some(more) = out.tail.as_ref().and_then(|v| self.bound.get(v)) {
            out.labels.extend(more.labels.iter().cloned());
            out.tail = more.tail.clone();
        }
        out
    }

    /// The variable at the end of `r`, if it can be bound. `r` was applied.
    pub fn open(&self, r: &Row) -> Option<Id> {
        r.tail.clone().filter(|v| v.as_str().starts_with('?'))
    }

    fn is_multishot(&self, v: &Id) -> bool {
        self.kinds.get(v) == Some(&RowKind::MultiShot)
    }

    /// `ms(eps)` of B.5.
    pub fn ms(&self, r: &Row) -> bool {
        r.labels.iter().any(|l| self.multishot.contains(l))
            || r.tail.as_ref().is_some_and(|v| self.is_multishot(v))
    }

    /// `v := r`, if the kind of `v` permits it (E-407). For a one-shot `v`, an unknown of the other
    /// kind at the end of `r` is first bound to a one-shot one, so that it does not matter which of two
    /// rows is the first.
    pub fn bind(&mut self, v: &Id, mut r: Row) -> Result<(), Diag> {
        if let Some(w) = self.open(&r)
            && !self.is_multishot(v)
            && self.is_multishot(&w)
        {
            let narrow = self.fresh(RowKind::OneShot);
            let to = Row {
                labels: Vec::new(),
                tail: Some(narrow),
            };
            r.tail = to.tail.clone();
            // It closes as the one that it stands for would.
            if self.split.contains(&w) {
                self.split.extend(to.tail.clone());
            }
            self.bound.insert(w, to);
        }
        if !self.is_multishot(v) && self.ms(&r) {
            let multishot = r.labels.iter().find(|l| self.multishot.contains(l));
            let what = multishot.or(r.tail.as_ref()).cloned();
            let msg = format!(
                "`{}` is multishot, and a `row` parameter stands only for rows that are not; \
                 a `multishot row` parameter stands for any",
                what.unwrap_or_else(Id::wildcard)
            );
            return Err(Diag::new(Code::E407, self.at, msg));
        }
        self.bound.insert(v.clone(), r);
        Ok(())
    }

    /// Splits the open variable `v` into `<labels | v'>` and gives `v'`.
    fn split(&mut self, v: &Id, labels: Vec<Id>) -> Result<Id, Diag> {
        let kind = self.kinds.get(v).copied().unwrap_or(RowKind::OneShot);
        let new = self.fresh(kind);
        let tail = Some(new.clone());
        self.bind(v, Row { labels, tail })?;
        self.split.push(new.clone());
        Ok(new)
    }

    /// Binds the variables of `split` after the first `from`, if they are still open, to `<>`: nothing
    /// asked for more than the labels found.
    pub fn close(&mut self, from: usize) {
        for v in self.split.split_off(from.min(self.split.len())) {
            self.bound.entry(v).or_default();
        }
    }

    /// Makes `eps`, which ends in a variable, contain `r`, and leaves it open for more. What is left of its
    /// variable closes when that variable would have.
    pub fn contain(&mut self, eps: &Row, r: &Row) -> Result<(), Diag> {
        let old = self.open(&self.apply(eps));
        let mark = self.split.len();
        row_leq(r, eps, self)?;
        self.split.truncate(mark);
        let place = self.split.iter().position(|v| Some(v) == old.as_ref());
        if let (Some(i), Some(new)) = (place, self.open(&self.apply(eps))) {
            self.split[i] = new;
        }
        Ok(())
    }

    fn mismatch(&self, what: &Id, r1: &Row, r2: &Row) -> Diag {
        let msg = format!(
            "`{what}` is in only one of the rows `{}` and `{}`, which have to be the same",
            print::row(r1),
            print::row(r2)
        );
        Diag::new(Code::E403, self.at, msg)
    }
}

/// `unify(eps1, eps2)` of B.5. Of the variables, those made by [`RowSubst::fresh`] can be bound; the
/// others stand for themselves.
pub fn row_unify(r1: &Row, r2: &Row, s: &mut RowSubst) -> Result<(), Diag> {
    let (mut r1, mut r2) = (s.apply(r1), s.apply(r2));
    let (whole1, whole2) = (r1.clone(), r2.clone());
    loop {
        match (r1.labels.is_empty(), r2.labels.is_empty()) {
            (true, true) if r1.tail == r2.tail => return Ok(()),
            (true, _) if s.open(&r1).is_some() => break,
            (_, true) if s.open(&r2).is_some() => {
                std::mem::swap(&mut r1, &mut r2);
                break;
            }
            (true, true) => {
                let what = r1.tail.or(r2.tail).unwrap_or_else(Id::wildcard);
                return Err(s.mismatch(&what, &whole1, &whole2));
            }
            (true, false) => return Err(s.mismatch(&r2.labels[0], &whole1, &whole2)),
            (false, _) => {
                let l = r1.labels.remove(0);
                if let Some(i) = r2.labels.iter().position(|m| *m == l) {
                    r2.labels.remove(i);
                    continue;
                }
                let Some(v) = s.open(&r2) else {
                    return Err(s.mismatch(&l, &whole1, &whole2));
                };
                if r1.tail.as_ref() == Some(&v) {
                    return Err(occurs(s, &whole1, &whole2));
                }
                r2.tail = Some(s.split(&v, vec![l])?);
            }
        }
    }
    // r1 is a variable alone.
    let Some(v) = s.open(&r1) else { return Ok(()) };
    if r2.tail.as_ref() == Some(&v) {
        return Err(occurs(s, &whole1, &whole2));
    }
    s.bind(&v, r2)
}

fn occurs(s: &RowSubst, r1: &Row, r2: &Row) -> Diag {
    let msg = format!(
        "the rows `{}` and `{}` cannot be the same: one is the other with more effects",
        print::row(r1),
        print::row(r2)
    );
    Diag::new(Code::E404, s.at, msg)
}

/// `eps1 <= eps2` (B.5) when the rows have variables that can be bound. A variable at the end of
/// `eps2` takes the labels that `eps2` lacks and stays open for more until [`RowSubst::close`].
pub fn row_leq(r1: &Row, r2: &Row, s: &mut RowSubst) -> Result<(), Diag> {
    let (r1, r2) = (s.apply(r1), s.apply(r2));
    let (rest, absent) = difference(&r2, &r1);
    let mut tail = r2.tail.clone();
    match s.open(&r2) {
        Some(v) if r1.tail.as_ref() == Some(&v) => {
            return match absent.first() {
                None => Ok(()),
                Some(_) => Err(occurs(s, &r1, &r2)),
            };
        }
        Some(v) => tail = Some(s.split(&v, absent)?),
        None => {
            if let Some(l) = absent.first() {
                return Err(not_permitted(l, &r2, s.at));
            }
        }
    }
    let rest = Row { labels: rest, tail };
    match (&r1.tail, s.open(&r1)) {
        (None, _) => Ok(()),
        // What `eps1` may still perform is what is left of `eps2`.
        (Some(_), Some(v)) => {
            if rest.tail.as_ref() == Some(&v) {
                return Ok(());
            }
            s.bind(&v, rest)
        }
        (Some(v), None) => match s.open(&rest) {
            Some(w) => s.bind(
                &w,
                Row {
                    labels: Vec::new(),
                    tail: Some(v.clone()),
                },
            ),
            None if rest.tail.as_ref() == Some(v) => Ok(()),
            None => Err(not_permitted(v, &r2, s.at)),
        },
    }
}
