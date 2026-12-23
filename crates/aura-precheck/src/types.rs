//! The simple types of the pre-checker, and their unification (H.1.1).
//!
//! A type is what VERAI's checker would find with refinements read as their base type and with effect
//! rows as sets of labels. An unknown part is a variable that unification fills; a row variable only
//! grows, so a row is read when everything around it has been checked.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// A type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Type {
    /// The type of something that already has a diagnostic: it agrees with every type.
    Unknown,
    /// `Int`.
    Int,
    /// `Bool`.
    Bool,
    /// `Str`.
    Str,
    /// `Unit`.
    Unit,
    /// A datatype or an abstract type, with its arguments.
    Data(String, Vec<Type>),
    /// `(a, b)`; a longer tuple is a pair whose second part is the rest.
    Pair(Box<Type>, Box<Type>),
    /// A record, its fields in order.
    Record(Vec<(String, Type)>),
    /// A function.
    Fun(Vec<Type>, Box<Type>, Row),
    /// A refinement: its base type, and its variable and predicate as text.
    Refined(Box<Type>, String),
    /// `Cap[P]`.
    Cap(String),
    /// A form that only the core checker types: `Ref`, `Hnd`, `Cont`.
    Core,
    /// A type parameter of the definition that is being checked.
    Param(String),
    /// Not known yet.
    Meta(usize),
}

impl Type {
    /// `Name` without arguments.
    pub fn named(name: &str) -> Type {
        Type::Data(name.to_string(), Vec::new())
    }

    /// True for a type called `name`.
    pub fn is(&self, name: &str) -> bool {
        matches!(self, Type::Data(n, _) if n == name)
    }
}

/// An effect row: a set of labels, with the row parameters and the unknown rows it extends.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    /// The labels, in surface spelling (2.1).
    pub labels: BTreeSet<String>,
    /// Row parameters of the definition that is being checked.
    pub params: BTreeSet<String>,
    /// Rows not known yet.
    pub metas: BTreeSet<usize>,
}

impl Row {
    /// A row of one label.
    pub fn of(label: &str) -> Row {
        Row {
            labels: BTreeSet::from([label.to_string()]),
            ..Row::default()
        }
    }

    /// True if the row has no label, no parameter and nothing unknown.
    pub fn is_empty(&self) -> bool {
        self.labels.is_empty() && self.params.is_empty() && self.metas.is_empty()
    }

    fn add(&mut self, other: &Row) {
        self.labels.extend(other.labels.iter().cloned());
        self.params.extend(other.params.iter().cloned());
        self.metas.extend(&other.metas);
    }
}

impl fmt::Display for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let labels: Vec<&str> = self.labels.iter().map(String::as_str).collect();
        let params: Vec<&str> = self.params.iter().map(String::as_str).collect();
        match (labels.is_empty(), params.is_empty()) {
            (_, true) => write!(f, "<{}>", labels.join(", ")),
            (true, false) => write!(f, "{}", params.join(", ")),
            (false, false) => write!(f, "<{} | {}>", labels.join(", "), params.join(", ")),
        }
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Unknown | Type::Meta(_) => f.write_str("?"),
            Type::Int => f.write_str("Int"),
            Type::Bool => f.write_str("Bool"),
            Type::Str => f.write_str("Str"),
            Type::Unit => f.write_str("Unit"),
            Type::Core => f.write_str("a type of the core"),
            Type::Param(n) => f.write_str(n),
            Type::Cap(p) => write!(f, "Cap[{p}]"),
            Type::Data(n, args) => {
                f.write_str(n)?;
                for a in args {
                    match a {
                        Type::Data(_, inner) if !inner.is_empty() => write!(f, " ({a})")?,
                        Type::Fun(..) => write!(f, " ({a})")?,
                        _ => write!(f, " {a}")?,
                    }
                }
                Ok(())
            }
            Type::Pair(a, b) => write!(f, "({a}, {b})"),
            Type::Record(fields) => {
                f.write_str("{ ")?;
                for (i, (n, t)) in fields.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{n} : {t}")?;
                }
                f.write_str(" }")
            }
            Type::Fun(params, ret, row) => {
                f.write_str("(")?;
                for (i, p) in params.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{p}")?;
                }
                write!(f, ") -> {ret}")?;
                if !row.is_empty() {
                    write!(f, " ! {row}")?;
                }
                Ok(())
            }
            Type::Refined(base, _) => write!(f, "a refinement of {base}"),
        }
    }
}

