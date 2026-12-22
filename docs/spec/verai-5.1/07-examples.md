> VERAI 5.1 specification --- file 8 of 11. Index, reading order and cross-reference key: [README.md](README.md).

# APPENDIX E: EXAMPLE PROGRAMS (ACCEPTANCE SET)

Ten programs in the grammar of Appendix A. They are executable acceptance criteria, not illustrations: each must parse (stage 0), and from the stage named in its heading must behave exactly as its comments say. Lines beginning `-- REJECTED:` describe a variant that must fail and the code it must fail with; each variant is a separate golden test. All examples share one namespace and may be concatenated into one program.

What has been checked mechanically: every program below, the prelude of P.1 and the REJECTED variants that are syntactically valid were parsed by a small recogniser written directly from Appendix A during this revision (`tools/grammar_check.py` in this directory), and since stage 0 by the parser of verai-syntax. The values that E.2, E.4 and E.10 state are, since stage 1, those that the interpreter computes. What has not: no verdict --- accepted, rejected, the code --- was produced by a tool, because no checker exists yet. The verdicts were derived by hand against Appendices B, C and P and section 4.2.

## E.1 Contracts: path refinement and a dependent result (stage 3)

```
def safeDiv(n: Int, d: {d: Int | d != 0}) : Int = n / d

def use(x: Int, y: Int) : Int =
  if y = 0 then 0 else safeDiv(x, y)

def max(x: Int, y: Int) : {r: Int | r >= x && r >= y} =
  if x >= y then x else y
```

```
-- ACCEPTED. In `use`, the else branch carries the hypothesis (y = 0) = false, which proves y != 0.
--   In `max`, the result type mentions both parameters; no ghost parameter is needed (D4).
-- REJECTED: def bad(x: Int, y: Int) : Int = safeDiv(x, y)        -> E-505, counter-model y = 0
-- REJECTED: max with body `x`                                    -> E-505, counter-model x < y
```

## E.2 A one-shot effect handled with a reference (runs at stage 1, checked at stage 2)

```
effect Counter { tick : Unit -> Unit ; read : Unit -> Int }

def prog() : Int ! <Counter> =
  do Counter.tick ();
  do Counter.tick ();
  do Counter.read ()

def runCounter() : Int ! <ST> =
  let c = new(0) in
  handle prog() with handler Counter {
    | return(x) => x
    | tick(u, k) => put(c, get(c) + 1); resume k(())
    | read(u, k) => resume k(get(c))
  }
```

```
-- ACCEPTED. runCounter() evaluates to 2. The handler has type Hnd(Counter, Int, Int, <ST>).
--   It captures `c`, a reference, which is unrestricted. Each clause uses its continuation once.
-- REJECTED: | tick(u, k) => resume k(()); resume k(())           -> E-301 (k has multiplicity 1: Counter is one-shot)
-- REJECTED: a handler without the `read` clause                  -> E-405
-- REJECTED: def leak() : Int = prog()                            -> E-403 (Counter is not in the row <>)
```

## E.3 Once-only values need no annotation (stage 2)

```
def good(cap: Cap[FS]) : Unit ! <IO> =
  let h = openFile("a.txt", cap) in
  closeFile(h)

def copyFile(cap: Cap[FS]) : Unit ! <IO> =
  let h = openFile("in.txt", cap) in
  let (s, h2) = readFile(h) in
  let out = createFile("out.txt", cap) in
  let out2 = writeFile(out, s) in
  closeFile(h2);
  closeFile(out2)
```

```
-- ACCEPTED. FileH is an affine type, so `h` is bound at multiplicity 1 without being told (D13).
--   The pattern (s, h2) binds s at w (a string) and h2 at 1 (a handle) (D16).
-- REJECTED: closeFile(h); closeFile(h)                           -> E-301 (finding RV-03)
-- REJECTED: let h:w = openFile("a.txt", cap) in ...              -> E-306 (annotation above the ceiling)
-- REJECTED: let hs = Cons(h, Nil) in ...                         -> E-308 (FileH as a type argument)
-- REJECTED: let r = new(h) in ...                                -> E-308 (FileH in a reference)
-- REJECTED: reading `h` again after readFile(h)                  -> E-301
```

## E.4 The multishot gate (stage 2; `allSums` runs at stage 1)

```
multishot effect Choice { pick : List Int -> Int }

def fine(cap: Cap[FS]) : Unit ! <IO, Choice> =
  let c = do Choice.pick Cons(1, Cons(2, Nil)) in
  let h = openFile("a.txt", cap) in
  closeFile(h)

def resumeAll(xs: List Int, k: Cont[w](Int, List Int, <>)) : List Int =
  match xs with
  | Nil => Nil
  | Cons(h, t) => append(resume k(h), resumeAll(t, k))
  end

def allSums() : List Int =
  handle (let a = do Choice.pick Cons(1, Cons(2, Nil)) in
          let b = do Choice.pick Cons(10, Cons(20, Nil)) in
          Cons(a + b, Nil))
  with handler Choice {
    | return(x) => x
    | pick(xs, k) => resumeAll(xs, k)
  }
```

