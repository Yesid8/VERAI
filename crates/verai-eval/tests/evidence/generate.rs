//! A generator of programs in the surface language. It follows the types, and counts the uses of
//! once-only variables as it writes, so that most programs are accepted; now and then it forgets to
//! (`sloppy`), so that some are not. It knows nothing of the checker: what it takes for correct is
//! only a guess, and the tests ask the checkers.

use crate::random::Random;
use std::collections::BTreeSet;

/// What every program begins with: the declarations that the generator can use.
pub const PROLOGUE: &str = "\
effect Ask { ask : Unit -> Int }
effect Tell { tell : Int -> Unit }
effect Lend { lend : Unit -> Token ; give : Token -> Int }
multishot effect Flip { flip : Unit -> Bool }
multishot effect Pick { pick : List Int -> Int }
affine type Token = Token(Int) | Burnt
affine type Purse = Purse(Token, Int)
type Shape = Dot | Line(Int, Int)
total def eat(t: Token) : Int = match t with | Token(n) => n | Burnt => 0 end
total def renew(t: Token) : Token = match t with | Token(n) => Token(n + 1) | Burnt => Burnt end
total def spend(p: Purse) : Int = match p with | Purse(t, n) => eat(t) + n end
total def mint(n: Int) : Token = Token(n)
total def made(n: Int) : Int = eat(Token(n)) + eat(renew(Token(n)))
total def plain(n:0 Int, m: Int) : Int = m
def id[a](x: a) : a = x
total def same[a](x: a) : a = x
total def seen[a](x: a) : {y: a | true} = x
def apply[a, b, row r](f: (x: a) -> b ! r, x: a) : b ! r = f(x)
def applyM[a, b, multishot row r](f: (x: a) -> b ! r, x: a) : b ! r = f(x)
def withAsk[row r](n: Int, body: (u: Unit) -> Int ! <Ask | r>) : Int ! r =
  handle body(()) with handler Ask { | return(x) => x | ask(u, k) => resume k(n) }
def both(k: Cont[w](Bool, Int, <>)) : Int = resume k(true) + resume k(false)
def keep(r: Ref Nat) : Int ! <ST> = get(r)
def size(xs: List Nat) : Int = match xs with | Nil => 0 | Cons(x, rest) => x + 1 end
";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ty {
    Int,
    Nat,
    Bool,
    Str,
    Unit,
    Token,
    Purse,
    Shape,
    File,
    Console,
    Files,
    Pair(Box<Ty>, Box<Ty>),
    List(Box<Ty>),
    Option(Box<Ty>),
    Ref(Box<Ty>),
    /// One parameter, with the multiplicity 1 if it is written.
    Fun(Box<Ty>, bool, Box<Ty>, Eff),
    /// The continuation of an effect.
    Cont(bool, Box<Ty>, Box<Ty>, Eff),
    Hnd(&'static str, Box<Ty>, Box<Ty>, Eff),
}

/// A row: labels, and whether it ends in the row variable of the definition.
#[derive(Clone, Debug, PartialEq, Eq, Default, PartialOrd, Ord)]
pub struct Eff {
    labels: BTreeSet<&'static str>,
    tail: bool,
}

const FLIP: [&str; 2] = ["Flip", "Pick"];
const EFFECTS: [&str; 5] = ["Ask", "Tell", "Lend", "Flip", "Pick"];

impl Eff {
    fn of(ls: &[&'static str]) -> Eff {
        Eff {
            labels: ls.iter().copied().collect(),
            tail: false,
        }
    }

    fn within(&self, o: &Eff) -> bool {
        self.labels.is_subset(&o.labels) && (o.tail || !self.tail)
    }

    fn with(&self, l: &'static str) -> Eff {
        let mut e = self.clone();
        e.labels.insert(l);
        e
    }

    fn add(&mut self, o: &Eff) {
        self.labels.extend(&o.labels);
        self.tail |= o.tail;
    }

    fn show(&self) -> String {
        let ls: Vec<&str> = self.labels.iter().copied().collect();
        match (ls.is_empty(), self.tail) {
            (true, true) => "r".into(),
            (_, true) => format!("<{} | r>", ls.join(", ")),
            (_, false) => format!("<{}>", ls.join(", ")),
        }
    }
}

fn boxed(t: &Ty) -> Box<Ty> {
    Box::new(t.clone())
}

impl Ty {
    fn once(&self) -> bool {
        match self {
            Ty::Token | Ty::Purse | Ty::File => true,
            Ty::Pair(a, b) => a.once() || b.once(),
            Ty::Cont(many, ..) => !many,
            _ => false,
        }
    }

    /// Puts `e` in the place of the row variable.
    fn instance(&mut self, e: &Eff) {
        match self {
            Ty::Fun(a, _, b, row) => {
                a.instance(e);
                b.instance(e);
                if row.tail {
                    row.tail = false;
                    row.add(e);
                }
            }
            Ty::Pair(a, b) => {
                a.instance(e);
                b.instance(e);
            }
            _ => {}
        }
    }

    /// Whether an expression of the type gives it only if the type is written.
    fn needs_writing(&self) -> bool {
        match self {
            Ty::Nat | Ty::Hnd(..) => true,
            Ty::Pair(a, b) => a.needs_writing() || b.needs_writing(),
            Ty::List(a) | Ty::Option(a) | Ty::Ref(a) => a.needs_writing(),
            _ => false,
        }
    }