/// How far two types may differ.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fit {
    /// `s <: t` (VERAI C.6).
    Below,
    /// `s <: t` and `t <: s`: an invariant position.
    Equal,
}

/// What a comparison of two rows found missing, to be read when the unknown rows are known.
#[derive(Clone, Debug)]
pub struct RowGoal {
    /// The row that must be contained.
    pub actual: Row,
    /// The row that must contain it.
    pub allowed: Row,
}

/// The unknown types and rows of one checking run.
#[derive(Clone, Debug, Default)]
pub struct Store {
    types: Vec<Option<Type>>,
    rows: Vec<Row>,
    /// Comparisons of rows still to be decided.
    pub goals: Vec<RowGoal>,
    /// A value of a base type was used at a refinement of it: a solver has to decide.
    pub needs_solver: bool,
}

impl Store {
    /// A new unknown type.
    pub fn fresh(&mut self) -> Type {
        self.types.push(None);
        Type::Meta(self.types.len() - 1)
    }

    /// A new unknown row.
    pub fn fresh_row(&mut self) -> Row {
        self.rows.push(Row::default());
        Row {
            metas: BTreeSet::from([self.rows.len() - 1]),
            ..Row::default()
        }
    }

    /// The type with what is known put in.
    pub fn resolve(&self, t: &Type) -> Type {
        match t {
            Type::Meta(i) => match &self.types[*i] {
                Some(t) => self.resolve(t),
                None => t.clone(),
            },
            Type::Data(n, args) => {
                Type::Data(n.clone(), args.iter().map(|a| self.resolve(a)).collect())
            }
            Type::Pair(a, b) => Type::Pair(self.resolve(a).into(), self.resolve(b).into()),
            Type::Record(fields) => Type::Record(
                fields
                    .iter()
                    .map(|(n, t)| (n.clone(), self.resolve(t)))
                    .collect(),
            ),
            Type::Fun(params, ret, row) => Type::Fun(
                params.iter().map(|p| self.resolve(p)).collect(),
                self.resolve(ret).into(),
                self.row(row),
            ),
            Type::Refined(b, p) => Type::Refined(self.resolve(b).into(), p.clone()),
            _ => t.clone(),
        }
    }

    /// The type itself, if it is known, without going into its parts.
    pub fn head(&self, t: &Type) -> Type {
        let mut t = t;
        while let Type::Meta(i) = t {
            match &self.types[*i] {
                Some(u) => t = u,
                None => break,
            }
        }
        t.clone()
    }

    /// The base type of a refinement; any other type as it is.
    pub fn base(&self, t: &Type) -> Type {
        match self.head(t) {
            Type::Refined(b, _) => self.base(&b),
            t => t,
        }
    }

    /// The row with what its unknown parts hold so far.
    pub fn row(&self, r: &Row) -> Row {
        let mut out = r.clone();
        let mut todo: Vec<usize> = r.metas.iter().copied().collect();
        let mut seen: BTreeSet<usize> = r.metas.clone();
        while let Some(i) = todo.pop() {
            let inner = &self.rows[i];
            out.add(inner);
            todo.extend(inner.metas.iter().filter(|m| seen.insert(**m)));
        }
        out
    }

    /// True if a value of type `s` may stand where one of type `t` is expected (VERAI C.6).
    pub fn below(&mut self, s: &Type, t: &Type) -> bool {
        self.fits(s, t, Fit::Below)
    }

    /// True if the two types are one type.
    pub fn equal(&mut self, s: &Type, t: &Type) -> bool {
        self.fits(s, t, Fit::Equal)
    }

    /// Runs `f`, and undoes what it learned if it answers false.
    pub fn attempt(&mut self, f: impl FnOnce(&mut Store) -> bool) -> bool {
        let before = self.clone();
        let ok = f(self);
        if !ok {
            *self = before;
        }
        ok
    }

