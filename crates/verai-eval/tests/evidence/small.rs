//! Every term of a small language up to a size (DT-2). The language has one of each thing that the
//! rules on use, effects and capture look at: a once-only value, a function that spends it, an operator, a one-shot
//! and a multishot operation, a function value with an effect, and a binder of each multiplicity.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use verai_core::{
    Arm, Atom, CorePat, Id, Lit, Mult, Param, PrimOp, Program, Row, Term, TermKind, Type,
};
use verai_syntax::ast::{BaseTy, BinOp, UnOp};
use verai_syntax::{FileId, Span};

/// The size of the largest terms, in nodes (DECISIONS.md, D-025).
pub const SIZE: usize = 5;
/// The same for the terms whose types need not fit.
pub const LOOSE: usize = 4;

const DECLS: &str = "
effect Ask { ask : Unit -> Int }
multishot effect Flip { flip : Unit -> Bool }
affine type Token = Token(Int)
total def eat(t: Token) : Int = match t with | Token(n) => n end
def f(t: Token, g: (x:1 Token) -> Int ! <Flip>, b: Bool) : Int ! <Flip> = 0
def main() : Unit =
  let n = handle f(Token(1), fn(x: Token) : Int ! <Flip> => eat(x), true) with handler Flip {
    | return(x) => x
    | flip(u, k) => let a = resume k(true) in let b = resume k(false) in a + b
  } in ()
";

fn at() -> Span {
    Span::point(FileId(2), 0)
}

fn arc(kind: TermKind) -> Arc<Term> {
    Arc::new(Term::new(kind, at()))
}

/// The program whose definition `f` has the body `body`.
pub fn program(body: &Arc<Term>) -> Program {
    static BASE: LazyLock<Program> = LazyLock::new(|| {
        let e = verai_elab::program("", &[DECLS]).unwrap_or_else(|ps| panic!("{ps:#?}"));
        e.program
    });
    let mut p = BASE.clone();
    let f = p.defs.iter_mut().find(|d| d.id.as_str() == "f").expect("f");
    f.body = body.clone();
    p
}

/// What a term gives. In the terms of [`Kind::Loose`] nothing is known of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    Loose,
    Int,
    Token,
    Fun,
}

impl Kind {
    const SORTS: [Kind; 3] = [Kind::Int, Kind::Token, Kind::Fun];

    fn ty(self) -> Option<Type> {
        match self {
            Kind::Loose => None,
            Kind::Int => Some(INT),
            Kind::Token => Some(token()),
            Kind::Fun => Some(Type::Fun {
                params: vec![Param {
                    name: Some(Id::new("a")),
                    m: Mult::One,
                    ty: token(),
                }],
                ret: Arc::new(INT),
                row: Row {
                    labels: vec![Id::new("Flip")],
                    tail: None,
                },
            }),
        }
    }
}

const INT: Type = Type::Base(BaseTy::Int);

fn token() -> Type {
    Type::Data(Id::new("Token"), Vec::new())
}

/// The terms made so far, by size, kind and the kinds of the variables in scope.
type Memo = HashMap<(usize, Kind, Vec<Kind>), Arc<Vec<Arc<Term>>>>;