```
-- REJECTED:  def leaky(cap: Cap[FS]) : Unit ! <IO, Choice> =
--              let h = openFile("a.txt", cap) in
--              let c = do Choice.pick Cons(1, Cons(2, Nil)) in
--              closeFile(h)
--   -> E-305 at `do Choice.pick`:
--   `h` has multiplicity 1 and is used after an operation of the multishot effect Choice.
--   This is finding RV-01, the program that VERAI 5.0 accepted. A handler that resumes twice would close the file twice.
-- ACCEPTED: `fine`. The file is opened after the choice, so each resumption opens and closes its own.
-- ACCEPTED: `allSums`, which evaluates to Cons(11, Cons(21, Cons(12, Cons(22, Nil)))).
--   The continuation of a multishot effect has type Cont[w](...), ceiling w, and may be passed around and resumed repeatedly.
--   `append` is defined in E.6.
```

## E.5 Closures and handlers capture only unrestricted variables (stage 2)

```
def withFile(path: Str, cap: Cap[FS], body: (h: FileH) -> (Int, FileH) ! <IO>) : Int ! <IO> =
  let h = openFile(path, cap) in
  let (n, h2) = body(h) in
  closeFile(h2);
  n

def size(cap: Cap[FS]) : Int ! <IO> =
  withFile("a.txt", cap,
           fn(h: FileH) : (Int, FileH) ! <IO> =>
             let (s, h2) = readFile(h) in (strLen(s), h2))
```

```
-- ACCEPTED. The resource is a parameter of the function value, never a captured variable.
--   The body must hand a handle back: this is the result-token idiom that makes a leak loud (3.2).
-- REJECTED:  def bad(cap: Cap[FS]) : Int ! <IO, ST> =
--              let h = openFile("a.txt", cap) in
--              let c = new(0) in
--              handle prog() with handler Counter {
--                | return(x) => x
--                | tick(u, k) => closeFile(h); resume k(())
--                | read(u, k) => resume k(get(c))
--              }
--   -> E-307: the handler captures `h`. This is finding RV-02: the clause runs once per tick.
-- REJECTED:  let h = openFile("a.txt", cap) in
--            let f = fn(u: Unit) : Unit ! <IO> => closeFile(h) in f(); f()
--   -> E-307: the function value captures `h`.
```

## E.6 A lemma by induction (stage 3)

```
total def len(xs: List Int) : Nat =
  match xs with
  | Nil => 0
  | Cons(h, t) => 1 + len(t)
  end

total def append(xs: List Int, ys: List Int) : List Int =
  match xs with
  | Nil => ys
  | Cons(h, t) => Cons(h, append(t, ys))
  end

total def lenAppend(xs: List Int, ys: List Int)
    : {u: Unit | len(append(xs, ys)) = len(xs) + len(ys)} =
  match xs with
  | Nil =>
      unfold append(xs, ys);
      unfold len(xs);
      ()
  | Cons(h, t) =>
      lenAppend(t, ys);
      unfold append(xs, ys);
      unfold len(xs);
      unfold len(append(xs, ys));
      ()
  end

def concatLen(xs: List Int, ys: List Int) : {n: Int | n = len(xs) + len(ys)} =
  let _:0 = lenAppend(xs, ys) in
  len(append(xs, ys))
```

```
-- ACCEPTED. In the Cons arm the hypotheses are:
--     xs = Cons(h, t)                                            path condition of the arm
--     len(append(t, ys)) = len(t) + len(ys)                      the recursive call: the induction hypothesis
--     append(xs, ys) = Cons(h, append(t, ys))                    first unfold, simplified with the path condition
--     len(xs) = 1 + len(t)                                       second unfold
--     len(append(xs, ys)) = 1 + len(append(t, ys))               third unfold
--   from which the goal follows by linear arithmetic and congruence. No quantifier is involved.
--   All three definitions pass the totality check by structural descent on xs.
--   In `concatLen` the lemma call is bound at multiplicity 0 and erased; its conclusion is still a hypothesis.
-- REJECTED: omitting the recursive call lenAppend(t, ys)         -> E-505
-- REJECTED: lenAppend(xs, ys) as the recursive call              -> E-507 (no structural descent)
-- REJECTED: `total` on a definition that calls `print`           -> E-507
```

