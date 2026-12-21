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
//! (2.2). A match on Bool becomes an `if`, and `()` asks for nothing: rule (MatchLit) wants a
//! wildcard after the literals, which these two do not need.

use crate::Elab;
use crate::expr::bind_to;
use std::sync::Arc;
use verai_core::{Arm, Atom, CorePat, Id, Lit, Term, TermKind};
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
    Con(Id, Vec<Id>),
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

impl<'a> Elab<'a> {
    pub(crate) fn match_(&mut self, span: Span, scrut: Atom, arms: &'a [ast::Arm]) -> Term {
        let mut pats = Vec::new();
        let mut bodies = Vec::new();
        for arm in arms {
            let depth = self.scope.len();
            pats.push(self.pattern(&arm.pat, depth));
            bodies.push((Arc::new(self.expr(&arm.body)), arm.pat.span));
            self.scope.truncate(depth);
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
        Term::new(t.kind.clone(), t.span)
    }

    /// Resolves a pattern and binds its variables, which are those of the scope from `first` on.
    fn pattern(&mut self, p: &'a Pat, first: usize) -> P {
        match &p.kind {
            PatKind::Wildcard | PatKind::Unit => P::Any,
            PatKind::Var(x) => {
                if self.scope[first..].iter().any(|(n, _)| *n == x.text) {
                    self.duplicate("pattern variable", x);
                }
                P::Var(self.bind(&x.text))
            }
            PatKind::Int(n) => P::Lit(Lit::Int(crate::types::int(n))),
            PatKind::Str(s) => P::Lit(Lit::Str(s.as_str().into())),
            PatKind::Bool(b) => P::Lit(Lit::Bool(*b)),
            PatKind::Ctor { name, args } => {
                let problems = self.problems.len();
                let id = self.ctor(name, args.len());
                let ps = args.iter().map(|p| self.pattern(p, first)).collect();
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
                let mut ps: Vec<P> = items.iter().map(|p| self.pattern(p, first)).collect();
                let mut p = ps.pop().unwrap_or(P::Any);
                while let Some(q) = ps.pop() {
                    p = P::Pair(Box::new(q), Box::new(p));
                }
                p
            }
        }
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
            return cx.leaf(first, occs);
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

    /// The names of the fields of a constructor or pair: the variable that a row gives the field, a
    /// fresh one if some row looks further into it, or `_` if no row does.
    fn field_names(&mut self, rows: &[Row<'_>], c: usize, n: usize) -> Vec<Id> {
        (c..c + n)
            .map(|j| {
                let named = rows.iter().find_map(|r| match r.pats[j] {
                    P::Var(x) => Some(x.clone()),
                    _ => None,
                });
                match named {
                    Some(x) => x,
                    None if rows.iter().all(|r| matches!(r.pats[j], P::Any)) => Id::wildcard(),
                    None => self.fresh(),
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
        let mut arms = Vec::new();
        for (id, n) in &named {
            let rows = specialise(rows, occs, c, *n, |p| match p {
                P::Con(d, _, ps) if d == *id => Some(ps.iter().collect()),
                _ => None,
            });
            let xs = self.field_names(&rows, c, *n);
            cx.facts
                .push((occs[c].clone(), Fact::Con((*id).clone(), xs.clone())));
            let body = self.compile(cx, &replace(occs, c, &xs), rows);
            cx.facts.pop();
            let pat = CorePat::Con((*id).clone(), xs);
            arms.push(Arm { pat, body });
        }
        let all = self.datas.get(data)?.ctors.clone();
        let mut others = all
            .iter()
            .filter(|(k, _)| !named.iter().any(|(n, _)| *n == k));
        if let Some((missing, n)) = others.next() {
            let fields = vec![Id::wildcard(); *n];
            cx.facts
                .push((occs[c].clone(), Fact::Con(missing.clone(), fields)));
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
        let rows = specialise(rows, occs, c, 2, |p| match p {
            P::Pair(a, b) => Some(vec![&**a, &**b]),
            _ => None,
        });
        let xs = self.field_names(&rows, c, 2);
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

    /// The arm of `row`, with its variables bound to the parts of the scrutinee.
    fn leaf(&mut self, row: &Row<'_>, occs: &[Atom]) -> Arc<Term> {
        self.used[row.arm] = true;
        let (body, span) = &self.bodies[row.arm];
        let mut binds = row.binds.clone();
        for (p, occ) in row.pats.iter().zip(occs) {
            if let P::Var(x) = p {
                binds.push((x.clone(), occ.clone()));
            }
        }
        // A part that already has the name of the variable needs no binding.
        binds.retain(|(x, occ)| !matches!(occ, Atom::Var(y) if y == x));
        binds
            .into_iter()
            .rev()
            .fold(body.clone(), |body, (x, occ)| {
                let rhs = Arc::new(Term::atom(occ, *span));
                Arc::new(bind_to(x, rhs, body, self.span))
            })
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
        let fact = self.facts.iter().rev().find(|(a, _)| a == at);
        match fact.map(|(_, f)| f) {
            None => "_".to_string(),
            Some(Fact::Bool(b)) => b.to_string(),
            Some(Fact::Pair(x, y)) => format!("({}, {})", part(x), part(y)),
            Some(Fact::Con(c, xs)) if xs.is_empty() => c.to_string(),
            Some(Fact::Con(c, xs)) => {
                let xs: Vec<String> = xs.iter().map(part).collect();
                format!("{c}({})", xs.join(", "))
            }
        }
    }
}