/// The terms of the kind `want` with exactly `n` nodes, where `scope` has the kinds of the variables
/// `v0`, `v1`.. The variables of `f` are in scope too. Whether a variable may be used where it is, and
/// how often, is for the checkers to say.
fn terms(n: usize, want: Kind, scope: &[Kind], memo: &mut Memo) -> Arc<Vec<Arc<Term>>> {
    let key = (n, want, scope.to_vec());
    if let Some(ts) = memo.get(&key) {
        return ts.clone();
    }
    let loose = want == Kind::Loose;
    let var = |x: &str| Atom::Var(Id::new(x));
    // The variables that may stand for a value of the kind `k`.
    let vars = |k: Kind| -> Vec<Atom> {
        let own = [("t", Kind::Token), ("g", Kind::Fun)];
        let own = own.iter().filter(|(_, u)| loose || *u == k);
        let own = own.map(|(x, _)| var(x));
        let bound = scope.iter().enumerate().filter(|(_, u)| loose || **u == k);
        own.chain(bound.map(|(i, _)| var(&format!("v{i}"))))
            .collect()
    };
    let mut out = Vec::new();
    if n == 1 {
        if loose || want == Kind::Int {
            out.push(arc(TermKind::Atom(Atom::Lit(Lit::Int(0.into())))));
            let eat = Atom::Global(Id::new("eat"));
            for f in std::iter::once(eat).chain(vars(Kind::Fun)) {
                for x in vars(Kind::Token) {
                    let (f, args) = (f.clone(), vec![x]);
                    out.push(arc(TermKind::App { f, args }));
                }
            }
        }
        if loose || want == Kind::Int {
            // An operator uses each operand once.
            let ints = vars(Kind::Int);
            for (i, x) in ints.iter().enumerate() {
                for y in &ints[i..] {
                    out.push(arc(TermKind::Prim {
                        op: PrimOp::Bin(BinOp::Add),
                        tys: Vec::new(),
                        rows: Vec::new(),
                        args: vec![x.clone(), y.clone()],
                    }));
                }
            }
            for x in ints {
                out.push(arc(TermKind::Prim {
                    op: PrimOp::Un(UnOp::Neg),
                    tys: Vec::new(),
                    rows: Vec::new(),
                    args: vec![x],
                }));
            }
        }
        if want == Kind::Token {
            let (ctor, args) = (Id::new("Token"), vec![Atom::Lit(Lit::Int(0.into()))]);
            out.push(arc(TermKind::Con { ctor, args }));
        }
        if loose {
            out.push(flip());
        }
        out.extend(vars(want).into_iter().map(|x| arc(TermKind::Atom(x))));
    } else {
        let x = Id::new(&format!("v{}", scope.len()));
        let with = |k: Kind| [scope, &[k]].concat();
        // A function value that takes a token.
        if loose || want == Kind::Fun {
            let (result, inner) = match want {
                Kind::Loose => (Kind::Loose, Kind::Loose),
                _ => (Kind::Int, Kind::Token),
            };
            for body in terms(n - 1, result, &with(inner), memo).iter() {
                let params = vec![Param {
                    name: Some(x.clone()),
                    m: Mult::One,
                    ty: token(),
                }];
                let body = body.clone();
                out.push(arc(TermKind::Fn { params, body }));
            }
        }
        // A match that spends a token, and a computation that comes after `flip`.
        for body in terms(
            n - 1,
            want,
            &with(if loose { want } else { Kind::Int }),
            memo,
        )
        .iter()
        {
            for scrut in vars(Kind::Token) {
                out.push(arc(TermKind::Match {
                    scrut,
                    arms: vec![Arm {
                        pat: CorePat::Con(Id::new("Token"), vec![x.clone()]),
                        body: body.clone(),
                    }],
                }));
            }
        }
        if !loose {
            for body in terms(n - 1, want, scope, memo).iter() {
                out.push(arc(TermKind::Let {
                    x: Id::wildcard(),
                    m: Mult::Many,
                    ty: None,
                    rhs: flip(),
                    body: body.clone(),
                }));
            }
        }
        for left in 1..n - 1 {
            let right = n - 1 - left;
            let sorts: &[Kind] = if loose { &[Kind::Loose] } else { &Kind::SORTS };
            for &k in sorts {
                let (rhs, body) = (
                    terms(left, k, scope, memo),
                    terms(right, want, &with(k), memo),
                );
                for (r, b) in rhs.iter().flat_map(|r| body.iter().map(move |b| (r, b))) {
                    // The type is written only where the core needs it.
                    let simple = matches!(
                        r.kind,
                        TermKind::Atom(_)
                            | TermKind::App { .. }
                            | TermKind::Prim { .. }
                            | TermKind::Fn { .. }
                            | TermKind::Con { .. }
                    );
                    for m in Mult::ALL {
                        out.push(arc(TermKind::Let {
                            x: x.clone(),
                            m,
                            ty: if simple { None } else { k.ty() },
                            rhs: r.clone(),
                            body: b.clone(),
                        }));
                    }
                }
            }
            let (yes, no) = (
                terms(left, want, scope, memo),
                terms(right, want, scope, memo),
            );
            for (t, e) in yes.iter().flat_map(|t| no.iter().map(move |e| (t, e))) {
                out.push(arc(TermKind::If {
                    c: var("b"),
                    t: t.clone(),
                    e: e.clone(),
                }));
            }
        }
    }
    let out = Arc::new(out);
    memo.insert(key, out.clone());
    out
}

fn flip() -> Arc<Term> {
    arc(TermKind::Do {
        effect: Id::new("Flip"),
        op: Id::new("flip"),
        arg: Atom::Lit(Lit::Unit),
    })
}

/// Every body with at most [`LOOSE`] nodes, whatever its types, and every one with at most [`SIZE`]
/// nodes whose types fit.
pub fn bodies() -> Vec<Arc<Term>> {
    let mut memo = Memo::new();
    let mut out = Vec::new();
    for (most, kind) in [(LOOSE, Kind::Loose), (SIZE, Kind::Int)] {
        for n in 1..=most {
            out.extend(terms(n, kind, &[], &mut memo).iter().cloned());
        }
    }
    out
}
