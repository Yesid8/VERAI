//! The machine of Appendix B, with the instrumented semantics of B.4 always on.
//!
//! The rules substitute values for variables. This machine keeps the values in an environment
//! instead, which H.5 permits (DECISIONS.md D-018): a configuration is a term with the environment
//! that closes it, or a value, and a frame stack. Each step below names the rule that it is.

use crate::host::{Host, HostAction, PrimResult, Suspended};
use crate::kont::{Kont, Top};
use crate::memory;
use crate::prims::{self, Named};
use crate::value::{Env, Tags, Value};
use crate::world::World;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use verai_core::{Arm, Atom, CorePat, Id, Lit, Param, PrimOp, Program, Term, TermKind, Type};
use verai_syntax::ast::DeclKind;
use verai_syntax::{Code, Diag, FileId, Span, parse_source};

/// The rules of B.3 and B.4, in the order of the document. `veraic doc-check` compares them (D23).
pub const RULES: [&str; 20] = [
    "let-push",
    "let-val",
    "let-pop",
    "app",
    "app-def",
    "inst",
    "prim",
    "prim-trap",
    "if-true",
    "if-false",
    "match",
    "handle-push",
    "return",
    "op",
    "resume",
    "new",
    "get",
    "put",
    "unfold",
    "con-affine",
];

/// How many bytes a run may keep, more or less, unless [`Machine::limit`] says otherwise.
pub const DEFAULT_LIMIT: usize = 1 << 30;

/// Why a step was not taken.
#[derive(Debug)]
pub(crate) enum Halt {
    /// No rule applies (B.6).
    Stuck(String),
    /// The run needs more memory than the interpreter gives it.
    Exhausted(String),
    /// A trap (B.6).
    Trap(Code, String),
}

fn stuck<T>(msg: impl Into<String>) -> Result<T, Halt> {
    Err(Halt::Stuck(msg.into()))
}

/// How a run ended.
#[derive(Debug)]
pub enum Outcome {
    /// With a value: a final configuration.
    Done(Value),
    /// With a trap (B.6): the diagnostic has its code and the expression that raised it.
    Trap(Diag),
    /// No rule applied (B.6). It has no code of F.5: no accepted program gets here, and one that was
    /// not checked is not an error of the compiler.
    Stuck {
        /// The expression.
        span: Span,
        /// Why no rule applies to it.
        msg: String,
    },
    /// The run needed more memory than its limit.
    Exhausted {
        /// The expression that was being evaluated.
        span: Span,
        /// What to look for.
        msg: String,
    },
    /// The host parked the run (H.5). [`Machine::resume`] goes on with it.
    Parked(Suspended),
}

/// The store: the content of each location.
#[derive(Debug, Default)]
pub struct Store(Vec<Value>);

impl Store {
    fn size(&self) -> usize {
        self.0.capacity() * size_of::<Value>()
    }

    /// A new location that holds `v`.
    pub fn new_location(&mut self, v: Value) -> Value {
        self.0.push(v);
        Value::Loc(self.0.len() - 1)
    }

    /// What `loc` holds. `None` if it is not a location of this store.
    pub fn get(&self, loc: &Value) -> Option<&Value> {
        match loc {
            Value::Loc(n) => self.0.get(*n),
            _ => None,
        }
    }

    /// Makes `loc` hold `v`. False if it is not a location of this store.
    #[must_use]
    pub fn put(&mut self, loc: &Value, v: Value) -> bool {
        let Value::Loc(n) = loc else { return false };
        match self.0.get_mut(*n) {
            Some(slot) => {
                *slot = v;
                true
            }
            None => false,
        }
    }
}

/// A definition as a call needs it.
struct Def {
    params: Vec<Param>,
    body: Arc<Term>,
}

/// What the machine does next: evaluate a term in an environment, or give a value to the innermost
/// frame.
enum Control {
    Eval(Arc<Term>, Env),
    Return(Value),
}

/// A machine for one program.
pub struct Machine<'a> {
    defs: HashMap<Id, Rc<Def>>,
    /// The constructors of the affine datatypes.
    affine: HashSet<Id>,
    multishot: HashSet<Id>,
    /// The effects that the host handles.
    host_effects: HashSet<String>,
    entry: Result<Vec<Value>, Diag>,
    store: Store,
    tags: Tags,
    host: &'a mut dyn Host,
    world: &'a mut dyn World,
    limit: usize,
}

