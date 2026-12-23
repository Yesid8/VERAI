//! Changes to core programs. The random ones may give anything, and most of what they give is wrong:
//! DT-2 compares the two checkers on it. Those of [`DOUBLE`] always use a once-only value twice (PT-4).
//! [`Mutator::rename`] changes only names, and with them what a type means (S-20).

use crate::random::Random;
use std::sync::Arc;
use verai_core::{
    Arm, Atom, CorePat, Def, Id, Kappa, Lit, Mult, OpClause, PTerm, Param, Pred, PrimDecl, PrimOp,
    Program, Row, RowKind, Term, TermKind, Type,
};
use verai_syntax::Span;
use verai_syntax::ast::{BaseTy, BinOp};

const UNIT: Atom = Atom::Lit(Lit::Unit);
const INT: Type = Type::Base(BaseTy::Int);

fn arc(kind: TermKind, span: Span) -> Arc<Term> {
    Arc::new(Term::new(kind, span))
}

fn var(x: &Id) -> Atom {
    Atom::Var(x.clone())
}

fn nat() -> Type {
    let v = Id::new("v");
    let zero = PTerm::Lit(Lit::Int(0.into()));
    Type::Refined {
        x: v.clone(),
        base: Arc::new(INT),
        pred: Pred::Cmp(BinOp::Ge, PTerm::Var(v), zero),
    }
}

fn data(name: &str) -> Type {
    Type::Data(Id::new(name), Vec::new())
}

/// How many terms there are in `t`, itself included.
pub fn size(t: &Term) -> usize {
    1 + children(t).iter().map(|t| size(t)).sum::<usize>()
}

fn children(t: &Term) -> Vec<&Arc<Term>> {
    match &t.kind {
        TermKind::Fn { body, .. } | TermKind::Handle { body, .. } => vec![body],
        TermKind::Handler { ret, ops, .. } => {
            let ops = ops.iter().map(|c| &c.body);
            std::iter::once(&ret.1).chain(ops).collect()
        }
        TermKind::Let { rhs, body, .. } => vec![rhs, body],
        TermKind::If { t, e, .. } => vec![t, e],
        TermKind::Match { arms, .. } => arms.iter().map(|a| &a.body).collect(),
        _ => Vec::new(),
    }
}

/// What gives the new term, from the old one and the variables in scope there.
type Change<'a> = dyn FnMut(&Arc<Term>, &[Id]) -> Arc<Term> + 'a;

/// `t` with the term number `at`, counted from the outside in, replaced by what `f` gives for it and
/// the variables in scope there.
fn at_term(t: &Arc<Term>, at: &mut usize, scope: &mut Vec<Id>, f: &mut Change) -> Arc<Term> {
    if *at == 0 {
        *at = usize::MAX;
        return f(t, scope);
    }
    if *at == usize::MAX {
        return t.clone();
    }
    *at -= 1;
    let depth = scope.len();
    let mut go = |t: &Arc<Term>, xs: &[&Id], scope: &mut Vec<Id>| {
        scope.extend(xs.iter().filter(|x| !x.is_wildcard()).map(|x| (*x).clone()));
        let out = at_term(t, at, scope, f);
        scope.truncate(depth);
        out
    };
    let mut kind = t.kind.clone();
    match &mut kind {
        TermKind::Fn { params, body } => {
            let xs: Vec<&Id> = params.iter().filter_map(|p| p.name.as_ref()).collect();
            *body = go(body, &xs, scope);
        }
        TermKind::Handle { body, .. } => *body = go(body, &[], scope),
        TermKind::Handler { ret, ops, .. } => {
            ret.1 = go(&ret.1, &[&ret.0], scope);
            for c in ops {
                c.body = go(&c.body, &[&c.x, &c.k], scope);
            }
        }
        TermKind::Let { x, rhs, body, .. } => {
            *rhs = go(rhs, &[], scope);
            *body = go(body, &[x], scope);
        }
        TermKind::If { t, e, .. } => {
            *t = go(t, &[], scope);
            *e = go(e, &[], scope);
        }
        TermKind::Match { arms, .. } => {
            for a in arms {
                let xs: Vec<&Id> = match &a.pat {
                    CorePat::Con(_, xs) => xs.iter().collect(),
                    CorePat::Pair(x, y) => vec![x, y],
                    CorePat::Lit(_) | CorePat::Wild => Vec::new(),
                };
                a.body = go(&a.body, &xs, scope);
            }
        }
        _ => return t.clone(),
    }
    arc(kind, t.span)
}

