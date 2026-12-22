//! Programs that mix what the elaborator infers. Each is accepted, by the elaborator and by the core
//! checker, or rejected by the elaborator with the code given: never E-903.

mod common;

use common::{codes, verdict_of_library};

const DECLS: &str = "
effect Ask { ask : Unit -> Int }
effect Tell { tell : Int -> Unit }
multishot effect Many { flip : Unit -> Bool }
affine type Two = Two(FileH, FileH) | Zero
def id[a](x: a) : a = x
def fst[a, b](p: (a, b)) : a = let (x, _y) = p in x
def map[a, b, row r](f: (x: a) -> b ! r, xs: List a) : List b ! r =
  match xs with | Nil => Nil | Cons(h, t) => Cons(f(h), map(f, t)) end
def fold[a, b, row r](f: (acc: b, x: a) -> b ! r, z: b, xs: List a) : b ! r =
  match xs with | Nil => z | Cons(h, t) => fold(f, f(z, h), t) end
def compose[a, b, c, row r](f: (x: a) -> b ! r, g: (y: b) -> c ! r) : (x: a) -> c ! r =
  fn(x: a) => g(f(x))
def withAsk[a, row r](n: Int, body: (u: Unit) -> a ! <Ask | r>) : a ! r =
  handle body() with handler Ask { | return(x) => x | ask(u, k) => resume k(n) }
";

