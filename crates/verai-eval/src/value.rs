//! Values (B.1), environments, and the tags of once-only values (B.4).

use crate::int::Int;
use crate::kont::Captured;
use crate::memory::{Garbage, claim, node, release};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use verai_core::{Id, Lit, Term};

/// The tag of a once-only value: `live` until it is consumed.
///
/// The tag table of B.4 maps numbers to `live` or `consumed`. Here each tag holds its own state, so
/// the table does not grow with every operation that a program performs.
#[derive(Clone, Debug)]
pub struct Tag(Rc<Cell<bool>>);

impl Tag {
    /// False if it was consumed.
    pub(crate) fn is_live(&self) -> bool {
        self.0.get()
    }

    /// True if both are one tag.
    pub(crate) fn same(&self, o: &Tag) -> bool {
        Rc::ptr_eq(&self.0, &o.0)
    }
}

/// Creates and consumes tags. Only a machine makes one, so a host cannot put another in its place.
#[derive(Debug)]
pub struct Tags {
    /// The machine that they are of.
    machine: Rc<()>,
    /// Some tag was consumed a second time.
    twice: bool,
}

impl Tags {
    pub(crate) fn new(machine: Rc<()>) -> Tags {
        let twice = false;
        Tags { machine, twice }
    }

    /// True if they are those of `machine`: a host can exchange them with those of another one.
    pub(crate) fn are_of(&self, machine: &Rc<()>) -> bool {
        Rc::ptr_eq(&self.machine, machine)
    }

    /// A new tag, live.
    pub fn fresh(&mut self) -> Tag {
        Tag(Rc::new(Cell::new(true)))
    }

    /// Consumes a tag. False if it was consumed before, which is the trap E-902. If a host does it, the
    /// machine traps after the primitive or the operation, whatever the host answers.
    #[must_use]
    pub fn consume(&mut self, t: &Tag) -> bool {
        let live = t.0.replace(false);
        self.twice |= !live;
        live
    }

    /// True if some tag was consumed a second time since the last call.
    pub(crate) fn take_twice(&mut self) -> bool {
        std::mem::take(&mut self.twice)
    }
}

/// A string: one that the program writes, or one that it makes.
#[derive(Clone, Debug)]
pub struct Text(TextRepr);

#[derive(Clone, Debug)]
enum TextRepr {
    Written(Arc<str>),
    Made(Rc<Made>),
}

#[derive(Debug)]
struct Made(String);

impl Made {
    fn size(&self) -> usize {
        node::<Made>() + self.0.len()
    }
}

impl Drop for Made {
    fn drop(&mut self) {
        release(self.size(), []);
    }
}

impl Text {
    /// The characters.
    pub fn as_str(&self) -> &str {
        match &self.0 {
            TextRepr::Written(s) => s,
            TextRepr::Made(s) => &s.0,
        }
    }
}

impl From<String> for Text {
    fn from(s: String) -> Text {
        let s = Made(s);
        claim(s.size());
        Text(TextRepr::Made(Rc::new(s)))
    }
}

/// A function value with the variables it captures. `term` is a function of the program.
#[derive(Debug)]
pub struct Closure {
    pub(crate) term: Arc<Term>,
    pub(crate) env: Env,
}

/// A handler value with the variables it captures. `term` is a handler of the program.
#[derive(Debug)]
pub struct HandlerValue {
    pub(crate) effect: Id,
    pub(crate) term: Arc<Term>,
    pub(crate) env: Env,
}

/// A constructor applied to values. [`Value::data`] makes one.
#[derive(Debug)]
#[non_exhaustive]
pub struct DataValue {
    /// The constructor.
    pub ctor: Id,
    /// Its arguments.
    pub args: Vec<Value>,
    /// The tag of a value of an affine datatype.
    pub tag: Option<Tag>,
}

impl DataValue {
    fn size(&self) -> usize {
        node::<DataValue>() + self.args.len() * size_of::<Value>() + 16
    }
}

