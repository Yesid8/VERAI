//! Whole programs: the declarations, (Def) and (Main) (C.1, C.8).

use crate::check::Checker;
use crate::ctx::{Ctx, Delta};
use crate::env::{Env, Scheme, is_primitive};
use crate::rows;
use crate::wf::Scope;
use std::collections::{BTreeMap, HashSet};
use verai_core::{Def, EffectDecl, Id, Program, Row, Type, print};
use verai_syntax::{Code, Diag, FileId, Span, on_stack};

/// What the checker found in an accepted program.
#[derive(Clone, Debug)]
pub struct Checked {
    /// The signature of every definition.
    pub schemes: BTreeMap<Id, Scheme>,
    /// The row that the body of each definition was found to perform, which its signature may exceed.
    pub rows: BTreeMap<Id, Row>,
    /// The warnings (W-310).
    pub warnings: Vec<Diag>,
    /// The digest of the program that was checked: the machine runs no other (F-09).
    pub digest: u64,
}

/// The stack of the passes that recurse on types: the type of a tuple is as deep as the tuple is long.
/// Only what is used is committed by the operating system.
pub const STACK_SIZE: usize = 512 << 20;

/// Checks a program by the rules of Appendix C, in mode NoRefinements (P.5).
pub fn check_program(p: &Program) -> Result<Checked, Vec<Diag>> {
    on_stack(STACK_SIZE, || program(p))
}

fn program(p: &Program) -> Result<Checked, Vec<Diag>> {
    let env = Env::new(p);
    let mut errors = Vec::new();
    declarations(p, &env, &mut errors);
    let (mut schemes, mut rows) = (BTreeMap::new(), BTreeMap::new());
    let mut warnings = Vec::new();
    for d in &p.defs {
        match definition(d, &env) {
            Ok((row, ws)) => {
                warnings.extend(ws);
                let s = env.def(&d.id).cloned();
                schemes.extend(s.map(|s| (d.id.clone(), s)));
                rows.insert(d.id.clone(), row);
            }
            Err(es) => errors.extend(es),
        }
    }
    errors.extend(main(p).err());
    if errors.is_empty() {
        let digest = p.digest();
        // The body of an arm can be in several places of the core.
        warnings.sort_by_key(Diag::span);
        warnings.dedup();
        Ok(Checked {
            schemes,
            rows,
            warnings,
            digest,
        })
    } else {
        errors.sort_by_key(Diag::span);
        errors.dedup();
        Err(errors)
    }
}

/// The start of the program, for what has no place of its own.
fn start() -> Span {
    Span::point(FileId(0), 0)
}

/// Every declaration but the definitions is well-formed (C.1).
fn declarations(p: &Program, env: &Env, errors: &mut Vec<Diag>) {
    let mut names: HashSet<(&str, &Id)> = HashSet::new();
    let ctors = p.datas.iter().flat_map(|d| d.ctors.iter().flatten());
    let all = p.datas.iter().map(|d| ("type", &d.id));
    let all = all.chain(ctors.map(|c| ("constructor", &c.id)));
    let all = all.chain(p.effects.iter().map(|e| ("effect", &e.label)));
    let all = all.chain(p.permissions.iter().map(|q| ("permission", q)));
    let all = all.chain(p.prims.iter().map(|q| ("definition", &q.id)));
    let all = all.chain(p.defs.iter().map(|d| ("definition", &d.id)));
    for (what, id) in all {
        if !names.insert((what, id)) || (what == "effect" && is_primitive(id)) {
            let msg = format!("the {what} `{id}` is declared twice");
            errors.push(Diag::new(Code::E203, start(), msg));
        }
    }
    let scope = |tys, rows| Scope {
        env,
        tys,
        rows,
        vars: &|_| None,
        at: start(),
    };
    for d in &p.datas {
        let fields = d.ctors.iter().flatten().flat_map(|c| &c.fields);
        let ok = distinct(&d.params, start());
        let s = scope(&d.params, &[]);
        let what = format!("a field of `{}`, which is not declared `affine`,", d.id);
        let field = |t: &Type| {
            s.ty(t)?;
            if d.affine {
                return Ok(());
            }
            s.unrestricted(t, &what)
        };
        errors.extend(ok.and_then(|()| fields.clone().try_for_each(field)).err());
    }
    for e in &p.effects {
        // Closed and monomorphic.
        let s = scope(&[], &[]);
        let ok = e.ops.iter().try_for_each(|o| {
            s.ty(&o.arg)?;
            s.ty(&o.ret)
        });
        let ops: Vec<Id> = e.ops.iter().map(|o| o.id.clone()).collect();
        errors.extend(ok.and_then(|()| distinct(&ops, start())).err());
    }
    for q in &p.prims {
        let s = scope(&q.ty_params, &q.row_params);
        let mut bound = Vec::new();
        let ok = parameters(&q.ty_params, &q.row_params, start()).and_then(|()| {
            s.params(&q.params, &mut bound)?;
            s.row(&q.row)
        });
        errors.extend(ok.and_then(|()| s.inner(&q.ret, &mut bound)).err());
    }
}