impl<'a> Machine<'a> {
    /// A machine that runs `program`, whose digest was `checked` when it was accepted. If it is not
    /// that any more, something changed the program in between, which is E-903 (F-09).
    pub fn new(
        program: &Program,
        checked: u64,
        host: &'a mut dyn Host,
        world: &'a mut dyn World,
    ) -> Result<Machine<'a>, Diag> {
        if program.digest() != checked {
            let start = Span::point(FileId(0), 0);
            let msg = "the program to run is not the one that was checked";
            return Err(Diag::new(Code::E903, start, msg));
        }
        // The effects that the extension declares are those that the host handles (H.5).
        let extension = parse_source(FileId(1), host.prelude_extension());
        let extension = extension.map_err(|ds| {
            let start = Span::point(FileId(1), 0);
            let first = ds.into_iter().next();
            first.unwrap_or_else(|| Diag::new(Code::E903, start, "the host's prelude is wrong"))
        })?;
        let mut host_effects = HashSet::new();
        for d in &extension.decls {
            if let DeclKind::Effect(e) = &d.kind {
                host_effects.insert(e.name.text.clone());
            }
        }
        let defs = program.defs.iter().map(|d| {
            let params = d.params.clone();
            let body = d.body.clone();
            (d.id.clone(), Rc::new(Def { params, body }))
        });
        let affine = program.datas.iter().filter(|d| d.affine);
        let ctors = affine.flat_map(|d| d.ctors.iter().flatten());
        let multishot = program.effects.iter().filter(|e| e.multishot);
        Ok(Machine {
            defs: defs.collect(),
            affine: ctors.map(|c| c.id.clone()).collect(),
            multishot: multishot.map(|e| e.label.clone()).collect(),
            entry: entry(program, &host_effects),
            host_effects,
            store: Store::default(),
            tags: Tags::default(),
            host,
            world,
            limit: DEFAULT_LIMIT,
        })
    }

    /// Sets how many bytes the run may keep, more or less.
    pub fn limit(&mut self, bytes: usize) {
        self.limit = bytes;
    }

    /// The store.
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// Runs `main` with a capability for each of its parameters (B.3). An error is E-209: the
    /// program has no `main` that can be run.
    pub fn main(&mut self) -> Result<Outcome, Diag> {
        let args = self.entry.clone()?;
        Ok(self.call("main", args))
    }

    /// Calls the definition `def`.
    pub fn call(&mut self, def: &str, args: Vec<Value>) -> Outcome {
        let span = Span::point(FileId(0), 0);
        match self.enter(&Value::Global(Id::new(def)), args) {
            Ok(c) => self.run(c, Kont::default(), span),
            Err(h) => halted(h, span),
        }
    }

    /// Runs a core term built by hand, without any check (H.5). It exists so that the traps have
    /// tests, and `veraic run` cannot reach it.
    pub fn run_term_for_tests(&mut self, t: Arc<Term>) -> Outcome {
        let span = t.span;
        self.run(Control::Eval(t, Env::default()), Kont::default(), span)
    }

    /// Goes on with a run that the host parked, with `v` as the result of its operation. A run can
    /// go on at most once (H.5); a second time is the trap E-902.
    pub fn resume(&mut self, s: Suspended, v: Value) -> Outcome {
        if !self.tags.consume(&s.tag) {
            let msg = "a run that the host suspended is resumed twice";
            return Outcome::Trap(Diag::new(Code::E902, s.span, msg));
        }
        self.run(Control::Return(v), s.kont, s.span)
    }

    fn run(&mut self, mut control: Control, mut kont: Kont, mut span: Span) -> Outcome {
        loop {
            if memory::live().saturating_add(self.store.size()) > self.limit {
                let msg = "the program needs too much memory; look for a recursion that does not \
                           end, or that is too deep";
                return halted(Halt::Exhausted(msg.into()), span);
            }
            let next = match control {
                Control::Eval(t, env) => {
                    span = t.span;
                    // Only (op) with a handler of the host leaves the loop from inside a step.
                    if let TermKind::Do { effect, op, arg } = &t.kind {
                        match self.perform(effect, op, arg, &env, &mut kont, span) {
                            Ok(Performed::Next(c)) => Ok(c),
                            Ok(Performed::Resumed(v, k)) => {
                                kont = k;
                                Ok(Control::Return(v))
                            }
                            Ok(Performed::Parked(s)) => return Outcome::Parked(s),
                            Err(h) => Err(h),
                        }
                    } else if let TermKind::Let { x, rhs, body, .. } = &t.kind
                        && is_simple(&rhs.kind)
                    {
                        // (let-val), extended to what gives a value in one step and does not use the
                        // stack.
                        span = rhs.span;
                        match self.step(rhs, env.clone(), &mut kont) {
                            Ok(Control::Return(v)) => {
                                Ok(Control::Eval(body.clone(), env.with(x, v)))
                            }
                            other => other,
                        }
                    } else {
                        self.step(&t, env, &mut kont)
                    }
                }
                Control::Return(v) => match kont.pop() {
                    Top::Empty => return Outcome::Done(v),
                    // (let-pop)
                    Top::LetBody(x, body, env) => Ok(Control::Eval(body, env.with(&x, v))),
                    // (return)
                    Top::Handle(h) => match &h.term.kind {
                        TermKind::Handler { ret: (x, body), .. } => {
                            Ok(Control::Eval(body.clone(), h.env.clone().with(x, v)))
                        }
                        _ => stuck("this is not a handler"),
                    },
                },
            };
            match next {
                Ok(c) => control = c,
                Err(h) => return halted(h, span),
            }
        }
    }

    /// One step from a term other than an operation.
    fn step(&mut self, t: &Arc<Term>, env: Env, kont: &mut Kont) -> Result<Control, Halt> {
        let value = match &t.kind {
            TermKind::Atom(a) => atom(a, &env)?,
            TermKind::Fn { .. } => Value::closure(t.clone(), env),
            TermKind::Handler { effect, .. } => Value::handler(effect.clone(), t.clone(), env),
            TermKind::Con { ctor, args } => {
                let args = atoms(args, &env)?;
                // (con-affine)
                let tag = self.affine.contains(ctor).then(|| self.tags.fresh());
                Value::data(ctor.clone(), args, tag)
            }
            TermKind::Pair(a, b) => Value::pair(atom(a, &env)?, atom(b, &env)?),
            // (app), (app-def)
            TermKind::App { f, args } => return self.enter(&atom(f, &env)?, atoms(args, &env)?),
            // (inst)
            TermKind::Inst { def, .. } => Value::Global(def.clone()),
            // (prim), (prim-trap)
            TermKind::Prim { op, args } => self.primitive(op, &atoms(args, &env)?)?,
            // (let-push)
            TermKind::Let { x, rhs, body, .. } => {
                kont.push_let(x.clone(), body.clone(), env.clone());
                return Ok(Control::Eval(rhs.clone(), env));
            }
            // (if-true), (if-false)
            TermKind::If { c, t, e } => {
                let branch = match atom(c, &env)? {
                    Value::Bool(true) => t,
                    Value::Bool(false) => e,
                    v => {
                        let v = v.describe();
                        return stuck(format!("a condition needs a truth value, and this is {v}"));
                    }
                };
                return Ok(Control::Eval(branch.clone(), env));
            }
            TermKind::Match { scrut, arms } => {
                let v = atom(scrut, &env)?;
                return self.select(&v, arms, env);
            }
            // (handle-push)
            TermKind::Handle { body, handler } => match atom(handler, &env)? {
                Value::Handler(h) => {
                    kont.push_handler(h);
                    return Ok(Control::Eval(body.clone(), env));
                }
                v => {
                    let v = v.describe();
                    return stuck(format!("`handle` needs a handler, and this is {v}"));
                }
            },
            // (resume)
            TermKind::Resume { k, arg } => {
                let c = match atom(k, &env)? {
                    Value::Cont(c) => c,
                    v => {
                        let v = v.describe();
                        return stuck(format!("`resume` needs a continuation, and this is {v}"));
                    }
                };
                let v = atom(arg, &env)?;
                if let Some(tag) = &c.tag
                    && !self.tags.consume(tag)
                {
                    let msg = "the continuation of a one-shot effect is resumed twice";
                    return Err(Halt::Trap(Code::E902, msg.into()));
                }
                kont.reinstall(&c.captured);
                v
            }
            TermKind::New(a) => {
                let v = atom(a, &env)?;
                self.store.new_location(v)
            }
            TermKind::Get(l) => {
                let l = atom(l, &env)?;
                match self.store.get(&l) {
                    Some(v) => v.clone(),
                    None => {
                        let l = l.describe();
                        return stuck(format!("`get` needs a reference, and this is {l}"));
                    }
                }
            }
            TermKind::Put(l, v) => {
                let l = atom(l, &env)?;
                if !self.store.put(&l, atom(v, &env)?) {
                    let l = l.describe();
                    return stuck(format!("`put` needs a reference, and this is {l}"));
                }
                Value::Unit
            }
            // (unfold)
            TermKind::Unfold { .. } => Value::Unit,
            TermKind::Hole(h) => return stuck(format!("the hole `?{h}` is not filled yet")),
            TermKind::Do { .. } => return stuck("an operation out of its place"),
        };
        Ok(Control::Return(value))
    }

    /// (app) and (app-def): the body of `f`, with its parameters bound to `args`.
    fn enter(&self, f: &Value, args: Vec<Value>) -> Result<Control, Halt> {
        let (params, body, env) = match f {
            Value::Fn(c) => match &c.term.kind {
                TermKind::Fn { params, body } => (params, body, c.env.clone()),
                _ => return stuck("this is not a function"),
            },
            Value::Global(g) => match self.defs.get(g) {
                Some(d) => (&d.params, &d.body, Env::default()),
                None => return stuck(format!("there is no definition `{g}`")),
            },
            v => {
                let v = v.describe();
                return stuck(format!("this is applied to arguments, and it is {v}"));
            }
        };
        if params.len() != args.len() {
            return stuck(format!(
                "this function takes {} arguments, and it is given {}",
                params.len(),
                args.len()
            ));
        }
        let env = params
            .iter()
            .zip(args)
            .fold(env, |e, (p, v)| match &p.name {
                Some(x) => e.with(x, v),
                None => e,
            });
        Ok(Control::Eval(body.clone(), env))
    }

    fn primitive(&mut self, op: &PrimOp, args: &[Value]) -> Result<Value, Halt> {
        let PrimOp::Named(id) = op else {
            return prims::operator(op, args);
        };
        if let Some(p) = Named::lookup(id) {
            return prims::named(p, id, args, self.world, &mut self.tags);
        }
        match self.host.prim(id, args, &mut self.store, &mut self.tags) {
            PrimResult::Value(v) => Ok(v),
            PrimResult::Trap(code) => {
                let msg = format!("the primitive `{id}` of the host failed");
                Err(Halt::Trap(code, msg))
            }
        }
    }

    /// (match): the first arm whose pattern matches `v`.
    fn select(&mut self, v: &Value, arms: &[Arm], env: Env) -> Result<Control, Halt> {
        if let Value::Data(d) = v
            && let Some(tag) = &d.tag
            && !self.tags.consume(tag)
        {
            let msg = format!("a once-only value, `{}`, is matched twice", d.ctor);
            return Err(Halt::Trap(Code::E902, msg));
        }
        for arm in arms {
            let env = match (&arm.pat, v) {
                (CorePat::Wild, _) => env,
                (CorePat::Con(c, xs), Value::Data(d)) if *c == d.ctor => {
                    if xs.len() != d.args.len() {
                        let n = d.args.len();
                        return stuck(format!(
                            "`{c}` has {n} fields, and the pattern another number"
                        ));
                    }
                    let fields = xs.iter().zip(&d.args);
                    fields.fold(env, |e, (x, v)| e.with(x, v.clone()))
                }
                (CorePat::Pair(x, y), Value::Pair(p)) => {
                    env.with(x, p.0.clone()).with(y, p.1.clone())
                }
                (CorePat::Lit(l), v) if literal(l, v) => env,
                _ => continue,
            };
            return Ok(Control::Eval(arm.body.clone(), env));
        }
        stuck(format!("no arm of this match covers `{}`", v.show(4)))
    }

    /// (op): to the innermost handler for `effect`, or else to the host (H.5).
    fn perform(
        &mut self,
        effect: &Id,
        op: &Id,
        arg: &Atom,
        env: &Env,
        kont: &mut Kont,
        span: Span,
    ) -> Result<Performed, Halt> {
        let v = atom(arg, env)?;
        if let Some((captured, h)) = kont.capture(effect) {
            let clause = match &h.term.kind {
                TermKind::Handler { ops, .. } => ops.iter().find(|c| c.op == *op),
                _ => None,
            };
            let Some(clause) = clause else {
                return stuck(format!(
                    "the handler of `{effect}` has no clause for `{op}`"
                ));
            };
            let tag = (!self.multishot.contains(effect)).then(|| self.tags.fresh());
            let env = h.env.clone().with(&clause.x, v);
            let env = env.with(&clause.k, Value::continuation(captured, tag));
            return Ok(Performed::Next(Control::Eval(clause.body.clone(), env)));
        }
        if !self.host_effects.contains(effect.as_str()) {
            return stuck(format!(
                "no handler of `{effect}` is around `{effect}.{op}`"
            ));
        }
        let kont = std::mem::take(kont);
        let tag = self.tags.fresh();
        let s = Suspended { kont, tag, span };
        // A copy, so that the host can answer at once. Both share the tag: only one can go on.
        let copy = Suspended {
            kont: s.kont.clone(),
            tag: s.tag.clone(),
            span,
        };
        match self.host.handle(effect, op, v, copy) {
            HostAction::Resume(v) if self.tags.consume(&s.tag) => Ok(Performed::Resumed(v, s.kont)),
            HostAction::Resume(_) => {
                let msg = "a run that the host suspended is resumed twice";
                Err(Halt::Trap(Code::E902, msg.into()))
            }
            HostAction::Park(s) => Ok(Performed::Parked(s)),
            HostAction::Trap(code) => {
                let msg = format!("the host's handler of `{effect}.{op}` failed");
                Err(Halt::Trap(code, msg))
            }
        }
    }
}