/// A pair of values. [`Value::pair`] makes one, and nothing changes it.
#[derive(Debug)]
pub struct PairValue {
    pub(crate) fst: Value,
    pub(crate) snd: Value,
    /// A component, or a component of one that is a pair, has a tag. It is known when the pair is made,
    /// so that nothing has to walk through it later.
    pub(crate) once_only: bool,
}

impl PairValue {
    /// The first component.
    pub fn fst(&self) -> &Value {
        &self.fst
    }

    /// The second component.
    pub fn snd(&self) -> &Value {
        &self.snd
    }
}

/// The value of an abstract affine type: a resource outside the program.
#[derive(Clone, Debug)]
pub struct Token {
    /// Its tag.
    pub tag: Tag,
    /// The type it is a value of.
    pub kind: Id,
    /// The number that the world or the host knows the resource by.
    pub resource: usize,
}

/// A continuation captured by an operation.
#[derive(Debug)]
pub struct ContValue {
    pub(crate) captured: Captured,
    /// The tag of the continuation of a one-shot effect.
    pub(crate) tag: Option<Tag>,
}

/// A value of the machine (B.1).
#[derive(Clone, Debug, Default)]
pub enum Value {
    /// `()`
    #[default]
    Unit,
    /// `true` or `false`
    Bool(bool),
    /// An integer.
    Int(Int),
    /// A string.
    Str(Text),
    /// A function value.
    Fn(Rc<Closure>),
    /// The name of a top-level definition.
    Global(Id),
    /// Data.
    Data(Rc<DataValue>),
    /// A pair.
    Pair(Rc<PairValue>),
    /// A handler.
    Handler(Rc<HandlerValue>),
    /// A store location.
    Loc(usize),
    /// The capability for a permission.
    Cap(Id),
    /// A resource token.
    Token(Token),
    /// A continuation.
    Cont(Rc<ContValue>),
}

impl Value {
    /// The value of a literal.
    pub fn literal(l: &Lit) -> Value {
        match l {
            Lit::Int(n) => Value::Int(Int::from_big(n.clone())),
            Lit::Bool(b) => Value::Bool(*b),
            Lit::Str(s) => Value::Str(Text(TextRepr::Written(s.clone()))),
            Lit::Unit => Value::Unit,
        }
    }

    /// A pair.
    pub fn pair(a: Value, b: Value) -> Value {
        claim(node::<PairValue>());
        let once_only = a.is_once_only() || b.is_once_only();
        Value::Pair(Rc::new(PairValue {
            fst: a,
            snd: b,
            once_only,
        }))
    }

    /// The constructor `ctor` applied to `args`.
    pub fn data(ctor: Id, args: Vec<Value>, tag: Option<Tag>) -> Value {
        let d = DataValue { ctor, args, tag };
        claim(d.size());
        Value::Data(Rc::new(d))
    }

    pub(crate) fn closure(term: Arc<Term>, env: Env) -> Value {
        claim(node::<Closure>());
        Value::Fn(Rc::new(Closure { term, env }))
    }

    pub(crate) fn continuation(captured: Captured, tag: Option<Tag>) -> Value {
        Value::Cont(Rc::new(ContValue { captured, tag }))
    }

    pub(crate) fn handler(effect: Id, term: Arc<Term>, env: Env) -> Value {
        claim(node::<HandlerValue>());
        Value::Handler(Rc::new(HandlerValue { effect, term, env }))
    }

    /// The tag of the value itself.
    pub(crate) fn outer_tag(&self) -> Option<&Tag> {
        match self {
            Value::Token(k) => Some(&k.tag),
            Value::Data(d) => d.tag.as_ref(),
            Value::Cont(c) => c.tag.as_ref(),
            _ => None,
        }
    }

    /// True if the value, or a component of the pairs that it is made of, has a tag. Such a value cannot
    /// be in the store.
    pub(crate) fn is_once_only(&self) -> bool {
        match self {
            Value::Pair(p) => p.once_only,
            v => v.outer_tag().is_some(),
        }
    }