    pub fn show(&self) -> String {
        match self {
            Ty::Int => "Int".into(),
            Ty::Nat => "Nat".into(),
            Ty::Bool => "Bool".into(),
            Ty::Str => "Str".into(),
            Ty::Unit => "Unit".into(),
            Ty::Token => "Token".into(),
            Ty::Purse => "Purse".into(),
            Ty::Shape => "Shape".into(),
            Ty::File => "FileH".into(),
            Ty::Console => "Cap[Console]".into(),
            Ty::Files => "Cap[FS]".into(),
            Ty::Pair(a, b) => format!("({}, {})", a.show(), b.show()),
            Ty::List(a) => format!("(List ({}))", a.show()),
            Ty::Option(a) => format!("(Option ({}))", a.show()),
            Ty::Ref(a) => format!("(Ref ({}))", a.show()),
            Ty::Fun(a, one, b, e) => {
                let m = if *one { "1 " } else { "" };
                format!("((x:{m}{}) -> {} ! {})", a.show(), b.show(), e.show())
            }
            Ty::Cont(many, a, b, e) => {
                let m = if *many { "w" } else { "1" };
                format!("(Cont[{m}]({}, {}, {}))", a.show(), b.show(), e.show())
            }
            Ty::Hnd(l, a, b, e) => {
                format!("Hnd({l}, {}, {}, {})", a.show(), b.show(), e.show())
            }
        }
    }
}

#[derive(Clone, Debug)]
struct Var {
    name: String,
    ty: Ty,
    /// It may be used once.
    once: bool,
    /// It may not be used any more.
    gone: bool,
    /// It has multiplicity 0.
    erased: bool,
}

/// A definition that the program can call.
#[derive(Clone, Debug)]
struct Sig {
    name: String,
    params: Vec<Ty>,
    ret: Ty,
    eff: Eff,
    /// Whether the row variable that `eff` ends in, if it does, is multishot.
    many: bool,
}

/// A program, and the constructs that it uses.
pub struct Generated {
    pub text: String,
    pub uses: BTreeSet<&'static str>,
}

struct Gen<'a> {
    r: &'a mut Random,
    env: Vec<Var>,
    sigs: Vec<Sig>,
    /// The row that the place permits.
    eff: Eff,
    /// The row variable of the definition is multishot.
    many_tail: bool,
    /// What the text written since the last reset performs.
    done: Eff,
    fresh: usize,
    fuel: usize,
    sloppy: bool,
    uses: BTreeSet<&'static str>,
}

/// The program number `n`. A larger `size` gives longer definitions.
pub fn program(n: u64, size: usize) -> Generated {
    let mut r = Random::new(n);
    let sloppy = r.one_in(8);
    let sig = |name: &str, params: &[Ty], ret: Ty, ls: &[&'static str]| Sig {
        name: name.into(),
        params: params.to_vec(),
        ret,
        eff: Eff::of(ls),
        many: false,
    };
    let mut g = Gen {
        r: &mut r,
        env: Vec::new(),
        sigs: vec![
            sig("eat", &[Ty::Token], Ty::Int, &[]),
            sig("renew", &[Ty::Token], Ty::Token, &[]),
            sig("spend", &[Ty::Purse], Ty::Int, &[]),
            sig("keep", &[Ty::Ref(Box::new(Ty::Nat))], Ty::Int, &["ST"]),
            sig("size", &[Ty::List(Box::new(Ty::Nat))], Ty::Int, &[]),
        ],
        eff: Eff::default(),
        many_tail: false,
        done: Eff::default(),
        fresh: 0,
        fuel: 0,
        sloppy,
        uses: BTreeSet::new(),
    };
    let mut text = String::from(PROLOGUE);
    for i in 0..1 + g.r.below(3) {
        text.push_str(&g.def(i, size));
    }
    text.push_str(&g.main(size));
    Generated { text, uses: g.uses }
}