fn atoms(k: &mut TermKind) -> Vec<&mut Atom> {
    match k {
        TermKind::Atom(a)
        | TermKind::Do { arg: a, .. }
        | TermKind::New(a)
        | TermKind::Get(a)
        | TermKind::If { c: a, .. }
        | TermKind::Match { scrut: a, .. }
        | TermKind::Handle { handler: a, .. } => vec![a],
        TermKind::Con { args, .. } | TermKind::Prim { args, .. } => args.iter_mut().collect(),
        TermKind::App { f, args } => std::iter::once(f).chain(args).collect(),
        TermKind::Pair(a, b) | TermKind::Put(a, b) | TermKind::Resume { k: a, arg: b } => {
            vec![a, b]
        }
        _ => Vec::new(),
    }
}

/// Random changes to one program.
pub struct Mutator<'a> {
    pub r: &'a mut Random,
    pub fresh: usize,
}

const LABELS: [&str; 7] = ["IO", "ST", "Ask", "Tell", "Lend", "Flip", "Pick"];
const GLOBALS: [&str; 8] = [
    "eat", "renew", "spend", "made", "mint", "keep", "size", "f0",
];

impl Mutator<'_> {
    fn name(&mut self, stem: &str) -> Id {
        self.fresh += 1;
        Id::new(&format!("{stem}_{}", self.fresh))
    }

    fn mult(&mut self) -> Mult {
        *self.r.pick(&Mult::ALL)
    }

    /// Changes `p` in one place. Of the definitions of the prologue, before `first`, only the kinds
    /// of the row variables change; the other declarations can change too.
    pub fn program(&mut self, p: &mut Program, first: usize) {
        let i = first + self.r.below(p.defs.len() - first);
        match self.r.below(25) {
            24 => {
                // An effect is native if a primitive has it in its own row, and not if a function that
                // the primitive takes has it (S-16).
                let e = self.r.below(p.effects.len());
                let row = Row {
                    labels: vec![p.effects[e].label.clone()],
                    tail: None,
                };
                let f = |row| Type::Fun {
                    params: Vec::new(),
                    ret: Arc::new(Type::UNIT),
                    row,
                };
                let own = self.r.one_in(2);
                let (ty, row) = match own {
                    true => (Type::UNIT, row),
                    false => (f(row), Row::default()),
                };
                let id = self.name("prim");
                p.prims.push(PrimDecl {
                    id,
                    ty_params: Vec::new(),
                    row_params: Vec::new(),
                    params: vec![Param {
                        name: None,
                        m: Mult::Many,
                        ty,
                    }],
                    ret: Type::UNIT,
                    row,
                });
            }
            0 => {
                let e = self.r.below(p.effects.len());
                p.effects[e].multishot ^= true;
            }
            1 => {
                // An abstract type stays affine: the machine gives a tag to its values in any case.
                let of: Vec<usize> = (0..p.datas.len())
                    .filter(|&i| p.datas[i].ctors.is_some())
                    .collect();
                let d = *self.r.pick(&of);
                p.datas[d].affine ^= true;
            }
            2 => {
                // An instance that gave a multishot row to the variable is then E-407.
                let of: Vec<usize> = (0..p.defs.len())
                    .filter(|&i| !p.defs[i].row_params.is_empty())
                    .collect();
                let d = *self.r.pick(&of);
                if let Some((_, k)) = p.defs[d].row_params.first_mut() {
                    *k = match k {
                        RowKind::OneShot => RowKind::MultiShot,
                        RowKind::MultiShot => RowKind::OneShot,
                    };
                }
            }
            3 => p.defs[i].row = self.row(&p.defs[i].row),
            4 => p.defs[i].ret = self.ty(&p.defs[i].ret),
            5 | 6 => {
                let n = self.r.below(p.defs[i].params.len());
                let q = p.defs[i].params[n].clone();
                p.defs[i].params[n] = self.param(&q);
            }
            _ => {
                let d = &mut p.defs[i];
                let mut scope: Vec<Id> = d.params.iter().filter_map(|p| p.name.clone()).collect();
                let mut at = self.r.below(size(&d.body));
                d.body = at_term(&d.body, &mut at, &mut scope, &mut |t, scope| {
                    self.term(t, scope)
                });
            }
        }
    }

    fn param(&mut self, p: &Param) -> Param {
        let mut p = p.clone();
        if self.r.one_in(2) {
            p.m = self.mult();
        } else {
            p.ty = self.ty(&p.ty);
        }
        p
    }

    fn row(&mut self, e: &Row) -> Row {
        let mut e = e.clone();
        match self.r.below(4) {
            0 if !e.labels.is_empty() => {
                let i = self.r.below(e.labels.len());
                e.labels.remove(i);
            }
            1 => e.tail = None,
            _ => {
                let l = Id::new(self.r.pick(&LABELS));
                let i = self.r.below(e.labels.len() + 1);
                e.labels.insert(i, l);
            }
        }
        e
    }

    fn ty(&mut self, t: &Type) -> Type {
        // Down to a part, or here.
        let down = !self.r.one_in(3);
        match t {
            Type::Fun { params, ret, row } => {
                let (mut params, mut ret, mut row) = (params.clone(), ret.clone(), row.clone());
                match self.r.below(3) {
                    0 => {
                        let i = self.r.below(params.len());
                        params[i] = self.param(&params[i]);
                    }
                    1 => ret = Arc::new(self.ty(&ret)),
                    _ => row = self.row(&row),
                }
                Type::Fun { params, ret, row }
            }
            Type::Pair(a, b) if down => {
                if self.r.one_in(2) {
                    Type::Pair(Arc::new(self.ty(a)), b.clone())
                } else {
                    Type::Pair(a.clone(), Arc::new(self.ty(b)))
                }
            }
            Type::Data(d, ts) if down && !ts.is_empty() => {
                let mut ts = ts.clone();
                let i = self.r.below(ts.len());
                ts[i] = self.ty(&ts[i]);
                Type::Data(d.clone(), ts)
            }
            Type::RefCell(t) if down => Type::RefCell(Arc::new(self.ty(t))),
            Type::Hnd {
                effect,
                arg,
                ret,
                row,
            } => {
                let (mut arg, mut ret, mut row) = (arg.clone(), ret.clone(), row.clone());
                match self.r.below(3) {
                    0 => arg = Arc::new(self.ty(&arg)),
                    1 => ret = Arc::new(self.ty(&ret)),
                    _ => row = self.row(&row),
                }
                Type::Hnd {
                    effect: effect.clone(),
                    arg,
                    ret,
                    row,
                }
            }
            Type::Cont {
                kappa,
                arg,
                ret,
                row,
            } => Type::Cont {
                kappa: match kappa {
                    Kappa::One => Kappa::Many,
                    Kappa::Many => Kappa::One,
                },
                arg: arg.clone(),
                ret: ret.clone(),
                row: self.row(row),
            },
            _ => match self.r.below(6) {
                0 => data("Token"),
                1 => Type::RefCell(Arc::new(t.clone())),
                2 => Type::Data(Id::new("List"), vec![t.clone()]),
                _ if *t == INT => nat(),
                _ => INT,
            },
        }
    }

    fn atom(&mut self, scope: &[Id]) -> Atom {
        match self.r.below(12) {
            0 => Atom::Lit(Lit::Int(1.into())),
            1 => UNIT,
            2 => Atom::Lit(Lit::Bool(true)),
            3 => Atom::Global(Id::new(self.r.pick(&GLOBALS))),
            _ if scope.is_empty() => UNIT,
            _ => var(self.r.pick(scope)),
        }
    }

    fn flip(&mut self, body: &Arc<Term>) -> TermKind {
        let (effect, op, arg) = (Id::new("Flip"), Id::new("flip"), UNIT);
        TermKind::Let {
            x: self.name("b"),
            m: Mult::Many,
            ty: None,
            rhs: arc(TermKind::Do { effect, op, arg }, body.span),
            body: body.clone(),
        }
    }

    fn twice(&mut self, m: Mult, t: &Arc<Term>) -> TermKind {
        TermKind::Let {
            x: self.name("d"),
            m,
            ty: None,
            rhs: t.clone(),
            body: t.clone(),
        }
    }

    /// `let f = fn(u: Unit) => t in let _ = f(()) in f(())`
    fn closure(&mut self, t: &Arc<Term>) -> TermKind {
        let (f, u, d) = (self.name("f"), self.name("u"), self.name("d"));
        let params = vec![Param {
            name: Some(u),
            m: Mult::Many,
            ty: Type::UNIT,
        }];
        let body = t.clone();
        let call = TermKind::App {
            f: var(&f),
            args: vec![UNIT],
        };
        let call = arc(call, t.span);
        let calls = TermKind::Let {
            x: d,
            m: Mult::One,
            ty: None,
            rhs: call.clone(),
            body: call,
        };
        TermKind::Let {
            x: f,
            m: Mult::Many,
            ty: None,
            rhs: arc(TermKind::Fn { params, body }, t.span),
            body: arc(calls, t.span),
        }
    }

    fn term(&mut self, t: &Arc<Term>, scope: &[Id]) -> Arc<Term> {
        let mut kind = t.kind.clone();
        if let TermKind::Let {
            x,
            m,
            ty,
            rhs,
            body,
        } = &t.kind
            && self.r.one_in(3)
        {
            // What is bound happens twice. A `let` that is bound needs its type, so the new ones go
            // before this one.
            let bind = |x: &Id, m, rhs: Arc<Term>, body: Arc<Term>| {
                let (x, ty) = (x.clone(), None);
                arc(
                    TermKind::Let {
                        x,
                        m,
                        ty,
                        rhs,
                        body,
                    },
                    t.span,
                )
            };
            if self.r.one_in(3) {
                let d = self.name("d");
                return bind(&d, self.mult(), rhs.clone(), t.clone());
            }
            if let TermKind::Let {
                x: f,
                m: many,
                rhs,
                body: calls,
                ..
            } = self.closure(rhs)
                && let TermKind::Let {
                    x: d, rhs: call, ..
                } = &calls.kind
            {
                let last = TermKind::Let {
                    x: x.clone(),
                    m: *m,
                    ty: ty.clone(),
                    rhs: call.clone(),
                    body: body.clone(),
                };
                let calls = bind(d, Mult::One, call.clone(), arc(last, t.span));
                return bind(&f, many, rhs, calls);
            }
        }
        match self.r.below(16) {
            0 => {
                let m = self.mult();
                return arc(self.twice(m, t), t.span);
            }
            1 => return arc(self.closure(t), t.span),
            2 => return arc(self.flip(t), t.span),
            3 => return Arc::new(Term::atom(self.atom(scope), t.span)),
            4..=8 => {
                let mut atoms = atoms(&mut kind);
                if !atoms.is_empty() {
                    let i = self.r.below(atoms.len());
                    *atoms[i] = self.atom(scope);
                    return arc(kind, t.span);
                }
            }
            _ => {}
        }
        match &mut kind {
            TermKind::Fn { params, .. } => {
                let i = self.r.below(params.len());
                params[i] = self.param(&params[i]);
            }
            TermKind::Handler { ops, effect, .. } if !ops.is_empty() => match self.r.below(4) {
                0 => {
                    ops.pop();
                }
                1 => ops.push(ops[0].clone()),
                2 => *effect = Id::new(self.r.pick(&LABELS)),
                _ => {
                    let c: &mut OpClause = &mut ops[0];
                    std::mem::swap(&mut c.x, &mut c.k);
                }
            },
            TermKind::Inst { tys, rows, .. } => match self.r.below(4) {
                0 if !tys.is_empty() => {
                    let i = self.r.below(tys.len());
                    tys[i] = self.ty(&tys[i]);
                }
                1 => {
                    tys.pop();
                }
                _ if !rows.is_empty() => rows[0] = self.row(&rows[0]),
                _ => tys.push(INT),
            },
            TermKind::Do { effect, .. } => *effect = Id::new(self.r.pick(&LABELS)),
            TermKind::Con { args, .. }
            | TermKind::Prim { args, .. }
            | TermKind::App { args, .. } => match self.r.below(3) {
                0 if args.len() > 1 => args.swap(0, 1),
                1 => {
                    args.pop();
                }
                _ => args.push(self.atom(scope)),
            },
            TermKind::If { t, e, .. } => std::mem::swap(t, e),
            TermKind::Match { arms, .. } if !arms.is_empty() => {
                let i = self.r.below(arms.len());
                let a: Arm = arms[i].clone();
                match self.r.below(4) {
                    0 => {
                        arms.remove(i);
                    }
                    1 => arms.push(a),
                    2 => arms.push(Arm {
                        pat: CorePat::Wild,
                        ..a
                    }),
                    _ => arms.reverse(),
                }
            }
            TermKind::Let {
                m, ty, body, rhs, ..
            } => match self.r.below(6) {
                0..=2 => *m = self.mult(),
                3 => return body.clone(),
                4 => return rhs.clone(),
                _ => *ty = ty.as_ref().map(|t| self.ty(t)),
            },
            _ => {}
        }
        arc(kind, t.span)
    }
}

