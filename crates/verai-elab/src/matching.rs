//! The compilation of nested patterns to core matches, one constructor level at a time, left to
//! right (A.7, step 5).
//!
//! The arms of a source `match` are the rows of a matrix whose columns are the parts of the
//! scrutinee still to be looked at. The first row decides the next column: the leftmost one where
//! its pattern asks for something. The rows are then split by what that part can be. A row that asks
//! for nothing more is the arm that is taken, so the first arm that matches wins, as in the source.
//!
//! An arm can end up in several places of the result. Its body is elaborated once and shared, and
//! duplicating it does not change what a program uses, because usage over alternatives is a maximum
//! (2.2).
//!
//! A match on a value of an affine datatype consumes it (B.4), so an arm that wants that value whole,
//! as `x` in `| A(1) => ... | x => f(x)`, cannot have it any more. It gets one built again from the
//! constructor and the fields that the matches before it found.
//!
//! A match on Bool becomes an `if`, and `()` asks for nothing: rule (MatchLit) wants a
//! wildcard after the literals, which these two do not need.

use crate::Elab;
use crate::infer::{BOOL, INT, Origin, STR, unknown};
use std::sync::Arc;
use verai_core::{Arm, Atom, CorePat, Id, Lit, Term, TermKind, Type};
use verai_syntax::ast::{self, Pat, PatKind};
use verai_syntax::{Code, Diag, Span};

/// How many nodes the compilation of one match may produce. Splitting can multiply the arms, so a
/// short match could give a core term of any size.
const MAX_NODES: usize = 100_000;
/// How deep the compilation of one match may nest.
const MAX_DEPTH: usize = 10_000;

/// A pattern with its names resolved.
enum P {
    /// Asks for nothing: `_`, or `()`.
    Any,
    Var(Id),
    Con(Id, String, Vec<P>),
    Pair(Box<P>, Box<P>),
    Lit(Lit),
}

static ANY: P = P::Any;

/// One arm during the compilation: what it still asks, what it has bound, and which arm it is.
#[derive(Clone)]
struct Row<'p> {
    pats: Vec<&'p P>,
    binds: Vec<(Id, Atom)>,
    arm: usize,
}

/// What is known about a part of the scrutinee, to describe a missing case.
enum Fact {
    /// A constructor with the names of its fields, and whether its datatype is affine.
    Con(Id, Vec<Id>, bool),
    Pair(Id, Id),
    Bool(bool),
}

struct Cx<'c> {
    span: Span,
    bodies: &'c [(Arc<Term>, Span)],
    used: Vec<bool>,
    facts: Vec<(Atom, Fact)>,
    root: Atom,
    nodes: usize,
    depth: usize,
    failed: bool,
}

/// The pattern of the first component of a pair, or of the second.
pub(crate) fn pair(x: Id, first: bool) -> CorePat {
    if first {
        CorePat::Pair(x, Id::wildcard())
    } else {
        CorePat::Pair(Id::wildcard(), x)
    }
}

impl<'a> Elab<'a> {
    /// The match of `scrut`, a value of the type `scrut_ty`, and its type: `want` if one is expected,
    /// and otherwise the one that its arms have in common.
    pub(crate) fn match_(
        &mut self,
        span: Span,
        scrut: Atom,
        scrut_ty: &Type,
        arms: &'a [ast::Arm],
        want: Option<&Type>,
    ) -> (Term, Type) {
        let mark = self.order;
        let mut ty = want.cloned();
        let mut pats = Vec::new();
        let mut bodies = Vec::new();
        for arm in arms {
            let depth = self.scope.len();
            pats.push(self.pattern(&arm.pat, depth, scrut_ty));
            let (body, found) = self.tail(&arm.body, want);
            bodies.push((body, arm.pat.span));
            self.scope.truncate(depth);
            if want.is_none() {
                let found = self.leave(&found, mark, arm.body.span);
                ty = Some(match ty {
                    Some(t) => self.common(&t, &found, arm.body.span),
                    None => found,
                });
            }
        }
        let rows = pats.iter().enumerate();
        let rows = rows
            .map(|(arm, p)| Row {
                pats: vec![p],
                binds: Vec::new(),
                arm,
            })
            .collect();
        let mut cx = Cx {
            span,
            bodies: &bodies,
            used: vec![false; arms.len()],
            facts: Vec::new(),
            root: scrut.clone(),
            nodes: 0,
            depth: 0,
            failed: false,
        };
        let t = self.compile(&mut cx, &[scrut], rows);
        if !cx.failed {
            for (used, (_, at)) in cx.used.iter().zip(&bodies) {
                if !used {
                    let msg = "no value reaches this arm: the ones before it match first";
                    self.warnings.push(Diag::new(Code::W208, *at, msg));
                }
            }
        }
        let t = Term::new(t.kind.clone(), t.span);
        (t, ty.unwrap_or_else(unknown))
    }

