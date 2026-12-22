//! Compiled patterns (A.7, step 5) against a matcher that reads the patterns as they are written.
//!
//! The programs are made at random from a fixed seed: matches of nested patterns on integers,
//! booleans, strings, pairs, a datatype and an affine datatype. Each arm gives its number and its
//! variables, and consumes each once-only value in them on the way, so a wrong arm, a wrong part and a
//! value that the match has already consumed all show.

mod common;

use common::{core, show};
use std::fmt::Write;
use verai_eval::{Machine, NoHost, Rehearsal, Value};

struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        // The generator of Knuth's MMIX; its high bits are the good ones.
        self.0 = self.0.wrapping_mul(6364136223846793005);
        self.0 = self.0.wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

#[derive(Clone)]
enum Ty {
    Int,
    Bool,
    Str,
    /// `Tree`, or `Box`, which is affine.
    Data(&'static str),
    Pair(Box<Ty>, Box<Ty>),
}

/// The constructors of the two datatypes, with their fields.
fn ctors(data: &str) -> Vec<(&'static str, Vec<Ty>)> {
    let own = |d| Ty::Data(d);
    match data {
        "Tree" => vec![
            ("Leaf", vec![]),
            ("Node", vec![own("Tree"), Ty::Int, own("Tree")]),
        ],
        _ => vec![
            ("Empty", vec![]),
            ("Full", vec![Ty::Int]),
            ("Both", vec![own("Box"), own("Box")]),
        ],
    }
}

const DECLS: &str = "
type Tree = Leaf | Node(Tree, Int, Tree)
affine type Box = Empty | Full(Int) | Both(Box, Box)
def again(b: Box) : Box = match b with
  | Empty => Empty | Full(n) => Full(n) | Both(a, b) => Both(again(a), again(b)) end
";

/// An expression with the value of `x`, of type `t`, that consumes every once-only value in it.
fn consume(x: &str, t: &Ty) -> String {
    match t {
        Ty::Data("Box") => format!("again({x})"),
        Ty::Pair(a, b) => {
            let (l, r) = (format!("{x}l"), format!("{x}r"));
            let (a, b) = (consume(&l, a), consume(&r, b));
            format!("(let ({l}, {r}) = {x} in ({a}, {b}))")
        }
        _ => x.into(),
    }
}

fn ty(r: &mut Random, depth: u64) -> Ty {
    match r.below(if depth == 0 { 6 } else { 9 }) {
        0 => Ty::Int,
        1 => Ty::Bool,
        2 => Ty::Str,
        3 => Ty::Data("Tree"),
        4 | 5 => Ty::Data("Box"),
        _ => Ty::Pair(Box::new(ty(r, depth - 1)), Box::new(ty(r, depth - 1))),
    }
}

fn ty_text(t: &Ty) -> String {
    match t {
        Ty::Int => "Int".into(),
        Ty::Bool => "Bool".into(),
        Ty::Str => "Str".into(),
        Ty::Data(d) => d.to_string(),
        Ty::Pair(a, b) => format!("({}, {})", ty_text(a), ty_text(b)),
    }
}

/// A pattern or a value. A value has no `Any` and no `Var`.
enum Shape {
    Any,
    Var(String),
    /// A literal or a constructor without fields.
    Word(String),
    Con(&'static str, Vec<Shape>),
    Pair(Box<Shape>, Box<Shape>),
}

/// A random value of type `t`, or a pattern if there are `vars`, which gets the types of its
/// variables.
fn shape(r: &mut Random, t: &Ty, depth: u64, vars: &mut Option<Vec<Ty>>) -> Shape {
    if let Some(types) = vars {
        match r.below(if depth == 0 { 2 } else { 5 }) {
            0 => return Shape::Any,
            1 => {
                types.push(t.clone());
                return Shape::Var(format!("x{}", types.len()));
            }
            _ => {}
        }
    }
    let depth = depth.saturating_sub(1);
    match t {
        Ty::Int => Shape::Word(r.below(3).to_string()),
        Ty::Bool => Shape::Word((r.below(2) == 0).to_string()),
        Ty::Str => Shape::Word(["\"\"", "\"a\"", "\"b\""][r.below(3) as usize].into()),
        Ty::Pair(a, b) => Shape::Pair(
            Box::new(shape(r, a, depth, vars)),
            Box::new(shape(r, b, depth, vars)),
        ),
        Ty::Data(d) => {
            let mut cs = ctors(d);
            let n = if depth == 0 { 1 } else { cs.len() as u64 };
            let (name, fields) = cs.swap_remove(r.below(n) as usize);
            if fields.is_empty() {
                return Shape::Word(name.into());
            }
            let fields = fields.iter().map(|t| shape(r, t, depth, vars)).collect();
            Shape::Con(name, fields)
        }
    }
}

fn text(s: &Shape) -> String {
    match s {
        Shape::Any => "_".into(),
        Shape::Var(x) => x.clone(),
        Shape::Word(w) => w.clone(),
        Shape::Con(c, xs) => {
            let xs: Vec<String> = xs.iter().map(text).collect();
            format!("{c}({})", xs.join(", "))
        }
        Shape::Pair(a, b) => format!("({}, {})", text(a), text(b)),
    }
}

/// Matches `v` against `p`, and adds what each variable of `p` stands for, in order.
fn matches(p: &Shape, v: &Shape, found: &mut Vec<String>) -> bool {
    match (p, v) {
        (Shape::Any, _) => true,
        (Shape::Var(_), v) => {
            found.push(text(v));
            true
        }
        (Shape::Word(a), Shape::Word(b)) => a == b,
        (Shape::Con(c, ps), Shape::Con(d, vs)) => {
            c == d && ps.iter().zip(vs).all(|(p, v)| matches(p, v, found))
        }
        (Shape::Pair(a, b), Shape::Pair(c, d)) => matches(a, c, found) && matches(b, d, found),
        _ => false,
    }
}

/// What arm `arm` of the match `n` gives: a value of `R{n}`, which has a constructor for each arm.
fn result(n: usize, arm: usize, parts: impl DoubleEndedIterator<Item = String>) -> String {
    let parts = parts
        .rev()
        .fold("()".to_string(), |r, p| format!("({p}, {r})"));
    format!("A{n}_{arm}({parts})")
}

#[test]
fn compiled_patterns_choose_the_arm_and_the_parts_that_the_source_says() {
    let mut r = Random(20261221);
    let mut src = DECLS.to_string();
    let mut wanted = Vec::new();
    for n in 0..400 {
        let t = ty(&mut r, 2);
        let arms = 1 + r.below(5) as usize;
        let mut pats: Vec<(Shape, Vec<Ty>)> = Vec::new();
        for _ in 0..arms {
            let mut vars = Some(Vec::new());
            let p = shape(&mut r, &t, 4, &mut vars);
            pats.push((p, vars.unwrap_or_default()));
        }
        pats.push((Shape::Var("x1".into()), vec![t.clone()]));
        let ctors = pats.iter().enumerate().map(|(i, (_, vars))| {
            let parts = vars.iter().rev().map(ty_text);
            let parts = parts.fold("Unit".to_string(), |r, t| format!("({t}, {r})"));
            format!("A{n}_{i}({parts})")
        });
        let ctors: Vec<String> = ctors.collect();
        let _ = writeln!(src, "affine type R{n} = {}", ctors.join(" | "));
        let _ = write!(src, "def m{n}(v: {}) : R{n} = match v with", ty_text(&t));
        for (i, (p, vars)) in pats.iter().enumerate() {
            let vars = (1..).zip(vars);
            let vars: Vec<String> = vars.map(|(n, t)| consume(&format!("x{n}"), t)).collect();
            let body = result(n, i, vars.into_iter());
            let _ = write!(src, " | {} => {body}", text(p));
        }
        src.push_str(" end\n");
        for k in 0..8 {
            let v = shape(&mut r, &t, 4, &mut None);
            let _ = writeln!(src, "def t{n}_{k}() : R{n} = m{n}({})", text(&v));
            let want = pats.iter().enumerate().find_map(|(i, (p, _))| {
                let mut found = Vec::new();
                matches(p, &v, &mut found).then(|| result(n, i, found.into_iter()))
            });
            wanted.push((format!("t{n}_{k}"), want.expect("the last arm matches")));
        }
    }
    // What an arm takes whole is built again, so it is used once also by the count of uses.
    let main = "def main() : Unit = ()";
    let whole = verai_elab::check("", &[&src, main]);
    assert!(whole.is_ok(), "{:?}\n{src}", whole.map(|_| ()));
    let p = core(&[&src]);
    let (mut host, mut world) = (NoHost, Rehearsal::default());
    let mut m = Machine::new(&p, p.digest(), &mut host, &mut world).expect("not changed");
    let mut arms = std::collections::BTreeMap::new();
    for (def, want) in &wanted {
        let got = show(m.call(def, vec![Value::Unit]));
        assert_eq!(got, *want, "{def} of:\n{src}");
        let arm = want.split(['_', '(']).nth(1).expect("an arm");
        *arms.entry(arm).or_insert(0) += 1;
    }
    // The programs would test little if one arm took almost everything.
    assert!(
        arms.len() >= 5 && arms.values().all(|n| *n < 2400),
        "{arms:?}"
    );
}
