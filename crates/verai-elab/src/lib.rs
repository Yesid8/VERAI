//! verai-elab: from the surface syntax to the core (A.7), without the steps that need types.
//!
//! Stage 1 does these steps of A.7: resolution of names, desugaring, A-normalisation and the
//! compilation of nested patterns, with their diagnostics. Three things wait for stage 2, because
//! they are directed by types: records (a [`Problem::NotYet`]), the instantiation of polymorphic
//! names (dropped here, since types and rows are erased at run time) and the multiplicity of a
//! `let` that writes none (left absent in the core).
//!
//! Every binder of a definition gets a name of its own in the core, so nothing in a core term is
//! ever shadowed: the name of the source when it is free, and otherwise that name with `$2`,
//! `$3`, .... The binders that A-normalisation adds are `$1`, `$2`, ....
//!
//! [`program`] is the way in: it parses and elaborates the prelude and the files, in one namespace
//! (H.1).

#![deny(missing_docs)]

mod expr;
mod matching;
mod types;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use verai_core as core;
use verai_core::{CtorDecl, DataDecl, Def, EffectDecl, Id, OpDecl, PrimDecl, RowKind, Type};
use verai_syntax::ast::{self, DeclKind, Name, TParamKind};
use verai_syntax::{Code, Diag, FileId, Program, Span, on_deep_stack, parse_source};

/// The prelude of P.1, which every program starts with.
pub const PRELUDE: &str = include_str!("../../../prelude/prelude.verai");

/// The file number of the prelude.
pub const PRELUDE_FILE: FileId = FileId(0);
/// The file number of the declarations that a host adds to the prelude (H.5).
pub const HOST_FILE: FileId = FileId(1);
/// The file number of the first file of the program; the others follow it.
pub const FIRST_FILE: FileId = FileId(2);

/// Why a program was not elaborated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// An error of the program, with its code of F.5.
    Diag(Diag),
    /// The program may be right, but this version of VERAI cannot elaborate it.
    NotYet {
        /// The construct.
        span: Span,
        /// What is missing.
        msg: String,
    },
}

impl Problem {
    /// Where the problem is.
    pub fn span(&self) -> Span {
        match self {
            Problem::Diag(d) => d.span(),
            Problem::NotYet { span, .. } => *span,
        }
    }
}

/// An elaborated program.
#[derive(Clone, Debug)]
pub struct Elaborated {
    /// The core program.
    pub program: core::Program,
    /// The warnings.
    pub warnings: Vec<Diag>,
}

/// Parses and elaborates the prelude, the declarations that a host adds to it, and `files`, in one
/// namespace. The files are numbered from [`FIRST_FILE`] on, in the order given.
pub fn program(host_prelude: &str, files: &[&str]) -> Result<Elaborated, Vec<Problem>> {
    let mut problems = Vec::new();
    let mut parse = |file, src| match parse_source(file, src) {
        Ok(p) => Some(p),
        Err(ds) => {
            problems.extend(ds.into_iter().map(Problem::Diag));
            None
        }
    };
    let prelude: Vec<Program> = [(PRELUDE_FILE, PRELUDE), (HOST_FILE, host_prelude)]
        .into_iter()
        .filter_map(|(f, src)| parse(f, src))
        .collect();
    let user: Vec<Program> = (FIRST_FILE.0..)
        .zip(files)
        .filter_map(|(n, src)| parse(FileId(n), src))
        .collect();
    if !problems.is_empty() {
        return Err(problems);
    }
    elaborate(&prelude, &user)
}

/// Elaborates parsed programs, in one namespace. Only those of `prelude` may declare primitives and
/// abstract types (A.2).
pub fn elaborate(prelude: &[Program], user: &[Program]) -> Result<Elaborated, Vec<Problem>> {
    on_deep_stack(|| Elab::default().run(prelude, user))
}

/// A datatype or abstract type, as patterns and types need it.
struct Data {
    arity: usize,
    affine: bool,
    /// Its constructors with their number of fields, in order; none for an abstract type.
    ctors: Vec<(Id, usize)>,
}

struct Ctor {
    id: Id,
    data: String,
    arity: usize,
}

/// What a top-level term name is.
#[derive(Clone, Copy)]
enum Global<'a> {
    Def,
    Prim(&'a ast::PrimDecl),
}

/// How many nodes the expansion of aliases may produce in one type. An alias of pairs of another
/// doubles at each step, so a short program can stand for a type of any size.
const MAX_TYPE_NODES: usize = 300_000;

