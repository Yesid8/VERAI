//! verai-elab: from the surface syntax to the core (A.7).
//!
//! It resolves names, removes the sugar, gives a name to every operand, compiles nested patterns, and
//! infers the types that this needs: those of records, the arguments of polymorphic names, and the
//! types that the core has to be told. It reports the errors of names, types and effects that it
//! finds, but it has no authority: the checker of verai-types checks the core again (H.4). The use of
//! resources is counted only there.
//!
//! Every binder of a definition gets a name of its own in the core, so nothing in a core term is
//! ever shadowed: the name of the source when it is free, and otherwise that name with `$2`,
//! `$3`, .... The binders that A-normalisation adds are `$1`, `$2`, ....
//!
//! [`program`] is the way in: it parses and elaborates the prelude and the files, in one namespace
//! (H.1).

#![deny(missing_docs)]

mod expr;
mod finish;
mod infer;
mod matching;
mod scope;
mod types;

use infer::{Solver, has_unknown, plain, plain_param, show};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use verai_core as core;
use verai_core::{
    Atom, CtorDecl, DataDecl, Def, EffectDecl, Id, Lit, OpDecl, PrimDecl, Row, RowKind, Subst,
    Term, Type,
};
use verai_syntax::ast::{self, DeclKind, Name, TParamKind};
use verai_syntax::{Code, Diag, FileId, Group, Program, Span, on_stack, parse_source};
pub use verai_types::STACK_SIZE;
use verai_types::rows::{leq, not_permitted};
use verai_types::{Checked, Datas, Scheme, check_program, main_signature};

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

/// A program that the core checker accepts.
#[derive(Clone, Debug)]
pub struct Accepted {
    /// The core program.
    pub program: core::Program,
    /// What the checker found. Its digest is the one that the machine asks for (F-09).
    pub checked: Checked,
    /// The warnings of the elaborator and of the checker.
    pub warnings: Vec<Diag>,
}

/// Elaborates a program and checks its core, in mode NoRefinements (H.4, P.5).
///
/// The elaborator reports the errors of names, types and effects. If the checker finds one that the
/// elaborator did not, the elaborator is wrong: E-903. The checker alone reports holes (E-106), a
/// missing `main` (E-209), an instantiation whose type is not well-formed (E-206, E-501) and the errors
/// in the use of variables.
pub fn check(host_prelude: &str, files: &[&str]) -> Result<Accepted, Vec<Problem>> {
    let Elaborated {
        program,
        mut warnings,
    } = self::program(host_prelude, files)?;
    match check_program(&program) {
        Ok(checked) => {
            warnings.extend(checked.warnings.iter().cloned());
            warnings.sort_by_key(Diag::span);
            Ok(Accepted {
                program,
                checked,
                warnings,
            })
        }
        Err(ds) => Err(ds.into_iter().map(|d| Problem::Diag(own(d))).collect()),
    }
}

/// `d`, if the core checker is the one that reports it, and E-903 otherwise.
fn own(d: Diag) -> Diag {
    match (d.code(), d.code().group()) {
        (Code::E106 | Code::E206 | Code::E209 | Code::E501, _) | (_, Group::Usage) => d,
        _ => Diag::new(
            Code::E903,
            d.span(),
            format!("the elaborator accepted this program, and the checker says: {d}"),
        ),
    }
}

/// Elaborates parsed programs, in one namespace. Only those of `prelude` may declare primitives and
/// abstract types (A.2).
pub fn elaborate(prelude: &[Program], user: &[Program]) -> Result<Elaborated, Vec<Problem>> {
    on_stack(STACK_SIZE, || Elab::new().run(prelude, user))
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
enum Global {
    Def,
    Prim,
}

/// The types of a constructor. Here and in the signatures, record types keep their fields.
#[derive(Clone)]
struct Fields {
    data: Id,
    params: Vec<Id>,
    fields: Vec<Type>,
}

impl Fields {
    /// The types of the fields of a value of the type `t`.
    fn types(&self, t: &Type) -> Vec<Type> {
        let mut s = Subst::new();
        if let Type::Data(_, args) = t.unrefined() {
            let args = self.params.iter().zip(args);
            args.for_each(|(a, t)| s.ty_var(a, t.clone()));
        }
        self.fields.iter().map(|t| s.ty(t)).collect()
    }
}

/// A definition whose signature is elaborated and whose body is not.
struct Pending<'a> {
    decl: &'a ast::DefDecl,
    def: Def,
    /// The state after the signature.
    state: Local,
}