    fn occurs(&self, i: usize, t: &Type) -> bool {
        match self.head(t) {
            Type::Meta(j) => i == j,
            Type::Data(_, args) => args.iter().any(|a| self.occurs(i, a)),
            Type::Pair(a, b) => self.occurs(i, &a) || self.occurs(i, &b),
            Type::Record(fs) => fs.iter().any(|(_, t)| self.occurs(i, t)),
            Type::Fun(ps, r, _) => ps.iter().any(|p| self.occurs(i, p)) || self.occurs(i, &r),
            Type::Refined(b, _) => self.occurs(i, &b),
            _ => false,
        }
    }

    fn bind(&mut self, i: usize, t: &Type, fit: Fit) -> bool {
        // An argument inferred from a value is its base type, except where it must be equal (A.7).
        let t = if fit == Fit::Equal {
            self.head(t)
        } else {
            self.base(t)
        };
        if self.occurs(i, &t) {
            return false;
        }
        self.types[i] = Some(t);
        true
    }

    fn fits(&mut self, s: &Type, t: &Type, fit: Fit) -> bool {
        let (s, t) = (self.head(s), self.head(t));
        match (&s, &t) {
            (Type::Unknown, other) | (other, Type::Unknown) => {
                self.give_up(other);
                true
            }
            (Type::Meta(i), Type::Meta(j)) if i == j => true,
            (Type::Meta(i), _) => self.bind(*i, &t, Fit::Equal),
            (_, Type::Meta(j)) => self.bind(*j, &s, fit),
            (Type::Refined(a, p), Type::Refined(b, q)) => {
                if p != q {
                    if fit == Fit::Equal {
                        return false;
                    }
                    self.needs_solver = true;
                }
                self.fits(a, b, fit)
            }
            (Type::Refined(a, _), _) if fit == Fit::Below => self.fits(a, &t, fit),
            (_, Type::Refined(b, _)) if fit == Fit::Below => {
                self.needs_solver = true;
                self.fits(&s, b, fit)
            }
            (Type::Data(m, xs), Type::Data(n, ys)) => {
                m == n
                    && xs.len() == ys.len()
                    && xs.iter().zip(ys).all(|(x, y)| self.fits(x, y, Fit::Equal))
            }
            (Type::Pair(a, b), Type::Pair(c, d)) => self.fits(a, c, fit) && self.fits(b, d, fit),
            (Type::Record(xs), Type::Record(ys)) => {
                xs.len() == ys.len()
                    && xs
                        .iter()
                        .zip(ys)
                        .all(|((m, x), (n, y))| m == n && self.fits(x, y, fit))
            }
            (Type::Fun(ps, r, e), Type::Fun(qs, u, g)) => {
                if ps.len() != qs.len() {
                    return false;
                }
                let params = ps.iter().zip(qs).all(|(p, q)| self.fits(q, p, fit));
                if !params || !self.fits(r, u, fit) {
                    return false;
                }
                self.rows_fit(e, g) && (fit == Fit::Below || self.rows_fit(g, e))
            }
            _ => s == t,
        }
    }

    /// Makes every unknown part of a type one that agrees with everything, so that a mistake is not
    /// reported again where its type would have been needed.
    pub fn give_up(&mut self, t: &Type) {
        match self.head(t) {
            Type::Meta(i) => self.types[i] = Some(Type::Unknown),
            Type::Data(_, ts) => ts.iter().for_each(|t| self.give_up(t)),
            Type::Pair(a, b) => {
                self.give_up(&a);
                self.give_up(&b);
            }
            Type::Record(fs) => fs.iter().for_each(|(_, t)| self.give_up(t)),
            Type::Fun(ps, r, _) => {
                ps.iter().for_each(|t| self.give_up(t));
                self.give_up(&r);
            }
            Type::Refined(b, _) => self.give_up(&b),
            _ => {}
        }
    }

    /// `actual` is contained in `allowed`. What cannot be decided yet becomes a goal.
    fn rows_fit(&mut self, actual: &Row, allowed: &Row) -> bool {
        let actual = self.row(actual);
        let known = self.row(allowed);
        if let Some(&open) = allowed.metas.first() {
            // The unknown row grows to take what is missing.
            let mut missing = Row::default();
            missing
                .labels
                .extend(actual.labels.difference(&known.labels).cloned());
            missing
                .params
                .extend(actual.params.difference(&known.params).cloned());
            missing
                .metas
                .extend(actual.metas.iter().filter(|m| !known.metas.contains(m)));
            self.rows[open].add(&missing);
            return true;
        }
        if !actual.metas.is_empty() {
            self.goals.push(RowGoal {
                actual: actual.clone(),
                allowed: known.clone(),
            });
        }
        actual.labels.is_subset(&known.labels) && actual.params.is_subset(&known.params)
    }

