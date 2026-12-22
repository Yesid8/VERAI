//! The printed form of the core: the notation of 2.1, with every multiplicity, type and row that
//! the core holds. Golden tests compare it. Two programs may print alike: a variable and a definition of
//! one name, or a datatype without constructors and an abstract type.

use crate::{
    Arm, Atom, CorePat, Id, Kappa, Lit, Mult, PTerm, Param, Pred, PrimOp, Program, Row, RowKind,
    Term, TermKind, Type, UNNAMED,
};
use std::fmt::Write;
use verai_syntax::ast::{BaseTy, UnOp};
use verai_syntax::{on_deep_stack, quote};

/// Prints a whole program: datatypes, effects, permissions and primitives, then the definitions.
pub fn program(p: &Program) -> String {
    on_deep_stack(|| {
        let mut w = Writer::default();
        for d in &p.datas {
            if d.affine {
                w.s("affine ");
            }
            w.s("type ");
            w.id(&d.id);
            d.params.iter().for_each(|a| w.spaced(a));
            for (i, c) in d.ctors.iter().flatten().enumerate() {
                w.s(if i == 0 { " = " } else { " | " });
                w.id(&c.id);
                if !c.fields.is_empty() {
                    w.list("(", &c.fields, ")", Writer::ty);
                }
            }
            w.s("\n");
        }
        for e in &p.effects {
            if e.host {
                w.s("host ");
            }
            if e.multishot {
                w.s("multishot ");
            }
            w.s("effect ");
            w.id(&e.label);
            w.list(" { ", &e.ops, " }\n", |w, op| {
                w.id(&op.id);
                w.s(" : ");
                w.ty(&op.arg);
                w.s(" -> ");
                w.ty(&op.ret);
            });
        }
        for q in &p.permissions {
            w.s("permission ");
            w.id(q);
            w.s("\n");
        }
        for q in &p.prims {
            w.s("primitive ");
            w.signature(
                &q.id,
                &q.ty_params,
                &q.row_params,
                &q.params,
                &q.ret,
                &q.row,
            );
            w.s("\n");
        }
        for d in &p.defs {
            w.s(if w.out.is_empty() { "" } else { "\n" });
            w.def(d);
        }
        w.out
    })
}

/// Prints one definition.
pub fn def(d: &crate::Def) -> String {
    on_deep_stack(|| {
        let mut w = Writer::default();
        w.def(d);
        w.out
    })
}

/// Prints one term.
pub fn term(t: &Term) -> String {
    on_deep_stack(|| {
        let mut w = Writer::default();
        w.term(t);
        w.out
    })
}

/// Prints an atom.
pub fn atom(a: &Atom) -> String {
    let mut w = Writer::default();
    w.atom(a);
    w.out
}

/// Prints a type for a message: as the source writes it, without the multiplicities `w` and the empty
/// rows that the source leaves out.
pub fn ty(t: &Type) -> String {
    let mut w = Writer {
        brief: true,
        ..Writer::default()
    };
    w.ty(t);
    w.out
}

/// Prints a row.
pub fn row(r: &Row) -> String {
    let mut w = Writer::default();
    w.row(r);
    w.out
}

#[derive(Default)]
struct Writer {
    out: String,
    indent: usize,
    /// For a message, and not for a golden test or a digest.
    brief: bool,
}

/// A term laid out on lines of its own.
fn is_block(t: &Term) -> bool {
    match &t.kind {
        TermKind::Let { .. } | TermKind::Match { .. } | TermKind::Handler { .. } => true,
        TermKind::If { t, e, .. } => is_block(t) || is_block(e),
        TermKind::Fn { body, .. } | TermKind::Handle { body, .. } => is_block(body),
        _ => false,
    }
}

impl Writer {
    fn s(&mut self, s: &str) {
        self.out.push_str(s);
    }

    fn id(&mut self, i: &Id) {
        // The checker calls `_ 1`, `_ 2` and so on the parameters without a name.
        let unnamed = self.brief && i.as_str().starts_with(UNNAMED);
        self.s(if unnamed { "_" } else { i.as_str() });
    }

    fn spaced(&mut self, i: &Id) {
        self.s(" ");
        self.id(i);
    }

    fn fmt(&mut self, a: std::fmt::Arguments<'_>) {
        // Writing to a String does not fail.
        let _ = self.out.write_fmt(a);
    }

    fn list<T>(&mut self, open: &str, ts: &[T], close: &str, mut f: impl FnMut(&mut Self, &T)) {
        self.s(open);
        for (i, t) in ts.iter().enumerate() {
            if i > 0 {
                self.s(", ");
            }
            f(self, t);
        }
        self.s(close);
    }

