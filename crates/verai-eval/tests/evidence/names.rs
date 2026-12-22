//! Core programs about names: types that are equal, or almost, up to the names that they bind, with names from a
//! small pool, so that they repeat, hide each other and are captured. From the external review of round 4
//! of the audit (S-20, S-21, S-26).
//!
//! Each program is compared with itself after every binder, of a term or of a type, got a name of its own. So a
//! fault that both checkers share shows too: the verdict cannot depend on a name.

use crate::random::Random;
use std::sync::Arc;
use verai_core::*;
use verai_syntax::ast::{BaseTy, BinOp};
use verai_syntax::{FileId, Span};
use verai_types::{Ctx, Delta, Env, check, infer};

const INT: Type = Type::Base(BaseTy::Int);
fn id(s: &str) -> Id {
    Id::new(s)
}
fn arc(k: TermKind) -> Arc<Term> {
    Arc::new(Term::new(k, Span::point(FileId(2), 0)))
}
const DECLS: &str = "
effect Ask { ask : Unit -> Int }
multishot effect Flip { flip : Unit -> Bool }
type Box a = Box({y: a | true}, a)
type Dep a = Dep((x: Int) -> Ref {v: Int | v > x}, a)
def id[a](x: a) : a = x
def mk[a](x: a) : Ref a ! <ST> = new(x)
def dep(x: Int, r: Ref {v: Int | v > x}) : Ref {v: Int | v > x} = r
def dep2[a](x: a, y: a, r: Ref {v: a | v = x}) : Ref {q: a | q = x} = r
def cur[a](x: Int, y: a, f: (y: Int) -> Ref {v: Int | v > x}) : (z: Int) -> Ref {v: Int | v > x} = f
def two[a, b](x: a, y: b) : (a, b) = (x, y)
def app[a](n: Int, f: (n: Int) -> a) : a = f(n)
def main() : Unit = ()
def f(a: Int, b: Int) : Unit ! <ST, Ask> = ()
";
const POOL: [&str; 7] = ["x", "y", "v", "w", "z", "a", "b"];
const OWN: [&str; 4] = ["$", "_ 1", "parameter 1", "x$r1"];