/// What came of an operation.
enum Performed {
    Next(Control),
    /// The host answered at once: the run goes on from this stack.
    Resumed(Value, Kont),
    Parked(Suspended),
}

/// True for a term that [`Machine::step`] turns into a value without using the frame stack.
fn is_simple(t: &TermKind) -> bool {
    matches!(
        t,
        TermKind::Atom(_)
            | TermKind::Fn { .. }
            | TermKind::Handler { .. }
            | TermKind::Con { .. }
            | TermKind::Pair(..)
            | TermKind::Inst { .. }
            | TermKind::Prim { .. }
            | TermKind::New(_)
            | TermKind::Get(_)
            | TermKind::Put(..)
            | TermKind::Unfold { .. }
            | TermKind::Hole(_)
    )
}

fn halted(h: Halt, span: Span) -> Outcome {
    match h {
        Halt::Stuck(msg) => Outcome::Stuck { span, msg },
        Halt::Exhausted(msg) => Outcome::Exhausted { span, msg },
        Halt::Trap(code, msg) => Outcome::Trap(Diag::new(code, span, msg)),
    }
}

fn atom(a: &Atom, env: &Env) -> Result<Value, Halt> {
    match a {
        Atom::Lit(l) => Ok(Value::literal(l)),
        Atom::Global(g) => Ok(Value::Global(g.clone())),
        Atom::Var(x) => match env.get(x) {
            Some(v) => Ok(v.clone()),
            None => stuck(format!("the variable `{x}` has no value")),
        },
    }
}