    fn newline(&mut self) {
        self.s("\n");
        for _ in 0..self.indent {
            self.s("  ");
        }
    }

    // ---- types ------------------------------------------------------------------------------------

    fn row(&mut self, r: &Row) {
        match (&r.tail, r.labels.is_empty()) {
            (Some(v), true) => self.id(v),
            (tail, _) => {
                self.list("<", &r.labels, "", Writer::id);
                if let Some(v) = tail {
                    self.s(" | ");
                    self.id(v);
                }
                self.s(">");
            }
        }
    }

    fn param(&mut self, p: &Param) {
        if self.brief && p.m == Mult::Many {
            if let Some(n) = &p.name {
                self.fmt(format_args!("{n}: "));
            }
            return self.ty(&p.ty);
        }
        match &p.name {
            Some(n) => self.id(n),
            None => self.s("_"),
        }
        self.fmt(format_args!(":{} ", p.m));
        self.ty(&p.ty);
    }

    fn ty_atom(&mut self, t: &Type) {
        let bare = match t {
            Type::Fun { .. } | Type::RefCell(_) => false,
            Type::Data(_, args) => args.is_empty(),
            _ => true,
        };
        if bare {
            self.ty(t);
        } else {
            self.s("(");
            self.ty(t);
            self.s(")");
        }
    }

    fn ty(&mut self, t: &Type) {
        match t {
            Type::Base(b) => self.s(match b {
                BaseTy::Int => "Int",
                BaseTy::Bool => "Bool",
                BaseTy::Str => "Str",
                BaseTy::Unit => "Unit",
            }),
            Type::Var(a) => self.id(a),
            Type::Fun { params, ret, row } => {
                self.list("(", params, ") -> ", Writer::param);
                self.ty(ret);
                if !self.brief || *row != Row::default() {
                    self.s(" ! ");
                    self.row(row);
                }
            }
            Type::Pair(..) => {
                // A right-nested pair, written as the tuple it stands for.
                self.s("(");
                let mut t = t;
                while let Type::Pair(a, b) = t {
                    self.ty(a);
                    self.s(", ");
                    t = b;
                }
                self.ty(t);
                self.s(")");
            }
            Type::Data(d, args) => {
                self.id(d);
                for a in args {
                    self.s(" ");
                    self.ty_atom(a);
                }
            }
            Type::Refined { x, base, pred } => {
                self.s("{");
                self.id(x);
                self.s(": ");
                self.ty(base);
                self.s(" | ");
                self.pred(pred);
                self.s("}");
            }
            Type::RefCell(t) => {
                self.s("Ref ");
                self.ty_atom(t);
            }
            Type::Cap(p) => self.fmt(format_args!("Cap[{p}]")),
            Type::Hnd {
                effect,
                arg,
                ret,
                row,
            } => {
                self.fmt(format_args!("Hnd({effect}, "));
                self.three(arg, ret, row);
            }
            Type::Cont {
                kappa,
                arg,
                ret,
                row,
            } => {
                self.s(match kappa {
                    Kappa::One => "Cont[1](",
                    Kappa::Many => "Cont[w](",
                });
                self.three(arg, ret, row);
            }
        }
    }

    fn three(&mut self, a: &Type, b: &Type, r: &Row) {
        self.ty(a);
        self.s(", ");
        self.ty(b);
        self.s(", ");
        self.row(r);
        self.s(")");
    }

    // ---- predicates: every compound part in parentheses -----------------------------------------------

    fn pred(&mut self, p: &Pred) {
        let mut two = |a: &Pred, op: &str, b: &Pred| {
            self.pred_atom(a);
            self.s(op);
            self.pred_atom(b);
        };
        match p {
            Pred::And(a, b) => two(a, " && ", b),
            Pred::Or(a, b) => two(a, " || ", b),
            Pred::Implies(a, b) => two(a, " ==> ", b),
            Pred::Not(a) => {
                self.s("!");
                self.pred_atom(a);
            }
            Pred::Cmp(op, a, b) => {
                self.pterm(a);
                self.fmt(format_args!(" {} ", op.as_str()));
                self.pterm(b);
            }
            Pred::Term(t) => self.pterm(t),
        }
    }

    fn pred_atom(&mut self, p: &Pred) {
        if matches!(p, Pred::Cmp(..) | Pred::Term(_)) {
            self.pred(p);
        } else {
            self.s("(");
            self.pred(p);
            self.s(")");
        }
    }

