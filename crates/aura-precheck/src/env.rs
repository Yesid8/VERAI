//! The declarations of a program: what each name is, and its type.
//!
//! The prelude of VERAI (P.1) and the source names of AURA's (B.2, `prelude/prelude.aura`) are read as
//! programs and declared first, so a program that repeats one of their names gets E-203.

use crate::types::{Row, Subst, Type};
use aura_syntax::ast::*;
use aura_syntax::{Diag, parse};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;
use verai_syntax::ast::{BaseTy, NoExt, RowKind, TParam, TParamKind, TyKind};
use verai_syntax::{Code, FileId, Span, print_program_with};

/// The text of AURA's prelude: the names of B.2 that source may use, and the machine of 4.5.
pub const PRELUDE: &str = include_str!("../../../prelude/prelude.aura");

/// The prelude of VERAI, which the front end of VERAI reads too.
const CORE_PRELUDE: &str = include_str!("../../../prelude/prelude.verai");

/// The surface spelling of the ten effect labels, with the names of B.1 (2.1).
pub const LABELS: [(&str, &str); 10] = [
    ("SigRead", "sig.read"),
    ("SigWrite", "sig.write"),
    ("FsmRead", "fsm.read"),
    ("FsmSend", "fsm.send"),
    ("Dom", "dom"),
    ("Clock", "clock"),
    ("Fetch", "fetch"),
    ("Storage", "storage"),
    ("Navigate", "navigate"),
    ("Telemetry", "telemetry"),
];

/// The effects that source reaches only through its own syntax (3.2): the four reactive ones, and
/// Telemetry.
pub const REACTIVE: [&str; 5] = ["SigRead", "SigWrite", "FsmRead", "FsmSend", "Telemetry"];

/// The names of B.2 that only the elaborator uses (D39): types and constructors, then primitives.
pub const ELABORATOR_ONLY: [&str; 51] = [
    "Signal",
    "Machine",
    "FsmDef",
    "Held",
    "Payload",
    "AttrVal",
    "Handler",
    "VNode",
    "TVal",
    "TelemetryRecord",
    "TInt",
    "TStr",
    "TBool",
    "TNone",
    "HNone",
    "HSub",
    "HTrap",
    "HNav",
    "HBoth",
    "PUnit",
    "PStr",
    "PBool",
    "AStr",
    "AInt",
    "ABool",
    "ARef",
    "Element",
    "Text",
    "Keyed",
    "Instance",
    "Extern",
    "SigRead",
    "SigWrite",
    "FsmRead",
    "FsmSend",
    "Telemetry",
    "sigNew",
    "sigDerive",
    "sigGlobal",
    "sigGlobalDerive",
    "sigRead",
    "sigWrite",
    "fsmNew",
    "fsmState",
    "fsmCtx",
    "fsmSend",
    "fsmOnEnter",
    "compInstance",
    "compLifecycle",
    "nodeRef",
    "degraded",
];

/// The surface spelling of the label of an effect.
pub fn label(effect: &str) -> &str {
    LABELS
        .iter()
        .find(|(core, _)| *core == effect)
        .map_or(effect, |(_, surface)| surface)
}

/// The handler row H (2.1): the ten labels.
pub fn handler_row() -> Row {
    Row {
        labels: LABELS.iter().map(|(_, s)| (*s).to_string()).collect(),
        ..Row::default()
    }
}

/// A datatype or an abstract type.
#[derive(Clone, Debug)]
pub struct Data {
    /// Its type parameters.
    pub params: Vec<String>,
    /// Its constructors and their fields; `None` for an abstract type.
    pub ctors: Option<Vec<(String, Vec<Type>)>>,
    /// Declared `affine`.
    pub affine: bool,
}

/// An effect.
#[derive(Clone, Debug)]
pub struct Effect {
    /// The argument and the result of each operation.
    pub ops: BTreeMap<String, (Type, Type)>,
}

