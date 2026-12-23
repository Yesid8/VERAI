//! The machine of Appendix B, with the instrumented semantics of B.4 always on.
//!
//! The rules substitute values for variables. This machine keeps the values in an environment
//! instead, which H.5 permits (DECISIONS.md D-018): a configuration is a term with the environment
//! that closes it, or a value, and a frame stack. Each step below names the rule that it is.

use crate::given::Declared;
use crate::host::{Host, HostAction, PrimResult, Suspended};
use crate::kont::{Kont, Top};
use crate::memory;
use crate::prims::{self, Named};
use crate::value::{Env, Tags, Value};
use crate::world::World;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use verai_core::{Arm, Atom, CorePat, Id, Lit, Param, PrimOp, Program, Row, Term, TermKind, Type};
use verai_syntax::ast::{Decl, DeclKind};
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
    /// The run needed more memory, or more steps, than its limit.
    Exhausted {
        /// The expression that was being evaluated.
        span: Span,
        /// What to look for.
        msg: String,
    },
    /// The host parked the run (H.5). [`Machine::resume`] goes on with it.
    Parked(Suspended),
}

/// The store: the content of each location. Only a machine makes one, and it stops if a host puts that of
/// another machine in its place.
#[derive(Debug)]
pub struct Store {
    content: Vec<Value>,
    /// The machine that it is of.
    machine: Rc<()>,
    /// A host tried to write what a location cannot hold, or where there is none.
    refused: bool,
}

impl Store {
    pub(crate) fn new(machine: Rc<()>) -> Store {
        Store {
            content: Vec::new(),
            machine,
            refused: false,
        }
    }

    fn size(&self) -> usize {
        self.content.capacity() * size_of::<Value>()
    }

    /// A new location that holds `v`. `None` if `v` can be used once: a location holds no such value, and
    /// the machine stops with E-903 after the primitive.
    pub fn new_location(&mut self, v: Value) -> Option<Value> {
        self.refused |= v.is_once_only();
        (!v.is_once_only()).then(|| self.allocate(v))
    }

    pub(crate) fn allocate(&mut self, v: Value) -> Value {
        self.content.push(v);
        Value::Loc(self.content.len() - 1)
    }

    /// What `loc` holds. `None` if it is not a location of this store.
    pub fn get(&self, loc: &Value) -> Option<&Value> {
        match loc {
            Value::Loc(n) => self.content.get(*n),
            _ => None,
        }
    }

    /// Makes `loc` hold `v`. False if it is not a location of this store, or if `v` can be used once,
    /// and then the machine stops with E-903 after the primitive.
    #[must_use]
    pub fn put(&mut self, loc: &Value, v: Value) -> bool {
        let done = !v.is_once_only() && self.write(loc, v);
        self.refused |= !done;
        done
    }

