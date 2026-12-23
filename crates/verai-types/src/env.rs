//! What the declarations of a program say: the environment G of C.1, and the properties of types that
//! depend on the datatypes (ceilings, refinable types, equality types).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use verai_core::{
    CtorDecl, DataDecl, EffectDecl, Id, Kappa, Mult, OpDecl, Param, Program, Row, RowKind, Type,
};

/// A type scheme (2.1, H.2): `forall a1..aj, r1..rk. t`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scheme {
    /// The type parameters.
    pub ty_params: Vec<Id>,
    /// The row parameters with their kinds.
    pub row_params: Vec<(Id, RowKind)>,
    /// The type, always a function type.
    pub ty: Type,
}

impl Scheme {
    /// The scheme of a definition or primitive with this signature.
    pub fn new(
        ty_params: &[Id],
        row_params: &[(Id, RowKind)],
        params: &[Param],
        ret: &Type,
        row: &Row,
    ) -> Scheme {
        let mut params = params.to_vec();
        for p in &mut params {
            // `_` names nothing.
            p.name = p.name.take().filter(|n| !n.is_wildcard());
        }
        Scheme {
            ty_params: ty_params.to_vec(),
            row_params: row_params.to_vec(),
            ty: Type::Fun {
                params,
                ret: Arc::new(ret.clone()),
                row: row.clone(),
            },
        }
    }

    /// True if it has parameters, so that a use of the name must be an instantiation.
    pub fn is_polymorphic(&self) -> bool {
        !(self.ty_params.is_empty() && self.row_params.is_empty())
    }
}

/// The datatypes and abstract types of a program.
#[derive(Clone, Debug, Default)]
pub struct Datas {
    datas: HashMap<Id, DataDecl>,
    /// The datatype of each constructor and its position in it.
    ctors: HashMap<Id, (Id, usize)>,
    /// The datatypes whose fields are refinable when their arguments are.
    refinable: HashSet<Id>,
    /// The datatypes whose fields are equality types when their arguments are.
    equality: HashSet<Id>,
    /// The type parameters of each datatype that its fields use in a refinement (C.1).
    refines: HashMap<Id, HashSet<Id>>,
}

impl Datas {
    /// Collects declarations.
    pub fn new(decls: &[DataDecl]) -> Datas {
        let mut out = Datas::default();
        for d in decls {
            for (i, c) in d.ctors.iter().flatten().enumerate() {
                out.ctors.insert(c.id.clone(), (d.id.clone(), i));
            }
            out.datas.insert(d.id.clone(), d.clone());
        }
        out.refinable = out.closed(Datas::refinable_in);
        out.equality = out.closed(|d, t, set| d.equality_in(t, set, true));
        out.refines = out.refining();
        out
    }

    /// The least sets that C.1 asks for: a parameter is in the set of its datatype if a field has it
    /// in a type that is refined, in the type of a variable that a predicate mentions, or in an
    /// argument that another datatype refines.
    fn refining(&self) -> HashMap<Id, HashSet<Id>> {
        let mut sets: HashMap<Id, HashSet<Id>> = HashMap::new();
        loop {
            let mut grown = false;
            for d in self.datas.values() {
                let mut found = HashSet::new();
                for t in d.ctors.iter().flatten().flat_map(|c| &c.fields) {
                    self.refined_vars(t, &sets, &mut Vec::new(), &mut found);
                }
                let set = sets.entry(d.id.clone()).or_default();
                for a in found {
                    grown |= set.insert(a);
                }
            }
            if !grown {
                return sets;
            }
        }
    }