/// A definition or a primitive.
#[derive(Clone, Debug)]
pub struct Def<'a> {
    /// Its type and row parameters.
    pub tparams: Vec<&'a TParam>,
    /// Its parameters; a definition without any takes a `Unit`.
    pub params: Vec<Type>,
    /// Its result.
    pub ret: Type,
    /// Its row.
    pub row: Row,
    /// It may be called where evaluation has to end (4.4 of VERAI): `total def`, or a pure primitive.
    pub total: bool,
    /// Its declaration, unless it is a primitive.
    pub decl: Option<&'a verai_syntax::ast::DefDecl<Aura>>,
}

/// What may be done with a signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// A plain signal: read, written and bound to a prop of either mode.
    Plain,
    /// A derived signal: read only.
    Derived,
    /// A prop of mode `read`.
    ReadProp,
    /// A prop of mode `write`.
    WriteProp,
}

/// A signal, a derived signal or a signal prop.
#[derive(Clone, Debug)]
pub struct Signal {
    /// The type of its content.
    pub ty: Type,
    /// What may be done with it.
    pub mode: Mode,
    /// Where it is declared.
    pub span: Span,
}

/// How a machine is declared.
#[derive(Clone, Copy, Debug)]
pub enum MachineDecl<'a> {
    /// With states.
    Base(&'a FsmDecl),
    /// With `||`.
    Composite(&'a ComposeDecl),
}

/// A machine.
#[derive(Clone, Debug)]
pub struct Machine<'a> {
    /// Its declaration.
    pub decl: MachineDecl<'a>,
    /// Its events, with the type of their payload.
    pub events: BTreeMap<String, Option<Type>>,
    /// The fields of its context.
    pub context: Vec<(String, Type)>,
}

/// A prop of a component.
#[derive(Clone, Debug)]
pub struct PropInfo {
    /// Its name.
    pub name: String,
    /// Its type; for an optional prop, that of its value when it is given.
    pub ty: Type,
    /// `x? : t`.
    pub optional: bool,
    /// The mode of a signal prop; `None` for an ordinary one.
    pub signal: Option<Mode>,
}

/// A component.
#[derive(Clone, Debug)]
pub struct Signature<'a> {
    /// Its props.
    pub props: Vec<PropInfo>,
    /// Its declaration, unless it is extern.
    pub decl: Option<&'a Component>,
}

/// The declarations of a program, the preludes included.
#[derive(Clone, Debug, Default)]
pub struct Env<'a> {
    aliases: BTreeMap<String, (&'a [Name], &'a Ty)>,
    /// Datatypes and abstract types.
    pub data: BTreeMap<String, Data>,
    /// The datatype of each constructor.
    pub ctors: BTreeMap<String, String>,
    /// Effects, by their core name.
    pub effects: BTreeMap<String, Effect>,
    /// Permissions.
    pub permissions: BTreeSet<String>,
    /// Definitions and primitives.
    pub defs: BTreeMap<String, Def<'a>>,
    /// Signals of module scope.
    pub signals: BTreeMap<String, Signal>,
    /// Machines.
    pub machines: BTreeMap<String, Machine<'a>>,
    /// Components.
    pub components: BTreeMap<String, Signature<'a>>,
    /// The names of [`ELABORATOR_ONLY`] that the program uses, with where (UI-408).
    pub forbidden: Vec<(String, Span)>,
    first: BTreeMap<(Space, String), Span>,
}

/// The kinds of names that may repeat each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Space {
    Type,
    Ctor,
    Effect,
    Permission,
    Value,
    Machine,
    Component,
}

/// The parsed preludes. They are part of the compiler, and the tests check that they parse.
fn preludes() -> &'static [Program] {
    static ALL: OnceLock<Vec<Program>> = OnceLock::new();
    ALL.get_or_init(|| {
        [CORE_PRELUDE, PRELUDE]
            .iter()
            .filter_map(|text| parse(FileId(u32::MAX), text).ok())
            .collect()
    })
}

impl<'a> Env<'a> {
    /// The declarations of `program`, and what is wrong with them.
    pub fn new(program: &'a Program) -> (Env<'a>, Vec<Diag>) {
        let mut env = Env::default();
        let mut diags = Vec::new();
        for p in preludes() {
            env.declare(p, &mut diags);
        }
        // Nothing of the preludes is reported: the tests check them.
        diags.clear();
        env.forbidden.clear();
        env.declare(program, &mut diags);
        (env, diags)
    }

