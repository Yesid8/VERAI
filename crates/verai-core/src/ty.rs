//! Core types, rows and predicates (2.1, 4.1, H.2).

use crate::{BigInt, Id, Kappa, Lit, Mult};
use std::sync::Arc;
use verai_syntax::ast::{BaseTy, BinOp};

/// A row: labels with an optional variable at the end. Duplicate labels are legal and keep their
/// order (B.5).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Row {
    /// The labels, in the written order.
    pub labels: Vec<Id>,
    /// The row variable at the end, if any.
    pub tail: Option<Id>,
}

/// A parameter of a function type, a function value or a definition.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Param {
    /// Its name; absent in a function type that does not write one.
    pub name: Option<Id>,
    /// Its multiplicity: the one written, or the ceiling of its type.
    pub m: Mult,
    /// Its type, in which the names of the earlier parameters may occur.
    pub ty: Type,
}

/// A core type. Aliases are expanded and records are right-nested pairs.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    /// `Int`, `Bool`, `Str` or `Unit`.
    Base(BaseTy),
    /// A type variable.
    Var(Id),
    /// `(x1:m1 t1, ..., xn:mn tn) -> t ! eps`
    Fun {
        /// The parameters, at least one.
        params: Vec<Param>,
        /// The result type.
        ret: Arc<Type>,
        /// The row.
        row: Row,
    },
    /// `(t1, t2)`
    Pair(Arc<Type>, Arc<Type>),
    /// A datatype or abstract type with its arguments.
    Data(Id, Vec<Type>),
    /// `{x: t | phi}`
    Refined {
        /// The bound variable.
        x: Id,
        /// The refined type.
        base: Arc<Type>,
        /// The predicate.
        pred: Pred,
    },
    /// `Ref t`
    RefCell(Arc<Type>),
    /// `Cap[p]`
    Cap(Id),
    /// `Hnd(E, t, t', eps)`
    Hnd {
        /// The effect handled.
        effect: Id,
        /// The type of the handled computation.
        arg: Arc<Type>,
        /// The type of the result.
        ret: Arc<Type>,
        /// The effects of the clauses.
        row: Row,
    },
    /// `Cont[kappa](t, t', eps)`
    Cont {
        /// The discipline.
        kappa: Kappa,
        /// What the continuation is resumed with.
        arg: Arc<Type>,
        /// What it gives.
        ret: Arc<Type>,
        /// Its effects.
        row: Row,
    },
}

impl Type {
    /// `Unit`
    pub const UNIT: Type = Type::Base(BaseTy::Unit);
}

/// A tuple type is a right-nested pair, as long as the tuple: dropped by iteration, so that its
/// length cannot exhaust the stack.
impl Drop for Type {
    fn drop(&mut self) {
        // The rest of the tuple, if nothing else has it.
        fn rest(t: &mut Type) -> Option<Type> {
            match t {
                Type::Pair(_, t) => {
                    let t = Arc::get_mut(t)?;
                    matches!(t, Type::Pair(..)).then(|| std::mem::replace(t, Type::UNIT))
                }
                _ => None,
            }
        }
        let mut next = rest(self);
        while let Some(mut t) = next {
            next = rest(&mut t);
        }
    }
}

/// A predicate (4.1). Bounded quantifiers are expanded (4.6).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Pred {
    /// A comparison of two terms.
    Cmp(BinOp, PTerm, PTerm),
    /// A term of sort Bool, `true` and `false` among them.
    Term(PTerm),
    /// `phi && phi`
    And(Box<Pred>, Box<Pred>),
    /// `phi || phi`
    Or(Box<Pred>, Box<Pred>),
    /// `! phi`
    Not(Box<Pred>),
    /// `phi ==> phi`
    Implies(Box<Pred>, Box<Pred>),
}

/// A predicate term (4.1).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PTerm {
    /// A variable in scope.
    Var(Id),
    /// A literal.
    Lit(Lit),
    /// `q op q`, with `+`, `-`, `*`, `/` or `%`.
    Bin(BinOp, Box<PTerm>, Box<PTerm>),
    /// `- q`
    Neg(Box<PTerm>),
    /// A constructor applied to its arguments.
    Con(Id, Vec<PTerm>),
    /// `(q, q)`
    Pair(Box<PTerm>, Box<PTerm>),
    /// A definition or primitive applied to its arguments.
    Call(Id, Vec<PTerm>),
    /// `if phi then q else q`
    If(Box<Pred>, Box<PTerm>, Box<PTerm>),
}

impl Pred {
    /// `self` with the integer `n` for the variable `x` (the instances of a bounded quantifier).
    pub fn instance(&self, x: &Id, n: &BigInt) -> Pred {
        let p = |q: &Pred| Box::new(q.instance(x, n));
        match self {
            Pred::Cmp(op, a, b) => Pred::Cmp(*op, a.instance(x, n), b.instance(x, n)),
            Pred::Term(t) => Pred::Term(t.instance(x, n)),
            Pred::And(a, b) => Pred::And(p(a), p(b)),
            Pred::Or(a, b) => Pred::Or(p(a), p(b)),
            Pred::Not(a) => Pred::Not(p(a)),
            Pred::Implies(a, b) => Pred::Implies(p(a), p(b)),
        }
    }
}

impl PTerm {
    fn instance(&self, x: &Id, n: &BigInt) -> PTerm {
        let q = |t: &PTerm| Box::new(t.instance(x, n));
        let all = |ts: &[PTerm]| ts.iter().map(|t| t.instance(x, n)).collect();
        match self {
            PTerm::Var(y) if y == x => PTerm::Lit(Lit::Int(n.clone())),
            PTerm::Var(_) | PTerm::Lit(_) => self.clone(),
            PTerm::Bin(op, a, b) => PTerm::Bin(*op, q(a), q(b)),
            PTerm::Neg(a) => PTerm::Neg(q(a)),
            PTerm::Con(c, ts) => PTerm::Con(c.clone(), all(ts)),
            PTerm::Pair(a, b) => PTerm::Pair(q(a), q(b)),
            PTerm::Call(f, ts) => PTerm::Call(f.clone(), all(ts)),
            PTerm::If(c, a, b) => PTerm::If(Box::new(c.instance(x, n)), q(a), q(b)),
        }
    }
}