    pub(crate) fn is_node(&self) -> bool {
        matches!(
            self,
            Value::Fn(_) | Value::Data(_) | Value::Pair(_) | Value::Handler(_) | Value::Cont(_)
        )
    }

    /// What kind of value this is, for the message of a run that gets stuck.
    pub fn describe(&self) -> &'static str {
        match self {
            Value::Unit => "the unit value",
            Value::Bool(_) => "a truth value",
            Value::Int(_) => "an integer",
            Value::Str(_) => "a string",
            Value::Fn(_) | Value::Global(_) => "a function",
            Value::Data(_) => "a value of a datatype",
            Value::Pair(_) => "a pair",
            Value::Handler(_) => "a handler",
            Value::Loc(_) => "a reference",
            Value::Cap(_) => "a capability",
            Value::Token(_) => "a resource",
            Value::Cont(_) => "a continuation",
        }
    }

    /// The value in the notation of the language, cut short after `depth` levels.
    pub fn show(&self, depth: usize) -> String {
        if depth == 0 {
            return "...".into();
        }
        match self {
            Value::Unit => "()".into(),
            Value::Bool(b) => b.to_string(),
            Value::Int(n) => n.to_string(),
            Value::Str(s) => verai_syntax::quote(s.as_str()),
            Value::Global(g) => g.to_string(),
            Value::Pair(p) => format!("({}, {})", p.fst.show(depth - 1), p.snd.show(depth - 1)),
            Value::Data(d) if d.args.is_empty() => d.ctor.to_string(),
            Value::Data(d) => {
                let args: Vec<String> = d.args.iter().map(|v| v.show(depth - 1)).collect();
                format!("{}({})", d.ctor, args.join(", "))
            }
            _ => format!("<{}>", self.describe()),
        }
    }
}

impl Drop for Closure {
    fn drop(&mut self) {
        release(
            node::<Closure>(),
            [Garbage::Env(std::mem::take(&mut self.env))],
        );
    }
}

impl Drop for HandlerValue {
    fn drop(&mut self) {
        release(
            node::<HandlerValue>(),
            [Garbage::Env(std::mem::take(&mut self.env))],
        );
    }
}

impl Drop for DataValue {
    fn drop(&mut self) {
        let n = self.size();
        release(n, self.args.drain(..).map(Garbage::Value));
    }
}

impl Drop for PairValue {
    fn drop(&mut self) {
        let two = [&mut self.fst, &mut self.snd].map(|v| Garbage::Value(std::mem::take(v)));
        release(node::<PairValue>(), two);
    }
}

/// The variables in scope, innermost first. The core gives every binder of a definition a name of
/// its own (D-017), so this stands for the substitution of B.1: a name is found at most once.
#[derive(Clone, Debug, Default)]
pub struct Env(Option<Rc<Binding>>);

#[derive(Debug)]
struct Binding {
    name: Id,
    value: Value,
    next: Env,
}

impl Drop for Binding {
    fn drop(&mut self) {
        let value = Garbage::Value(std::mem::take(&mut self.value));
        release(
            node::<Binding>(),
            [value, Garbage::Env(std::mem::take(&mut self.next))],
        );
    }
}

impl Env {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    /// This environment with `name` bound to `value`; `_` binds nothing.
    pub(crate) fn with(self, name: &Id, value: Value) -> Env {
        if name.is_wildcard() {
            return self;
        }
        claim(node::<Binding>());
        Env(Some(Rc::new(Binding {
            name: name.clone(),
            value,
            next: self,
        })))
    }

    pub(crate) fn get(&self, name: &Id) -> Option<&Value> {
        let mut e = self;
        while let Some(b) = &e.0 {
            if b.name.same(name) || b.name == *name {
                return Some(&b.value);
            }
            e = &b.next;
        }
        None
    }
}