#[derive(Default)]
struct Elab<'a> {
    datas: HashMap<String, Data>,
    ctors: HashMap<String, Ctor>,
    aliases: HashMap<String, &'a ast::AliasDecl>,
    effects: HashMap<String, &'a ast::EffectDecl>,
    permissions: HashSet<String>,
    globals: HashMap<String, Global<'a>>,
    problems: Vec<Problem>,
    warnings: Vec<Diag>,

    // Of the definition being elaborated:
    /// The variables in scope, innermost last: the name in the source and the name in the core.
    scope: Vec<(String, Id)>,
    /// How many binders have been made from each source name.
    used: HashMap<String, usize>,
    fresh: usize,
    /// The type variables in scope, what each stands for (itself, or an argument of an alias) and the
    /// size of that.
    ty_vars: HashMap<String, (Type, usize)>,
    row_vars: HashSet<String>,
    /// The aliases being expanded.
    expanding: Vec<String>,
    ty_nodes: usize,
    /// Some type was too large, which is reported once: no other is expanded.
    too_large: bool,
}

impl<'a> Elab<'a> {
    fn error(&mut self, code: Code, span: Span, msg: impl Into<String>) {
        self.problems
            .push(Problem::Diag(Diag::new(code, span, msg)));
    }

    fn not_yet(&mut self, span: Span, msg: impl Into<String>) {
        let msg = msg.into();
        self.problems.push(Problem::NotYet { span, msg });
    }

    fn run(
        mut self,
        prelude: &'a [Program],
        user: &'a [Program],
    ) -> Result<Elaborated, Vec<Problem>> {
        let decls = || prelude.iter().chain(user).flat_map(|p| &p.decls);
        decls().for_each(|d| self.collect(d));
        for d in user.iter().flat_map(|p| &p.decls) {
            match &d.kind {
                DeclKind::Primitive(p) => self.error(
                    Code::E103,
                    p.name.span,
                    "a primitive can be declared only in the prelude (A.2)",
                ),
                DeclKind::Type(t) if t.ctors.is_none() => self.error(
                    Code::E103,
                    t.name.span,
                    "a type without constructors can be declared only in the prelude (A.2)",
                ),
                _ => {}
            }
        }
        let mut out = core::Program::default();
        decls().for_each(|d| self.decl(d, &mut out));
        if self.problems.is_empty() {
            Ok(Elaborated {
                program: out,
                warnings: self.warnings,
            })
        } else {
            self.problems.sort_by_key(Problem::span);
            Err(self.problems)
        }
    }

    // ---- names of the program --------------------------------------------------------------------

    fn duplicate(&mut self, what: &str, n: &Name) {
        self.error(
            Code::E203,
            n.span,
            format!("{what} `{}` is declared twice", n.text),
        );
    }

    fn unbound(&mut self, n: &Name, what: &str) {
        let msg = format!("there is no {what} `{}`", n.text);
        self.error(Code::E202, n.span, msg);
    }

    fn is_type(&self, name: &str) -> bool {
        self.datas.contains_key(name) || self.aliases.contains_key(name)
    }

    fn collect(&mut self, d: &'a ast::Decl) {
        match &d.kind {
            DeclKind::Type(t) if self.is_type(&t.name.text) => self.duplicate("type", &t.name),
            DeclKind::Type(t) => {
                let mut ctors = Vec::new();
                for c in t.ctors.iter().flatten() {
                    if self.ctors.contains_key(&c.name.text) {
                        self.duplicate("constructor", &c.name);
                        continue;
                    }
                    let id = Id::new(&c.name.text);
                    let arity = c.fields.len();
                    ctors.push((id.clone(), arity));
                    let data = t.name.text.clone();
                    self.ctors
                        .insert(c.name.text.clone(), Ctor { id, data, arity });
                }
                let data = Data {
                    arity: t.params.len(),
                    affine: t.affine,
                    ctors,
                };
                self.datas.insert(t.name.text.clone(), data);
            }
            DeclKind::Alias(a) if self.is_type(&a.name.text) => self.duplicate("type", &a.name),
            DeclKind::Alias(a) => {
                self.aliases.insert(a.name.text.clone(), a);
            }
            DeclKind::Effect(e) => {
                let primitive = matches!(e.name.text.as_str(), "IO" | "ST");
                if primitive || self.effects.contains_key(&e.name.text) {
                    return self.duplicate("effect", &e.name);
                }
                let mut ops = HashSet::new();
                for op in &e.ops {
                    if !ops.insert(&op.name.text) {
                        self.duplicate("operation", &op.name);
                    }
                }
                self.effects.insert(e.name.text.clone(), e);
            }
            DeclKind::Permission(p) => {
                if !self.permissions.insert(p.text.clone()) {
                    self.duplicate("permission", p);
                }
            }
            DeclKind::Primitive(p) => self.collect_global(&p.name, Global::Prim(p)),
            DeclKind::Def(f) => self.collect_global(&f.name, Global::Def),
            DeclKind::Ext(x) => match *x {},
        }
    }

    fn collect_global(&mut self, n: &Name, g: Global<'a>) {
        if self.globals.contains_key(&n.text) {
            return self.duplicate("definition", n);
        }
        self.globals.insert(n.text.clone(), g);
    }