/// What belongs to one declaration.
#[derive(Clone, Default)]
struct Local {
    scope: scope::Scope,
    /// How many binders have been made from each source name.
    used: HashMap<String, usize>,
    /// The type variables in scope, what each stands for (itself, or an argument of an alias) and the
    /// size of that.
    ty_vars: HashMap<String, (Type, usize)>,
    row_vars: HashSet<String>,
    /// The type of every variable of the declaration, in scope or not, and when it was declared.
    types: HashMap<Id, (usize, Type)>,
    order: usize,
}

/// How many nodes one type may have, written with its aliases expanded or inferred. An alias of pairs
/// of another doubles at each step, and so does `id(id)(id)`, so a short program can stand for a type of
/// any size.
const MAX_TYPE_NODES: usize = 300_000;

/// How many parts a tuple or record may have. Its type is as deep as it is long.
const MAX_PARTS: usize = 25_000;

struct Elab<'a> {
    datas: HashMap<String, Data>,
    ctors: HashMap<String, Ctor>,
    aliases: HashMap<String, &'a ast::AliasDecl>,
    effects: HashMap<String, &'a ast::EffectDecl>,
    /// The labels in the rows of the primitives, each with one of these (C.1).
    native: HashMap<String, &'a str>,
    permissions: HashSet<String>,
    globals: HashMap<String, Global>,
    /// The scheme of each definition and primitive.
    sigs: HashMap<String, Scheme>,
    /// The types of each constructor.
    fields: HashMap<String, Fields>,
    /// The types of each operation of each effect.
    ops: HashMap<(String, String), (Type, Type)>,
    /// The datatypes, once all are known.
    info: Datas,
    /// The refined types written so far, with their places, for E-206.
    refined: Vec<(Type, Span)>,
    /// The arguments of datatypes written so far, with their number and place, for E-206.
    applied: Vec<(Id, usize, Type, Span)>,
    /// The types of the variables that the predicates written so far mention, for E-501.
    mentioned: Vec<(Type, String, Span)>,
    /// The variables bound inside the type being read, with their types.
    binders: Vec<(Id, Type)>,
    problems: Vec<Problem>,
    warnings: Vec<Diag>,

    /// Of the declaration being elaborated.
    local: Local,
    fresh: usize,
    /// What is unknown in the body being elaborated.
    solver: Solver,
    /// The row expected where the elaboration is; `None` where any will do.
    allowed: Option<Row>,
    /// The rows performed in the expression being elaborated and in those around it.
    performed: Vec<Vec<Row>>,
    /// The rows that could not be compared yet: performed, expected, and where.
    waiting: Vec<(Row, Row, Span)>,
    /// The rows of the handlers whose clauses hold what is being elaborated, the innermost last. What a
    /// function value in a clause performs counts for them too: most are called there, and the row of
    /// one that is not may be larger than it needs.
    clause_rows: Vec<Row>,
    /// The types compared with `=`, and where.
    compared: Vec<(Type, Span)>,
    /// The types of the results of `e1` in `e1; e2`, and where (W-310).
    dropped: Vec<(Type, Span)>,
    /// The types that were not known at a `let` without a multiplicity, by the address of what it
    /// binds. The term is kept here: if it was dropped, another one could take its address.
    unsettled: HashMap<usize, (Arc<Term>, Type)>,
    /// The variable whose type is being read, while a refinement may repeat its name.
    refining: Option<String>,
    /// The aliases being expanded, and where each is used.
    expanding: Vec<(String, Span)>,
    /// The variables of the places that use them, which their bodies do not see.
    hidden: Vec<scope::Scope>,
    /// The alias being expanded is the one that is declared.
    declaring_alias: bool,
    ty_nodes: usize,
    /// Some type was too large, which is reported once: no other is expanded.
    too_large: bool,
}