/// A place where a definition has a name.
enum Name<'a> {
    /// That of a parameter, which may have none.
    Param(&'a mut Option<Id>),
    /// Another binder, or a variable in a predicate.
    Other(&'a mut Id),
}

/// Goes through the names of a definition, and gives each one to `f` with the variables in scope.
struct Names<'f> {
    scope: Vec<Id>,
    f: &'f mut dyn FnMut(Name, &[Id]),
}

impl Names<'_> {
    fn def(&mut self, d: &mut Def) {
        self.params(&mut d.params);
        self.ty(&mut d.ret);
        self.term(&mut d.body);
    }

    fn params(&mut self, ps: &mut [Param]) {
        for p in ps {
            self.ty(&mut p.ty);
            (self.f)(Name::Param(&mut p.name), &self.scope);
            self.scope.extend(p.name.clone());
        }
    }

    fn binder(&mut self, x: &mut Id) {
        (self.f)(Name::Other(x), &self.scope);
        self.scope.push(x.clone());
    }

    fn ty(&mut self, t: &mut Type) {
        let depth = self.scope.len();
        match t {
            Type::Fun { params, ret, .. } => {
                self.params(params);
                self.ty(Arc::make_mut(ret));
            }
            Type::Refined { x, base, pred } => {
                self.ty(Arc::make_mut(base));
                self.binder(x);
                self.pred(pred);
            }
            Type::Pair(a, b)
            | Type::Hnd { arg: a, ret: b, .. }
            | Type::Cont { arg: a, ret: b, .. } => {
                self.ty(Arc::make_mut(a));
                self.ty(Arc::make_mut(b));
            }
            Type::Data(_, ts) => ts.iter_mut().for_each(|t| self.ty(t)),
            Type::RefCell(t) => self.ty(Arc::make_mut(t)),
            Type::Base(_) | Type::Var(_) | Type::Cap(_) => {}
        }
        self.scope.truncate(depth);
    }

    /// The variables of the comparisons. Those of the other forms stay as they are.
    fn pred(&mut self, p: &mut Pred) {
        match p {
            Pred::Cmp(_, a, b) => [a, b].into_iter().for_each(|q| self.pterm(q)),
            Pred::Term(q) => self.pterm(q),
            _ => {}
        }
    }

    fn pterm(&mut self, q: &mut PTerm) {
        if let PTerm::Var(x) = q {
            (self.f)(Name::Other(x), &self.scope);
        }
    }

    fn term(&mut self, t: &mut Arc<Term>) {
        let depth = self.scope.len();
        match &mut Arc::make_mut(t).kind {
            TermKind::Fn { params, body } => {
                self.params(params);
                self.term(body);
            }
            TermKind::Handle { body, .. } => self.term(body),
            TermKind::Handler { ret, ops, .. } => {
                self.binder(&mut ret.0);
                self.term(&mut ret.1);
                for c in ops {
                    self.scope.truncate(depth);
                    self.binder(&mut c.x);
                    self.binder(&mut c.k);
                    self.term(&mut c.body);
                }
            }
            TermKind::Let {
                x, ty, rhs, body, ..
            } => {
                ty.iter_mut().for_each(|t| self.ty(t));
                self.term(rhs);
                self.binder(x);
                self.term(body);
            }
            TermKind::If { t, e, .. } => {
                self.term(t);
                self.term(e);
            }
            TermKind::Match { arms, .. } => {
                for a in arms {
                    match &mut a.pat {
                        CorePat::Con(_, xs) => xs.iter_mut().for_each(|x| self.binder(x)),
                        CorePat::Pair(x, y) => [x, y].into_iter().for_each(|x| self.binder(x)),
                        CorePat::Lit(_) | CorePat::Wild => {}
                    }
                    self.term(&mut a.body);
                    self.scope.truncate(depth);
                }
            }
            TermKind::Inst { tys, .. } | TermKind::Prim { tys, .. } => {
                tys.iter_mut().for_each(|t| self.ty(t));
            }
            _ => {}
        }
        self.scope.truncate(depth);
    }
}