impl Gen<'_> {
    fn note(&mut self, what: &'static str) {
        self.uses.insert(what);
    }

    fn name(&mut self, stem: &str) -> String {
        self.fresh += 1;
        format!("{stem}{}", self.fresh)
    }

    fn many(&self, e: &Eff) -> bool {
        e.labels.iter().any(|l| FLIP.contains(l)) || (e.tail && self.many_tail)
    }

    fn bind(&mut self, name: &str, ty: &Ty) {
        self.env.push(Var {
            name: name.into(),
            ty: ty.clone(),
            once: ty.once(),
            gone: false,
            erased: false,
        });
    }

    /// The row of a definition. With more than one or two effects nothing could call it.
    fn row(&mut self) -> Eff {
        let mut e = Eff::default();
        for l in ["IO", "ST"] {
            if self.r.one_in(2) {
                e.labels.insert(l);
            }
        }
        for _ in 0..self.r.below(3) {
            let l = *self.r.pick(&EFFECTS);
            e.labels.insert(l);
        }
        e
    }

    /// A part of what the place permits.
    fn part(&mut self) -> Eff {
        let all = self.eff.clone();
        let labels = all.labels.into_iter().filter(|_| !self.r.one_in(3));
        let labels = labels.collect();
        let tail = all.tail && !self.r.one_in(3);
        Eff { labels, tail }
    }

    fn data(&mut self) -> Ty {
        match self.r.below(8) {
            0 | 1 => Ty::Int,
            2 => Ty::Bool,
            3 => Ty::Str,
            4 => Ty::Shape,
            5 => Ty::List(Box::new(
                [Ty::Int, Ty::Nat, Ty::Bool][self.r.below(3)].clone(),
            )),
            6 => Ty::Option(Box::new(Ty::Int)),
            _ => Ty::Unit,
        }
    }

    fn ty(&mut self) -> Ty {
        match self.r.below(13) {
            0..=3 => self.data(),
            4 | 5 => Ty::Token,
            6 => Ty::Purse,
            7 => Ty::File,
            8 => Ty::Pair(Box::new(Ty::Token), Box::new(self.data())),
            9 => Ty::Pair(Box::new(self.data()), Box::new(self.data())),
            10 => Ty::Ref(Box::new(
                [Ty::Int, Ty::Nat, Ty::Bool][self.r.below(3)].clone(),
            )),
            _ => {
                let a = if self.r.one_in(3) {
                    Ty::Token
                } else {
                    self.data()
                };
                let one = self.r.one_in(4);
                let e = self.part();
                Ty::Fun(Box::new(a), one, Box::new(self.data()), e)
            }
        }
    }

    fn def(&mut self, i: usize, size: usize) -> String {
        self.env.clear();
        self.done = Eff::default();
        self.fuel = size;
        self.eff = self.row();
        let tail = self.r.one_in(4);
        self.many_tail = tail && self.r.one_in(2);
        self.eff.tail = tail;
        let mut ps: Vec<Ty> = (0..1 + self.r.below(3)).map(|_| self.ty()).collect();
        if self.eff.labels.contains("IO") && !self.r.one_in(4) {
            ps.push(Ty::Files);
        }
        if tail {
            // Something to perform it with.
            let e = Eff {
                labels: BTreeSet::new(),
                tail,
            };
            ps.push(Ty::Fun(Box::new(Ty::Unit), false, Box::new(Ty::Int), e));
        }
        let mut params = Vec::new();
        for t in &ps {
            let x = self.name("p");
            // A written multiplicity: 1 on an ordinary type.
            let written = !t.once() && self.r.one_in(10);
            self.bind(&x, t);
            if written {
                self.note("a written multiplicity 1");
                self.env.last_mut().expect("bound").once = true;
            }
            params.push(format!(
                "{x}:{} {}",
                if written { "1" } else { "" },
                t.show()
            ));
        }
        let ret = self.ty();
        let ret = if matches!(ret, Ty::Fun(..)) && tail {
            Ty::Int
        } else {
            ret
        };
        let eff = self.eff.clone();
        let (ret, body) = match self.body(&ret) {
            Some(b) => (ret, b),
            None => (Ty::Int, self.leaf(&Ty::Int).expect("a number")),
        };
        let name = format!("f{i}");
        let kind = match (tail, self.many_tail) {
            (false, _) => "",
            (_, false) => "[row r]",
            (_, true) => "[multishot row r]",
        };
        if tail {
            self.note(if self.many_tail {
                "a multishot row variable"
            } else {
                "a one-shot row variable"
            });
        }
        self.sigs.push(Sig {
            name: name.clone(),
            params: ps,
            ret: ret.clone(),
            eff: eff.clone(),
            many: self.many_tail,
        });
        format!(
            "def {name}{kind}({}) : {} ! {} =\n  {body}\n",
            params.join(", "),
            ret.show(),
            eff.show()
        )
    }

    fn main(&mut self, size: usize) -> String {
        self.env.clear();
        self.done = Eff::default();
        self.fuel = size + size / 2;
        self.eff = Eff::of(&["IO", "ST"]);
        self.many_tail = false;
        self.bind("con", &Ty::Console);
        self.bind("fs", &Ty::Files);
        let body = self.body(&Ty::Unit).expect("a body of type Unit");
        if self.done.labels.contains("IO") && self.done.labels.contains("ST") {
            self.note("main allocates and does input or output");
        }
        format!("def main(con: Cap[Console], fs: Cap[FS]) : Unit ! <IO, ST> =\n  {body}\n")
    }

    /// Tries `f`, and forgets what it did if it gives nothing.
    fn attempt<T>(&mut self, f: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let (env, done, uses) = (self.env.clone(), self.done.clone(), self.uses.clone());
        let out = f(self);
        if out.is_none() {
            (self.env, self.done, self.uses) = (env, done, uses);
        }
        out
    }

    /// The variables that can be used now, by number.
    fn ready(&mut self, want: impl Fn(&Ty) -> bool) -> Vec<usize> {
        let forget = self.sloppy && self.r.one_in(6);
        let vars = self.env.iter().enumerate();
        vars.filter(|(_, v)| want(&v.ty) && !v.erased && (!v.gone || forget))
            .map(|(i, _)| i)
            .collect()
    }

    fn take(&mut self, i: usize) -> String {
        let v = &mut self.env[i];
        v.gone |= v.once;
        v.name.clone()
    }

    /// A variable of the type `t`.
    fn var(&mut self, t: &Ty) -> Option<String> {
        let fits = |u: &Ty| u == t || (*t == Ty::Int && *u == Ty::Nat);
        let xs = self.ready(fits);
        if xs.is_empty() {
            return None;
        }
        let i = *self.r.pick(&xs);
        Some(self.take(i))
    }

    /// A value of the type `t` that performs nothing but opening a file.
    fn leaf(&mut self, t: &Ty) -> Option<String> {
        if !self.r.one_in(4)
            && let Some(x) = self.var(t)
        {
            return Some(x);
        }
        let n = self.r.below(4);
        Some(match t {
            Ty::Int | Ty::Nat => n.to_string(),
            Ty::Bool => ["true", "false"][n % 2].into(),
            Ty::Str => ["\"a\"", "\"b\""][n % 2].into(),
            Ty::Unit => "()".into(),
            Ty::Token => format!("Token({})", self.leaf(&Ty::Int)?),
            Ty::Purse => format!("Purse({}, {n})", self.leaf(&Ty::Token)?),
            Ty::Shape if n == 0 => "Dot".into(),
            Ty::Shape => format!("Line({n}, {})", self.leaf(&Ty::Int)?),
            Ty::File => {
                if !self.eff.labels.contains("IO") {
                    return self.var(t);
                }
                let Some(cap) = self.var(&Ty::Files) else {
                    return self.var(t);
                };
                self.done.add(&Eff::of(&["IO"]));
                self.note("a file");
                format!("createFile(\"f{n}\", {cap})")
            }
            Ty::Pair(a, b) => {
                let a = self.leaf(a)?;
                format!("({a}, {})", self.leaf(b)?)
            }
            Ty::List(a) if n > 1 => format!("Cons({}, Nil)", self.leaf(a)?),
            Ty::List(_) => "Nil".into(),
            Ty::Option(a) if n > 1 => format!("Some({})", self.leaf(a)?),
            Ty::Option(_) => "None".into(),
            Ty::Ref(a) => {
                if !self.eff.labels.contains("ST") {
                    return self.var(t);
                }
                self.done.add(&Eff::of(&["ST"]));
                self.note("a reference");
                format!("new({})", self.leaf(a)?)
            }
            Ty::Fun(a, one, b, e) => return self.function(a, *one, b, e),
            Ty::Console | Ty::Files | Ty::Cont(..) | Ty::Hnd(..) => return self.var(t),
        })
    }

    /// Runs `f` where nothing that can be used once is available, as in a function value.
    fn apart<T>(&mut self, eff: &Eff, f: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let env = self.env.clone();
        if !(self.sloppy && self.r.one_in(4)) {
            for v in &mut self.env {
                v.gone |= v.once;
            }
        }
        let outer = std::mem::replace(&mut self.eff, eff.clone());
        let done = std::mem::take(&mut self.done);
        let out = f(self);
        (self.env, self.eff, self.done) = (env, outer, done);
        out
    }

    fn function(&mut self, a: &Ty, one: bool, b: &Ty, e: &Eff) -> Option<String> {
        let x = self.name("a");
        self.note("a function value");
        let body = self.apart(e, |g| {
            g.bind(&x, a);
            if one {
                g.env.last_mut().expect("bound").once = true;
            }
            g.fuel /= 2;
            g.body(b)
        })?;
        Some(format!(
            "(fn({x}:{} {}) : {} ! {} => {body})",
            if one { "1" } else { "" },
            a.show(),
            b.show(),
            e.show()
        ))
    }

    /// Something to bind: an expression and its type.
    fn rhs(&mut self) -> Option<(String, Ty)> {
        match self.r.below(21) {
            0 => {
                // A continuation under another name, alone or in a pair, or any value.
                let ks = self.ready(|t| matches!(t, Ty::Cont(..)));
                let t = self.ty();
                if ks.is_empty() {
                    return Some((self.last(&t)?, t));
                }
                let i = *self.r.pick(&ks);
                let u = self.env[i].ty.clone();
                let k = self.take(i);
                self.note("a continuation that is moved");
                if self.r.one_in(2) {
                    return Some((k, u));
                }
                let n = self.leaf(&Ty::Int)?;
                Some((
                    format!("({k}, {n})"),
                    Ty::Pair(Box::new(u), Box::new(Ty::Int)),
                ))
            }
            1 => {
                let t = self.ty();
                Some((self.last(&t)?, t))
            }
            2..=5 => self.call(),
            6 | 7 => self.perform(),
            8 => self.resume(),
            9 => self.reference(),
            10..=12 => self.world(),
            13 => {
                let (a, b) = (self.leaf(&Ty::Int)?, self.leaf(&Ty::Int)?);
                let op = *self.r.pick(&["+", "-", "*", "<", "=", "/"]);
                let b = if op == "/" { "2".into() } else { b };
                let t = if "<=".contains(op) { Ty::Bool } else { Ty::Int };
                Some((format!("({a} {op} {b})"), t))
            }
            14 => {
                let t = self.data();
                self.fuel /= 2;
                Some((format!("({})", self.body(&t)?), t))
            }
            15..=17 => {
                // The answer can be a function, as in a handler that passes a state (2.6).
                let t = match self.r.below(8) {
                    0 | 1 => Ty::Token,
                    2 => Ty::Pair(Box::new(Ty::Token), Box::new(self.data())),
                    3 => {
                        self.note("a handler whose answer is a function");
                        let e = self.part();
                        Ty::Fun(Box::new(Ty::Int), false, Box::new(self.data()), e)
                    }
                    _ => self.data(),
                };
                Some((self.handle(&t)?, t))
            }
            18 | 19 => self.call_value(),
            _ => self.polymorphic(),
        }
    }

    fn call(&mut self) -> Option<(String, Ty)> {
        let here = self.eff.clone();
        let fits = |s: &&Sig| s.eff.labels.is_subset(&here.labels);
        let sigs: Vec<Sig> = self.sigs.iter().filter(fits).cloned().collect();
        let own: Vec<Sig> = sigs
            .iter()
            .filter(|s| s.name.starts_with('f'))
            .cloned()
            .collect();
        let from = if own.is_empty() || self.r.one_in(3) {
            &sigs
        } else {
            &own
        };
        let mut s = self.r.pick(from).clone();
        let mut row = String::new();
        if s.eff.tail {
            // The row variable of the definition stands for a part of what is permitted here.
            // Without its own labels: a row counts how often it has each.
            let mut e = self.part();
            e.labels.retain(|l| !s.eff.labels.contains(l));
            if self.many(&e) && !s.many {
                return None;
            }
            self.note("a call of a definition with a row variable");
            row = format!("[; {}]", e.show());
            for t in &mut s.params {
                t.instance(&e);
            }
            s.ret.instance(&e);
            s.eff.tail = false;
            s.eff.add(&e);
        }
        let mut args = Vec::new();
        for t in &s.params {
            args.push(self.leaf(t)?);
        }
        self.done.add(&s.eff);
        if s.name.starts_with('f') {
            self.note("a call of a generated definition");
        }
        Some((format!("{}{row}({})", s.name, args.join(", ")), s.ret))
    }

    /// A call of a variable that holds a function.
    fn call_value(&mut self) -> Option<(String, Ty)> {
        let eff = self.eff.clone();
        let fs = self.ready(|t| matches!(t, Ty::Fun(_, _, _, e) if e.within(&eff)));
        if fs.is_empty() {
            return None;
        }
        let i = *self.r.pick(&fs);
        let Ty::Fun(a, _, b, e) = self.env[i].ty.clone() else {
            return None;
        };
        let f = self.take(i);
        let arg = self.leaf(&a)?;
        self.done.add(&e);
        self.note("a call of a function value");
        Some((format!("{f}({arg})"), *b))
    }

    fn polymorphic(&mut self) -> Option<(String, Ty)> {
        self.note("an instantiation");
        match self.r.below(4) {
            0 if self.r.one_in(8) => {
                // A function is not refinable, and this one is not accepted.
                let f = self.function(&Ty::Int, false, &Ty::Int, &Eff::default())?;
                let t = Ty::Fun(boxed(&Ty::Int), false, boxed(&Ty::Int), Eff::default());
                Some((format!("seen[{}]({f})", t.show()), t))
            }
            0 => {
                let t = self.data();
                let x = self.leaf(&t)?;
                let f = *self.r.pick(&["id", "seen"]);
                if f == "seen" {
                    self.note("an instance that refines the type of its argument");
                }
                Some((format!("{f}[{}]({x})", t.show()), t))
            }
            1 => {
                let n = self.leaf(&Ty::Int)?;
                let e = self.part();
                if self.many(&e) {
                    return None;
                }
                let body = self.function(&Ty::Unit, false, &Ty::Int, &e.with("Ask"))?;
                self.done.add(&e);
                Some((format!("withAsk({n}, {body})"), Ty::Int))
            }
            _ => {
                let (a, b, e) = (self.data(), self.data(), self.part());
                let f = self.function(&a, false, &b, &e)?;
                let x = self.leaf(&a)?;
                self.done.add(&e);
                let g = if self.many(&e) { "applyM" } else { "apply" };
                Some((
                    format!("{g}[{}, {}; {}]({f}, {x})", a.show(), b.show(), e.show()),
                    b,
                ))
            }
        }
    }

    fn perform(&mut self) -> Option<(String, Ty)> {
        let es: Vec<&'static str> = EFFECTS
            .into_iter()
            .filter(|l| self.eff.labels.contains(l))
            .collect();
        if es.is_empty() {
            return None;
        }
        let e = *self.r.pick(&es);
        let (op, arg, ret) = match e {
            "Ask" => ("ask", Ty::Unit, Ty::Int),
            "Tell" => ("tell", Ty::Int, Ty::Unit),
            "Lend" if self.r.one_in(2) => ("lend", Ty::Unit, Ty::Token),
            "Lend" => ("give", Ty::Token, Ty::Int),
            "Flip" => ("flip", Ty::Unit, Ty::Bool),
            _ => ("pick", Ty::List(Box::new(Ty::Int)), Ty::Int),
        };
        let arg = self.leaf(&arg)?;
        self.done.add(&Eff::of(&[e]));
        self.note(if FLIP.contains(&e) {
            "a multishot operation"
        } else {
            "a one-shot operation"
        });
        if FLIP.contains(&e) && self.env.iter().any(|v| v.ty.once()) {
            self.note("a multishot operation with a once-only variable in scope");
        }
        Some((format!("(do {e}.{op} ({arg}))"), ret))
    }

    fn resume(&mut self) -> Option<(String, Ty)> {
        let eff = self.eff.clone();
        let ks = self.ready(|t| matches!(t, Ty::Cont(_, _, _, e) if e.within(&eff)));
        if ks.is_empty() {
            return None;
        }
        let i = *self.r.pick(&ks);
        let Ty::Cont(many, a, b, e) = self.env[i].ty.clone() else {
            return None;
        };
        let k = self.take(i);
        let v = self.leaf(&a)?;
        self.done.add(&e);
        self.note(if many {
            "a resumption of a multishot continuation"
        } else {
            "a resumption of a one-shot continuation"
        });
        Some((format!("(resume {k}({v}))"), *b))
    }

    fn reference(&mut self) -> Option<(String, Ty)> {
        if !self.eff.labels.contains("ST") {
            return None;
        }
        let rs = self.ready(|t| matches!(t, Ty::Ref(_)));
        if rs.is_empty() {
            return None;
        }
        let i = *self.r.pick(&rs);
        let Ty::Ref(t) = self.env[i].ty.clone() else {
            return None;
        };
        let x = self.take(i);
        self.done.add(&Eff::of(&["ST"]));
        if self.r.one_in(2) {
            return Some((format!("get({x})"), *t));
        }
        Some((format!("put({x}, {})", self.leaf(&t)?), Ty::Unit))
    }

    /// The console and the files.
    fn world(&mut self) -> Option<(String, Ty)> {
        if !self.eff.labels.contains("IO") {
            return None;
        }
        self.done.add(&Eff::of(&["IO"]));
        if self.r.one_in(4) {
            let s = self.leaf(&Ty::Str)?;
            let c = self.var(&Ty::Console)?;
            return Some((format!("print({s}, {c})"), Ty::Unit));
        }
        let Some(h) = self.var(&Ty::File) else {
            return Some((self.leaf(&Ty::File)?, Ty::File));
        };
        self.note("a file that is used");
        Some(match self.r.below(3) {
            0 => (format!("closeFile({h})"), Ty::Unit),
            1 => (
                format!("writeFile({h}, {})", self.leaf(&Ty::Str)?),
                Ty::File,
            ),
            _ => (
                format!("readFile({h})"),
                Ty::Pair(Box::new(Ty::Str), Box::new(Ty::File)),
            ),
        })
    }

    /// `handle .. with ..`, of the type `ret`.
    fn handle(&mut self, ret: &Ty) -> Option<String> {
        // An effect that a definition performs, or any.
        let asked = self.sigs.iter().flat_map(|s| s.eff.labels.iter().copied());
        let asked: Vec<&'static str> = asked.filter(|l| EFFECTS.contains(l)).collect();
        let l = if asked.is_empty() || self.r.one_in(3) {
            *self.r.pick(&EFFECTS)
        } else {
            *self.r.pick(&asked)
        };
        let many = FLIP.contains(&l);
        let t = if self.r.one_in(4) {
            Ty::Token
        } else {
            self.data()
        };
        let outer = self.eff.clone();
        let before = std::mem::take(&mut self.done);
        self.eff = outer.with(l);
        self.fuel = self.fuel * 2 / 3;
        let body = self.body(&t);
        self.eff = outer.clone();
        let mut done = std::mem::replace(&mut self.done, before);
        let body = body?;
        done.labels.remove(l);
        // The clauses can be run by the continuation, so its row has what they perform. They perform
        // something multishot only if the body does.
        let mut row = outer.clone();
        row.labels.remove(l);
        if !self.many(&done) {
            row.labels.retain(|l| !FLIP.contains(l));
            row.tail &= !self.many_tail;
        }
        let ops: &[(&str, Ty, Ty)] = match l {
            "Ask" => &[("ask", Ty::Unit, Ty::Int)],
            "Tell" => &[("tell", Ty::Int, Ty::Unit)],
            "Lend" => &[("lend", Ty::Unit, Ty::Token), ("give", Ty::Token, Ty::Int)],
            "Flip" => &[("flip", Ty::Unit, Ty::Bool)],
            _ => &[("pick", Ty::List(Box::new(Ty::Int)), Ty::Int)],
        };
        let x = self.name("x");
        let fuel = self.fuel / 2;
        let back = self.apart(&row, |g| {
            g.bind(&x, &t);
            g.fuel = fuel / 2;
            g.body(ret)
        })?;
        let mut clauses = vec![format!("return({x}) => {back}")];
        for (op, a, b) in ops {
            let (u, k) = (self.name("u"), self.name("k"));
            let clause = self.apart(&row, |g| {
                g.bind(&u, a);
                g.bind(&k, &Ty::Cont(many, boxed(b), boxed(ret), row.clone()));
                g.fuel = fuel.max(2);
                // Most clauses go on with the computation, and some go on twice.
                if g.r.one_in(6) {
                    g.note("a clause that may drop its continuation");
                    return g.body(ret);
                }
                let v = g.leaf(b)?;
                let i = g.env.iter().position(|v| v.name == k)?;
                if many && g.r.one_in(2) {
                    g.note("a continuation resumed twice");
                    let w = g.leaf(b)?;
                    let first = g.name("v");
                    return Some(format!("let {first} = resume {k}({w}) in resume {k}({v})"));
                }
                g.take(i);
                if g.r.one_in(2) {
                    g.note("a clause that ends with a resumption");
                    return Some(format!("resume {k}({v})"));
                }
                // The clause goes on after the computation ends, or before it does.
                if g.r.one_in(2) {
                    g.note("a clause that goes on after a resumption");
                    if g.many(&row) {
                        for v in &mut g.env {
                            v.gone |= v.once;
                        }
                    }
                    let y = g.name("v");
                    g.bind(&y, ret);
                    return Some(format!("let {y} = resume {k}({v}) in {}", g.body(ret)?));
                }
                g.env[i].gone = false;
                g.note("a clause that keeps its continuation for later");
                if g.r.one_in(2) {
                    let (j, n) = (g.name("v"), g.leaf(&Ty::Int)?);
                    let kt = g.env[i].ty.clone();
                    g.take(i);
                    g.note("a continuation that is moved");
                    let other = g.name("v");
                    g.bind(&j, &kt);
                    g.bind(&other, &Ty::Int);
                    return Some(format!(
                        "let {j}{n} = ({k}, {n}) in match {j}{n} with | ({j}, {other}) => {} end",
                        g.body(ret)?
                    ));
                }
                let j = g.name("v");
                let kt = g.env[i].ty.clone();
                g.take(i);
                g.bind(&j, &kt);
                let v = g.leaf(b)?;
                let last = g.env.iter().position(|v| v.name == j)?;
                g.take(last);
                Some(format!("let {j} = {k} in resume {j}({v})"))
            })?;
            clauses.push(format!("{op}({u}, {k}) => {clause}"));
        }
        done.add(&row);
        self.done.add(&done);
        self.note(if many {
            "a multishot handler"
        } else {
            "a one-shot handler"
        });
        let handler = format!("handler {l} {{ | {} }}", clauses.join(" | "));
        if self.r.one_in(4) {
            self.note("a handler in a variable");
            let h = self.name("h");
            let ty = Ty::Hnd(l, boxed(&t), boxed(ret), row).show();
            return Some(format!(
                "(let {h}: {ty} = {handler} in handle ({body}) with {h})"
            ));
        }
        Some(format!("(handle ({body}) with {handler})"))
    }

    /// `let x:0 = .. in`: what ends and performs nothing (C.3).
    fn erased(&mut self) -> Option<String> {
        let z = self.name("z");
        let n = self.leaf(&Ty::Int)?;
        let (text, ty) = match self.r.below(9) {
            0 => (n, Ty::Int),
            5 if self.eff.labels.contains("IO") && self.r.one_in(4) => {
                // An effect, and not accepted.
                let c = self.leaf(&Ty::Console)?;
                (format!("print(\"z\", {c})"), Ty::Unit)
            }
            6 if self.r.one_in(5) => {
                // Not total, and not accepted, wherever it is.
                let bad = format!("id[Int]({n})");
                let texts = [
                    format!("made({bad})"),
                    format!("if {n} > 0 then {bad} else 0"),
                    format!("(let q = id[Int] in q({n}))"),
                    bad,
                ];
                (self.r.pick(&texts).clone(), Ty::Int)
            }
            6 | 7 => {
                self.note("an erased computation with parts");
                let texts = [
                    format!("made({n} - 1)"),
                    format!("same[Int](made({n}))"),
                    format!("if {n} > 0 then made({n}) else -{n}"),
                    format!("(if {n} = 0 then (let q = same[Int]({n}) in q + 1) else 1)"),
                    format!("match ({n}, 2) with | (1, y) => y + 1 | (x, _) => made(x) end"),
                ];
                (self.r.pick(&texts).clone(), Ty::Int)
            }
            1 if self.r.one_in(6) => {
                // This one spends a value, and is not accepted.
                let t = self.leaf(&Ty::Token)?;
                (format!("eat({t})"), Ty::Int)
            }
            1 => {
                self.note("an erased call of a total definition that matches on an affine type");
                (format!("made({n})"), Ty::Int)
            }
            2 => (format!("same[Int]({n})"), Ty::Int),
            // Multiplicity 0 does not fit a once-only type, and this one is not accepted.
            3 if self.r.one_in(6) => (format!("mint({n})"), Ty::Token),
            3 => (
                format!("({n}, true)"),
                Ty::Pair(Box::new(Ty::Int), Box::new(Ty::Bool)),
            ),
            4 => (format!("plain({n}, {n})"), Ty::Int),
            _ => {
                let f = self.function(&Ty::Token, false, &Ty::Int, &Eff::default())?;
                (
                    f,
                    Ty::Fun(
                        Box::new(Ty::Token),
                        false,
                        Box::new(Ty::Int),
                        Eff::default(),
                    ),
                )
            }
        };
        self.note("a binding of multiplicity 0");
        self.bind(&z, &ty);
        self.env.last_mut().expect("bound").erased = true;
        Some(format!("let {z}:0 = {text} in\n  "))
    }

    /// A call that is given a variable at multiplicity 0, which it may not use.
    fn ghost(&mut self) -> Option<(String, Ty)> {
        let vars = self.env.iter().filter(|v| v.ty == Ty::Int);
        let vars: Vec<String> = vars.map(|v| v.name.clone()).collect();
        if vars.is_empty() {
            return None;
        }
        let x = self.r.pick(&vars).clone();
        let n = self.leaf(&Ty::Int)?;
        self.note("an argument of multiplicity 0");
        Some((format!("plain({x}, {n})"), Ty::Int))
    }

    /// The last expression of a body. Its type is written if it may not be known from it.
    fn last(&mut self, t: &Ty) -> Option<String> {
        let text = self.leaf(t)?;
        if t.needs_writing() || text.contains("Nil") || text.contains("None") {
            let x = self.name("v");
            return Some(format!("(let {x}: {} = {text} in {x})", t.show()));
        }
        Some(text)
    }

    /// An expression of the type `t`, as a sequence of bindings.
    fn body(&mut self, t: &Ty) -> Option<String> {
        if self.fuel == 0 {
            return self.last(t);
        }
        self.fuel -= 1;
        for _ in 0..4 {
            let depth = self.env.len();
            let out = match self.r.below(12) {
                0 => self.attempt(|g| g.last(t)),
                1 => self.attempt(|g| {
                    let zero = g.erased()?;
                    Some(format!("{zero}{}", g.body(t)?))
                }),
                2 | 3 => self.attempt(|g| g.branch(t)),
                4 | 5 => self.attempt(|g| g.matching(t)),
                _ => self.attempt(|g| g.binding(t)),
            };
            self.env.truncate(depth);
            if out.is_some() {
                return out;
            }
        }
        self.last(t)
    }

    fn binding(&mut self, t: &Ty) -> Option<String> {
        let before = std::mem::take(&mut self.done);
        let rhs = if self.r.one_in(12) {
            self.ghost()
        } else {
            self.rhs()
        };
        let done = std::mem::replace(&mut self.done, before);
        let (rhs, u) = rhs?;
        self.done.add(&done);
        if self.many(&done) && !(self.sloppy && self.r.one_in(2)) {
            // The gate.
            for v in &mut self.env {
                v.gone |= v.once;
            }
        }
        if u == Ty::Unit && self.r.one_in(2) {
            return Some(format!("{rhs};\n  {}", self.body(t)?));
        }
        if let Ty::Pair(a, b) = &u
            && self.r.one_in(2)
        {
            let (x, y) = (self.name("v"), self.name("v"));
            self.bind(&x, a);
            self.bind(&y, b);
            return Some(format!("let ({x}, {y}) = {rhs} in\n  {}", self.body(t)?));
        }
        let x = self.name("v");
        self.bind(&x, &u);
        let ann = if u.needs_writing() || self.r.one_in(4) {
            format!(": {}", u.show())
        } else {
            String::new()
        };
        Some(format!("let {x}{ann} = {rhs} in\n  {}", self.body(t)?))
    }

    /// Alternatives: each begins with the same variables, and what one uses is gone after all.
    fn arms<const N: usize>(
        &mut self,
        t: &Ty,
        binders: [&[(String, Ty)]; N],
    ) -> Option<[String; N]> {
        let start = self.env.clone();
        let mut end = start.clone();
        let fuel = self.fuel / 2;
        let mut out = std::array::from_fn(|_| String::new());
        for (bs, text) in binders.iter().zip(&mut out) {
            self.env.clone_from(&start);
            self.fuel = fuel;
            for (x, u) in *bs {
                self.bind(x, u);
            }
            *text = self.body(t)?;
            for (a, b) in end.iter_mut().zip(&self.env) {
                a.gone |= b.gone;
            }
        }
        self.env = end;
        Some(out)
    }

    fn branch(&mut self, t: &Ty) -> Option<String> {
        let c = self.leaf(&Ty::Bool)?;
        let [a, b] = self.arms(t, [&[], &[]])?;
        self.note("a branch");
        Some(format!("(if {c} then {a} else {b})"))
    }

    fn matching(&mut self, t: &Ty) -> Option<String> {
        let xs = self.ready(|t| {
            matches!(
                t,
                Ty::Token | Ty::Purse | Ty::Shape | Ty::Pair(..) | Ty::List(_) | Ty::Option(_)
            )
        });
        if xs.is_empty() {
            return None;
        }
        let i = *self.r.pick(&xs);
        let u = self.env[i].ty.clone();
        let s = self.take(i);
        let (x, y) = (self.name("m"), self.name("m"));
        let b = |x: &String, t: &Ty| (x.clone(), t.clone());
        Some(match &u {
            Ty::Token => {
                self.note("a match on an affine value");
                let [e1, e2] = self.arms(t, [&[b(&x, &Ty::Int)], &[]])?;
                format!("match {s} with | Token({x}) => {e1} | Burnt => {e2} end")
            }
            Ty::Purse => {
                self.note("a match on an affine value");
                if self.r.one_in(2) {
                    let [e1, e2] = self.arms(t, [&[b(&y, &Ty::Int)], &[b(&x, &Ty::Purse)]])?;
                    return Some(format!(
                        "match {s} with | Purse(Burnt, {y}) => {e1} | {x} => {e2} end"
                    ));
                }
                let [e] = self.arms(t, [&[b(&x, &Ty::Token), b(&y, &Ty::Int)]])?;
                format!("match {s} with | Purse({x}, {y}) => {e} end")
            }
            Ty::Shape => {
                let [e1, e2] = self.arms(t, [&[], &[b(&x, &Ty::Int), b(&y, &Ty::Int)]])?;
                format!("match {s} with | Dot => {e1} | Line({x}, {y}) => {e2} end")
            }
            Ty::Pair(a, c) => {
                let [e] = self.arms(t, [&[b(&x, a), b(&y, c)]])?;
                format!("match {s} with | ({x}, {y}) => {e} end")
            }
            Ty::List(a) => {
                let [e1, e2] = self.arms(t, [&[], &[b(&x, a), b(&y, &u)]])?;
                format!("match {s} with | Nil => {e1} | Cons({x}, {y}) => {e2} end")
            }
            Ty::Option(a) => {
                let [e1, e2] = self.arms(t, [&[], &[b(&x, a)]])?;
                format!("match {s} with | None => {e1} | Some({x}) => {e2} end")
            }
            _ => return None,
        })
    }
}
