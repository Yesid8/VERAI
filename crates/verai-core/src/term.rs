//! Core terms, in A-normal form (2.1, H.2).

use crate::{BigInt, Id, Mult, PTerm, Param, Row, Type};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, LazyLock};
use verai_syntax::ast::{BinOp, UnOp};
use verai_syntax::{FileId, Span};

/// A literal.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Lit {
    /// An integer, of any size.
    Int(BigInt),
    /// `true` or `false`
    Bool(bool),
    /// A string.
    Str(Arc<str>),
    /// `()`
    Unit,
}

/// An atom: what can be an argument, an operand, a scrutinee or a condition.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Atom {
    /// A variable.
    Var(Id),
    /// A literal.
    Lit(Lit),
    /// The name of a top-level definition.
    Global(Id),
}

/// A primitive of Appendix P: an operator of the language, or a declared `primitive`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PrimOp {
    /// A binary operator other than `&&` and `||`, which are `if`s in the core (A.7).
    Bin(BinOp),
    /// `!` or `-`
    Un(UnOp),
    /// A primitive with a name.
    Named(Id),
}

/// A core pattern: one constructor level.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum CorePat {
    /// `C(x1, ..., xn)`; `_` for a field that the arm does not use.
    Con(Id, Vec<Id>),
    /// `(x, y)`
    Pair(Id, Id),
    /// An integer or string literal.
    Lit(Lit),
    /// `_`
    Wild,
}

/// An arm of a match.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Arm {
    /// The pattern.
    pub pat: CorePat,
    /// The body. An arm of the source can be the body of several arms of the core.
    pub body: Arc<Term>,
}

/// A clause of a handler: `op(x, k) => e`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct OpClause {
    /// The operation.
    pub op: Id,
    /// The variable bound to its argument.
    pub x: Id,
    /// The variable bound to the continuation.
    pub k: Id,
    /// The body.
    pub body: Arc<Term>,
}

/// A core term with the span of the source it comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term {
    /// What kind of term.
    pub kind: TermKind,
    /// Where it comes from. For a term that the elaborator made, the source it stands for.
    pub span: Span,
}

/// The forms of a core term.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TermKind {
    /// An atom.
    Atom(Atom),
    /// `fn(x1:m1 t1, ..., xn:mn tn) => e`
    Fn {
        /// The parameters, each with a name.
        params: Vec<Param>,
        /// The body.
        body: Arc<Term>,
    },
    /// `C(at, ..., at)`
    Con {
        /// The constructor.
        ctor: Id,
        /// Its arguments.
        args: Vec<Atom>,
    },
    /// `(at, at)`
    Pair(Atom, Atom),
    /// `handler E { return(x) => e ; op(x, k) => e ; ... }`
    Handler {
        /// The effect handled.
        effect: Id,
        /// The variable and the body of the return clause.
        ret: (Id, Arc<Term>),
        /// One clause per operation.
        ops: Vec<OpClause>,
    },
    /// `at(at, ..., at)`
    App {
        /// The function.
        f: Atom,
        /// The arguments, at least one.
        args: Vec<Atom>,
    },
    /// `g[t.. ; eps..]`
    Inst {
        /// The definition.
        def: Id,
        /// The type arguments.
        tys: Vec<Type>,
        /// The row arguments.
        rows: Vec<Row>,
    },
    /// `p(at, ..., at)`
    Prim {
        /// The primitive.
        op: PrimOp,
        /// The type arguments, for a primitive with a name that has type parameters.
        tys: Vec<Type>,
        /// The row arguments.
        rows: Vec<Row>,
        /// Its arguments.
        args: Vec<Atom>,
    },
    /// `let x:m = e in e`
    Let {
        /// The binder; `_` binds nothing.
        x: Id,
        /// Its multiplicity: the one written, or the ceiling of its type.
        m: Mult,
        /// The type written, or the one that the elaborator writes because the bound computation does
        /// not synthesise one (C.9).
        ty: Option<Type>,
        /// The bound computation.
        rhs: Arc<Term>,
        /// The body.
        body: Arc<Term>,
    },
    /// `if at then e else e`
    If {
        /// The condition.
        c: Atom,
        /// The `then` branch.
        t: Arc<Term>,
        /// The `else` branch.
        e: Arc<Term>,
    },
    /// `match at with { pat => e ; ... }`
    Match {
        /// The scrutinee.
        scrut: Atom,
        /// The arms.
        arms: Vec<Arm>,
    },
    /// `do E.op at`
    Do {
        /// The effect.
        effect: Id,
        /// The operation.
        op: Id,
        /// Its argument.
        arg: Atom,
    },
    /// `handle e with at`
    Handle {
        /// The handled computation.
        body: Arc<Term>,
        /// The handler.
        handler: Atom,
    },
    /// `resume at at`
    Resume {
        /// The continuation.
        k: Atom,
        /// What it is resumed with.
        arg: Atom,
    },
    /// `new at`
    New(Atom),
    /// `get at`
    Get(Atom),
    /// `put at at`
    Put(Atom, Atom),
    /// `unfold g(q, ..., q)`
    Unfold {
        /// The definition.
        def: Id,
        /// The arguments.
        args: Vec<PTerm>,
    },
    /// `?h`
    Hole(Id),
}