    /// True if the program has a declaration of its own called `name`, whatever its kind.
    pub fn declares(&self, name: &str) -> bool {
        self.data.contains_key(name)
            || self.aliases.contains_key(name)
            || self.ctors.contains_key(name)
            || self.defs.contains_key(name)
            || self.effects.contains_key(name)
    }

    fn claim(&mut self, space: Space, n: &Name, what: &str, diags: &mut Vec<Diag>) -> bool {
        let key = (space, n.text.clone());
        let Some(&first) = self.first.get(&key) else {
            self.first.insert(key, n.span);
            return true;
        };
        let d = Diag::new(
            Code::E203,
            n.span,
            format!("the {what} `{}` is declared twice", n.text),
        );
        diags.push(if first.file() == FileId(u32::MAX) {
            d.with_note(None, "the prelude declares this name (B.2)")
        } else {
            d.with_note(Some(first), "declared here first")
        });
        false
    }

    fn declare(&mut self, program: &'a Program, diags: &mut Vec<Diag>) {
        // The names first, because declarations may use each other in any order.
        let mut kept = Vec::new();
        for d in &program.decls {
            let ok = match &d.kind {
                DeclKind::Type(t) => {
                    let ok = self.claim(Space::Type, &t.name, "type", diags);
                    if ok {
                        self.data.insert(
                            t.name.text.clone(),
                            Data {
                                params: t.params.iter().map(|p| p.text.clone()).collect(),
                                ctors: None,
                                affine: t.affine,
                            },
                        );
                        for c in t.ctors.iter().flatten() {
                            if self.claim(Space::Ctor, &c.name, "constructor", diags) {
                                self.ctors.insert(c.name.text.clone(), t.name.text.clone());
                            }
                        }
                    }
                    ok
                }
                DeclKind::Alias(a) => {
                    let ok = self.claim(Space::Type, &a.name, "type", diags);
                    if ok {
                        self.aliases
                            .insert(a.name.text.clone(), (a.params.as_slice(), &a.ty));
                    }
                    ok
                }
                DeclKind::Effect(e) => {
                    let ok = self.claim(Space::Effect, &e.name, "effect", diags);
                    if ok {
                        self.effects.insert(
                            e.name.text.clone(),
                            Effect {
                                ops: BTreeMap::new(),
                            },
                        );
                    }
                    ok
                }
                DeclKind::Permission(n) => {
                    let ok = self.claim(Space::Permission, n, "permission", diags);
                    if ok {
                        self.permissions.insert(n.text.clone());
                    }
                    ok
                }
                DeclKind::Def(d) => self.claim(Space::Value, &d.name, "definition", diags),
                DeclKind::Primitive(p) => self.claim(Space::Value, &p.name, "primitive", diags),
                DeclKind::Ext(x) => match x {
                    AuraDecl::Signal(s) | AuraDecl::Derive(s) => {
                        self.claim(Space::Value, &s.name, "signal", diags)
                    }
                    AuraDecl::Fsm(f) => self.claim(Space::Machine, &f.name, "machine", diags),
                    AuraDecl::Compose(c) => self.claim(Space::Machine, &c.name, "machine", diags),
                    AuraDecl::Component(c) => {
                        self.claim(Space::Component, &c.name, "component", diags)
                    }
                    AuraDecl::Extern(c) => {
                        self.claim(Space::Component, &c.name, "component", diags)
                    }
                    AuraDecl::Theme(_) | AuraDecl::Breakpoints(_) | AuraDecl::Telemetry(_) => false,
                },
            };
            if ok {
                kept.push(d);
            }
        }
        for d in kept {
            self.define(d, diags);
        }
        self.composites(program, diags);
    }