    #[must_use]
    pub(crate) fn write(&mut self, loc: &Value, v: Value) -> bool {
        let Value::Loc(n) = loc else { return false };
        match self.content.get_mut(*n) {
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
    row: Row,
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
    /// The types of what the host gives.
    declared: Declared,
    /// What a suspended run and the machine that it is from share.
    id: Rc<()>,
    entry: Result<Vec<Value>, Diag>,
    store: Store,
    tags: Tags,
    host: &'a mut dyn Host,
    world: &'a mut dyn World,
    limit: usize,
    steps: u64,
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
        // The program was checked with this host.
        if declared_by(&extension.decls) != assumed_by(program) {
            let start = Span::point(FileId(1), 0);
            let msg = "the effects and primitives of this host are not those of the host that the \
                       program was checked with";
            return Err(Diag::new(Code::E903, start, msg));
        }
        let defs = program.defs.iter().map(|d| {
            let (params, row) = (d.params.clone(), d.row.clone());
            let body = d.body.clone();
            (d.id.clone(), Rc::new(Def { params, row, body }))
        });
        let affine = program.datas.iter().filter(|d| d.affine);
        let ctors = affine.flat_map(|d| d.ctors.iter().flatten());
        let multishot = program.effects.iter().filter(|e| e.multishot);
        let id = Rc::new(());
        Ok(Machine {
            defs: defs.collect(),
            affine: ctors.map(|c| c.id.clone()).collect(),
            multishot: multishot.map(|e| e.label.clone()).collect(),
            entry: entry(program),
            host_effects,
            declared: Declared::new(program),
            store: Store::new(id.clone()),
            tags: Tags::new(id.clone()),
            id,
            host,
            world,
            limit: DEFAULT_LIMIT,
            steps: u64::MAX,
        })
    }

    /// Sets how many bytes the run may keep, more or less.
    pub fn limit(&mut self, bytes: usize) {
        self.limit = bytes;
    }

    /// Sets how many steps the machine may take from now on. There is no limit unless this is called.
    pub fn steps(&mut self, n: u64) {
        self.steps = n;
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

    /// Starts a run of the definition `def`, with an empty stack. The row of `def` is closed and contained
    /// in P (H.5): no handler is around it.
    pub fn call(&mut self, def: &str, args: Vec<Value>) -> Outcome {
        let span = Span::point(FileId(0), 0);
        if let Err(h) = self.can_start(def, &args) {
            return halted(h, span);
        }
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

    fn can_start(&self, def: &str, args: &[Value]) -> Result<(), Halt> {
        self.own_tables()?;
        let Some(d) = self.defs.get(&Id::new(def)) else {
            return broken(format!(
                "started a run of `{def}`, which is not a definition"
            ));
        };
        let in_p =
            |l: &&Id| ["IO", "ST"].contains(&l.as_str()) || self.host_effects.contains(l.as_str());
        let outside = d.row.labels.iter().find(|l| !in_p(l));
        if let Some(what) = outside.or(d.row.tail.as_ref()) {
            return broken(format!(
                "started a run of `{def}`, which performs `{what}`, and nothing handles it"
            ));
        }
        let labels = &d.row.labels;
        let again = labels
            .iter()
            .enumerate()
            .find(|(i, l)| labels[..*i].contains(l));
        if let Some((_, l)) = again {
            return broken(format!(
                "started a run of `{def}`, which has `{l}` more than once in its row"
            ));
        }
        if d.params.len() != args.len() {
            return broken(format!(
                "started a run of `{def}`, which takes {} arguments, with {}",
                d.params.len(),
                args.len()
            ));
        }
        let types = d.params.iter().map(|p| &p.ty);
        self.given(args.iter().zip(types), || {
            format!("started a run of `{def}` with")
        })
    }

    /// The store and the table of tags are still those of this machine (H.5).
    fn own_tables(&self) -> Result<(), Halt> {
        if !Rc::ptr_eq(&self.store.machine, &self.id) {
            return broken("put the store of another machine in the place of this one");
        }
        if !self.tags.are_of(&self.id) {
            return broken("put the tags of another machine in the place of these");
        }
        Ok(())
    }

    /// Checks the values that the host gives at once, each with its type (H.5).
    fn given<'v>(
        &self,
        vs: impl IntoIterator<Item = (&'v Value, &'v Type)>,
        who: impl Fn() -> String,
    ) -> Result<(), Halt> {
        let found = self.declared.check(vs, self.store.content.len());
        found.or_else(|what| broken(format!("{} {what}", who())))
    }

    /// Goes on with a run that the host parked, with `v` as the result of its operation. A run can
    /// go on at most once (H.5); a second time is the trap E-902. It goes on in the machine that it is
    /// from, which has its store.
    pub fn resume(&mut self, s: Suspended, v: Value) -> Outcome {
        if !s.tag.is_live() {
            let msg = "a run that the host suspended is resumed twice";
            return Outcome::Trap(Diag::new(Code::E902, s.span, msg));
        }
        let (effect, op) = &s.op;
        let ready = if Rc::ptr_eq(&s.machine, &self.id) {
            let t = self.declared.op(effect, op);
            self.own_tables()
                .and_then(|()| self.given(one(&v, t), || format!("answered `{effect}.{op}` with")))
        } else {
            broken("resumed a run in another machine")
        };
        if let Err(h) = ready {
            return halted(h, s.span);
        }
        // It is live, so this is the one time.
        let _ = self.tags.consume(&s.tag);
        self.run(Control::Return(v), s.kont, s.span)
    }

    fn run(&mut self, mut control: Control, mut kont: Kont, mut span: Span) -> Outcome {
        // What an earlier run did is not of this one.
        self.tags.take_twice();
        loop {
            if memory::live().saturating_add(self.store.size()) > self.limit {
                let msg = "the program needs too much memory; look for a recursion that does not \
                           end, or that is too deep";
                return halted(Halt::Exhausted(msg.into()), span);
            }
            if self.steps == 0 {
                let msg = "the program took the number of steps that it was given";
                return halted(Halt::Exhausted(msg.into()), span);
            }
            self.steps -= 1;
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
            TermKind::Prim { op, args, .. } => self.primitive(op, &atoms(args, &env)?)?,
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
                self.store.allocate(v)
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
                if !self.store.write(&l, atom(v, &env)?) {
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
        let result = self.host.prim(id, args, &mut self.store, &mut self.tags);
        let failed = || format!("the primitive `{id}` of the host failed");
        let refused = std::mem::take(&mut self.store.refused);
        self.own_tables()?;
        if self.tags.take_twice() {
            return Err(Halt::Trap(Code::E902, failed()));
        }
        if refused {
            return broken(format!(
                "wrote, for the primitive `{id}`, a once-only value in the store, or where there is no \
                 location"
            ));
        }
        match result {
            PrimResult::Value(v) => {
                let t = self.declared.prim(id);
                self.given(one(&v, t), || format!("gave, for the primitive `{id}`,"))?;
                Ok(v)
            }
            PrimResult::Trap(code) => {
                a_trap(code, self.declared.acts(id), || {
                    format!("the primitive `{id}`")
                })?;
                Err(Halt::Trap(code, failed()))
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
                    env.with(x, p.fst.clone()).with(y, p.snd.clone())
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
        // A copy, so that the host can answer at once. Both share the tag: only one can go on.
        let copy = Suspended {
            kont: kont.clone(),
            tag: tag.clone(),
            span,
            machine: self.id.clone(),
            op: (effect.clone(), op.clone()),
        };
        let action = self.host.handle(effect, op, v, copy, &mut self.tags);
        let failed = || format!("the host's handler of `{effect}.{op}` failed");
        let twice = self.tags.take_twice();
        let parked = matches!(&action, HostAction::Park(s) if s.tag.same(&tag));
        // Unless it is parked, the run goes on here or is over, and what the host may have kept of it
        // is of no use.
        let own = self.own_tables();
        let mine = (parked && !twice && own.is_ok()) || self.tags.consume(&tag);
        own?;
        if twice {
            return Err(Halt::Trap(Code::E902, failed()));
        }
        match action {
            HostAction::Resume(v) if mine => {
                let t = self.declared.op(effect, op);
                self.given(one(&v, t), || format!("answered `{effect}.{op}` with"))?;
                Ok(Performed::Resumed(v, kont))
            }
            HostAction::Resume(_) => {
                let msg = "a run that the host suspended is resumed twice";
                Err(Halt::Trap(Code::E902, msg.into()))
            }
            HostAction::Park(s) if parked => Ok(Performed::Parked(s)),
            HostAction::Park(_) => broken(format!(
                "parked another run than the one that performs `{effect}.{op}`"
            )),
            HostAction::Trap(code) => {
                a_trap(code, true, || format!("`{effect}.{op}`"))?;
                Err(Halt::Trap(code, failed()))
            }
        }
    }
}

/// The effects with their operations, and the primitives, that a host declares.
fn declared_by(extension: &[Decl]) -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    for d in extension {
        match &d.kind {
            DeclKind::Effect(e) => {
                let ops = e.ops.iter();
                all.extend(ops.map(|o| format!("{}.{}", e.name.text, o.name.text)));
            }
            DeclKind::Primitive(p) => {
                all.insert(p.name.text.clone());
            }
            _ => {}
        }
    }
    all
}

/// Those of the host that `program` was checked with.
fn assumed_by(program: &Program) -> BTreeSet<String> {
    let effects = program.effects.iter().filter(|e| e.host);
    let ops = effects.flat_map(|e| e.ops.iter().map(move |o| format!("{}.{}", e.label, o.id)));
    let prims = program.prims.iter().map(|p| &p.id);
    let prims = prims.filter(|p| Named::lookup(p).is_none());
    ops.chain(prims.map(Id::to_string)).collect()
}

/// The host did what H.5 does not permit.
fn broken<T>(what: impl std::fmt::Display) -> Result<T, Halt> {
    let msg = format!("the host broke the rule of H.5: it {what}");
    Err(Halt::Trap(Code::E903, msg))
}

/// One value of a host with its type, if that is declared.
fn one<'v>(v: &'v Value, t: Option<&'v Type>) -> Option<(&'v Value, &'v Type)> {
    t.map(|t| (v, t))
}

/// The traps of a host are E-901, if the row of what fails has a label, and E-904 (H.5).
fn a_trap(code: Code, acts: bool, what: impl Fn() -> String) -> Result<(), Halt> {
    match code {
        Code::E901 if !acts => broken(format!(
            "answered E-901 for {}, which has no label in its row",
            what()
        )),
        Code::E901 | Code::E904 => Ok(()),
        _ => broken(format!(
            "answered {code} for {}, and a host fails only with E-901 or E-904",
            what()
        )),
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
fn entry(program: &Program) -> Result<Vec<Value>, Diag> {
    let permissions = verai_types::main(program)?;
    if permissions.is_empty() {
        return Ok(vec![Value::Unit]);
    }
    Ok(permissions.into_iter().map(Value::Cap).collect())
}