struct G<'e> {
    r: Random,
    datas: &'e [DataDecl],
    env: &'e Env,
    ctx: Ctx,
    n: usize,
}
type B = Vec<Id>;
impl G<'_> {
    /// The constructors of the datatype `d` at `ts`, with the types of their fields.
    fn ctors(&self, d: &Id, ts: &[Type]) -> Vec<(Id, Vec<Type>)> {
        let d = self.datas.iter().find(|e| e.id == *d).expect("a datatype");
        let mut s = Subst::new();
        for (a, t) in d.params.iter().zip(ts) {
            s.ty_var(a, t.clone());
        }
        let ctors = d.ctors.iter().flatten();
        ctors
            .map(|c| (c.id.clone(), c.fields.iter().map(|t| s.ty(t)).collect()))
            .collect()
    }

    fn pool(&mut self) -> Id {
        id(POOL[self.r.below(POOL.len())])
    }
    /// A binder of a type: also a name that the checker makes for itself, or made (S-26, S-33). A binder of a term
    /// cannot have one.
    fn in_a_type(&mut self) -> Id {
        match self.r.one_in(10) {
            true => id(OWN[self.r.below(OWN.len())]),
            false => self.pool(),
        }
    }
    /// A binder of a term, new in the context.
    fn binder(&mut self) -> Id {
        if self.r.one_in(12) {
            return Id::wildcard();
        }
        for _ in 0..4 {
            let x = self.pool();
            if self.ctx.get(&x).is_none() {
                return x;
            }
        }
        self.n += 1;
        id(&format!("k{}", self.n))
    }
    fn ints(&self, b: &B) -> Vec<Id> {
        let mut out: Vec<Id> = self
            .ctx
            .bindings()
            .iter()
            .filter(|(x, _, t)| !x.is_wildcard() && *t.unrefined() == INT)
            .map(|(x, ..)| x.clone())
            .collect();
        out.extend(b.iter().cloned());
        out
    }
    fn pterm(&mut self, b: &B) -> PTerm {
        let xs = self.ints(b);
        if xs.is_empty() || self.r.one_in(6) {
            return PTerm::Lit(Lit::Int((self.r.below(3) as i64).into()));
        }
        let x = PTerm::Var(xs[self.r.below(xs.len())].clone());
        match self.r.below(6) {
            0 => PTerm::Neg(Box::new(x)),
            1 => {
                let y = PTerm::Var(xs[self.r.below(xs.len())].clone());
                PTerm::If(
                    Box::new(Pred::Cmp(BinOp::Gt, x.clone(), y.clone())),
                    Box::new(y),
                    Box::new(x),
                )
            }
            2 => {
                let y = PTerm::Var(xs[self.r.below(xs.len())].clone());
                PTerm::Pair(Box::new(x), Box::new(y))
            }
            _ => x,
        }
    }
    fn refined(&mut self, b: &mut B) -> Type {
        let x = if self.r.one_in(10) {
            Id::wildcard()
        } else {
            self.in_a_type()
        };
        let base = if self.r.one_in(5) {
            self.refined(b)
        } else {
            INT
        };
        // `_` is not a name, so nothing mentions it, but for a few programs that are wrong (E-501).
        let named = !x.is_wildcard() || self.r.one_in(20);
        if named {
            b.push(x.clone());
        }
        let l = if self.r.one_in(5) || !named {
            self.pterm(b)
        } else {
            PTerm::Var(x.clone())
        };
        let r = self.pterm(b);
        if named {
            b.pop();
        }
        let c = Pred::Cmp(BinOp::Gt, l, r);
        let pred = match self.r.below(8) {
            0 => Pred::Not(Box::new(c)),
            1 => Pred::Term(PTerm::Lit(Lit::Bool(true))),
            _ => c,
        };
        Type::Refined {
            x,
            base: Arc::new(base),
            pred,
        }
    }
    fn ty(&mut self, d: usize, b: &mut B) -> Type {
        if d == 0 {
            return if self.r.one_in(4) {
                INT
            } else {
                self.refined(b)
            };
        }
        match self.r.below(9) {
            0 => self.refined(b),
            1 | 2 => Type::RefCell(Arc::new(self.ty(d - 1, b))),
            3..=5 => {
                let n = b.len();
                let k = 1 + self.r.below(3);
                let mut params: Vec<Param> = Vec::new();
                for _ in 0..k {
                    let ty = if self.r.one_in(3) {
                        self.ty(d - 1, b)
                    } else {
                        INT
                    };
                    let name = match self.r.below(8) {
                        0 => None,
                        1 => Some(Id::wildcard()),
                        _ => Some(self.in_a_type()),
                    };
                    let name = name.filter(|x| {
                        x.is_wildcard()
                            || !params.iter().any(|p: &Param| p.name.as_ref() == Some(x))
                    });
                    if let Some(x) = &name
                        && !x.is_wildcard()
                    {
                        if ty == INT {
                            b.push(x.clone())
                        } else {
                            b.retain(|y| y != x)
                        }
                    }
                    let m = match self.r.below(16) {
                        0 => Mult::Zero,
                        1 => Mult::One,
                        _ => Mult::Many,
                    };
                    params.push(Param { name, m, ty });
                }
                let ret = Arc::new(self.ty(d - 1, b));
                b.truncate(n.min(b.len()));
                Type::Fun {
                    params,
                    ret,
                    row: Row::default(),
                }
            }
            // A field of `Box` is a refinement of its argument, and one of `Dep` a function type.
            6 => match self.r.below(4) {
                0 => Type::Data(id("Box"), vec![self.ty(0, b)]),
                1 => Type::Data(id("Dep"), vec![self.ty(d - 1, b)]),
                _ => Type::Data(id("List"), vec![self.ty(d - 1, b)]),
            },
            7 => Type::Pair(Arc::new(self.ty(d - 1, b)), Arc::new(self.ty(d - 1, b))),
            _ => Type::Hnd {
                effect: id("Ask"),
                arg: Arc::new(self.ty(d - 1, b)),
                ret: Arc::new(self.ty(d - 1, b)),
                row: Row::default(),
            },
        }
    }
    /// `t` with binders renamed at random and no care for capture: often equal to `t`, sometimes not.
    fn variant(&mut self, t: &Type, s: &mut Vec<(Id, Id)>) -> Type {
        let go = |g: &mut Self, t: &Type, s: &mut Vec<(Id, Id)>| Arc::new(g.variant(t, s));
        match t {
            Type::Refined { x, base, pred } => {
                let base = go(self, base, s);
                let y = if self.r.one_in(2) {
                    self.in_a_type()
                } else {
                    x.clone()
                };
                s.push((x.clone(), y.clone()));
                let pred = ren_pred(pred, s);
                s.pop();
                Type::Refined { x: y, base, pred }
            }
            Type::Fun { params, ret, row } => {
                let n = s.len();
                let mut ps: Vec<Param> = Vec::new();
                for p in params {
                    let ty = self.variant(&p.ty, s);
                    let mut name = p.name.clone();
                    if let Some(x) = &p.name {
                        let y = match self.r.below(4) {
                            0 => self.in_a_type(),
                            1 if self.r.one_in(3) => Id::wildcard(),
                            _ => x.clone(),
                        };
                        s.push((x.clone(), y.clone()));
                        name = Some(y);
                    } else if self.r.one_in(3) {
                        name = Some(self.in_a_type());
                    }
                    ps.push(Param { name, m: p.m, ty });
                }
                let ret = go(self, ret, s);
                s.truncate(n);
                Type::Fun {
                    params: ps,
                    ret,
                    row: row.clone(),
                }
            }
            Type::Pair(a, b) => Type::Pair(go(self, a, s), go(self, b, s)),
            Type::RefCell(a) => Type::RefCell(go(self, a, s)),
            Type::Data(d, ts) => {
                Type::Data(d.clone(), ts.iter().map(|t| self.variant(t, s)).collect())
            }
            Type::Hnd {
                effect,
                arg,
                ret,
                row,
            } => Type::Hnd {
                effect: effect.clone(),
                arg: go(self, arg, s),
                ret: go(self, ret, s),
                row: row.clone(),
            },
            Type::Cont {
                kappa,
                arg,
                ret,
                row,
            } => Type::Cont {
                kappa: *kappa,
                arg: go(self, arg, s),
                ret: go(self, ret, s),
                row: row.clone(),
            },
            _ => t.clone(),
        }
    }
    /// One occurrence of a variable in a predicate of `t` becomes another variable in scope there, bound
    /// inside `t` or not: what a substitution that captures would give, or would have to undo.
    fn confuse(&mut self, t: &Type) -> Type {
        let outer = self.ints(&vec![]);
        let mut n = 0;
        confuse_ty(
            t,
            &mut outer.clone(),
            &mut usize::MAX.clone(),
            &mut n,
            &mut |_| unreachable!(),
        );
        if n == 0 {
            return t.clone();
        }
        let mut at = self.r.below(n);
        let r = &mut self.r;
        confuse_ty(t, &mut outer.clone(), &mut at, &mut 0, &mut |scope| {
            scope[r.below(scope.len())].clone()
        })
    }
    fn vary(&mut self, t: &Type) -> Type {
        let mut t = self.variant(t, &mut Vec::new());
        if self.r.one_in(2) {
            return self.confuse(&t);
        }
        if self.r.one_in(6) {
            // one free variable for another
            let xs = self.ints(&vec![]);
            if xs.len() > 1 {
                let (x, y) = (
                    xs[self.r.below(xs.len())].clone(),
                    xs[self.r.below(xs.len())].clone(),
                );
                let mut s = Subst::new();
                s.atom(&x, &Atom::Var(y));
                t = s.ty(&t);
            }
        }
        t
    }
    fn vars(&self, f: impl Fn(&Type) -> bool) -> Vec<(Id, Type)> {
        self.ctx
            .bindings()
            .iter()
            .filter(|(x, _, t)| !x.is_wildcard() && f(t.unrefined()))
            .map(|(x, _, t)| (x.clone(), t.clone()))
            .collect()
    }
    fn any(&mut self) -> (Id, Type) {
        let v = self.vars(|_| true);
        if self.r.one_in(2) {
            return v[v.len() - 1].clone();
        }
        v[self.r.below(v.len())].clone()
    }
    /// An atom likely to have the type `t`.
    fn atom_of(&mut self, t: &Type) -> Atom {
        let v = self.vars(|u| std::mem::discriminant(u) == std::mem::discriminant(t.unrefined()));
        if v.is_empty() || (*t.unrefined() == INT && self.r.one_in(8)) {
            return Atom::Lit(Lit::Int(5.into()));
        }
        Atom::Var(v[self.r.below(v.len())].0.clone())
    }
    fn fun(&mut self, params: &[Param]) -> (Vec<Param>, usize) {
        // Parameters named anew, in the scope that they make.
        let mut s: Vec<(Id, Id)> = Vec::new();
        let depth = self.ctx.len();
        let mut out = Vec::new();
        for p in params {
            let ty = ren_ty(&p.ty, &mut s);
            let ty = if self.r.one_in(4) { self.vary(&ty) } else { ty };
            let x = match (&p.name, self.r.below(5)) {
                (Some(x), 0..=2) if self.ctx.get(x).is_none() && !OWN.contains(&x.as_str()) => {
                    x.clone()
                }
                _ => self.binder(),
            };
            let _ = self.ctx.push(&x, Mult::Many, ty.clone());
            if let Some(q) = &p.name {
                s.push((q.clone(), x.clone()));
            }
            out.push(Param {
                name: Some(x),
                m: p.m,
                ty,
            });
        }
        (out, depth)
    }
    /// A term that may check against `t`.
    fn term(&mut self, t: &Type, d: usize) -> Arc<Term> {
        match t.unrefined() {
            Type::Fun { params, ret, .. } if d > 0 && !self.r.one_in(3) => {
                let (params2, depth) = self.fun(params);
                let s: Vec<(Id, Id)> = params
                    .iter()
                    .zip(&params2)
                    .filter_map(|(p, q)| Some((p.name.clone()?, q.name.clone()?)))
                    .collect();
                let ret = ren_ty(ret, &mut s.clone());
                let body = self.block(&ret, d - 1);
                self.ctx.pop(depth);
                arc(TermKind::Fn {
                    params: params2,
                    body,
                })
            }
            Type::RefCell(t) if self.r.one_in(2) => arc(TermKind::New(self.atom_of(t))),
            Type::Data(c, ts) if self.r.one_in(2) => {
                let cs = self.ctors(c, ts);
                let (ctor, fields) = cs[self.r.below(cs.len())].clone();
                let args = fields.iter().map(|t| self.atom_of(t)).collect();
                arc(TermKind::Con { ctor, args })
            }
            Type::Pair(a, b) if self.r.one_in(2) => {
                arc(TermKind::Pair(self.atom_of(a), self.atom_of(b)))
            }
            Type::Hnd {
                effect, arg, ret, ..
            } if d > 0 && !self.r.one_in(4) => {
                let depth = self.ctx.len();
                let x = self.binder();
                let _ = self.ctx.push(&x, Mult::Many, (**arg).clone());
                let r = self.block(ret, d - 1);
                self.ctx.pop(depth);
                let (u, k) = (self.binder(), id("k_"));
                let _ = self.ctx.push(&u, Mult::Many, Type::UNIT);
                let kt = Type::Cont {
                    kappa: Kappa::One,
                    arg: Arc::new(INT),
                    ret: ret.clone(),
                    row: Row::default(),
                };
                let ok = self.ctx.push(&k, Mult::One, kt);
                let body = if ok && self.r.one_in(2) {
                    arc(TermKind::Resume {
                        k: Atom::Var(k.clone()),
                        arg: self.atom_of(&INT),
                    })
                } else {
                    self.block(ret, d - 1)
                };
                self.ctx.pop(depth);
                arc(TermKind::Handler {
                    effect: effect.clone(),
                    ret: (x, r),
                    ops: vec![OpClause {
                        op: id("ask"),
                        x: u,
                        k,
                        body,
                    }],
                })
            }
            _ => match self.r.below(4) {
                0 => {
                    // a call
                    let fs = self.vars(|t| matches!(t, Type::Fun { .. }));
                    if fs.is_empty() {
                        return arc(TermKind::Atom(self.atom_of(t)));
                    }
                    let (f, ft) = fs[self.r.below(fs.len())].clone();
                    self.call(Atom::Var(f), &ft)
                }
                _ => arc(TermKind::Atom(self.atom_of(t))),
            },
        }
    }
    fn call(&mut self, f: Atom, ft: &Type) -> Arc<Term> {
        let Type::Fun { params, .. } = ft.unrefined() else {
            return arc(TermKind::Atom(f));
        };
        let args = params.iter().map(|p| self.atom_of(&p.ty)).collect();
        arc(TermKind::App { f, args })
    }
    /// The bound computation of a `let` and its type, if it is written.
    fn rhs(&mut self, d: usize) -> (Option<Type>, Arc<Term>) {
        let (x, t) = self.any();
        match self.r.below(20) {
            // A type of the context under binders that may capture its variables, and a function value whose
            // parameters have other names, or none, that gives the variable back.
            16..=19 => {
                let vs = self.vars(|t| !matches!(t, Type::Base(_)));
                let (x, t) = if vs.is_empty() {
                    (x, t)
                } else {
                    vs[self.r.below(vs.len())].clone()
                };
                let (mut want, mut e) = (t.clone(), arc(TermKind::Atom(Atom::Var(x))));
                for _ in 0..1 + self.r.below(2) {
                    let k = 1 + self.r.below(3);
                    let (mut ps, mut qs): (Vec<Param>, Vec<Param>) = (vec![], vec![]);
                    for _ in 0..k {
                        let free: Vec<Id> = t.free_vars().into_iter().collect();
                        let y = if !free.is_empty() && self.r.one_in(2) {
                            let mut f = free;
                            f.sort();
                            f[self.r.below(f.len())].clone()
                        } else {
                            self.in_a_type()
                        };
                        let y = if ps.iter().any(|p| p.name.as_ref() == Some(&y)) {
                            None
                        } else {
                            Some(y)
                        };
                        ps.push(Param {
                            name: y,
                            m: Mult::Many,
                            ty: INT,
                        });
                        self.n += 1;
                        let z = match self.r.below(4) {
                            0 => None,
                            1 => Some(Id::wildcard()),
                            _ => Some(id(&format!("k{}", self.n))),
                        };
                        qs.push(Param {
                            name: z,
                            m: Mult::Many,
                            ty: INT,
                        });
                    }
                    want = Type::Fun {
                        params: ps,
                        ret: Arc::new(want),
                        row: Row::default(),
                    };
                    e = arc(TermKind::Fn {
                        params: qs,
                        body: e,
                    });
                }
                (Some(want), e)
            }
            0..=2 => (Some(self.vary(&t)), arc(TermKind::Atom(Atom::Var(x)))),
            4 => {
                let u = self.vary(&t);
                let e = self.term(&t, d);
                (Some(u), e)
            }
            5..=7 => {
                let t = self.ty(2, &mut vec![]);
                let e = self.term(&t, d);
                (Some(t), e)
            }
            8 | 9 | 3 => {
                let fs = self.vars(|t| matches!(t, Type::Fun { .. }));
                if fs.is_empty() {
                    return (None, arc(TermKind::New(Atom::Var(x))));
                }
                let (f, ft) = fs[self.r.below(fs.len())].clone();
                (None, self.call(Atom::Var(f), &ft))
            }
            10 | 11 => {
                let u = self.any().1; // the type arguments speak of the context
                let (def, tys) = [
                    ("id", 1),
                    ("mk", 1),
                    ("dep2", 1),
                    ("cur", 1),
                    ("two", 2),
                    ("app", 1),
                ][self.r.below(6)];
                let ts = [self.vary(&t), u];
                (
                    None,
                    arc(TermKind::Inst {
                        def: id(def),
                        tys: ts[..tys].to_vec(),
                        rows: vec![],
                    }),
                )
            }
            12 => {
                let g = Type::Fun {
                    params: vec![
                        Param {
                            name: None,
                            m: Mult::Many,
                            ty: INT,
                        },
                        Param {
                            name: None,
                            m: Mult::Many,
                            ty: Type::RefCell(Arc::new(INT)),
                        },
                    ],
                    ret: Arc::new(INT),
                    row: Row::default(),
                };
                (None, self.call(Atom::Global(id("dep")), &g))
            }
            13 => (None, arc(TermKind::New(Atom::Var(x)))),
            14 => {
                let hs = self.vars(|t| matches!(t, Type::Hnd { .. }));
                if hs.is_empty() {
                    return (None, arc(TermKind::Get(Atom::Var(x))));
                }
                let (h, ht) = hs[self.r.below(hs.len())].clone();
                let Type::Hnd { ref arg, .. } = *ht.unrefined() else {
                    unreachable!()
                };
                let body = if d > 0 {
                    self.block(arg, d - 1)
                } else {
                    self.term(arg, 0)
                };
                (
                    None,
                    arc(TermKind::Handle {
                        body,
                        handler: Atom::Var(h),
                    }),
                )
            }
            _ => {
                // a function value in synthesis position
                let ft = self.ty(2, &mut vec![]);
                let ps = match &ft {
                    Type::Fun { params, .. } => params.clone(),
                    _ => vec![Param {
                        name: Some(id("x")),
                        m: Mult::Many,
                        ty: ft,
                    }],
                };
                let (params, depth) = self.fun(&ps);
                let (y, _) = self.any();
                let body = match self.r.below(3) {
                    0 => arc(TermKind::New(Atom::Var(y))),
                    1 => {
                        let z = self.any().0;
                        arc(TermKind::Pair(Atom::Var(y), Atom::Var(z)))
                    }
                    _ => arc(TermKind::Atom(Atom::Var(y))),
                };
                self.ctx.pop(depth);
                (None, arc(TermKind::Fn { params, body }))
            }
        }
    }
    /// A binder of a term that nothing else has.
    fn new_name(&mut self, t: &Type) -> Id {
        self.n += 1;
        let x = id(&format!("k{}", self.n));
        let _ = self.ctx.push(&x, Mult::Many, t.clone());
        x
    }

    /// Something that has the type `t`, whatever is in scope. The refinements are not kept.
    fn sure(&mut self, t: &Type) -> Arc<Term> {
        let depth = self.ctx.len();
        // The parts of the value, each in a `let` of its own.
        let parts = |g: &mut Self, ts: &[Type]| -> Vec<(Id, Type, Arc<Term>)> {
            let part = |t: &Type| {
                let rhs = g.sure(t);
                (g.new_name(t), t.clone(), rhs)
            };
            ts.iter().map(part).collect()
        };
        let atom = |x: &(Id, Type, Arc<Term>)| Atom::Var(x.0.clone());
        let (lets, last) = match t.unrefined() {
            Type::Pair(a, b) => {
                let ps = parts(self, &[(**a).clone(), (**b).clone()]);
                let last = TermKind::Pair(atom(&ps[0]), atom(&ps[1]));
                (ps, last)
            }
            Type::RefCell(t) => {
                let ps = parts(self, &[(**t).clone()]);
                let last = TermKind::New(atom(&ps[0]));
                (ps, last)
            }
            Type::Data(d, ts) => {
                let (ctor, fields) = self.ctors(d, ts).swap_remove(0);
                let ps = parts(self, &fields);
                let args = ps.iter().map(atom).collect();
                (ps, TermKind::Con { ctor, args })
            }
            Type::Fun { params, ret, .. } => {
                let mut s = Subst::new();
                let mut own = Vec::new();
                for p in params {
                    let ty = s.ty(&p.ty);
                    let x = self.new_name(&ty);
                    if let Some(y) = &p.name {
                        s.atom(y, &Atom::Var(x.clone()));
                    }
                    let (name, m) = (Some(x), p.m);
                    own.push(Param { name, m, ty });
                }
                let body = self.sure(&s.ty(ret));
                (Vec::new(), TermKind::Fn { params: own, body })
            }
            Type::Hnd {
                effect, arg, ret, ..
            } => {
                let x = self.new_name(arg);
                let ret_clause = (x, self.sure(ret));
                let (u, k) = (self.new_name(&Type::UNIT), self.new_name(&Type::UNIT));
                let body = self.sure(ret);
                let op = id("ask");
                let ops = vec![OpClause { op, x: u, k, body }];
                let (effect, ret) = (effect.clone(), ret_clause);
                (Vec::new(), TermKind::Handler { effect, ret, ops })
            }
            Type::Base(BaseTy::Unit) => (Vec::new(), TermKind::Atom(Atom::Lit(Lit::Unit))),
            _ => (Vec::new(), TermKind::Atom(Atom::Lit(Lit::Int(5.into())))),
        };
        self.ctx.pop(depth);
        lets.into_iter().rev().fold(arc(last), |body, (x, t, rhs)| {
            let (m, ty) = (Mult::Many, Some(t));
            arc(TermKind::Let {
                x,
                m,
                ty,
                rhs,
                body,
            })
        })
    }

    /// Lets that check, now and then one that does not, and then something for `t`.
    fn block(&mut self, t: &Type, d: usize) -> Arc<Term> {
        let depth = self.ctx.len();
        let mut lets: Vec<(Id, Option<Type>, Arc<Term>)> = Vec::new();
        for _ in 0..if d > 1 { 5 } else { 1 + d } {
            let (ty, rhs) = self.rhs(d.saturating_sub(1));
            let any = Row {
                labels: vec![id("ST"), id("Ask")],
                tail: None,
            };
            let mut delta = Delta::default();
            let got = match &ty {
                None => infer(self.env, &self.ctx, &mut delta, &rhs).map(|(t, ..)| t),
                Some(t) => {
                    // the type first, by a function that takes it
                    let p = Param {
                        name: Some(Id::wildcard()),
                        m: Mult::Many,
                        ty: t.clone(),
                    };
                    let wf = Term::new(
                        TermKind::Fn {
                            params: vec![p],
                            body: arc(TermKind::Atom(Atom::Lit(Lit::Unit))),
                        },
                        rhs.span,
                    );
                    infer(self.env, &self.ctx, &mut delta, &wf)
                        .and_then(|_| check(self.env, &self.ctx, &mut delta, &rhs, t, &any))
                        .map(|_| t.clone())
                }
            };
            let x = self.binder();
            match got {
                Ok(t) if print::ty(&t).len() > 250 => {}
                Ok(t) => {
                    let _ = self.ctx.push(&x, Mult::Many, t);
                    lets.push((x, ty, rhs));
                }
                Err(_) if self.r.one_in(25) => {
                    if let Some(t) = &ty {
                        let _ = self.ctx.push(&x, Mult::Many, t.clone());
                        lets.push((x, ty, rhs));
                    }
                }
                Err(_) => {}
            }
            // Take a pair or a list apart now and then: the binders of the arm.
        }
        let mut e = None;
        for _ in 0..2 {
            let one = match (
                self.vars(|t| matches!(t, Type::Pair(..) | Type::Data(..))),
                self.r.below(3),
            ) {
                (v, 0) if !v.is_empty() && d > 0 => {
                    let (p, pt) = v[self.r.below(v.len())].clone();
                    let here = self.ctx.len();
                    match pt.unrefined().clone() {
                        Type::Pair(ref a, ref b) => {
                            let x = self.binder();
                            let _ = self.ctx.push(&x, Mult::Many, (**a).clone());
                            let y = self.binder();
                            let _ = self.ctx.push(&y, Mult::Many, (**b).clone());
                            let body = self.block(t, d - 1);
                            self.ctx.pop(here);
                            arc(TermKind::Match {
                                scrut: Atom::Var(p),
                                arms: vec![Arm {
                                    pat: CorePat::Pair(x, y),
                                    body,
                                }],
                            })
                        }
                        Type::Data(ref c, ref ts) => {
                            let cs = self.ctors(c, ts);
                            let arm = |(ctor, fields): (Id, Vec<Type>)| {
                                let xs = fields.into_iter().map(|t| {
                                    let x = self.binder();
                                    let _ = self.ctx.push(&x, Mult::Many, t);
                                    x
                                });
                                let xs: Vec<Id> = xs.collect();
                                let body = match xs.is_empty() {
                                    true => self.term(t, 0),
                                    false => self.block(t, d - 1),
                                };
                                self.ctx.pop(here);
                                let pat = CorePat::Con(ctor, xs);
                                Arm { pat, body }
                            };
                            let arms = cs.into_iter().map(arm).collect();
                            let scrut = Atom::Var(p);
                            arc(TermKind::Match { scrut, arms })
                        }
                        _ => unreachable!(),
                    }
                }
                _ => self.term(t, d.min(1)),
            };
            let any = Row {
                labels: vec![id("ST"), id("Ask")],
                tail: None,
            };
            let ok = check(self.env, &self.ctx, &mut Delta::default(), &one, t, &any).is_ok();
            if ok || self.r.one_in(60) {
                e = Some(one);
                break;
            }
        }
        let mut e = e.unwrap_or_else(|| self.sure(t));
        self.ctx.pop(depth);
        for (x, ty, rhs) in lets.into_iter().rev() {
            e = arc(TermKind::Let {
                x,
                m: Mult::Many,
                ty,
                rhs,
                body: e,
            });
        }
        e
    }
}