    /// Resolves a pattern for values of the type `ty` and binds its variables, which are those of the
    /// scope from `first` on.
    fn pattern(&mut self, p: &'a Pat, first: usize, ty: &Type) -> P {
        match &p.kind {
            PatKind::Wildcard => P::Any,
            PatKind::Unit => self.of_type(P::Any, &Type::UNIT, ty, p.span),
            PatKind::Var(x) => {
                if self.scope[first..].iter().any(|(n, _)| *n == x.text) {
                    self.duplicate("pattern variable", x);
                }
                let x = self.bind(&x.text);
                self.declare(&x, ty.clone());
                P::Var(x)
            }
            PatKind::Int(n) => {
                let l = P::Lit(Lit::Int(crate::types::int(n)));
                self.of_type(l, &INT, ty, p.span)
            }
            PatKind::Str(s) => {
                let l = P::Lit(Lit::Str(s.as_str().into()));
                self.of_type(l, &STR, ty, p.span)
            }
            PatKind::Bool(b) => self.of_type(P::Lit(Lit::Bool(*b)), &BOOL, ty, p.span),
            PatKind::Ctor { name, args } => {
                let problems = self.problems.len();
                let id = self.ctor(name, args.len());
                let types = if self.problems.len() == problems {
                    self.field_types(name, ty, p.span)
                } else {
                    Vec::new()
                };
                let mut types = types.into_iter().chain(std::iter::repeat_with(unknown));
                let ps = args.iter().zip(&mut types);
                let ps = ps.map(|(p, t)| self.pattern(p, first, &t)).collect();
                match self.ctors.get(&name.text) {
                    Some(c) if self.problems.len() == problems => P::Con(id, c.data.clone(), ps),
                    // Reported; the arm then matches anything, so that nothing else is.
                    _ => P::Any,
                }
            }
            PatKind::Tuple(items) if items.len() > MAX_DEPTH => {
                self.not_yet(p.span, "this pattern has too many parts");
                P::Any
            }
            PatKind::Tuple(items) => {
                let mut rest = ty.clone();
                let mut ps = Vec::new();
                for (i, q) in items.iter().enumerate() {
                    if i + 1 == items.len() {
                        ps.push(self.pattern(q, first, &rest));
                        break;
                    }
                    let (a, b) = self.pair_type(&rest, p.span);
                    ps.push(self.pattern(q, first, &a));
                    rest = b;
                }
                let mut p = ps.pop().unwrap_or(P::Any);
                while let Some(q) = ps.pop() {
                    p = P::Pair(Box::new(q), Box::new(p));
                }
                p
            }
        }
    }

    /// `p`, a pattern for values of the type `own`, where those of the type `ty` are matched (E-401).
    fn of_type(&mut self, p: P, own: &Type, ty: &Type, at: Span) -> P {
        let problems = self.problems.len();
        self.fits(own, ty, at);
        if self.problems.len() == problems {
            p
        } else {
            P::Any
        }
    }