    /// Adds to `out` the type variables of `t` that must be refinable. `bound` has the parameters of
    /// the function types around `t`.
    fn refined_vars<'t>(
        &self,
        t: &'t Type,
        sets: &HashMap<Id, HashSet<Id>>,
        bound: &mut Vec<(&'t Id, &'t Type)>,
        out: &mut HashSet<Id>,
    ) {
        match t {
            Type::Base(_) | Type::Var(_) | Type::Cap(_) => {}
            Type::Pair(a, b) => {
                self.refined_vars(a, sets, bound, out);
                self.refined_vars(b, sets, bound, out);
            }
            Type::RefCell(t) => self.refined_vars(t, sets, bound, out),
            Type::Hnd { arg, ret, .. } | Type::Cont { arg, ret, .. } => {
                self.refined_vars(arg, sets, bound, out);
                self.refined_vars(ret, sets, bound, out);
            }
            Type::Fun { params, ret, .. } => {
                let depth = bound.len();
                for p in params {
                    self.refined_vars(&p.ty, sets, bound, out);
                    bound.extend(p.name.as_ref().map(|x| (x, &p.ty)));
                }
                self.refined_vars(ret, sets, bound, out);
                bound.truncate(depth);
            }
            Type::Data(d, args) => {
                let params = self.datas.get(d).map(|d| &d.params[..]).unwrap_or_default();
                for (a, t) in params.iter().zip(args) {
                    if sets.get(d).is_some_and(|s| s.contains(a)) {
                        type_vars(t, out);
                    }
                    self.refined_vars(t, sets, bound, out);
                }
            }
            Type::Refined { base, .. } => {
                self.refined_vars(base, sets, bound, out);
                type_vars(base, out);
                for y in t.free_vars() {
                    if let Some((_, t)) = bound.iter().rev().find(|(z, _)| **z == y) {
                        type_vars(t, out);
                    }
                }
            }
        }
    }

    /// True if the datatype `d` asks for a refinable type as its argument number `i` (C.1).
    pub fn refines(&self, d: &Id, i: usize) -> bool {
        let param = self.datas.get(d).and_then(|d| d.params.get(i));
        param.is_some_and(|a| self.refines.get(d).is_some_and(|s| s.contains(a)))
    }

    /// The largest set of datatypes, none of them affine, all of whose fields have the property when
    /// the datatypes of the set and the type parameters have it. An abstract type has no constructors
    /// that would say what its values are made of, so it is not in the set.
    fn closed(&self, holds: impl Fn(&Datas, &Type, &HashSet<Id>) -> bool) -> HashSet<Id> {
        let first = self.datas.values().filter(|d| !d.affine);
        let first = first.filter(|d| d.ctors.is_some());
        let mut set: HashSet<Id> = first.map(|d| d.id.clone()).collect();
        loop {
            let fields = |d: &Id| {
                let ctors = self.datas.get(d).and_then(|d| d.ctors.as_ref());
                ctors.into_iter().flatten().flat_map(|c| &c.fields)
            };
            let fails = |d: &&Id| !fields(d).all(|t| holds(self, t, &set));
            let out: Vec<Id> = set.iter().filter(fails).cloned().collect();
            if out.is_empty() {
                return set;
            }
            out.iter().for_each(|d| {
                set.remove(d);
            });
        }
    }

    /// The datatype named `d`.
    pub fn get(&self, d: &Id) -> Option<&DataDecl> {
        self.datas.get(d)
    }

    /// The constructor named `c`, with its datatype.
    pub fn ctor(&self, c: &Id) -> Option<(&DataDecl, &CtorDecl)> {
        let (d, i) = self.ctors.get(c)?;
        let d = self.datas.get(d)?;
        Some((d, d.ctors.as_ref()?.get(*i)?))
    }

    /// `m fits t` (2.2): `m` is not above the ceiling of `t`, and is 0 only if the ceiling is w.
    pub fn fits(&self, m: Mult, t: &Type) -> bool {
        let ceil = self.ceil(t);
        m.leq(ceil) && (m != Mult::Zero || ceil == Mult::Many)
    }

    /// The usage ceiling of a type (Definition 2.2).
    pub fn ceil(&self, t: &Type) -> Mult {
        let mut t = t;
        loop {
            match t {
                Type::Pair(a, b) => {
                    if self.ceil(a) == Mult::One {
                        return Mult::One;
                    }
                    t = b;
                }
                Type::Data(d, _) if self.datas.get(d).is_some_and(|d| d.affine) => {
                    return Mult::One;
                }
                Type::Cont {
                    kappa: Kappa::One, ..
                } => return Mult::One,
                _ => return Mult::Many,
            }
        }
    }

    /// True for the types whose values hold a resource: those of ceiling 1, continuations aside. Not
    /// to resume a continuation is a way to use it, as a handler of an exception does (W-310).
    pub fn resource(&self, t: &Type) -> bool {
        match t {
            Type::Pair(a, b) => self.resource(a) || self.resource(b),
            Type::Cont { .. } => false,
            t => self.ceil(t) == Mult::One,
        }
    }

    /// True for the types that can be refined (Definition 4.1).
    pub fn refinable(&self, t: &Type) -> bool {
        self.refinable_in(t, &self.refinable)
    }

    fn refinable_in(&self, t: &Type, set: &HashSet<Id>) -> bool {
        match t {
            Type::Base(_) | Type::Var(_) => true,
            Type::Pair(a, b) => self.refinable_in(a, set) && self.refinable_in(b, set),
            Type::Data(d, args) => {
                set.contains(d) && args.iter().all(|t| self.refinable_in(t, set))
            }
            Type::Refined { base, .. } => self.refinable_in(base, set),
            _ => false,
        }
    }

    /// True for the types at which `=` is defined (P.2). A refinement compares as its base type.
    pub fn equality(&self, t: &Type) -> bool {
        self.equality_in(t, &self.equality, false)
    }

    fn equality_in(&self, t: &Type, set: &HashSet<Id>, vars: bool) -> bool {
        match t {
            Type::Base(_) => true,
            Type::Var(_) => vars,
            Type::Pair(a, b) => self.equality_in(a, set, vars) && self.equality_in(b, set, vars),
            Type::Data(d, args) => {
                set.contains(d) && args.iter().all(|t| self.equality_in(t, set, vars))
            }
            Type::Refined { base, .. } => self.equality_in(base, set, vars),
            _ => false,
        }
    }
}