    /// The types of a declaration whose name is known.
    fn define(&mut self, d: &'a Decl, diags: &mut Vec<Diag>) {
        match &d.kind {
            DeclKind::Type(t) => {
                let ps: BTreeSet<&str> = t.params.iter().map(|p| p.text.as_str()).collect();
                let ctors = t.ctors.as_ref().map(|all| {
                    all.iter()
                        .map(|c| {
                            let fields = c.fields.iter().map(|f| self.ty(f, &ps, diags)).collect();
                            (c.name.text.clone(), fields)
                        })
                        .collect()
                });
                if let Some(data) = self.data.get_mut(&t.name.text) {
                    data.ctors = ctors;
                }
            }
            DeclKind::Alias(a) => {
                // Read for its errors; each use reads it again.
                let ps: BTreeSet<&str> = a.params.iter().map(|p| p.text.as_str()).collect();
                self.ty(&a.ty, &ps, diags);
            }
            DeclKind::Effect(e) => {
                let mut ops = BTreeMap::new();
                for op in &e.ops {
                    let none = BTreeSet::new();
                    let sig = (
                        self.ty(&op.arg, &none, diags),
                        self.ty(&op.ret, &none, diags),
                    );
                    if ops.insert(op.name.text.clone(), sig).is_some() {
                        diags.push(Diag::new(
                            Code::E203,
                            op.name.span,
                            format!("the operation `{}` is declared twice", op.name.text),
                        ));
                    }
                }
                if let Some(x) = self.effects.get_mut(&e.name.text) {
                    x.ops = ops;
                }
            }
            DeclKind::Def(f) => {
                let sig = (f.tparams.as_slice(), f.params.as_slice(), &f.ret, &f.row);
                let mut def = self.signature(sig, f.total, diags);
                def.decl = Some(f);
                self.defs.insert(f.name.text.clone(), def);
            }
            DeclKind::Primitive(p) => {
                let sig = (p.tparams.as_slice(), p.params.as_slice(), &p.ret, &p.row);
                let def = self.signature(sig, p.row.is_none(), diags);
                self.defs.insert(p.name.text.clone(), def);
            }
            DeclKind::Permission(_) => {}
            DeclKind::Ext(x) => match x {
                AuraDecl::Signal(s) | AuraDecl::Derive(s) => {
                    let ty = self.ty(&s.ty, &BTreeSet::new(), diags);
                    let mode = if matches!(x, AuraDecl::Signal(_)) {
                        Mode::Plain
                    } else {
                        Mode::Derived
                    };
                    let span = s.name.span;
                    self.signals
                        .insert(s.name.text.clone(), Signal { ty, mode, span });
                }
                AuraDecl::Fsm(f) => {
                    let machine = self.machine(f, diags);
                    self.machines.insert(f.name.text.clone(), machine);
                }
                AuraDecl::Component(c) => {
                    let props = self.props(&c.props, diags);
                    let decl = Some(&**c);
                    self.components
                        .insert(c.name.text.clone(), Signature { props, decl });
                }
                AuraDecl::Extern(c) => {
                    let props = self.props(&c.props, diags);
                    self.components
                        .insert(c.name.text.clone(), Signature { props, decl: None });
                }
                AuraDecl::Compose(_)
                | AuraDecl::Theme(_)
                | AuraDecl::Breakpoints(_)
                | AuraDecl::Telemetry(_) => {}
            },
        }
    }