    /// The types of the fields of the constructor `name` in a value of the type `ty`. The value has to
    /// be of its datatype (E-401).
    fn field_types(&mut self, name: &ast::Name, ty: &Type, at: Span) -> Vec<Type> {
        let Some(info) = self.fields.get(&name.text).cloned() else {
            return Vec::new();
        };
        let origin = || Origin::Ctor(name.text.clone());
        let params = info.params.iter();
        let own = params.map(|_| self.solver.fresh(at, origin())).collect();
        let own = Type::Data(info.data.clone(), own);
        self.fits(&own, ty, at);
        info.types(&own)
    }

    /// The types of the fields of the part `occ` of a scrutinee when its constructor is `c`.
    fn parts(&self, occ: &Atom, c: &Id) -> Vec<Type> {
        let info = self.fields.get(c.as_str());
        info.map(|i| i.types(&self.atom_ty(occ)))
            .unwrap_or_default()
    }

    fn compile(&mut self, cx: &mut Cx<'_>, occs: &[Atom], rows: Vec<Row<'_>>) -> Arc<Term> {
        cx.nodes += 1;
        if (cx.nodes > MAX_NODES || cx.depth > MAX_DEPTH) && !cx.failed {
            cx.failed = true;
            self.not_yet(cx.span, "this match is too large to be compiled");
        }
        let Some(first) = rows.first() else {
            if !cx.failed {
                cx.failed = true;
                let msg = format!("no arm of this match covers `{}`", cx.missing());
                self.error(Code::E207, cx.span, msg);
            }
            return cx.nothing();
        };
        if cx.failed {
            return cx.nothing();
        }
        let asks = |p: &&P| !matches!(p, P::Any | P::Var(_));
        let Some(c) = first.pats.iter().position(asks) else {
            return self.leaf(cx, first, occs);
        };
        cx.depth += 1;
        let facts = cx.facts.len();
        let t = match first.pats[c] {
            P::Con(_, data, _) => self.split_data(cx, occs, &rows, c, data),
            P::Pair(..) => self.split_pair(cx, occs, &rows, c),
            P::Lit(Lit::Bool(_)) => self.split_bool(cx, occs, &rows, c),
            _ => self.split_lit(cx, occs, &rows, c),
        };
        cx.facts.truncate(facts);
        cx.depth -= 1;
        t.unwrap_or_else(|| {
            if !cx.failed {
                cx.failed = true;
                let msg = "the arms of this match have patterns of different types";
                self.error(Code::E401, cx.span, msg);
            }
            cx.nothing()
        })
    }

    /// The arm of `row`, with its variables bound to the parts of the scrutinee.
    fn leaf(&mut self, cx: &mut Cx<'_>, row: &Row<'_>, occs: &[Atom]) -> Arc<Term> {
        cx.used[row.arm] = true;
        let (body, span) = cx.bodies[row.arm].clone();
        let mut binds = row.binds.clone();
        for (p, occ) in row.pats.iter().zip(occs) {
            if let P::Var(x) = p {
                binds.push((x.clone(), occ.clone()));
            }
        }
        // A part that already has the name of the variable needs no binding.
        binds.retain(|(x, occ)| !matches!(occ, Atom::Var(y) if y == x));
        let mut consumed = cx.facts.iter();
        let consumed = consumed.any(|(_, f)| matches!(f, Fact::Con(_, _, true)));
        let mut lets = Vec::new();
        for (x, occ) in binds {
            let built = consumed.then(|| self.build(cx, &occ, &mut lets));
            lets.push((x, built.flatten().unwrap_or(TermKind::Atom(occ))));
        }
        lets.into_iter().rev().fold(body, |body, (x, rhs)| {
            let rhs = Term::new(rhs, span);
            let t = self.atom_ty(&Atom::Var(x.clone()));
            let kind = TermKind::Let {
                x,
                m: self.ceiling(&t),
                ty: self.needs_type(&rhs, &t).then_some(t),
                rhs: Arc::new(rhs),
                body,
            };
            cx.term(kind)
        })
    }