#[test]
fn the_elaborator_and_the_checker_agree() {
    let mut wrong = Vec::new();
    for (src, want) in [
        ("def f(xs: List Int) : List Str = map(fn(n: Int) => intToStr(n), xs)", ""),
        ("def f(xs: List Int) : List Str = map(intToStr, xs)", ""),
        ("def f(xs: List Int) : Int = fold(fn(a: Int, x: Int) => a + x, 0, xs)", ""),
        ("def f(xs: List (List Int)) : List (List Int) = map(id, xs)", ""),
        ("def f(xs: List Int) : List Int = map(id[Int], xs)", ""),
        ("def f(n: Int) : Int = compose(fn(x: Int) => x + 1, fn(y: Int) => y * 2)(n)", ""),
        (
            "def f(c: Cap[Console]) : Unit ! <IO> =
               let g = compose(fn(x: Int) => intToStr(x), fn(y: Str) => print(y, c)) in g(1)",
            "",
        ),
        (
            "def f(c: Cap[Console]) : Unit ! <IO> =
               let g = compose[Int, Str, Unit; <IO>](fn(x: Int) => intToStr(x), fn(y: Str) => print(y, c)) in
               g(1)",
            "",
        ),
        ("def f() : Int = withAsk(3, fn(u: Unit) => do Ask.ask () + do Ask.ask ())", ""),
        (
            "def f() : Int ! <Tell> =
               withAsk(3, fn(u: Unit) => do Tell.tell 1; do Ask.ask ())",
            "",
        ),
        (
            "def f() : Int = withAsk(1, fn(u: Unit) => withAsk(2, fn(v: Unit) => do Ask.ask ()))",
            "",
        ),
        // Types that mention what is bound on the way.
        ("def f(x: Int) : Int = let y = (let z = x in z + 1) in y", ""),
        (
            "def f(b: Bool, x: Int) : {r: Int | r > x} =
               let y = (if b then (let x = x + 1 in x) else x) in y",
            "",
        ),
        (
            "def g(n: Int) : {r: Int | r > n} = n + 1
             def f(b: Bool) : Int = let y = (if b then (let n = 3 in g(n)) else g(2)) in y",
            "",
        ),
        (
            "def g(n: Int) : List {r: Int | r > n} = Nil
             def f(b: Bool) : Int = let y = (if b then (let n = 3 in g(n)) else Nil) in 1",
            "E-205",
        ),
        (
            "def g(n: Int) : List {r: Int | r > n} = Nil
             def f() : List {r: Int | r > 3} = let n = 3 in g(3)",
            "",
        ),
        // Hoisting out of the right-hand side keeps the order and the names apart.
        (
            "def f(x: Int) : Int =
               let a = (let x = 1 in let y = x + 1 in y * x) in
               let b = (let x = 2 in let y = x + a in y * x) in a + b + x",
            "",
        ),
        // Records.
        (
            "alias P = {x: Int, y: {u: Str, v: Bool}}
             def f(p: P) : (Int, P) = (p.x, {y = {v = p.y.v, u = p.y.u ++ \"a\"}, x = p.x + 1})",
            "",
        ),
        (
            "alias P = {x: Int, y: Str}
             def f(ps: List P) : List Int = map(fn(p: P) => p.x, ps)
             def g(p: P) : P = id(p)
             def h(p: P) : Int = id(p).x",
            "",
        ),
        ("def f(p: {x: Int, y: Str}) : (Int, Str) = p", "E-401"),
        ("def f(p: (Int, Str)) : {x: Int, y: Str} = p", "E-401"),
        (
            "def f(p: {x: Int, y: Str}) : Int = match p with | (1, s) => strLen(s) | (n, _) => n end",
            "",
        ),
        // The fields of the literal are in another order, and nothing expects a type here.
        (
            "def f(b: Bool, p: {x: Int, y: Str}) : Int = (if b then p else {y = \"a\", x = 2}).x",
            "E-401",
        ),
        (
            "def f(b: Bool, p: {x: Int, y: Str}) : Int = (if b then p else {x = 2, y = \"a\"}).x",
            "",
        ),
        // Handlers as values, and as results.
        (
            "def h(n: Int) : Hnd(Ask, Int, Int, <Tell>) =
               handler Ask { | return(x) => x | ask(u, k) => do Tell.tell n; resume k(n) }
             def f() : Int ! <Tell> = handle do Ask.ask () + 1 with h(2)",
            "",
        ),
        (
            "def f() : (Int, Str) =
               handle do Ask.ask () with handler Ask {
                 | return(x) => (x, \"end\")
                 | ask(u, k) => let (n, s) = resume k(1) in (n + 1, s ++ \"!\") }",
            "",
        ),
        (
            "def f() : Int =
               let r = handle do Ask.ask () with handler Ask { | return(x) => Some(x) | ask(u, k) => None } in
               match r with | None => 0 | Some(n) => n end",
            "",
        ),
        (
            "def f() : Int =
               let r = handle do Ask.ask () with handler Ask { | return(x) => Some(x) | ask(u, k) => resume k(1) } in
               match r with | None => 0 | Some(n) => n end",
            "",
        ),
        (
            "def f[row r](g: (u: Unit) -> Int ! <Ask, Tell | r>) : Int ! r =
               handle (handle g() with handler Ask { | return(x) => x | ask(u, k) => resume k(1) })
               with handler Tell { | return(x) => x | tell(n, k) => resume k(()) + n }",
            "",
        ),
        (
            "def f() : List Bool =
               handle (let a = do Many.flip () in Cons(a, Nil)) with handler Many {
                 | return(x) => x
                 | flip(u, k) => fold(fn(l: List Bool, b: Bool) => Cons(b, l), resume k(true), resume k(false)) }",
            "",
        ),
        // Once-only values through matches that build them again.
        (
            "def f(t: Two) : Two = match t with | Zero => Zero | whole => whole end",
            "",
        ),
        (
            "def f(p: (Two, Option Int)) : (Two, Int) =
               match p with | (Zero, None) => (Zero, 0) | (t, Some(n)) => (t, n) | (t, _) => (t, 1) end",
            "",
        ),
        ("def f(o: Option (Option Int)) : Option Int = match o with | Some(x) => x | _ => None end", ""),
        // References and types found late.
        (
            "def f() : Int ! <ST> =
               let r = new(Nil) in put(r, Cons(1, get(r))); fold(fn(a: Int, x: Int) => a + x, 0, get(r))",
            "",
        ),
        (
            "def f(n: Nat) : List Nat ! <ST> = let r = new(Nil) in put(r, Cons(n, get(r))); get(r)",
            "E-401",
        ),
        ("def f() : Unit ! <ST> = let r: Ref (List Int) = new(Nil) in put(r, Cons(-1, Nil))", ""),
        ("def loop[a]() : a = loop()\ndef f() : Int = let n = loop() in n + 1", ""),
        // A type argument has ceiling w, by (Inst).
        ("def loop[a]() : a = loop()\ndef f() : Unit ! <IO> = let h = loop() in closeFile(h)", "E-308"),
        ("def f(g: (n: Int) -> (m: {v: Int | v > n}) -> Int) : Int = g(1)(2)", ""),
        ("def f(g: (n: Int) -> (m: {v: Int | v > n}) -> Int) : (m: {v: Int | v > 1}) -> Int = g(1)", ""),
        (
            "def f(b: Bool) : (x: Int) -> Int = if b then fn(x: Int) => x else fn(y: Int) => y + 1",
            "",
        ),
        (
            "def f(b: Bool) : Int = let g = (if b then fn(x: Int) => x else fn(y: Int) => y + 1) in g(1)",
            "",
        ),
        (
            "def f(b: Bool, c: Cap[Console]) : Unit ! <IO> =
               let g = (if b then fn(s: Str) => print(s, c) else fn(s: Str) => ()) in g(\"a\")",
            "",
        ),
        ("def f(b: Bool, x: Int) : Bool = b && x / 2 = 1 || !b && (x, b) = (1, true)", ""),
        ("def f(n: Int) : Int = match (n, n + 1) with | (0, m) => m | (a, b) => a + b end", ""),
        ("def f() : Int = (match None with | None => 1 | Some(x) => 2 end)", "E-205"),
        ("def f() : Int = fst((1, Nil))", "E-205"),
    ] {
        let src = format!("{DECLS}{src}");
        let got = codes(&[&src]).join(" ");
        if got != want {
            wrong.push(format!("{}\n  wanted `{want}`: {:#?}", &src[DECLS.len()..], verdict_of_library(&[&src])));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