impl Mutator<'_> {
    /// Changes a name in a definition after `first`, and no use of it: to `_`, to none, or to that of
    /// another variable in scope.
    pub fn rename(&mut self, p: &mut Program, first: usize) {
        let i = first + self.r.below(p.defs.len() - first);
        let mut n = 0;
        let mut go = |f: &mut dyn FnMut(Name, &[Id])| {
            let scope = Vec::new();
            Names { scope, f }.def(&mut p.defs[i]);
        };
        go(&mut |_, _| n += 1);
        if n == 0 {
            return;
        }
        let at = self.r.below(n);
        let mut now = 0;
        go(&mut |name, scope| {
            now += 1;
            if now != at + 1 {
                return;
            }
            let new = match self.r.below(4) {
                0 => Id::wildcard(),
                _ if scope.is_empty() => Id::wildcard(),
                _ => self.r.pick(scope).clone(),
            };
            match name {
                Name::Param(x) => *x = (!self.r.one_in(4)).then_some(new),
                Name::Other(x) => *x = new,
            }
        });
    }
}

/// Gives the parameters of the function values of `d` the name `_`, or none.
pub fn unname(d: &mut Def, wild: bool) {
    fn go(t: &mut Arc<Term>, wild: bool) {
        let kind = &mut Arc::make_mut(t).kind;
        if let TermKind::Fn { params, .. } = kind {
            params
                .iter_mut()
                .for_each(|p| p.name = wild.then(Id::wildcard));
        }
        match kind {
            TermKind::Fn { body, .. } | TermKind::Handle { body, .. } => go(body, wild),
            TermKind::Let { rhs, body, .. } => {
                go(rhs, wild);
                go(body, wild);
            }
            _ => {}
        }
    }
    go(&mut d.body, wild);
}