// ---- naive renaming (may capture, on purpose) -------------------------------------------------
fn look(x: &Id, s: &[(Id, Id)]) -> Id {
    s.iter()
        .rev()
        .find(|(y, _)| x == y)
        .map_or(x.clone(), |(_, z)| z.clone())
}
fn ren_pt(t: &PTerm, s: &[(Id, Id)]) -> PTerm {
    let b = |t: &PTerm| Box::new(ren_pt(t, s));
    match t {
        PTerm::Var(x) => PTerm::Var(look(x, s)),
        PTerm::Lit(_) => t.clone(),
        PTerm::Bin(o, x, y) => PTerm::Bin(*o, b(x), b(y)),
        PTerm::Neg(x) => PTerm::Neg(b(x)),
        PTerm::Pair(x, y) => PTerm::Pair(b(x), b(y)),
        PTerm::Con(c, ts) => PTerm::Con(c.clone(), ts.iter().map(|t| ren_pt(t, s)).collect()),
        PTerm::Call(c, ts) => PTerm::Call(c.clone(), ts.iter().map(|t| ren_pt(t, s)).collect()),
        PTerm::If(c, x, y) => PTerm::If(Box::new(ren_pred(c, s)), b(x), b(y)),
    }
}
fn ren_pred(p: &Pred, s: &[(Id, Id)]) -> Pred {
    let b = |p: &Pred| Box::new(ren_pred(p, s));
    match p {
        Pred::Cmp(o, x, y) => Pred::Cmp(*o, ren_pt(x, s), ren_pt(y, s)),
        Pred::Term(t) => Pred::Term(ren_pt(t, s)),
        Pred::And(x, y) => Pred::And(b(x), b(y)),
        Pred::Or(x, y) => Pred::Or(b(x), b(y)),
        Pred::Implies(x, y) => Pred::Implies(b(x), b(y)),
        Pred::Not(x) => Pred::Not(b(x)),
    }
}
/// Structural: `new(binder)` gives the name that a binder of a type takes.
fn map_ty(t: &Type, s: &mut Vec<(Id, Id)>, new: &mut dyn FnMut(&Id) -> Id) -> Type {
    match t {
        Type::Refined { x, base, pred } => {
            let base = Arc::new(map_ty(base, s, new));
            let y = new(x);
            s.push((x.clone(), y.clone()));
            let pred = ren_pred(pred, s);
            s.pop();
            Type::Refined { x: y, base, pred }
        }
        Type::Fun { params, ret, row } => {
            let n = s.len();
            let params = params
                .iter()
                .map(|p| {
                    let ty = map_ty(&p.ty, s, new);
                    // `_` binds nothing, and neither does a name that is not there.
                    let name = p.name.as_ref().filter(|x| !x.is_wildcard()).map(|x| {
                        let y = new(x);
                        s.push((x.clone(), y.clone()));
                        y
                    });
                    Param { name, m: p.m, ty }
                })
                .collect();
            let ret = Arc::new(map_ty(ret, s, new));
            s.truncate(n);
            Type::Fun {
                params,
                ret,
                row: row.clone(),
            }
        }
        Type::Pair(a, b) => Type::Pair(Arc::new(map_ty(a, s, new)), Arc::new(map_ty(b, s, new))),
        Type::RefCell(a) => Type::RefCell(Arc::new(map_ty(a, s, new))),
        Type::Data(d, ts) => Type::Data(d.clone(), ts.iter().map(|t| map_ty(t, s, new)).collect()),
        Type::Hnd {
            effect,
            arg,
            ret,
            row,
        } => Type::Hnd {
            effect: effect.clone(),
            arg: Arc::new(map_ty(arg, s, new)),
            ret: Arc::new(map_ty(ret, s, new)),
            row: row.clone(),
        },
        Type::Cont {
            kappa,
            arg,
            ret,
            row,
        } => Type::Cont {
            kappa: *kappa,
            arg: Arc::new(map_ty(arg, s, new)),
            ret: Arc::new(map_ty(ret, s, new)),
            row: row.clone(),
        },
        _ => t.clone(),
    }
}
fn ren_ty(t: &Type, s: &mut Vec<(Id, Id)>) -> Type {
    map_ty(t, s, &mut |x| x.clone())
}

