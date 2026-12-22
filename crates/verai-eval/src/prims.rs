//! The primitives of Appendix P: their delta rules (P.3, P.4) and the runtime checks of P.5.

use crate::int::Int;
use crate::machine::Halt;
use crate::value::{Tags, Text, Token, Value};
use crate::world::World;
use std::io;
use verai_core::{Id, PrimOp};
use verai_syntax::Code;
use verai_syntax::ast::{BinOp, UnOp};

/// The largest string that a primitive makes, in bytes. Doubling reaches any size in a few steps.
const MAX_STR: usize = 1 << 30;
/// The largest integer, in bits (16 megabytes). The time of a product grows faster than its size, and
/// a few squarings would otherwise take hours.
const MAX_BITS: u64 = 1 << 27;

fn stuck<T>(msg: impl Into<String>) -> Result<T, Halt> {
    Err(Halt::Stuck(msg.into()))
}

fn too_large<T>(what: &str) -> Result<T, Halt> {
    Err(Halt::Exhausted(format!("the program makes {what}")))
}

fn precondition<T>(msg: &str) -> Result<T, Halt> {
    Err(Halt::Trap(Code::E904, msg.into()))
}

fn int(v: &Value, op: &str) -> Result<Int, Halt> {
    match v {
        Value::Int(n) => Ok(n.clone()),
        _ => stuck(format!(
            "`{op}` needs an integer, and this is {}",
            v.describe()
        )),
    }
}

fn text<'v>(v: &'v Value, op: &str) -> Result<&'v str, Halt> {
    match v {
        Value::Str(s) => Ok(s.as_str()),
        _ => stuck(format!(
            "`{op}` needs a string, and this is {}",
            v.describe()
        )),
    }
}

/// `=` on the equality types of P.2. The values are compared by a loop, because they can be nested
/// as deep as the program builds them.
fn equal(a: &Value, b: &Value) -> Result<bool, Halt> {
    let mut todo = vec![(a, b)];
    while let Some((a, b)) = todo.pop() {
        let same = match (a, b) {
            (Value::Unit, Value::Unit) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a.as_str() == b.as_str(),
            (Value::Pair(a), Value::Pair(b)) => {
                todo.push((&a.snd, &b.snd));
                todo.push((&a.fst, &b.fst));
                true
            }
            (Value::Data(a), Value::Data(b)) if a.tag.is_none() && b.tag.is_none() => {
                todo.extend(a.args.iter().zip(&b.args).rev());
                a.ctor == b.ctor
            }
            _ => {
                return stuck(format!(
                    "`=` cannot compare {} with {}",
                    a.describe(),
                    b.describe()
                ));
            }
        };
        if !same {
            return Ok(false);
        }
    }
    Ok(true)
}

/// A binary operator (P.3).
fn binary(op: BinOp, a: &Value, b: &Value) -> Result<Value, Halt> {
    let name = op.as_str();
    match op {
        BinOp::Eq => return Ok(Value::Bool(equal(a, b)?)),
        BinOp::Ne => return Ok(Value::Bool(!equal(a, b)?)),
        BinOp::Concat => {
            let (a, b) = (text(a, name)?, text(b, name)?);
            if a.len() + b.len() > MAX_STR {
                return too_large("a string of more than a gigabyte");
            }
            return Ok(Value::Str(Text::from([a, b].concat())));
        }
        // The core has `if`s in their place (A.7).
        BinOp::And | BinOp::Or => return stuck(format!("`{name}` is not a primitive")),
        _ => {}
    }
    let (x, y) = (int(a, name)?, int(b, name)?);
    Ok(match op {
        BinOp::Add => Value::Int(x.plus(&y)),
        BinOp::Sub => Value::Int(x.minus(&y)),
        BinOp::Mul if x.bits() + y.bits() > MAX_BITS => {
            return too_large("an integer of more than 16 megabytes");
        }
        BinOp::Mul => Value::Int(x.times(&y)),
        BinOp::Div | BinOp::Mod => {
            let n = if op == BinOp::Div {
                x.divided_by(&y)
            } else {
                x.modulo(&y)
            };
            match n {
                Some(n) => Value::Int(n),
                None => return precondition(&format!("`{name}` by zero")),
            }
        }
        BinOp::Lt => Value::Bool(x < y),
        BinOp::Le => Value::Bool(x <= y),
        BinOp::Gt => Value::Bool(x > y),
        _ => Value::Bool(x >= y),
    })
}

/// The primitives with a name that Appendix P defines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Named {
    StrLen,
    IntToStr,
    Absurd,
    Print,
    ReadLine,
    Now,
    OpenFile,
    CreateFile,
    ReadFile,
    WriteFile,
    CloseFile,
}