fn atoms(args: &[Atom], env: &Env) -> Result<Vec<Value>, Halt> {
    args.iter().map(|a| atom(a, env)).collect()
}

fn literal(l: &Lit, v: &Value) -> bool {
    match (Value::literal(l), v) {
        (Value::Int(a), Value::Int(b)) => a == *b,
        (Value::Str(a), Value::Str(b)) => a.as_str() == b.as_str(),
        (Value::Bool(a), Value::Bool(b)) => a == *b,
        (Value::Unit, Value::Unit) => true,
        _ => false,
    }
}

/// The arguments of `main`: the unit value, or a capability per parameter. An error is E-209, the
/// part of rule (Main) that says what the runtime can start.
fn entry(program: &Program, host_effects: &HashSet<String>) -> Result<Vec<Value>, Diag> {
    let e209 = |span, msg: String| Err(Diag::new(Code::E209, span, msg));
    let Some(main) = program.def("main") else {
        let start = Span::point(FileId(2), 0);
        return e209(start, "the program has no definition named `main`".into());
    };
    let span = main.span;
    if !main.ty_params.is_empty() || !main.row_params.is_empty() {
        return e209(span, "`main` cannot have type or row parameters".into());
    }
    if main.ret != Type::UNIT {
        return e209(span, "the result of `main` must be `Unit`".into());
    }
    let mine = |l: &&Id| !matches!(l.as_str(), "IO" | "ST") && !host_effects.contains(l.as_str());
    if let Some(l) = main.row.labels.iter().find(mine) {
        return e209(span, format!("nothing handles the effect `{l}` of `main`"));
    }
    if let [p] = &main.params[..]
        && p.ty == Type::UNIT
        && p.name.as_ref().is_none_or(Id::is_wildcard)
    {
        return Ok(vec![Value::Unit]);
    }
    let mut caps: Vec<Value> = Vec::new();
    let mut seen = HashSet::new();
    for p in &main.params {
        let Type::Cap(perm) = &p.ty else {
            let msg = "every parameter of `main` must be a capability, `Cap[p]`";
            return e209(span, msg.into());
        };
        if !seen.insert(perm) {
            return e209(span, format!("`main` asks for `Cap[{perm}]` twice"));
        }
        caps.push(Value::Cap(perm.clone()));
    }
    Ok(caps)
}