impl std::ops::Deref for Elab<'_> {
    type Target = Local;

    fn deref(&self) -> &Local {
        &self.local
    }
}

impl std::ops::DerefMut for Elab<'_> {
    fn deref_mut(&mut self) -> &mut Local {
        &mut self.local
    }
}

impl<'a> Elab<'a> {
    fn new() -> Elab<'a> {
        Elab {
            datas: HashMap::new(),
            ctors: HashMap::new(),
            aliases: HashMap::new(),
            effects: HashMap::new(),
            native: HashMap::new(),
            permissions: HashSet::new(),
            globals: HashMap::new(),
            sigs: HashMap::new(),
            fields: HashMap::new(),
            ops: HashMap::new(),
            info: Datas::default(),
            refined: Vec::new(),
            applied: Vec::new(),
            mentioned: Vec::new(),
            binders: Vec::new(),
            problems: Vec::new(),
            warnings: Vec::new(),
            local: Local::default(),
            fresh: 0,
            solver: Solver::new(HashSet::new(), &[]),
            allowed: None,
            performed: Vec::new(),
            waiting: Vec::new(),
            clause_rows: Vec::new(),
            compared: Vec::new(),
            dropped: Vec::new(),
            unsettled: HashMap::new(),
            refining: None,
            expanding: Vec::new(),
            hidden: Vec::new(),
            declaring_alias: false,
            ty_nodes: 0,
            too_large: false,
        }
    }

    fn error(&mut self, code: Code, span: Span, msg: impl Into<String>) {
        self.problems
            .push(Problem::Diag(Diag::new(code, span, msg)));
    }

    fn not_yet(&mut self, span: Span, msg: impl Into<String>) {
        let msg = msg.into();
        self.problems.push(Problem::NotYet { span, msg });
    }

    /// False, with a report, if a tuple or record at `span` has too many parts.
    fn parts_fit(&mut self, n: usize, span: Span) -> bool {
        if n > MAX_PARTS {
            self.not_yet(span, "this tuple or record has too many parts");
        }
        n <= MAX_PARTS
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
        let mut pending = Vec::new();
        decls().for_each(|d| pending.extend(self.decl(d, &mut out)));
        self.info = Datas::new(&out.datas);
        // Whether there has to be a `main` is not known here.
        if let Some(main) = pending.iter().find(|p| p.def.id.as_str() == "main")
            // A type that was reported is not wrong again.
            && !main.def.params.iter().any(|p| has_unknown(&p.ty))
            && !has_unknown(&main.def.ret)
            && let Err(d) = main_signature(&main.def, &out.effects)
        {
            self.problems.push(Problem::Diag(d));
        }
        for p in pending {
            let def = self.body(p);
            out.defs.push(def);
        }
        for (t, at) in std::mem::take(&mut self.refined) {
            if !self.info.refinable(&plain(&t)) {
                let msg = format!("the type `{}` cannot be refined", show(&t));
                self.error(Code::E206, at, msg);
            }
        }
        for (d, i, t, at) in std::mem::take(&mut self.applied) {
            if self.info.refines(&d, i) && !self.info.refinable(&plain(&t)) {
                let msg = format!(
                    "the type `{}` cannot be refined, and `{d}` refines its argument",
                    show(&t)
                );
                self.error(Code::E206, at, msg);
            }
        }
        for (t, x, at) in std::mem::take(&mut self.mentioned) {
            if !self.info.refinable(&plain(&t)) {
                let msg = format!(
                    "the predicate uses `{x}`, whose type `{}` cannot be refined",
                    show(&t)
                );
                self.error(Code::E501, at, msg);
            }
        }
        if self.problems.is_empty() {
            Ok(Elaborated {
                program: out,
                warnings: self.warnings,
            })
        } else {
            self.problems.sort_by_key(Problem::span);
            // What an alias stands for is read at each use, with its faults.
            self.problems.dedup();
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
            DeclKind::Primitive(p) => {
                self.collect_global(&p.name, Global::Prim);
                if let Some(ast::RowKind::Labels { labels, .. }) = p.row.as_ref().map(|r| &r.kind) {
                    let native = labels
                        .iter()
                        .map(|l| (l.text.clone(), p.name.text.as_str()));
                    self.native.extend(native);
                }
            }
            DeclKind::Def(f) => self.collect_global(&f.name, Global::Def),
            DeclKind::Ext(x) => match *x {},
        }
    }

    fn collect_global(&mut self, n: &Name, g: Global) {
        if self.globals.contains_key(&n.text) {
            return self.duplicate("definition", n);
        }
        self.globals.insert(n.text.clone(), g);
    }

    // ---- binders ---------------------------------------------------------------------------------

    fn start_declaration(&mut self) {
        self.local = Local::default();
        self.fresh = 0;
    }

    /// A name of the core for a binder written `name`, different from every other one of this
    /// definition and from the top-level names.
    fn unique(&mut self, name: &str) -> Id {
        let n = self.local.used.entry(name.to_string()).or_insert(0);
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
        self.scope.push(name, id.clone());
        id
    }

    fn lookup(&self, name: &str) -> Option<&Id> {
        self.scope.get(name)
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

    /// Elaborates a declaration. The body of a definition waits until every signature is known.
    fn decl(&mut self, d: &'a ast::Decl, out: &mut core::Program) -> Option<Pending<'a>> {
        self.start_declaration();
        match &d.kind {
            DeclKind::Type(t) => {
                let params: Vec<Id> = t.params.iter().map(|p| self.ty_param(p)).collect();
                let ctor = |c: &'a ast::Ctor| {
                    let fields: Vec<Type> = c.fields.iter().map(|f| self.ty(f)).collect();
                    let what = format!(
                        "a field of `{}`, which is not declared `affine`,",
                        t.name.text
                    );
                    for (ty, f) in fields.iter().zip(&c.fields).filter(|_| !t.affine) {
                        self.unrestricted(ty, &what, f.span);
                    }
                    let decl = CtorDecl {
                        id: Id::new(&c.name.text),
                        fields: fields.iter().map(plain).collect(),
                    };
                    let (data, params) = (Id::new(&t.name.text), params.clone());
                    let info = Fields {
                        data,
                        params,
                        fields,
                    };
                    self.fields.entry(c.name.text.clone()).or_insert(info);
                    decl
                };
                let ctors = t.ctors.as_ref().map(|cs| cs.iter().map(ctor).collect());
                out.datas.push(DataDecl {
                    id: Id::new(&t.name.text),
                    affine: t.affine,
                    params,
                    ctors,
                });
            }
            DeclKind::Alias(a) => {
                // Checked here even if nothing uses it; it has no core declaration.
                a.params.iter().for_each(|p| {
                    self.ty_param(p);
                });
                self.expanding.push((a.name.text.clone(), a.name.span));
                self.declaring_alias = true;
                self.ty(&a.ty);
                self.declaring_alias = false;
                self.expanding.clear();
            }
            DeclKind::Effect(e) => {
                let op = |op: &'a ast::OpSig| {
                    let (arg, ret) = (self.ty(&op.arg), self.ty(&op.ret));
                    let decl = OpDecl {
                        id: Id::new(&op.name.text),
                        arg: plain(&arg),
                        ret: plain(&ret),
                    };
                    let key = (e.name.text.clone(), op.name.text.clone());
                    self.ops.entry(key).or_insert((arg, ret));
                    decl
                };
                out.effects.push(EffectDecl {
                    label: Id::new(&e.name.text),
                    multishot: e.multishot,
                    host: d.span.file() == HOST_FILE,
                    ops: e.ops.iter().map(op).collect(),
                });
            }
            DeclKind::Permission(p) => out.permissions.push(Id::new(&p.text)),
            DeclKind::Primitive(p) => {
                let (ty_params, row_params) = self.tparams(&p.tparams);
                let params = self.params(&p.params);
                let (ret, row) = (self.ty(&p.ret), self.opt_row(p.row.as_ref()));
                let scheme = Scheme::new(&ty_params, &row_params, &params, &ret, &row);
                self.sigs.entry(p.name.text.clone()).or_insert(scheme);
                out.prims.push(PrimDecl {
                    id: Id::new(&p.name.text),
                    ty_params,
                    row_params,
                    params: params.iter().map(plain_param).collect(),
                    ret: plain(&ret),
                    row,
                });
            }
            DeclKind::Def(f) => {
                let (ty_params, row_params) = self.tparams(&f.tparams);
                let params = self.params(&f.params);
                let (ret, row) = (self.ty(&f.ret), self.opt_row(f.row.as_ref()));
                let scheme = Scheme::new(&ty_params, &row_params, &params, &ret, &row);
                self.sigs.entry(f.name.text.clone()).or_insert(scheme);
                let unit = Term::atom(Atom::Lit(Lit::Unit), f.body.span);
                let def = Def {
                    id: Id::new(&f.name.text),
                    span: f.name.span,
                    total: f.total,
                    ty_params,
                    row_params,
                    params,
                    ret,
                    row,
                    decreases: f.decreases.as_ref().map(|t| self.pterm(t)),
                    body: Arc::new(unit),
                };
                let state = std::mem::take(&mut self.local);
                return Some(Pending {
                    decl: f,
                    def,
                    state,
                });
            }
            DeclKind::Ext(x) => match *x {},
        }
        None
    }

    /// Elaborates the body of a definition.
    fn body(&mut self, p: Pending<'a>) -> Def {
        let Pending { decl, def, state } = p;
        self.local = state;
        self.fresh = 0;
        let multishot = self.effects.values().filter(|e| e.multishot);
        let multishot = multishot.map(|e| Id::new(&e.name.text)).collect();
        self.solver = Solver::new(multishot, &def.row_params);
        let problems = self.problems.len();
        let row = Some(def.row.clone());
        let ((body, _), _) = self.collect_rows(row, |s| s.tail(&decl.body, Some(&def.ret)));
        // What is unknown in a wrong program is not another error of it.
        for d in self.solver.leftovers() {
            if self.problems.len() == problems {
                self.problems.push(Problem::Diag(d));
            }
        }
        for (r, eps, at) in std::mem::take(&mut self.waiting) {
            let (r, eps) = (self.solver.rows.apply(&r), self.solver.rows.apply(&eps));
            if let Err(what) = leq(&r, &eps) {
                let d = not_permitted(&what, &eps, at);
                self.error(d.code(), at, d.msg());
            }
        }
        self.check_comparisons();
        for (t, at) in std::mem::take(&mut self.dropped) {
            let t = plain(&self.solver.apply(&t));
            if self.info.resource(&t) {
                let msg = format!(
                    "the result is never consumed: a value of the type `{}` can be used once, and it is \
                     dropped here; write `let _ =` if that is what you want",
                    show(&t)
                );
                self.warnings.push(Diag::new(Code::W310, at, msg));
            }
        }
        let body = if self.problems.len() == problems {
            self.finish(&def.params, &body)
        } else {
            body
        };
        self.unsettled.clear();
        // What was found later can make the type of an earlier expression larger.
        if self.solver.was_huge() && !self.too_large {
            self.too_large = true;
            let msg = "a type found in this definition is too large";
            self.not_yet(def.span, msg);
        }
        Def {
            params: def.params.iter().map(plain_param).collect(),
            ret: plain(&def.ret),
            body,
            ..def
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