/// The primitives with a name, in the order of P.1. `veraic doc-check` compares them (D23).
pub const PRIMITIVES: [&str; 11] = [
    "strLen",
    "intToStr",
    "absurd",
    "print",
    "readLine",
    "now",
    "openFile",
    "createFile",
    "readFile",
    "writeFile",
    "closeFile",
];

impl Named {
    /// In the order of [`PRIMITIVES`].
    const ALL: [Named; 11] = [
        Named::StrLen,
        Named::IntToStr,
        Named::Absurd,
        Named::Print,
        Named::ReadLine,
        Named::Now,
        Named::OpenFile,
        Named::CreateFile,
        Named::ReadFile,
        Named::WriteFile,
        Named::CloseFile,
    ];

    pub(crate) fn lookup(id: &Id) -> Option<Named> {
        let mut all = PRIMITIVES.iter().zip(Named::ALL);
        all.find(|(name, _)| **name == id.as_str()).map(|(_, p)| p)
    }
}

/// An operator applied to its operands.
pub(crate) fn operator(op: &PrimOp, args: &[Value]) -> Result<Value, Halt> {
    match (op, args) {
        (PrimOp::Bin(op), [a, b]) => binary(*op, a, b),
        (PrimOp::Un(UnOp::Neg), [a]) => Ok(Value::Int(Int::from(0).minus(&int(a, "-")?))),
        (PrimOp::Un(UnOp::Not), [Value::Bool(b)]) => Ok(Value::Bool(!b)),
        (PrimOp::Un(UnOp::Not), [a]) => stuck(format!(
            "`!` needs a truth value, and this is {}",
            a.describe()
        )),
        _ => stuck("an operator with the wrong number of operands"),
    }
}

fn wrong<T>(name: &Id, args: &[Value]) -> Result<T, Halt> {
    let args: Vec<&str> = args.iter().map(Value::describe).collect();
    stuck(format!(
        "`{name}` cannot be applied to {}",
        args.join(" and ")
    ))
}

/// Consumes a file handle (B.4) and returns the number of its file.
fn consume(name: &Id, h: &Token, tags: &mut Tags) -> Result<usize, Halt> {
    if tags.consume(&h.tag) {
        Ok(h.resource)
    } else {
        let msg = format!("`{name}` is given a file that was already used");
        Err(Halt::Trap(Code::E902, msg))
    }
}

fn handle(resource: usize, tags: &mut Tags) -> Value {
    Value::Token(Token {
        tag: tags.fresh(),
        kind: Id::new("FileH"),
        resource,
    })
}

/// A primitive with a name applied to its arguments: its delta rule (P.3, P.4).
pub(crate) fn named(
    p: Named,
    name: &Id,
    args: &[Value],
    world: &mut dyn World,
    tags: &mut Tags,
) -> Result<Value, Halt> {
    let cap = |v: &Value, p: &str| matches!(v, Value::Cap(q) if q.as_str() == p);
    let failed = |e: io::Error| Halt::Trap(Code::E901, format!("`{name}`: {e}"));
    let str = |s: String| Value::Str(Text::from(s));
    Ok(match (p, args) {
        (Named::StrLen, [Value::Str(s)]) => {
            let n = s.as_str().chars().count();
            Value::Int(Int::from(i64::try_from(n).unwrap_or(i64::MAX)))
        }
        (Named::IntToStr, [Value::Int(n)]) => str(n.to_string()),
        (Named::Absurd, [_]) => return precondition("this call of `absurd` was reached"),
        (Named::Print, [Value::Str(s), c]) if cap(c, "Console") => {
            world.print(s.as_str()).map_err(failed)?;
            Value::Unit
        }
        (Named::ReadLine, [c]) if cap(c, "Console") => str(world.read_line().map_err(failed)?),
        (Named::Now, [c]) if cap(c, "Clock") => Value::Int(Int::from(world.now().map_err(failed)?)),
        (Named::OpenFile | Named::CreateFile, [Value::Str(path), c]) if cap(c, "FS") => {
            let path = path.as_str();
            let opened = match p {
                Named::OpenFile => world.open(path),
                _ => world.create(path),
            };
            let n = opened.map_err(|e| {
                let path = verai_syntax::quote(path);
                Halt::Trap(Code::E901, format!("`{name}` of {path}: {e}"))
            })?;
            handle(n, tags)
        }
        (Named::ReadFile, [Value::Token(h)]) => {
            let n = consume(name, h, tags)?;
            let s = world.read(n).map_err(failed)?;
            Value::pair(str(s), handle(n, tags))
        }
        (Named::WriteFile, [Value::Token(h), Value::Str(s)]) => {
            let n = consume(name, h, tags)?;
            world.write(n, s.as_str()).map_err(failed)?;
            handle(n, tags)
        }
        (Named::CloseFile, [Value::Token(h)]) => {
            let n = consume(name, h, tags)?;
            world.close(n).map_err(failed)?;
            Value::Unit
        }
        _ => return wrong(name, args),
    })
}