/// What a child is replaced by while its parent is dropped.
static LEAF: LazyLock<Arc<Term>> = LazyLock::new(|| {
    Arc::new(Term {
        kind: TermKind::Atom(Atom::Lit(Lit::Unit)),
        span: Span::point(FileId(0), 0),
    })
});

impl Term {
    /// A term from `kind` and `span`.
    pub fn new(kind: TermKind, span: Span) -> Term {
        Term { kind, span }
    }

    /// The atom `at` as a term.
    pub fn atom(at: Atom, span: Span) -> Term {
        Term::new(TermKind::Atom(at), span)
    }

    fn take_children(&mut self, out: &mut Vec<Arc<Term>>) {
        let mut take = |t: &mut Arc<Term>| out.push(std::mem::replace(t, LEAF.clone()));
        match &mut self.kind {
            TermKind::Fn { body, .. } | TermKind::Handle { body, .. } => take(body),
            TermKind::Handler { ret, ops, .. } => {
                take(&mut ret.1);
                ops.iter_mut().for_each(|c| take(&mut c.body));
            }
            TermKind::Let { rhs, body, .. } => {
                take(rhs);
                take(body);
            }
            TermKind::If { t, e, .. } => {
                take(t);
                take(e);
            }
            TermKind::Match { arms, .. } => arms.iter_mut().for_each(|a| take(&mut a.body)),
            _ => {}
        }
    }

    fn has_children(&self) -> bool {
        matches!(
            self.kind,
            TermKind::Fn { .. }
                | TermKind::Handle { .. }
                | TermKind::Handler { .. }
                | TermKind::Let { .. }
                | TermKind::If { .. }
                | TermKind::Match { .. }
        )
    }
}

/// The place in the source is left out: a digest does not see it (F-09). The bodies of nested `let`s are
/// walked by a loop, for the reason that [`Term`] is dropped by one.
impl Hash for Term {
    fn hash<H: Hasher>(&self, h: &mut H) {
        let mut t = self;
        while let TermKind::Let {
            x,
            m,
            ty,
            rhs,
            body,
        } = &t.kind
        {
            true.hash(h);
            (x, m, ty, rhs).hash(h);
            t = body;
        }
        false.hash(h);
        t.kind.hash(h);
    }
}

/// A-normal form turns a long argument list into as many nested `let`s, so a term can be much
/// deeper than its source: it is dropped by iteration.
impl Drop for Term {
    fn drop(&mut self) {
        if !self.has_children() {
            return;
        }
        let mut stack = Vec::new();
        self.take_children(&mut stack);
        while let Some(t) = stack.pop() {
            if let Some(mut t) = Arc::into_inner(t) {
                t.take_children(&mut stack);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// S-31: a digest walks a chain of `let`s of any length.
    #[test]
    fn a_very_deep_term_has_a_digest() {
        let span = Span::point(FileId(0), 0);
        let chain = |last: Lit| {
            let mut t = Term::atom(Atom::Lit(last), span);
            for _ in 0..2_000_000 {
                t = Term::new(
                    TermKind::Let {
                        x: Id::wildcard(),
                        m: Mult::Many,
                        ty: None,
                        rhs: LEAF.clone(),
                        body: Arc::new(t),
                    },
                    span,
                );
            }
            let def = crate::Def {
                id: Id::new("f"),
                span,
                total: false,
                ty_params: vec![],
                row_params: vec![],
                params: vec![],
                ret: Type::UNIT,
                row: Row::default(),
                decreases: None,
                body: Arc::new(t),
            };
            crate::Program {
                defs: vec![def],
                ..Default::default()
            }
            .digest()
        };
        assert_ne!(chain(Lit::Unit), chain(Lit::Bool(true)));
    }

    #[test]
    fn a_very_deep_term_is_dropped_without_exhausting_the_stack() {
        let span = Span::point(FileId(0), 0);
        let mut t = Term::atom(Atom::Lit(Lit::Unit), span);
        for _ in 0..300_000 {
            t = Term::new(
                TermKind::Let {
                    x: Id::wildcard(),
                    m: Mult::Many,
                    ty: None,
                    rhs: LEAF.clone(),
                    body: Arc::new(t),
                },
                span,
            );
        }
        drop(t);
        let mut ty = Type::UNIT;
        for _ in 0..300_000 {
            ty = Type::Pair(Arc::new(Type::UNIT), Arc::new(ty));
        }
        drop(ty);
    }
}