    /// The first pending comparison of rows that does not hold now that everything is known. Forgets
    /// them all.
    pub fn failed_goal(&mut self) -> Option<RowGoal> {
        std::mem::take(&mut self.goals)
            .into_iter()
            .map(|g| RowGoal {
                actual: self.row(&g.actual),
                ..g
            })
            .find(|g| {
                !g.actual.labels.is_subset(&g.allowed.labels)
                    || !g.actual.params.is_subset(&g.allowed.params)
            })
    }
}

/// Replaces type and row parameters.
#[derive(Clone, Debug, Default)]
pub struct Subst {
    /// Types for type parameters.
    pub types: BTreeMap<String, Type>,
    /// Rows for row parameters.
    pub rows: BTreeMap<String, Row>,
}

impl Subst {
    /// `t` with the parameters replaced.
    pub fn apply(&self, t: &Type) -> Type {
        match t {
            Type::Param(n) => self.types.get(n).unwrap_or(t).clone(),
            Type::Data(n, args) => {
                Type::Data(n.clone(), args.iter().map(|a| self.apply(a)).collect())
            }
            Type::Pair(a, b) => Type::Pair(self.apply(a).into(), self.apply(b).into()),
            Type::Record(fs) => {
                Type::Record(fs.iter().map(|(n, t)| (n.clone(), self.apply(t))).collect())
            }
            Type::Fun(ps, r, e) => Type::Fun(
                ps.iter().map(|p| self.apply(p)).collect(),
                self.apply(r).into(),
                self.row(e),
            ),
            Type::Refined(b, p) => Type::Refined(self.apply(b).into(), p.clone()),
            _ => t.clone(),
        }
    }

    /// `r` with the parameters replaced.
    pub fn row(&self, r: &Row) -> Row {
        let mut out = Row {
            labels: r.labels.clone(),
            metas: r.metas.clone(),
            params: BTreeSet::new(),
        };
        for p in &r.params {
            match self.rows.get(p) {
                Some(row) => out.add(row),
                None => {
                    out.params.insert(p.clone());
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fun(label: &str) -> Type {
        let row = if label.is_empty() {
            Row::default()
        } else {
            Row::of(label)
        };
        Type::Fun(vec![Type::Unit], Type::Unit.into(), row)
    }

    #[test]
    fn a_function_with_fewer_effects_fits() {
        let mut s = Store::default();
        assert!(s.below(&fun(""), &fun("dom")));
        assert!(!s.below(&fun("dom"), &fun("")));
        let list = |t: Type| Type::Data("List".into(), vec![t]);
        assert!(!s.below(&list(fun("")), &list(fun("dom"))));
    }

    #[test]
    fn an_unknown_row_takes_what_it_is_given() {
        let mut s = Store::default();
        let r = s.fresh_row();
        let open = Type::Fun(vec![Type::Unit], Type::Unit.into(), r.clone());
        assert!(s.below(&fun("dom"), &open) && s.below(&fun("clock"), &open));
        assert_eq!(s.row(&r).labels.len(), 2);
        assert!(!s.below(&open, &fun("dom")) || s.failed_goal().is_some());
    }

    #[test]
    fn a_refinement_is_its_base_type_and_not_the_converse() {
        let mut s = Store::default();
        let r = Type::Refined(Type::Int.into(), "x > 0".into());
        assert!(s.below(&r, &Type::Int) && !s.needs_solver);
        assert!(s.below(&Type::Int, &r) && s.needs_solver);
        let m = s.fresh();
        assert!(s.below(&r, &m));
        assert_eq!(s.resolve(&m), Type::Int);
    }

    #[test]
    fn a_type_does_not_contain_itself() {
        let mut s = Store::default();
        let m = s.fresh();
        assert!(!s.below(&m, &Type::Data("List".into(), vec![m.clone()])));
    }
}