/// The changes that use a once-only value twice, and the code that each must give (H.8, PT-4).
pub const DOUBLE: [(&str, &str); 9] = [
    ("use it again", "E-301"),
    ("use it again under another name", "E-301"),
    ("use it in a binding of multiplicity 0", "E-309"),
    ("call twice a function value that uses it", "E-307"),
    ("use it in a clause that runs twice", "E-307"),
    ("use it after an operation that returns twice", "E-305"),
    ("bind it at multiplicity w", "E-306"),
    ("put it in a list and take it out twice", "E-308"),
    ("put it in a reference and read it twice", "E-308"),
];

/// The once-only variable that `t` consumes, the type of that variable, and the type of `t`.
fn spent(t: &Term) -> Option<(&Id, Type, Type)> {
    let (what, a) = match &t.kind {
        TermKind::App {
            f: Atom::Global(f),
            args,
        } => (f, args.first()?),
        TermKind::Prim {
            op: PrimOp::Named(f),
            args,
            ..
        } => (f, args.first()?),
        _ => return None,
    };
    let Atom::Var(x) = a else { return None };
    let file = || data("FileH");
    let str = || Arc::new(Type::Base(BaseTy::Str));
    let (of, gives) = match what.as_str() {
        "eat" => (data("Token"), INT),
        "renew" => (data("Token"), data("Token")),
        "spend" => (data("Purse"), INT),
        "closeFile" => (file(), Type::UNIT),
        "writeFile" => (file(), file()),
        "readFile" => (file(), Type::Pair(str(), Arc::new(file()))),
        _ => return None,
    };
    Some((x, of, gives))
}