    fn pterm(&mut self, t: &PTerm) {
        match t {
            PTerm::Var(x) => self.id(x),
            PTerm::Lit(l) => self.lit(l),
            PTerm::Bin(op, a, b) => {
                self.pterm_atom(a);
                self.fmt(format_args!(" {} ", op.as_str()));
                self.pterm_atom(b);
            }
            PTerm::Neg(a) => {
                self.s("-");
                self.pterm_atom(a);
            }
            PTerm::Con(c, ts) if ts.is_empty() => self.id(c),
            PTerm::Con(c, ts) | PTerm::Call(c, ts) => {
                self.id(c);
                self.list("(", ts, ")", Writer::pterm);
            }
            PTerm::Pair(a, b) => {
                self.s("(");
                self.pterm(a);
                self.s(", ");
                self.pterm(b);
                self.s(")");
            }
            PTerm::If(c, a, b) => {
                self.s("(if ");
                self.pred(c);
                self.s(" then ");
                self.pterm(a);
                self.s(" else ");
                self.pterm(b);
                self.s(")");
            }
        }
    }

    fn pterm_atom(&mut self, t: &PTerm) {
        if matches!(t, PTerm::Bin(..) | PTerm::Neg(_)) {
            self.s("(");
            self.pterm(t);
            self.s(")");
        } else {
            self.pterm(t);
        }
    }

    // ---- terms --------------------------------------------------------------------------------------

    fn lit(&mut self, l: &Lit) {
        match l {
            Lit::Int(n) => self.fmt(format_args!("{n}")),
            Lit::Bool(b) => self.fmt(format_args!("{b}")),
            Lit::Str(s) => self.s(&quote(s)),
            Lit::Unit => self.s("()"),
        }
    }

    fn atom(&mut self, a: &Atom) {
        match a {
            Atom::Var(x) | Atom::Global(x) => self.id(x),
            Atom::Lit(l) => self.lit(l),
        }
    }

    fn instance(&mut self, tys: &[Type], rows: &[Row]) {
        self.list("[", tys, "", Writer::ty);
        if !rows.is_empty() {
            self.list(
                if tys.is_empty() { "; " } else { " ; " },
                rows,
                "",
                Writer::row,
            );
        }
        self.s("]");
    }

    fn call(&mut self, f: &Id, args: &[Atom]) {
        self.id(f);
        self.list("(", args, ")", Writer::atom);
    }

    /// A body after `=>` or `=`: on the same line, or on lines of its own.
    fn body(&mut self, t: &Term) {
        if is_block(t) {
            self.indent += 1;
            self.newline();
            self.term(t);
            self.indent -= 1;
        } else {
            self.s(" ");
            self.term(t);
        }
    }

    fn arm(&mut self, a: &Arm) {
        self.newline();
        match &a.pat {
            CorePat::Con(c, xs) => {
                self.id(c);
                if !xs.is_empty() {
                    self.list("(", xs, ")", Writer::id);
                }
            }
            CorePat::Pair(x, y) => self.fmt(format_args!("({x}, {y})")),
            CorePat::Lit(l) => self.lit(l),
            CorePat::Wild => self.s("_"),
        }
        self.s(" =>");
        self.body(&a.body);
    }