fn confuse_pt(
    t: &PTerm,
    sc: &[Id],
    at: &mut usize,
    n: &mut usize,
    f: &mut dyn FnMut(&[Id]) -> Id,
) -> PTerm {
    let mut b = |t: &PTerm| Box::new(confuse_pt(t, sc, at, n, f));
    match t {
        PTerm::Var(_) => {
            *n += 1;
            if *at == 0 {
                *at = usize::MAX;
                return PTerm::Var(f(sc));
            }
            if *at != usize::MAX {
                *at -= 1;
            }
            t.clone()
        }
        PTerm::Neg(x) => PTerm::Neg(b(x)),
        PTerm::Pair(x, y) => {
            let x = b(x);
            PTerm::Pair(x, b(y))
        }
        _ => t.clone(),
    }
}
fn confuse_ty(
    t: &Type,
    sc: &mut Vec<Id>,
    at: &mut usize,
    n: &mut usize,
    f: &mut dyn FnMut(&[Id]) -> Id,
) -> Type {
    let d = sc.len();
    let out = match t {
        Type::Refined { x, base, pred } => {
            let base = Arc::new(confuse_ty(base, sc, at, n, f));
            sc.push(x.clone());
            let pred = match pred {
                Pred::Cmp(o, a, b) => {
                    let a = confuse_pt(a, sc, at, n, f);
                    Pred::Cmp(*o, a, confuse_pt(b, sc, at, n, f))
                }
                p => p.clone(),
            };
            Type::Refined {
                x: x.clone(),
                base,
                pred,
            }
        }
        Type::Fun { params, ret, row } => {
            let params = params
                .iter()
                .map(|p| {
                    let ty = confuse_ty(&p.ty, sc, at, n, f);
                    if let Some(x) = &p.name
                        && !x.is_wildcard()
                        && *p.ty.unrefined() == INT
                    {
                        sc.push(x.clone());
                    }
                    Param {
                        name: p.name.clone(),
                        m: p.m,
                        ty,
                    }
                })
                .collect();
            Type::Fun {
                params,
                ret: Arc::new(confuse_ty(ret, sc, at, n, f)),
                row: row.clone(),
            }
        }
        Type::Pair(a, b) => {
            let a = confuse_ty(a, sc, at, n, f);
            Type::Pair(Arc::new(a), Arc::new(confuse_ty(b, sc, at, n, f)))
        }
        Type::RefCell(a) => Type::RefCell(Arc::new(confuse_ty(a, sc, at, n, f))),
        Type::Data(c, ts) => Type::Data(
            c.clone(),
            ts.iter().map(|t| confuse_ty(t, sc, at, n, f)).collect(),
        ),
        Type::Hnd {
            effect,
            arg,
            ret,
            row,
        } => {
            let arg = confuse_ty(arg, sc, at, n, f);
            Type::Hnd {
                effect: effect.clone(),
                arg: Arc::new(arg),
                ret: Arc::new(confuse_ty(ret, sc, at, n, f)),
                row: row.clone(),
            }
        }
        _ => t.clone(),
    };
    sc.truncate(d);
    out
}