fn distinct(names: &[Id], at: Span) -> Result<(), Diag> {
    for (i, a) in names.iter().enumerate() {
        if names[..i].contains(a) {
            return Err(Diag::new(
                Code::E203,
                at,
                format!("`{a}` is declared twice"),
            ));
        }
    }
    Ok(())
}

fn parameters(tys: &[Id], rows: &[(Id, verai_core::RowKind)], at: Span) -> Result<(), Diag> {
    let rows: Vec<Id> = rows.iter().map(|(r, _)| r.clone()).collect();
    distinct(tys, at)?;
    distinct(&rows, at)
}

/// (Def). The result is the row that the body performs, and the warnings.
fn definition(d: &Def, env: &Env) -> Result<(Row, Vec<Diag>), Vec<Diag>> {
    let mut delta = Delta::default();
    let mut c = Checker::new(env, Ctx::new(&d.ty_params, &d.row_params), &mut delta);
    let row = body(d, &mut c);
    let mut errors = std::mem::take(&mut c.errors);
    match row {
        Ok(row) if errors.is_empty() => Ok((row, std::mem::take(&mut c.warnings))),
        row => {
            errors.extend(row.err());
            Err(errors)
        }
    }
}

fn body(d: &Def, c: &mut Checker<'_>) -> Result<Row, Diag> {
    parameters(&d.ty_params, &d.row_params, d.span)?;
    c.params(&d.params, d.span)?;
    c.signature(&d.ret, &d.row, d.decreases.as_ref(), d.span)?;
    let (row, used) = c.check(&d.body, &d.ret, Some(&d.row))?;
    c.pop(0, used, d.span);
    Ok(row)
}

/// (Main): the permissions of the parameters of `main`, in order, or E-209.
pub fn main(p: &Program) -> Result<Vec<Id>, Diag> {
    let Some(d) = p.def("main") else {
        // The first file that is not of the prelude.
        let start = Span::point(FileId(2), 0);
        let msg = "the program has no definition named `main`";
        return Err(Diag::new(Code::E209, start, msg));
    };
    main_signature(d, &p.effects)
}

/// [`main`] for a definition with that name, of which only the signature counts.
pub fn main_signature(d: &Def, effects: &[EffectDecl]) -> Result<Vec<Id>, Diag> {
    let e209 = |at, msg: String| Err(Diag::new(Code::E209, at, msg));
    if !(d.ty_params.is_empty() && d.row_params.is_empty()) {
        return e209(d.span, "`main` has no type or row parameters".into());
    }
    if d.params.is_empty() {
        let msg = "`main` has the parameter `_: Unit` if it asks for no capability";
        return e209(d.span, msg.into());
    }
    let mut permissions = Vec::new();
    // `main()` has the parameter `_: Unit` (A.2).
    let none = matches!(&d.params[..], [q] if q.ty == Type::UNIT && q.name.as_ref().is_none_or(Id::is_wildcard));
    for q in d.params.iter().filter(|_| !none) {
        let Type::Cap(c) = &q.ty else {
            let msg = format!(
                "the parameters of `main` are capabilities, and this one has the type `{}`",
                print::ty(&q.ty)
            );
            return e209(d.span, msg);
        };
        if permissions.contains(c) {
            return e209(d.span, format!("`main` asks for `Cap[{c}]` twice"));
        }
        permissions.push(c.clone());
    }
    if d.ret != Type::UNIT {
        let msg = format!(
            "the result of `main` is `Unit`, not `{}`",
            print::ty(&d.ret)
        );
        return e209(d.span, msg);
    }
    // `<IO, ST>` and the effects that the host handles (H.5), each of them once.
    let mut labels = vec![Id::new("IO"), Id::new("ST")];
    labels.extend(effects.iter().filter(|e| e.host).map(|e| e.label.clone()));
    match rows::leq(
        &d.row,
        &Row {
            labels: labels.clone(),
            tail: None,
        },
    ) {
        Err(l) if labels.contains(&l) => e209(
            d.span,
            format!("the row of `main` has the effect `{l}` more than once"),
        ),
        Err(l) => e209(
            d.span,
            format!("nothing handles the effect `{l}` of `main`"),
        ),
        Ok(()) => Ok(permissions),
    }
}