/// Adds the type variables of `t` to `out`.
fn type_vars(t: &Type, out: &mut HashSet<Id>) {
    match t {
        Type::Base(_) | Type::Cap(_) => {}
        Type::Var(a) => {
            out.insert(a.clone());
        }
        Type::Pair(a, b) => {
            type_vars(a, out);
            type_vars(b, out);
        }
        Type::Data(_, args) => args.iter().for_each(|t| type_vars(t, out)),
        Type::Refined { base: t, .. } | Type::RefCell(t) => type_vars(t, out),
        Type::Fun { params, ret, .. } => {
            params.iter().for_each(|p| type_vars(&p.ty, out));
            type_vars(ret, out);
        }
        Type::Hnd { arg, ret, .. } | Type::Cont { arg, ret, .. } => {
            type_vars(arg, out);
            type_vars(ret, out);
        }
    }
}

/// The environment of a program: its declarations and the signature of every definition.
#[derive(Clone, Debug, Default)]
pub struct Env {
    /// The datatypes and abstract types.
    pub datas: Datas,
    effects: HashMap<Id, EffectDecl>,
    /// The native effects, each with a primitive that performs it.
    native: HashMap<Id, Id>,
    permissions: HashSet<Id>,
    prims: HashMap<Id, Scheme>,
    defs: HashMap<Id, Scheme>,
    total: HashSet<Id>,
}

impl Env {
    /// The environment of `p`.
    pub fn new(p: &Program) -> Env {
        let prim = |q: &verai_core::PrimDecl| {
            let s = Scheme::new(&q.ty_params, &q.row_params, &q.params, &q.ret, &q.row);
            (q.id.clone(), s)
        };
        let def = |d: &verai_core::Def| {
            let s = Scheme::new(&d.ty_params, &d.row_params, &d.params, &d.ret, &d.row);
            (d.id.clone(), s)
        };
        let total = p.defs.iter().filter(|d| d.total);
        let effects = p.effects.iter().map(|e| (e.label.clone(), e.clone()));
        let labels = |q: &verai_core::PrimDecl| {
            let id = q.id.clone();
            q.row
                .labels
                .clone()
                .into_iter()
                .map(move |l| (l, id.clone()))
        };
        Env {
            datas: Datas::new(&p.datas),
            native: p.prims.iter().flat_map(labels).collect(),
            effects: effects.collect(),
            permissions: p.permissions.iter().cloned().collect(),
            prims: p.prims.iter().map(prim).collect(),
            defs: p.defs.iter().map(def).collect(),
            total: total.map(|d| d.id.clone()).collect(),
        }
    }

    /// The scheme of the definition `g`.
    pub fn def(&self, g: &Id) -> Option<&Scheme> {
        self.defs.get(g)
    }

    /// True for a definition declared `total`. That it ends is checked from stage 3 on (4.4).
    pub fn is_total(&self, g: &Id) -> bool {
        self.total.contains(g)
    }

    /// The scheme of the primitive `p`.
    pub fn prim(&self, p: &Id) -> Option<&Scheme> {
        self.prims.get(p)
    }

    /// The effect with the label `l`.
    pub fn effect(&self, l: &Id) -> Option<&EffectDecl> {
        self.effects.get(l)
    }

    /// A primitive that performs the effect `l` by itself, if `l` is native (C.1): it has no handler.
    pub fn native(&self, l: &Id) -> Option<&Id> {
        self.native.get(l)
    }

    /// The operation `op` of the effect `l`.
    pub fn op(&self, l: &Id, op: &Id) -> Option<&OpDecl> {
        self.effects.get(l)?.ops.iter().find(|o| o.id == *op)
    }

    /// True if there is a permission `p`.
    pub fn permission(&self, p: &Id) -> bool {
        self.permissions.contains(p)
    }

    /// True for the labels that a row can have: a declared effect, `IO` or `ST`.
    pub fn is_label(&self, l: &Id) -> bool {
        is_primitive(l) || self.effects.contains_key(l)
    }

    /// True if the effect `l` is declared `multishot`.
    pub fn is_multishot(&self, l: &Id) -> bool {
        self.effects.get(l).is_some_and(|e| e.multishot)
    }
}

/// True for the primitive labels, `IO` and `ST` (2.7).
pub fn is_primitive(l: &Id) -> bool {
    matches!(l.as_str(), "IO" | "ST")
}

/// The usage ceiling of a type (Definition 2.2).
pub fn ceil(env: &Env, t: &Type) -> Mult {
    env.datas.ceil(t)
}