// ---- every binder gets a name of its own ------------------------------------------------------
struct U(usize);
impl U {
    fn own(&mut self) -> Id {
        self.0 += 1;
        id(&format!("u{}", self.0))
    }
    fn bind(&mut self, x: &Id, s: &mut Vec<(Id, Id)>) -> Id {
        let y = self.own();
        if !x.is_wildcard() {
            s.push((x.clone(), y.clone()));
        }
        y
    }
    fn ty(&mut self, t: &Type, s: &mut Vec<(Id, Id)>) -> Type {
        map_ty(t, s, &mut |_| self.own())
    }
    fn at(&self, a: &Atom, s: &[(Id, Id)]) -> Atom {
        match a {
            Atom::Var(x) => Atom::Var(look(x, s)),
            _ => a.clone(),
        }
    }
    fn term(&mut self, t: &Term, s: &mut Vec<(Id, Id)>) -> Arc<Term> {
        let n = s.len();
        let k = match &t.kind {
            TermKind::Atom(a) => TermKind::Atom(self.at(a, s)),
            TermKind::New(a) => TermKind::New(self.at(a, s)),
            TermKind::Get(a) => TermKind::Get(self.at(a, s)),
            TermKind::Pair(a, b) => TermKind::Pair(self.at(a, s), self.at(b, s)),
            TermKind::Resume { k, arg } => TermKind::Resume {
                k: self.at(k, s),
                arg: self.at(arg, s),
            },
            TermKind::Con { ctor, args } => TermKind::Con {
                ctor: ctor.clone(),
                args: args.iter().map(|a| self.at(a, s)).collect(),
            },
            TermKind::App { f, args } => TermKind::App {
                f: self.at(f, s),
                args: args.iter().map(|a| self.at(a, s)).collect(),
            },
            TermKind::Inst { def, tys, rows } => TermKind::Inst {
                def: def.clone(),
                tys: tys.iter().map(|t| self.ty(t, s)).collect(),
                rows: rows.clone(),
            },
            TermKind::Fn { params, body } => {
                let params = params
                    .iter()
                    .map(|p| {
                        let ty = self.ty(&p.ty, s);
                        let y = self.bind(&p.name.clone().unwrap_or_else(Id::wildcard), s);
                        Param {
                            name: Some(y),
                            m: p.m,
                            ty,
                        }
                    })
                    .collect();
                TermKind::Fn {
                    params,
                    body: self.term(body, s),
                }
            }
            TermKind::Handler { effect, ret, ops } => {
                let x = self.bind(&ret.0, s);
                let r = self.term(&ret.1, s);
                s.truncate(n);
                let ops = ops
                    .iter()
                    .map(|c| {
                        let x = self.bind(&c.x, s);
                        let k = self.bind(&c.k, s);
                        let body = self.term(&c.body, s);
                        s.truncate(n);
                        OpClause {
                            op: c.op.clone(),
                            x,
                            k,
                            body,
                        }
                    })
                    .collect();
                TermKind::Handler {
                    effect: effect.clone(),
                    ret: (x, r),
                    ops,
                }
            }
            TermKind::Handle { body, handler } => TermKind::Handle {
                body: self.term(body, s),
                handler: self.at(handler, s),
            },
            TermKind::Let {
                x,
                m,
                ty,
                rhs,
                body,
            } => {
                let ty = ty.as_ref().map(|t| self.ty(t, s));
                let rhs = self.term(rhs, s);
                let x = self.bind(x, s);
                TermKind::Let {
                    x,
                    m: *m,
                    ty,
                    rhs,
                    body: self.term(body, s),
                }
            }
            TermKind::Match { scrut, arms } => {
                let scrut = self.at(scrut, s);
                let arms = arms
                    .iter()
                    .map(|a| {
                        let pat = match &a.pat {
                            CorePat::Con(c, xs) => CorePat::Con(
                                c.clone(),
                                xs.iter().map(|x| self.bind(x, s)).collect(),
                            ),
                            CorePat::Pair(x, y) => {
                                let x = self.bind(x, s);
                                CorePat::Pair(x, self.bind(y, s))
                            }
                            p => p.clone(),
                        };
                        let body = self.term(&a.body, s);
                        s.truncate(n);
                        Arm { pat, body }
                    })
                    .collect();
                TermKind::Match { scrut, arms }
            }
            k => panic!("not generated: {k:?}"),
        };
        s.truncate(n);
        arc(k)
    }
}