    fn term(&mut self, mut t: &Term) {
        // The body of a `let` is printed by the loop: a term can be a very long chain of them.
        while let TermKind::Let {
            x,
            m,
            ty,
            rhs,
            body,
        } = &t.kind
        {
            self.s("let ");
            self.id(x);
            self.fmt(format_args!(":{m}"));
            if let Some(ty) = ty {
                self.s(" ");
                self.ty(ty);
            }
            self.s(" =");
            self.body(rhs);
            if is_block(rhs) {
                self.newline();
                self.s("in");
            } else {
                self.s(" in");
            }
            self.newline();
            t = body;
        }
        match &t.kind {
            TermKind::Let { .. } => {}
            TermKind::Atom(a) => self.atom(a),
            TermKind::Fn { params, body } => {
                self.list("fn(", params, ") =>", Writer::param);
                self.body(body);
            }
            TermKind::Con { ctor, args } if args.is_empty() => self.id(ctor),
            TermKind::Con { ctor, args } => self.call(ctor, args),
            TermKind::Pair(a, b) => {
                self.s("(");
                self.atom(a);
                self.s(", ");
                self.atom(b);
                self.s(")");
            }
            TermKind::Handler { effect, ret, ops } => {
                self.fmt(format_args!("handler {effect} {{"));
                self.indent += 1;
                self.newline();
                self.fmt(format_args!("return({}) =>", ret.0));
                self.body(&ret.1);
                for c in ops {
                    self.newline();
                    self.fmt(format_args!("{}({}, {}) =>", c.op, c.x, c.k));
                    self.body(&c.body);
                }
                self.indent -= 1;
                self.newline();
                self.s("}");
            }
            TermKind::App { f, args } => {
                self.atom(f);
                self.list("(", args, ")", Writer::atom);
            }
            TermKind::Inst { def, tys, rows } => {
                self.id(def);
                self.instance(tys, rows);
            }
            TermKind::Prim {
                op,
                tys,
                rows,
                args,
            } => match (op, &args[..]) {
                (PrimOp::Bin(op), [a, b]) => {
                    self.atom(a);
                    self.fmt(format_args!(" {} ", op.as_str()));
                    self.atom(b);
                }
                (PrimOp::Un(op), [a]) => {
                    self.s(match op {
                        UnOp::Not => "!",
                        UnOp::Neg => "-",
                    });
                    // `-(-1)`: two signs would be a comment.
                    self.s("(");
                    self.atom(a);
                    self.s(")");
                }
                (PrimOp::Named(p), args) => {
                    self.id(p);
                    if !(tys.is_empty() && rows.is_empty()) {
                        self.instance(tys, rows);
                    }
                    self.list("(", args, ")", Writer::atom);
                }
                (PrimOp::Bin(op), args) => self.call(&Id::new(op.as_str()), args),
                (PrimOp::Un(_), args) => self.call(&Id::new("unary"), args),
            },
            TermKind::If { c, t: a, e: b } => {
                self.s("if ");
                self.atom(c);
                self.s(" then");
                let block = is_block(t);
                for (branch, last) in [(a, false), (b, true)] {
                    if block {
                        self.indent += 1;
                        self.newline();
                        self.term(branch);
                        self.indent -= 1;
                    } else {
                        self.s(" ");
                        self.term(branch);
                    }
                    if !last && block {
                        self.newline();
                        self.s("else");
                    } else if !last {
                        self.s(" else");
                    }
                }
            }
            TermKind::Match { scrut, arms } => {
                self.s("match ");
                self.atom(scrut);
                self.s(" with {");
                self.indent += 1;
                arms.iter().for_each(|a| self.arm(a));
                self.indent -= 1;
                self.newline();
                self.s("}");
            }
            TermKind::Do { effect, op, arg } => {
                self.fmt(format_args!("do {effect}.{op} "));
                self.atom(arg);
            }
            TermKind::Handle { body, handler } => {
                self.s("handle");
                self.body(body);
                if is_block(body) {
                    self.newline();
                    self.s("with ");
                } else {
                    self.s(" with ");
                }
                self.atom(handler);
            }
            TermKind::Resume { k, arg } => {
                self.s("resume ");
                self.atom(k);
                self.s(" ");
                self.atom(arg);
            }
            TermKind::New(a) => self.word("new ", a),
            TermKind::Get(a) => self.word("get ", a),
            TermKind::Put(a, b) => {
                self.word("put ", a);
                self.s(" ");
                self.atom(b);
            }
            TermKind::Unfold { def, args } => {
                self.s("unfold ");
                self.id(def);
                self.list("(", args, ")", Writer::pterm);
            }
            TermKind::Hole(h) => self.fmt(format_args!("?{h}")),
        }
    }

    fn word(&mut self, w: &str, a: &Atom) {
        self.s(w);
        self.atom(a);
    }

    // ---- definitions --------------------------------------------------------------------------------

    fn signature(
        &mut self,
        id: &Id,
        tys: &[Id],
        rows: &[(Id, RowKind)],
        params: &[Param],
        ret: &Type,
        row: &Row,
    ) {
        self.id(id);
        if !(tys.is_empty() && rows.is_empty()) {
            self.list("[", tys, "", Writer::id);
            for (i, (r, k)) in rows.iter().enumerate() {
                self.s(if i > 0 || !tys.is_empty() { ", " } else { "" });
                self.s(match k {
                    RowKind::OneShot => "row ",
                    RowKind::MultiShot => "multishot row ",
                });
                self.id(r);
            }
            self.s("]");
        }
        self.list("(", params, ") : ", Writer::param);
        self.ty(ret);
        self.s(" ! ");
        self.row(row);
    }

    fn def(&mut self, d: &crate::Def) {
        self.s(if d.total { "total def " } else { "def " });
        self.signature(
            &d.id,
            &d.ty_params,
            &d.row_params,
            &d.params,
            &d.ret,
            &d.row,
        );
        if let Some(q) = &d.decreases {
            self.s(" decreases ");
            self.pterm(q);
        }
        self.s(" =");
        self.indent += 1;
        self.newline();
        self.term(&d.body);
        self.indent -= 1;
        self.s("\n");
    }
}