    // ---- binders ---------------------------------------------------------------------------------

    fn start_declaration(&mut self) {
        self.scope.clear();
        self.used.clear();
        self.fresh = 0;
        self.ty_vars.clear();
        self.row_vars.clear();
    }

    /// A name of the core for a binder written `name`, different from every other one of this
    /// definition and from the top-level names.
    fn unique(&mut self, name: &str) -> Id {
        let n = self.used.entry(name.to_string()).or_insert(0);
        *n += 1;
        if *n == 1 && self.globals.contains_key(name) {
            *n = 2;
        }
        if *n == 1 {
            Id::new(name)
        } else {
            Id::new(&format!("{name}${n}"))
        }
    }

    /// A name for a binder that the source does not write.
    fn fresh(&mut self) -> Id {
        self.fresh += 1;
        Id::new(&format!("${}", self.fresh))
    }

    fn bind(&mut self, name: &str) -> Id {
        let id = self.unique(name);
        self.scope.push((name.to_string(), id.clone()));
        id
    }

    fn lookup(&self, name: &str) -> Option<&Id> {
        let found = self.scope.iter().rev().find(|(n, _)| n == name);
        found.map(|(_, id)| id)
    }

    // ---- declarations ----------------------------------------------------------------------------

    fn ty_param(&mut self, n: &Name) -> Id {
        let id = Id::new(&n.text);
        let var = (Type::Var(id.clone()), 1);
        let old = self.ty_vars.insert(n.text.clone(), var);
        if old.is_some() {
            self.duplicate("type parameter", n);
        }
        id
    }

    fn decl(&mut self, d: &'a ast::Decl, out: &mut core::Program) {
        self.start_declaration();
        match &d.kind {
            DeclKind::Type(t) => {
                let params = t.params.iter().map(|p| self.ty_param(p)).collect();
                let ctor = |c: &'a ast::Ctor| CtorDecl {
                    id: Id::new(&c.name.text),
                    fields: c.fields.iter().map(|f| self.ty(f)).collect(),
                };
                out.datas.push(DataDecl {
                    id: Id::new(&t.name.text),
                    affine: t.affine,
                    params,
                    ctors: t.ctors.as_ref().map(|cs| cs.iter().map(ctor).collect()),
                });
            }
            DeclKind::Alias(a) => {
                // Checked here even if nothing uses it; it has no core declaration.
                a.params.iter().for_each(|p| {
                    self.ty_param(p);
                });
                self.expanding.push(a.name.text.clone());
                self.ty(&a.ty);
                self.expanding.clear();
            }
            DeclKind::Effect(e) => {
                let op = |op: &'a ast::OpSig| OpDecl {
                    id: Id::new(&op.name.text),
                    arg: self.ty(&op.arg),
                    ret: self.ty(&op.ret),
                };
                out.effects.push(EffectDecl {
                    label: Id::new(&e.name.text),
                    multishot: e.multishot,
                    ops: e.ops.iter().map(op).collect(),
                });
            }
            DeclKind::Permission(p) => out.permissions.push(Id::new(&p.text)),
            DeclKind::Primitive(p) => {
                let (ty_params, row_params) = self.tparams(&p.tparams);
                out.prims.push(PrimDecl {
                    id: Id::new(&p.name.text),
                    ty_params,
                    row_params,
                    params: self.params(&p.params),
                    ret: self.ty(&p.ret),
                    row: self.opt_row(p.row.as_ref()),
                });
            }
            DeclKind::Def(f) => {
                let (ty_params, row_params) = self.tparams(&f.tparams);
                out.defs.push(Def {
                    id: Id::new(&f.name.text),
                    span: f.name.span,
                    total: f.total,
                    ty_params,
                    row_params,
                    params: self.params(&f.params),
                    ret: self.ty(&f.ret),
                    row: self.opt_row(f.row.as_ref()),
                    decreases: f.decreases.as_ref().map(|t| self.pterm(t)),
                    body: Arc::new(self.expr(&f.body)),
                });
            }
            DeclKind::Ext(x) => match *x {},
        }
    }

    fn tparams(&mut self, ts: &'a [ast::TParam]) -> (Vec<Id>, Vec<(Id, RowKind)>) {
        let (mut tys, mut rows) = (Vec::new(), Vec::new());
        for t in ts {
            let kind = match t.kind {
                TParamKind::Type => {
                    tys.push(self.ty_param(&t.name));
                    continue;
                }
                TParamKind::Row => RowKind::OneShot,
                TParamKind::MultishotRow => RowKind::MultiShot,
            };
            if !self.row_vars.insert(t.name.text.clone()) {
                self.duplicate("row parameter", &t.name);
            }
            rows.push((Id::new(&t.name.text), kind));
        }
        (tys, rows)
    }
}
