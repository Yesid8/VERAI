//! Core programs: the declarations and the definitions.

use crate::{Id, PTerm, Param, Row, RowKind, Term, Type};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use verai_syntax::{Span, on_deep_stack};

/// A constructor of a datatype.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CtorDecl {
    /// Its name.
    pub id: Id,
    /// The types of its fields.
    pub fields: Vec<Type>,
}

/// A datatype, or an abstract type.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DataDecl {
    /// Its name.
    pub id: Id,
    /// Declared `affine`.
    pub affine: bool,
    /// Its type parameters.
    pub params: Vec<Id>,
    /// Its constructors; `None` for an abstract type.
    pub ctors: Option<Vec<CtorDecl>>,
}

/// An operation of an effect.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct OpDecl {
    /// Its name.
    pub id: Id,
    /// The type of its argument.
    pub arg: Type,
    /// The type of its result.
    pub ret: Type,
}

/// An effect.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EffectDecl {
    /// Its label.
    pub label: Id,
    /// Declared `multishot`.
    pub multishot: bool,
    /// Declared by the host, which handles its operations (H.5).
    pub host: bool,
    /// Its operations.
    pub ops: Vec<OpDecl>,
}

/// A primitive with a name.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PrimDecl {
    /// Its name.
    pub id: Id,
    /// Its type parameters.
    pub ty_params: Vec<Id>,
    /// Its row parameters.
    pub row_params: Vec<(Id, RowKind)>,
    /// Its parameters.
    pub params: Vec<Param>,
    /// Its result type.
    pub ret: Type,
    /// Its row.
    pub row: Row,
}

/// A top-level definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Def {
    /// Its name.
    pub id: Id,
    /// Where the source writes its name.
    pub span: Span,
    /// Marked `total`.
    pub total: bool,
    /// Its type parameters.
    pub ty_params: Vec<Id>,
    /// Its row parameters.
    pub row_params: Vec<(Id, RowKind)>,
    /// Its parameters, at least one: a definition without parameters has `_: Unit` (A.2).
    pub params: Vec<Param>,
    /// Its result type.
    pub ret: Type,
    /// Its row.
    pub row: Row,
    /// The `decreases` measure, if written.
    pub decreases: Option<PTerm>,
    /// Its body.
    pub body: Arc<Term>,
}

/// The place in the source is left out: a digest does not see it (F-09).
impl Hash for Def {
    fn hash<H: Hasher>(&self, h: &mut H) {
        let Def {
            id,
            span: _,
            total,
            ty_params,
            row_params,
            params,
            ret,
            row,
            decreases,
            body,
        } = self;
        (id, total, ty_params, row_params).hash(h);
        (params, ret, row, decreases, body).hash(h);
    }
}

/// A core program: the prelude and the files, in one namespace (H.1), in source order.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Program {
    /// The datatypes and abstract types.
    pub datas: Vec<DataDecl>,
    /// The effects.
    pub effects: Vec<EffectDecl>,
    /// The permissions.
    pub permissions: Vec<Id>,
    /// The primitives with a name.
    pub prims: Vec<PrimDecl>,
    /// The definitions.
    pub defs: Vec<Def>,
}

impl Program {
    /// The definition named `id`.
    pub fn def(&self, id: &str) -> Option<&Def> {
        self.defs.iter().find(|d| d.id.as_str() == id)
    }

    /// A hash of the whole program, spans aside. Two passes that must see the same program (F-09)
    /// compare it. It is not the hash of the printed form, where a variable and a definition of one name
    /// look alike.
    pub fn digest(&self) -> u64 {
        on_deep_stack(|| {
            let mut h = DefaultHasher::new();
            self.hash(&mut h);
            h.finish()
        })
    }
}