    fn signature(
        &mut self,
        (tparams, params, ret, row): (
            &'a [TParam],
            &'a [verai_syntax::ast::Param<Aura>],
            &'a Ty,
            &'a Option<verai_syntax::ast::Row>,
        ),
        total: bool,
        diags: &mut Vec<Diag>,
    ) -> Def<'a> {
        let names: BTreeSet<&str> = tparams.iter().map(|t| t.name.text.as_str()).collect();
        let mut types: Vec<Type> = params
            .iter()
            .map(|p| self.ty(&p.ty, &names, diags))
            .collect();
        if types.is_empty() {
            types.push(Type::Unit);
        }
        Def {
            tparams: tparams.iter().collect(),
            params: types,
            ret: self.ty(ret, &names, diags),
            row: row
                .as_ref()
                .map_or_else(Row::default, |r| self.row(r, &names, diags)),
            total,
            decl: None,
        }
    }

    fn props(&mut self, props: &'a [Prop], diags: &mut Vec<Diag>) -> Vec<PropInfo> {
        let none = BTreeSet::new();
        props
            .iter()
            .map(|p| {
                let (ty, optional, signal) = match &p.kind {
                    PropKind::Value { ty, optional, .. } => (ty, *optional, None),
                    PropKind::Signal { ty, write: true } => (ty, false, Some(Mode::WriteProp)),
                    PropKind::Signal { ty, write: false } => (ty, false, Some(Mode::ReadProp)),
                };
                PropInfo {
                    name: p.name.text.clone(),
                    ty: self.ty(ty, &none, diags),
                    optional,
                    signal,
                }
            })
            .collect()
    }

    fn machine(&mut self, f: &'a FsmDecl, diags: &mut Vec<Diag>) -> Machine<'a> {
        let none = BTreeSet::new();
        for (i, s) in f.states.iter().enumerate() {
            if let Some(first) = f.states[..i].iter().find(|x| x.text == s.text) {
                diags.push(twice("state", s, first));
            }
        }
        let mut events = BTreeMap::new();
        for (i, e) in f.events.iter().enumerate() {
            if let Some(first) = f.events[..i].iter().find(|x| x.name.text == e.name.text) {
                diags.push(twice("event", &e.name, &first.name));
            }
            let payload = e.payload.as_ref().map(|t| self.ty(t, &none, diags));
            events.insert(e.name.text.clone(), payload);
        }
        let fields = f.context.as_deref().unwrap_or_default();
        let mut context = Vec::new();
        for (i, c) in fields.iter().enumerate() {
            if let Some(first) = fields[..i].iter().find(|x| x.name.text == c.name.text) {
                diags.push(twice("context field", &c.name, &first.name));
            }
            context.push((c.name.text.clone(), self.ty(&c.ty, &none, diags)));
        }
        Machine {
            decl: MachineDecl::Base(f),
            events,
            context,
        }
    }

    /// The composites, each after the two machines it is made of.
    fn composites(&mut self, program: &'a Program, diags: &mut Vec<Diag>) {
        let mut todo: Vec<&'a ComposeDecl> = program
            .decls
            .iter()
            .filter_map(|d| match &d.kind {
                DeclKind::Ext(AuraDecl::Compose(c))
                    if self.first.get(&(Space::Machine, c.name.text.clone()))
                        == Some(&c.name.span) =>
                {
                    Some(c)
                }
                _ => None,
            })
            .collect();
        loop {
            let before = todo.len();
            todo.retain(|c| {
                let (Some(a), Some(b)) = (
                    self.machines.get(&c.left.text),
                    self.machines.get(&c.right.text),
                ) else {
                    return true;
                };
                let mut events = a.events.clone();
                for (n, t) in &b.events {
                    events.entry(n.clone()).or_insert_with(|| t.clone());
                }
                let machine = Machine {
                    decl: MachineDecl::Composite(c),
                    events,
                    context: [a.context.clone(), b.context.clone()].concat(),
                };
                self.machines.insert(c.name.text.clone(), machine);
                false
            });
            if todo.len() == before {
                break;
            }
        }
        for c in todo {
            for part in [&c.left, &c.right] {
                if self.machines.contains_key(&part.text) {
                    continue;
                }
                let declared = self
                    .first
                    .contains_key(&(Space::Machine, part.text.clone()));
                let msg = if declared {
                    format!("the machine `{}` is made of itself", c.name.text)
                } else {
                    format!("no machine is called `{}`", part.text)
                };
                diags.push(Diag::new(Code::E202, part.span, msg));
            }
        }
    }

    /// A type as written, with the names in `params` as type or row parameters.
    pub fn ty(&mut self, t: &Ty, params: &BTreeSet<&str>, diags: &mut Vec<Diag>) -> Type {
        self.ty_at(t, params, diags, 0)
    }

    fn ty_at(&mut self, t: &Ty, ps: &BTreeSet<&str>, diags: &mut Vec<Diag>, depth: usize) -> Type {
        match &t.kind {
            TyKind::Base(b) => match b {
                BaseTy::Int => Type::Int,
                BaseTy::Bool => Type::Bool,
                BaseTy::Str => Type::Str,
                BaseTy::Unit => Type::Unit,
            },
            TyKind::Paren(t) => self.ty_at(t, ps, diags, depth),
            TyKind::Tuple(ts) => {
                let mut all: Vec<Type> =
                    ts.iter().map(|t| self.ty_at(t, ps, diags, depth)).collect();
                let last = all.pop().unwrap_or(Type::Unit);
                all.into_iter()
                    .rev()
                    .fold(last, |rest, t| Type::Pair(t.into(), rest.into()))
            }
            TyKind::Record(fields) => {
                let mut out: Vec<(String, Type)> = Vec::new();
                for f in fields {
                    if out.iter().any(|(n, _)| *n == f.name.text) {
                        diags.push(Diag::new(
                            Code::E204,
                            f.name.span,
                            format!("the field `{}` is declared twice", f.name.text),
                        ));
                    }
                    out.push((f.name.text.clone(), self.ty_at(&f.ty, ps, diags, depth)));
                }
                Type::Record(out)
            }
            TyKind::Refine { base, .. } => {
                let base = self.ty_at(base, ps, diags, depth);
                Type::Refined(base.into(), text(t))
            }
            TyKind::Var(n) => {
                if ps.contains(n.text.as_str()) {
                    return Type::Param(n.text.clone());
                }
                diags.push(Diag::new(
                    Code::E202,
                    n.span,
                    format!("no type parameter is called `{}`", n.text),
                ));
                Type::Unknown
            }
            TyKind::Cap(n) => {
                if !self.permissions.contains(&n.text) {
                    diags.push(Diag::new(
                        Code::E202,
                        n.span,
                        format!("no permission is called `{}`", n.text),
                    ));
                }
                Type::Cap(n.text.clone())
            }
            TyKind::Fun {
                params, ret, row, ..
            } => {
                let mut args: Vec<Type> = params
                    .iter()
                    .map(|p| self.ty_at(&p.ty, ps, diags, depth))
                    .collect();
                if args.is_empty() {
                    args.push(Type::Unit);
                }
                self.fun(args, ret, row.as_deref(), ps, diags, depth)
            }
            TyKind::Arrow { arg, ret, row, .. } => {
                let arg = self.ty_at(arg, ps, diags, depth);
                self.fun(vec![arg], ret, row.as_deref(), ps, diags, depth)
            }
            TyKind::Named { name, args } => {
                let args: Vec<Type> = args
                    .iter()
                    .map(|a| self.ty_at(a, ps, diags, depth))
                    .collect();
                self.named(name, args, diags, depth)
            }
            TyKind::Ref(t) => {
                self.ty_at(t, ps, diags, depth);
                Type::Core
            }
            TyKind::Hnd { effect, .. } => {
                if REACTIVE.contains(&effect.text.as_str()) {
                    self.forbidden.push((effect.text.clone(), effect.span));
                }
                Type::Core
            }
            TyKind::Cont { .. } => Type::Core,
            TyKind::Ext(x) => {
                let x: &NoExt = x;
                match *x {}
            }
        }
    }

    fn fun(
        &mut self,
        args: Vec<Type>,
        ret: &Ty,
        row: Option<&verai_syntax::ast::Row>,
        ps: &BTreeSet<&str>,
        diags: &mut Vec<Diag>,
        depth: usize,
    ) -> Type {
        let ret = self.ty_at(ret, ps, diags, depth);
        let row = row.map_or_else(Row::default, |r| self.row(r, ps, diags));
        Type::Fun(args, ret.into(), row)
    }

    fn named(&mut self, n: &Name, args: Vec<Type>, diags: &mut Vec<Diag>, depth: usize) -> Type {
        let arity = |expected: usize, diags: &mut Vec<Diag>| {
            if expected == args.len() {
                return true;
            }
            diags.push(Diag::new(
                Code::E204,
                n.span,
                format!(
                    "`{}` takes {expected} type argument{}, and has {}",
                    n.text,
                    if expected == 1 { "" } else { "s" },
                    args.len()
                ),
            ));
            false
        };
        if let Some((params, body)) = self.aliases.get(&n.text).copied() {
            if !arity(params.len(), diags) {
                return Type::Unknown;
            }
            if depth > 64 {
                diags.push(Diag::new(
                    Code::E202,
                    n.span,
                    format!("the alias `{}` is defined by itself", n.text),
                ));
                return Type::Unknown;
            }
            let names: BTreeSet<&str> = params.iter().map(|p| p.text.as_str()).collect();
            // The errors of the alias are reported at its declaration.
            let mut inside = Vec::new();
            let forbidden = self.forbidden.len();
            let body = self.ty_at(body, &names, &mut inside, depth + 1);
            self.forbidden.truncate(forbidden);
            if depth > 0 {
                diags.append(&mut inside);
            } else if let Some(d) = inside
                .into_iter()
                .find(|d| d.msg().ends_with("is defined by itself"))
            {
                diags.push(d);
            }
            let subst = Subst {
                types: params.iter().map(|p| p.text.clone()).zip(args).collect(),
                ..Subst::default()
            };
            return subst.apply(&body);
        }
        if let Some(d) = self.data.get(&n.text) {
            if !arity(d.params.len(), diags) {
                return Type::Unknown;
            }
            return Type::Data(n.text.clone(), args);
        }
        if ELABORATOR_ONLY.contains(&n.text.as_str()) {
            self.forbidden.push((n.text.clone(), n.span));
            return Type::Unknown;
        }
        let known = self.data.keys().chain(self.aliases.keys());
        diags.push(unknown(Code::E202, "type", n, known.map(String::as_str)));
        Type::Unknown
    }

    /// A row as written.
    pub fn row(
        &mut self,
        r: &verai_syntax::ast::Row,
        ps: &BTreeSet<&str>,
        diags: &mut Vec<Diag>,
    ) -> Row {
        let mut out = Row::default();
        let (labels, tail) = match &r.kind {
            RowKind::Labels { labels, tail } => (labels.as_slice(), tail.as_ref()),
            RowKind::Var(n) => (&[][..], Some(n)),
        };
        for l in labels {
            let surface = LABELS.iter().any(|(_, s)| *s == l.text);
            if REACTIVE.contains(&l.text.as_str()) {
                // The core name of one of these is for the elaborator (B.2).
                self.forbidden.push((l.text.clone(), l.span));
                out.labels.insert(label(&l.text).to_string());
            } else if surface || self.effects.contains_key(&l.text) || is_core_label(&l.text) {
                out.labels.insert(label(&l.text).to_string());
            } else {
                let known = LABELS.iter().map(|(_, s)| *s);
                diags.push(unknown(Code::E202, "effect", l, known));
            }
        }
        if let Some(t) = tail {
            if ps.contains(t.text.as_str()) {
                out.params.insert(t.text.clone());
            } else {
                diags.push(Diag::new(
                    Code::E202,
                    t.span,
                    format!("no row parameter is called `{}`", t.text),
                ));
            }
        }
        out
    }

    /// The arguments that make a type out of a datatype's fields.
    pub fn fields(&self, ctor: &str, args: &[Type]) -> Vec<Type> {
        let Some(data) = self.ctors.get(ctor).and_then(|d| self.data.get(d)) else {
            return Vec::new();
        };
        let subst = Subst {
            types: data
                .params
                .iter()
                .cloned()
                .zip(args.iter().cloned())
                .collect(),
            ..Subst::default()
        };
        data.ctors
            .iter()
            .flatten()
            .find(|(n, _)| n == ctor)
            .map(|(_, fs)| fs.iter().map(|f| subst.apply(f)).collect())
            .unwrap_or_default()
    }

    /// The constructors of a type with those of their parts, for a match.
    pub fn ctors_of(&self, t: &Type) -> Option<Vec<(String, Vec<Type>)>> {
        match t {
            Type::Bool => Some(vec![("true".into(), vec![]), ("false".into(), vec![])]),
            Type::Unit => Some(vec![("()".into(), vec![])]),
            Type::Pair(a, b) => Some(vec![(",".into(), vec![(**a).clone(), (**b).clone()])]),
            Type::Refined(b, _) => self.ctors_of(b),
            Type::Data(n, args) => {
                let ctors = self.data.get(n)?.ctors.as_ref()?;
                Some(
                    ctors
                        .iter()
                        .map(|(c, _)| (c.clone(), self.fields(c, args)))
                        .collect(),
                )
            }
            _ => None,
        }
    }

    /// True if `test` holds of `t` or of a type inside it, at any depth: in a pair, a record, an
    /// argument or a field of a datatype. A function is not entered.
    pub fn contains(&self, t: &Type, test: &dyn Fn(&Type) -> bool) -> bool {
        let mut todo = vec![t.clone()];
        let mut seen: Vec<Type> = Vec::new();
        while let Some(t) = todo.pop() {
            if test(&t) {
                return true;
            }
            match &t {
                Type::Pair(a, b) => todo.extend([(**a).clone(), (**b).clone()]),
                Type::Record(fs) => todo.extend(fs.iter().map(|(_, t)| t.clone())),
                Type::Refined(b, _) => todo.push((**b).clone()),
                Type::Data(_, args) => {
                    // A datatype that grows its own argument would go on for ever.
                    if seen.contains(&t) || seen.len() > 256 {
                        continue;
                    }
                    seen.push(t.clone());
                    todo.extend(args.iter().cloned());
                    let ctors = self.ctors_of(&t).unwrap_or_default();
                    todo.extend(ctors.into_iter().flat_map(|(_, fs)| fs));
                }
                _ => {}
            }
        }
        false
    }

    /// True for a type whose values `=` can compare (P.2 of VERAI).
    pub fn has_equality(&self, t: &Type) -> bool {
        !self.contains(t, &|t| match t {
            Type::Fun(..) | Type::Cap(_) | Type::Core | Type::Param(_) => true,
            Type::Data(n, _) => self
                .data
                .get(n)
                .is_none_or(|d| d.affine || d.ctors.is_none()),
            _ => false,
        })
    }
}