/// `t` with the variable `y` in the place of what it spends.
fn spending(t: &Arc<Term>, y: &Id) -> Arc<Term> {
    let mut kind = t.kind.clone();
    match &mut kind {
        TermKind::App { args, .. } | TermKind::Prim { args, .. } => args[0] = var(y),
        _ => {}
    }
    arc(kind, t.span)
}

/// `t` with the type of what is bound at each `let` that binds a changed place: another `let`, which
/// gives no type by itself.
fn typed(t: &Arc<Term>) -> Arc<Term> {
    let mut at = 0;
    let mut out = t.clone();
    while at < size(&out) {
        out = at_term(&out, &mut at.clone(), &mut Vec::new(), &mut |t, _| {
            let mut kind = t.kind.clone();
            if let TermKind::Let { ty, rhs, .. } = &mut kind
                && ty.is_none()
                && matches!(rhs.kind, TermKind::Let { .. })
            {
                *ty = first_spent(rhs);
            }
            arc(kind, t.span)
        });
        at += 1;
    }
    out
}

/// What the first term of `t` that spends something gives.
fn first_spent(t: &Term) -> Option<Type> {
    let here = spent(t).map(|(_, _, gives)| gives);
    here.or_else(|| children(t).iter().find_map(|t| first_spent(t)))
}