## E.7 Reflection by explicit unfolding, and a parameter type that mentions an earlier parameter (stage 3)

```
total def sorted(xs: List Int) : Bool =
  match xs with
  | Nil => true
  | Cons(h, t) =>
      match t with
      | Nil => true
      | Cons(h2, t2) => h <= h2 && sorted(t)
      end
  end

def pair2(x: Int, y: {v: Int | x <= v}) : {l: List Int | sorted(l)} =
  let l = Cons(x, Cons(y, Nil)) in
  unfold sorted(l);
  unfold sorted(Cons(y, Nil));
  l
```

```
-- ACCEPTED. The first unfold gives sorted(l) = (if x <= y then sorted(Cons(y, Nil)) else false);
--   the second gives sorted(Cons(y, Nil)) = true; the type of y gives x <= y.
-- REJECTED: omitting the second unfold                           -> E-505. To the solver `sorted` is uninterpreted,
--   and nothing says what it returns on a one-element list.
-- REJECTED: {l: List Int | sorted(l) && x * y > 0}               -> E-503 (non-linear product in a predicate)
```

## E.8 Polymorphism and the two kinds of row variable (stage 2)

```
def twice[a, row r](f: (u: Unit) -> a ! r) : (a, a) ! r =
  (f(), f())

def twiceM[a, multishot row r](f: (u: Unit) -> a ! r) : (a, a) ! r =
  (f(), f())

def readTwice() : (Int, Int) ! <Counter> =
  twice(fn(u: Unit) : Int ! <Counter> => do Counter.read ())

def logged[a, row r](f: (u: Unit) -> a ! r, cap: Cap[FS]) : a ! <IO | r> =
  let h = createFile("log.txt", cap) in
  let x = f() in
  let h2 = writeFile(h, "called") in
  closeFile(h2);
  x
```

```
-- ACCEPTED. In readTwice the elaborator infers a := Int and r := <Counter>.
--   `logged` holds a file handle across the call f(): allowed, because r is a one-shot row variable.
-- REJECTED: twice(fn(u: Unit) : Int ! <Choice> => do Choice.pick Cons(1, Nil))
--   -> E-407 (a one-shot row variable cannot be instantiated with the multishot label Choice); twiceM accepts it.
-- REJECTED: `logged` declared with `multishot row r`             -> E-305 at f(): `h` is used after a call that may be multishot.
-- REJECTED: twice[FileH; <>](...)                                -> E-308 (once-only type argument)
```

## E.9 Recursion with a contract, dead code, and an erased parameter (stage 3)

```
def replicate(n: Nat, x: Int) : {l: List Int | len(l) = n} =
  if n = 0 then
    let l: List Int = Nil in
    unfold len(l);
    l
  else
    let rest = replicate(n - 1, x) in
    let l = Cons(x, rest) in
    unfold len(l);
    l

def nth(xs: List Int, i: {k: Int | 0 <= k && k < len(xs)}) : Int =
  match xs with
  | Nil =>
      unfold len(xs);
      absurd[Int](())
  | Cons(h, t) =>
      if i = 0 then h
      else (unfold len(xs); nth(t, i - 1))
  end

def above(n:0 Int, x: {v: Int | v > n}) : {r: Int | r > n} = x
```

```
-- ACCEPTED. `replicate` is not total and does not need to be: its contract is partial correctness.
--   In `nth`, the type of i mentions the runtime parameter xs. In the Nil arm, len(xs) = 0 contradicts
--   0 <= i < len(xs), so the hypotheses prove false and `absurd` is accepted: the arm is dead.
--   In the Cons arm, len(xs) = 1 + len(t) gives i - 1 < len(t) for the recursive call.
--   In `above`, n is erased: it occurs only in types.
-- REJECTED: replicate(n - 1, x) without the test n = 0           -> E-505 (n - 1 >= 0 is not provable)
-- REJECTED: nth(t, i) in the Cons arm                            -> E-505, counter-model i = len(t)
-- REJECTED: `x + n` as the body of `above`                       -> E-302 (n has multiplicity 0)
-- REJECTED: a match on xs without the Nil arm                    -> E-207
```

## E.10 A complete program (runs at stage 1)

```
def main(con: Cap[Console]) : Unit ! <IO, ST> =
  let n = runCounter() in
  print("ticks: " ++ intToStr(n), con)
```

```
-- ACCEPTED. Prints "ticks: 2". `main` receives its capabilities from the runtime; nothing else can create one.
-- REJECTED: main declared with row <IO, Counter>                 -> E-209 (a user effect escapes main)
-- REJECTED: print("x", con) inside a definition with no Cap[Console] parameter in scope   -> E-201 (no such variable)
-- REJECTED: two definitions named main                           -> E-203
```