/// What the programs are made in: the declarations, and the environment of the checker.
pub struct Base {
    program: Program,
    env: Env,
}

impl Base {
    pub fn new() -> Base {
        let e = verai_elab::program("", &[DECLS]).unwrap_or_else(|p| panic!("{p:?}"));
        let env = Env::new(&e.program);
        Base {
            program: e.program,
            env,
        }
    }

    /// The program number `i`, and the same one with a name of its own for each binder. `None` if it is
    /// too large.
    pub fn program(&self, i: u64) -> Option<(Program, Program)> {
        let mut g = G {
            r: Random::new(i),
            datas: &self.program.datas,
            env: &self.env,
            ctx: Ctx::new(&[], &[]),
            n: 0,
        };
        let mut p = self.program.clone();
        // Parameters: two integers, and three that speak of them.
        let mut params: Vec<Param> = Vec::new();
        for k in 0..5 {
            let ty = if k < 2 { INT } else { g.ty(2, &mut vec![]) };
            let x = if k < 2 { id(["a", "b"][k]) } else { g.binder() };
            let _ = g.ctx.push(&x, Mult::Many, ty.clone());
            params.push(Param {
                name: Some(x),
                m: Mult::Many,
                ty,
            });
        }
        let ret = if g.r.one_in(2) {
            Type::UNIT
        } else {
            g.ty(2, &mut vec![])
        };
        let body = g.block(&ret, 3);
        let d = p.defs.last_mut().expect("f");
        (d.params, d.ret, d.body) = (params, ret, body);
        if print::def(d).len() > 6000 {
            return None;
        }
        let mut q = p.clone();
        let d = q.defs.last_mut().expect("f");
        let (mut u, mut s) = (U(0), Vec::new());
        for r in &mut d.params {
            r.ty = u.ty(&r.ty, &mut s);
            r.name = r.name.as_ref().map(|x| u.bind(x, &mut s));
        }
        d.ret = u.ty(&d.ret, &mut s);
        d.body = u.term(&d.body, &mut s);
        Some((p, q))
    }
}