impl Mutator<'_> {
    /// Changes a place of a definition after `first` that spends a variable by the change `which` of
    /// [`DOUBLE`]. False if there is no such place.
    pub fn double(&mut self, p: &mut Program, first: usize, which: usize) -> bool {
        fn places(t: &Term, n: &mut usize, out: &mut Vec<usize>) {
            if spent(t).is_some() {
                out.push(*n);
            }
            *n += 1;
            children(t).iter().for_each(|t| places(t, n, out));
        }
        let mut all: Vec<(usize, usize)> = Vec::new();
        for (i, d) in p.defs.iter().enumerate().skip(first) {
            let mut out = Vec::new();
            places(&d.body, &mut 0, &mut out);
            all.extend(out.into_iter().map(|n| (i, n)));
        }
        if all.is_empty() {
            return false;
        }
        let (i, mut at) = *self.r.pick(&all);
        let d = &mut p.defs[i];
        d.body = at_term(&d.body, &mut at, &mut Vec::new(), &mut |t, _| {
            let Some((x, of, gives)) = spent(t) else {
                return t.clone();
            };
            arc(self.doubled(which, t, x, &of, &gives), t.span)
        });
        d.body = typed(&d.body);
        true
    }

    /// `let h: Hnd(..) = handler .. in handle body with h`, for an effect with one operation. The
    /// result has the type `gives` and the row of `t`.
    fn handled(
        &mut self,
        t: &Term,
        gives: &Type,
        (effect, op): (&str, &str),
        body: TermKind,
        clause: &dyn Fn(&Id) -> TermKind,
    ) -> TermKind {
        let (h, v) = (self.name("h"), self.name("x"));
        let (u, k) = (self.name("u"), self.name("k"));
        let io = matches!(&t.kind, TermKind::Prim { .. });
        let clause = OpClause {
            op: Id::new(op),
            x: u,
            body: arc(clause(&k), t.span),
            k,
        };
        let handler = TermKind::Handler {
            effect: Id::new(effect),
            ret: (v.clone(), arc(TermKind::Atom(var(&v)), t.span)),
            ops: vec![clause],
        };
        let ty = Type::Hnd {
            effect: Id::new(effect),
            arg: Arc::new(gives.clone()),
            ret: Arc::new(gives.clone()),
            row: Row {
                labels: io.then(|| Id::new("IO")).into_iter().collect(),
                tail: None,
            },
        };
        let handle = TermKind::Handle {
            body: arc(body, t.span),
            handler: var(&h),
        };
        TermKind::Let {
            x: h,
            m: Mult::Many,
            ty: Some(ty),
            rhs: arc(handler, t.span),
            body: arc(handle, t.span),
        }
    }

    fn doubled(
        &mut self,
        which: usize,
        t: &Arc<Term>,
        x: &Id,
        of: &Type,
        gives: &Type,
    ) -> TermKind {
        let span = t.span;
        let bind =
            |x: Id, m: Mult, ty: Option<Type>, rhs: TermKind, body: TermKind| TermKind::Let {
                x,
                m,
                ty,
                rhs: arc(rhs, span),
                body: arc(body, span),
            };
        let resume = |k: &Id, arg: Atom| TermKind::Resume { k: var(k), arg };
        match which {
            0 => self.twice(Mult::One, t),
            1 => {
                let y = self.name("y");
                let both = self.twice(Mult::One, t);
                let TermKind::Let { x: d, rhs, .. } = both.clone() else {
                    return both;
                };
                let last = spending(t, &y).kind.clone();
                let both = bind(d, Mult::One, None, rhs.kind.clone(), last);
                bind(y, Mult::One, None, TermKind::Atom(var(x)), both)
            }
            2 => self.twice(Mult::Zero, t),
            3 => self.closure(t),
            4 => {
                // The operation runs twice, and the last time its clause gives the result.
                let tell = |n: i64| TermKind::Do {
                    effect: Id::new("Tell"),
                    op: Id::new("tell"),
                    arg: Atom::Lit(Lit::Int(n.into())),
                };
                let again = t.kind.clone();
                let wild = || Id::wildcard();
                let body = bind(
                    wild(),
                    Mult::Many,
                    None,
                    tell(1),
                    bind(wild(), Mult::Many, None, tell(2), again.clone()),
                );
                self.handled(t, gives, ("Tell", "tell"), body, &|k| {
                    bind(wild(), Mult::One, None, again.clone(), resume(k, UNIT))
                })
            }
            5 => {
                let body = self.flip(t);
                let truth = |b: bool| Atom::Lit(Lit::Bool(b));
                self.handled(t, gives, ("Flip", "flip"), body, &|k| {
                    let (first, last) = (resume(k, truth(true)), resume(k, truth(false)));
                    bind(Id::wildcard(), Mult::One, None, first, last)
                })
            }
            6 => {
                let y = self.name("y");
                let again = self.twice(Mult::One, &spending(t, &y));
                bind(y, Mult::Many, None, TermKind::Atom(var(x)), again)
            }
            7 | 8 => {
                let (l, y, z) = (self.name("l"), self.name("y"), self.name("z"));
                let first = spending(t, &y);
                let last = spending(t, &z).kind.clone();
                if which == 8 {
                    let get = || TermKind::Get(var(&l));
                    let end = bind(z.clone(), Mult::One, None, get(), last);
                    let end = bind(Id::wildcard(), Mult::One, None, first.kind.clone(), end);
                    let end = bind(y, Mult::One, None, get(), end);
                    return bind(l.clone(), Mult::Many, None, TermKind::New(var(x)), end);
                }
                let list = Type::Data(Id::new("List"), vec![of.clone()]);
                let (cons, nil, n) = (Id::new("Cons"), Id::new("Nil"), self.name("n"));
                let empty = TermKind::Con {
                    ctor: nil.clone(),
                    args: Vec::new(),
                };
                let one = TermKind::Con {
                    ctor: cons.clone(),
                    args: vec![var(x), var(&n)],
                };
                // The list is not empty, so the last arm never runs.
                let take = |y: &Id, e: TermKind| TermKind::Match {
                    scrut: var(&l),
                    arms: vec![
                        Arm {
                            pat: CorePat::Con(cons.clone(), vec![y.clone(), Id::wildcard()]),
                            body: arc(e, span),
                        },
                        Arm {
                            pat: CorePat::Con(nil.clone(), Vec::new()),
                            body: t.clone(),
                        },
                    ],
                };
                let end = bind(
                    Id::wildcard(),
                    Mult::One,
                    Some(gives.clone()),
                    take(&y, first.kind.clone()),
                    take(&z, last),
                );
                let end = bind(l.clone(), Mult::Many, Some(list.clone()), one, end);
                bind(n, Mult::Many, Some(list), empty, end)
            }
            _ => t.kind.clone(),
        }
    }
}