/// The labels of VERAI's own primitives.
fn is_core_label(l: &str) -> bool {
    l == "IO" || l == "ST"
}

fn text(t: &Ty) -> String {
    // The printer has no entry point for a type alone; an alias carries it.
    let d = Decl {
        kind: DeclKind::Alias(verai_syntax::ast::AliasDecl {
            name: Name {
                text: "T".into(),
                span: t.span,
            },
            params: Vec::new(),
            ty: t.clone(),
        }),
        span: t.span,
    };
    print_program_with(&Program { decls: vec![d] }, &aura_syntax::parser::Front)
}

fn twice(what: &str, second: &Name, first: &Name) -> Diag {
    Diag::new(
        Code::E203,
        second.span,
        format!("the {what} `{}` is declared twice", second.text),
    )
    .with_note(Some(first.span), "declared here first")
}

/// The diagnostic for a name that nothing declares, with the known name nearest to it.
pub fn unknown<'n>(
    code: impl Into<aura_syntax::Code>,
    what: &str,
    n: &Name,
    known: impl Iterator<Item = &'n str>,
) -> Diag {
    let d = Diag::new(code, n.span, format!("no {what} is called `{}`", n.text));
    let near = known
        .map(|k| (distance(k, &n.text), k))
        .filter(|(d, k)| *d <= 1 + k.len() / 4)
        .min();
    match near {
        Some((_, k)) => d.with_note(None, format!("is it `{k}`?")),
        None => d,
    }
}