    /// The value `at` built again, its parts being bound in `lets`. `None` if no match has consumed
    /// it, nor a value that a pair `at` holds.
    fn build(
        &mut self,
        cx: &mut Cx<'_>,
        at: &Atom,
        lets: &mut Vec<(Id, TermKind)>,
    ) -> Option<TermKind> {
        cx.nodes += 1;
        let xs = match cx.fact(at)? {
            Fact::Con(_, xs, true) => xs.clone(),
            Fact::Pair(x, y) => vec![x.clone(), y.clone()],
            _ => return None,
        };
        let mut intact = true;
        let mut args = Vec::new();
        for x in xs {
            let x = Atom::Var(x);
            args.push(match self.build(cx, &x, lets) {
                None => x,
                Some(t) => {
                    intact = false;
                    let ty = self.atom_ty(&x);
                    let x = self.fresh();
                    self.declare(&x, ty);
                    lets.push((x.clone(), t));
                    Atom::Var(x)
                }
            });
        }
        match (cx.fact(at)?, &args[..]) {
            (Fact::Con(c, ..), _) => {
                let ctor = c.clone();
                Some(TermKind::Con { ctor, args })
            }
            (Fact::Pair(..), [x, y]) if !intact => Some(TermKind::Pair(x.clone(), y.clone())),
            _ => None,
        }
    }

    /// True if matching a value against `p` consumes it, or a value that a pair holds.
    fn consumes(&self, p: &P) -> bool {
        let mut todo = vec![p];
        while let Some(p) = todo.pop() {
            match p {
                P::Con(_, data, _) if self.datas.get(data).is_some_and(|d| d.affine) => {
                    return true;
                }
                P::Pair(a, b) => todo.extend([&**a, &**b]),
                _ => {}
            }
        }
        false
    }