/// The number of letters to insert, delete or change to make one word of the other, without regard to
/// case.
fn distance(a: &str, b: &str) -> usize {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let change = diagonal + usize::from(x != *y);
            diagonal = row[j + 1];
            row[j + 1] = change.min(row[j] + 1).min(diagonal + 1);
        }
    }
    row[b.len()]
}

/// True for a row parameter.
pub fn is_row(t: &TParam) -> bool {
    t.kind != TParamKind::Type
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preludes_parse_and_have_no_errors() {
        assert_eq!(preludes().len(), 2);
        let mut env = Env::default();
        let mut diags = Vec::new();
        for p in preludes() {
            env.declare(p, &mut diags);
        }
        // `Clock` is a permission of VERAI and an effect of AURA: two kinds of name.
        assert!(diags.is_empty(), "{}", diags[0]);
        assert!(env.machines.contains_key("Resource"));
        // The row of the handler that Fetch.subscribe takes is H, written with the core names.
        let subscribe = &env.effects["Fetch"].ops["subscribe"].0;
        let handler = |t: &Type| matches!(t, Type::Fun(_, _, row) if *row == handler_row());
        assert!(env.contains(subscribe, &handler));
    }

    #[test]
    fn a_near_name_is_suggested() {
        assert_eq!(distance("restoreFocus", "restorefocus"), 0);
        assert_eq!(distance("List", "Lits"), 2);
        assert_eq!(distance("", "ab"), 2);
    }
}