    /// The names of the fields of a constructor or pair: the variable that a row gives the field, a
    /// fresh one if some row looks further into it, or `_` if no row does. With `whole`, none is `_`.
    /// The fields have the types `tys`.
    fn field_names(&mut self, rows: &[Row<'_>], c: usize, tys: &[Type], whole: bool) -> Vec<Id> {
        let unused = |r: &Row<'_>, j: usize| matches!(r.pats[j], P::Any);
        (c..)
            .zip(tys)
            .map(|(j, ty)| {
                // A variable is not the name of a part that may be consumed: it stands for another
                // value then.
                let consumed = rows.iter().any(|r| self.consumes(r.pats[j]));
                let named = rows.iter().find_map(|r| match r.pats[j] {
                    P::Var(x) => Some(x.clone()),
                    _ => None,
                });
                match named {
                    Some(x) if !consumed => x,
                    _ if !whole && rows.iter().all(|r| unused(r, j)) => Id::wildcard(),
                    _ => {
                        let x = self.fresh();
                        self.declare(&x, ty.clone());
                        x
                    }
                }
            })
            .collect()
    }

    fn split_data(
        &mut self,
        cx: &mut Cx<'_>,
        occs: &[Atom],
        rows: &[Row<'_>],
        c: usize,
        data: &str,
    ) -> Option<Arc<Term>> {
        // The constructors that the rows name, in the order in which they first do.
        let mut named: Vec<(&Id, usize)> = Vec::new();
        for r in rows {
            match r.pats[c] {
                P::Con(id, d, ps) if d == data => {
                    if !named.iter().any(|(n, _)| *n == id) {
                        named.push((id, ps.len()));
                    }
                }
                P::Any | P::Var(_) => {}
                _ => return None,
            }
        }
        let data = self.datas.get(data)?;
        let affine = data.affine;
        let all = data.ctors.clone();
        let whole = affine && wants_whole(rows, c);
        if whole {
            // No arm can be `_`, which would not give the fields.
            for (id, n) in &all {
                if !named.iter().any(|(k, _)| *k == id) {
                    named.push((id, *n));
                }
            }
        }
        let mut arms = Vec::new();
        for (id, n) in &named {
            let rows = specialise(rows, occs, c, *n, |p| match p {
                P::Con(d, _, ps) if d == *id => Some(ps.iter().collect()),
                _ => None,
            });
            let mut tys = self.parts(&occs[c], id);
            tys.resize_with(*n, unknown);
            let xs = self.field_names(&rows, c, &tys, whole);
            let fact = Fact::Con((*id).clone(), xs.clone(), affine);
            cx.facts.push((occs[c].clone(), fact));
            let body = self.compile(cx, &replace(occs, c, &xs), rows);
            cx.facts.pop();
            let pat = CorePat::Con((*id).clone(), xs);
            arms.push(Arm { pat, body });
        }
        let mut others = all
            .iter()
            .filter(|(k, _)| !named.iter().any(|(n, _)| *n == k));
        if let Some((missing, n)) = others.next() {
            let fields = vec![Id::wildcard(); *n];
            let fact = Fact::Con(missing.clone(), fields, affine);
            cx.facts.push((occs[c].clone(), fact));
            let rows = specialise(rows, occs, c, 0, |_| None);
            let body = self.compile(cx, &replace(occs, c, &[]), rows);
            cx.facts.pop();
            let pat = CorePat::Wild;
            arms.push(Arm { pat, body });
        }
        let scrut = occs[c].clone();
        Some(cx.term(TermKind::Match { scrut, arms }))
    }

    fn split_pair(
        &mut self,
        cx: &mut Cx<'_>,
        occs: &[Atom],
        rows: &[Row<'_>],
        c: usize,
    ) -> Option<Arc<Term>> {
        if !rows
            .iter()
            .all(|r| matches!(r.pats[c], P::Pair(..) | P::Any | P::Var(_)))
        {
            return None;
        }
        let whole = wants_whole(rows, c) && rows.iter().any(|r| self.consumes(r.pats[c]));
        let rows = specialise(rows, occs, c, 2, |p| match p {
            P::Pair(a, b) => Some(vec![&**a, &**b]),
            _ => None,
        });
        let (a, b) = self.pair_type(&self.atom_ty(&occs[c]), cx.span);
        let xs = self.field_names(&rows, c, &[a, b], whole);
        let [x, y] = &xs[..] else {
            return None;
        };
        cx.facts
            .push((occs[c].clone(), Fact::Pair(x.clone(), y.clone())));
        let pat = CorePat::Pair(x.clone(), y.clone());
        let body = self.compile(cx, &replace(occs, c, &xs), rows);
        let scrut = occs[c].clone();
        let arms = vec![Arm { pat, body }];
        Some(cx.term(TermKind::Match { scrut, arms }))
    }

    fn split_bool(
        &mut self,
        cx: &mut Cx<'_>,
        occs: &[Atom],
        rows: &[Row<'_>],
        c: usize,
    ) -> Option<Arc<Term>> {
        let mut branch = |cx: &mut Cx<'_>, b: bool| {
            let rows = specialise(rows, occs, c, 0, |p| {
                matches!(p, P::Lit(Lit::Bool(d)) if *d == b).then(Vec::new)
            });
            cx.facts.push((occs[c].clone(), Fact::Bool(b)));
            let t = self.compile(cx, &replace(occs, c, &[]), rows);
            cx.facts.pop();
            t
        };
        let bools = |r: &Row<'_>| matches!(r.pats[c], P::Lit(Lit::Bool(_)) | P::Any | P::Var(_));
        if !rows.iter().all(bools) {
            return None;
        }
        let t = branch(cx, true);
        let e = branch(cx, false);
        let c = occs[c].clone();
        Some(cx.term(TermKind::If { c, t, e }))
    }

    fn split_lit(
        &mut self,
        cx: &mut Cx<'_>,
        occs: &[Atom],
        rows: &[Row<'_>],
        c: usize,
    ) -> Option<Arc<Term>> {
        let mut lits: Vec<&Lit> = Vec::new();
        for r in rows {
            match (r.pats[c], lits.first()) {
                (P::Any | P::Var(_), _) => {}
                (P::Lit(Lit::Int(_)), Some(Lit::Str(_)))
                | (P::Lit(Lit::Str(_)), Some(Lit::Int(_)))
                | (P::Lit(Lit::Bool(_)), _) => return None,
                (P::Lit(l), _) if lits.contains(&l) => {}
                (P::Lit(l), _) => lits.push(l),
                _ => return None,
            }
        }
        let mut arms = Vec::new();
        for l in lits {
            let rows = specialise(rows, occs, c, 0, |p| {
                matches!(p, P::Lit(m) if m == l).then(Vec::new)
            });
            let body = self.compile(cx, &replace(occs, c, &[]), rows);
            let pat = CorePat::Lit(l.clone());
            arms.push(Arm { pat, body });
        }
        // There are always more integers and strings than the arms name.
        let rows = specialise(rows, occs, c, 0, |_| None);
        let body = self.compile(cx, &replace(occs, c, &[]), rows);
        let pat = CorePat::Wild;
        arms.push(Arm { pat, body });
        let scrut = occs[c].clone();
        Some(cx.term(TermKind::Match { scrut, arms }))
    }
}

/// True if some row may want the value of column `c`, or one that it is a part of, as a whole.
fn wants_whole(rows: &[Row<'_>], c: usize) -> bool {
    let wants = |r: &Row<'_>| matches!(r.pats[c], P::Var(_)) || !r.binds.is_empty();
    rows.iter().any(wants)
}

/// `occs` with its column `c` replaced by the parts `xs`.
fn replace(occs: &[Atom], c: usize, xs: &[Id]) -> Vec<Atom> {
    let mut out = occs[..c].to_vec();
    out.extend(xs.iter().cloned().map(Atom::Var));
    out.extend_from_slice(&occs[c + 1..]);
    out
}

/// The rows that can still match when column `c` has the form that `parts` recognises, with the `n`
/// patterns of its parts in its place. A row that asks nothing of the column stays, and asks nothing
/// of the parts.
fn specialise<'p>(
    rows: &[Row<'p>],
    occs: &[Atom],
    c: usize,
    n: usize,
    parts: impl Fn(&'p P) -> Option<Vec<&'p P>>,
) -> Vec<Row<'p>> {
    let mut out = Vec::new();
    for r in rows {
        let mut binds = r.binds.clone();
        let ps = match r.pats[c] {
            P::Any => vec![&ANY; n],
            P::Var(x) => {
                binds.push((x.clone(), occs[c].clone()));
                vec![&ANY; n]
            }
            p => match parts(p) {
                Some(ps) => ps,
                None => continue,
            },
        };
        let mut pats = r.pats[..c].to_vec();
        pats.extend(ps);
        pats.extend_from_slice(&r.pats[c + 1..]);
        out.push(Row {
            pats,
            binds,
            arm: r.arm,
        });
    }
    out
}

impl Cx<'_> {
    fn term(&self, kind: TermKind) -> Arc<Term> {
        Arc::new(Term::new(kind, self.span))
    }

    /// What stands for a case that was reported.
    fn nothing(&self) -> Arc<Term> {
        self.term(TermKind::Atom(Atom::Lit(Lit::Unit)))
    }

    fn fact(&self, at: &Atom) -> Option<&Fact> {
        let mut facts = self.facts.iter().rev();
        facts.find(|(a, _)| a == at).map(|(_, f)| f)
    }

    /// The case that the facts describe, as a pattern.
    fn missing(&self) -> String {
        self.describe(&self.root)
    }

    fn describe(&self, at: &Atom) -> String {
        let part = |x: &Id| {
            if x.is_wildcard() {
                "_".to_string()
            } else {
                self.describe(&Atom::Var(x.clone()))
            }
        };
        match self.fact(at) {
            None => "_".to_string(),
            Some(Fact::Bool(b)) => b.to_string(),
            Some(Fact::Pair(x, y)) => format!("({}, {})", part(x), part(y)),
            Some(Fact::Con(c, xs, _)) if xs.is_empty() => c.to_string(),
            Some(Fact::Con(c, xs, _)) => {
                let xs: Vec<String> = xs.iter().map(part).collect();
                format!("{c}({})", xs.join(", "))
            }
        }
    }
}
