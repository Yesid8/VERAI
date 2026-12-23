# VERAI and AURA

VERAI is a small programming language in which the compiler checks three things usually left to
tests: that a resource is not used twice, that a function performs only the effects its type lists,
and that a value meets the contract its type states. It is meant for code written by a model as much
as by a person: the plan includes a protocol in which the model fills one checked gap at a time.

AURA is a language for user interfaces built on VERAI. Accessibility rules, the states of an
interface and once-only resources are to be decided at compile time, and one source is to produce
React components, CSS, stories and tests.

**Status.** You can parse, format, check and run VERAI programs. The checker covers names, types, effects and
resources that are used twice, and its verdict has been tested in the ways described below. That a contract holds
is not checked at all yet. AURA has a specification and a tested grammar, and no compiler.

| | Done | Next |
|---|---|---|
| VERAI | Stage 0, Read; stage 1, Run; stage 2, Check | Stage 3, Prove |
| AURA | Stage P, the syntax pilot | Stage S, the standalone compiler |

This is an open-source project built by volunteers. Stages have an order and no dates.

## What works today

Save this as `half.verai`:

```
-- Half of a positive number.
def half(n:{n:Int|n>0}):Int=let two=2 in n/two -- rounds down
```

**`veraic fmt`** prints it formatted, with every comment kept in its place:

```
$ cargo run -q -p veraic -- fmt half.verai
-- Half of a positive number.
def half(n: {n: Int | n > 0}) : Int =
  let two = 2 in
  n / two -- rounds down
```

**`veraic parse`** says nothing and exits with 0 when a program parses. When it does not, it gives the
line, the column and a code. If the last line of the formatted program were `n / * two`:

```
$ cargo run -q -p veraic -- parse broken.verai
broken.verai:4:7: error E-103: expected an expression, found `*`
```

**`veraic run --unchecked`** runs a program. An effect says what a function asks for, and a handler says
what to do about it: here `work` ticks a counter, and `main` keeps the count in a reference. The
console is a parameter, because nothing else gives access to it. This is `ticks.verai`:

```
effect Counter { tick : Unit -> Unit ; read : Unit -> Int }

def work() : Int ! <Counter> =
  do Counter.tick ();
  do Counter.tick ();
  do Counter.read ()

def main(con: Cap[Console]) : Unit ! <IO, ST> =
  let c = new(0) in
  let n = handle work() with handler Counter {
    | return(x) => x
    | tick(u, k) => put(c, get(c) + 1); resume k(())
    | read(u, k) => resume k(get(c))
  } in
  print("ticks: " ++ intToStr(n), con)
```

```
$ cargo run -q -p veraic -- run --unchecked ticks.verai
ticks: 2
```

It is called unchecked because the contracts are not proved. The rest is checked first, and a program with
an error does not start.

**`veraic check`** checks and does not run. It says nothing and exits with 0 when it finds no error. `Counter`
is an effect whose operations go on once. If the clause for `tick` ended in `resume k(()); resume k(())`:

```
$ cargo run -q -p veraic -- check twice.verai
twice.verai:12:55: error E-301: `k` has multiplicity 1, and this is another use of it
```

What stands behind the verdict on names, types, effects and resources:

- It agrees with a second, slower checker, written from the specification without reading the first one: on every
  small program of the core language (48,563 of them) and on random ones.
- Random programs that it accepts run without using a resource twice, performing an effect that their type does
  not list, or getting stuck.
- When any one of 27 safety rules is switched off in the checker, those tests fail.
- Auditors who did not write it attacked it in six rounds. The first five found defects, in the checker, in the
  rules that it follows or in what surrounds it. They are repaired, and all are listed in `SOUNDNESS.md`; those about contracts
  are repaired in the rules, which stage 3 will implement. The sixth round found none that `veraic` can reach.

None of this is a proof. And a contract such as `n > 0` is read and not checked: `half(0)` is accepted today.

**`veraic doc-check`** checks the specification against the code, and every cross-reference in it:

```
$ cargo run -q -p veraic -- doc-check
doc-check: the mirrors of Appendices A, B and P and of F.5 equal docs/spec/verai-5.1, every reference in it resolves, and every entry of SOUNDNESS.md names a regression that exists
```

There are more programs to try in `testsuite/golden/run/`.

## What does not exist yet

| What | Arrives in |
|---|---|
| Verifying contracts with a solver (`veraic vc`), and running only what was verified (`veraic run`) | VERAI stage 3 |
| The protocol with models (`veraic tclp-serve`) | VERAI stage 4 |
| Measuring whether that protocol helps | VERAI stage 5 |
| An AURA compiler, with accessibility rules and React output | AURA Stage S |
| AURA on top of VERAI's checker | AURA Stage E, after VERAI stage 3 |

## Build and test

You need [Rust](https://rustup.rs), current stable. Python 3 is optional: without it, the tests that
compare the parser with an independent one are skipped.

```
git clone https://github.com/Yesid8/VERAI.git
cd VERAI
cargo build --workspace
cargo test --workspace
```

The tests take a few minutes.

The two independent grammar checkers run with Python alone (`python` instead of `python3` on Windows):

```
python3 docs/spec/verai-5.1/tools/grammar_check.py docs/spec/verai-5.1
python3 docs/spec/aura-3.3/tools/grammar_check.py docs/spec/aura-3.3
```

## What is honest to say today

- What the tests cover is syntax, names, the translation to the core language and running it: the
  parser, the formatter, the elaborator, the checker, the interpreter, their error codes, and the consistency of the
  VERAI specification.
- No theorem is proved. They are sketches, each with a named test. Those about running, effects and
  resources are written and pass; those about erased code, contracts and the protocol are not written yet. The only
  statement that AURA marks as proved holds by the construction of a compiler that does not exist yet.
- The interpreter gives the values that the examples of the VERAI specification state. The checker gives
  the verdicts that they state about types, effects and resources, which were derived by hand, and a second
  checker written apart agrees with it. Nothing has checked those about contracts and accessibility.
- Whether any of this helps a model write better code is not known. Both plans end in a measurement
  designed so that it can fail.

## Where things are

| Path | What it is |
|---|---|
| `docs/spec/verai-5.1/`, `docs/spec/aura-3.3/` | The specifications. Start with their READMEs. |
| `docs/spec/*/tools/` | The independent grammar checkers, in Python. |
| `docs/spec/archive/` | Superseded versions, kept for history. |
| `docs/reviews/` | Reviews, in Spanish: the ones that led to VERAI 5.1 and to AURA 3.3, and a comparison with Rattle. |
| `crates/` | The Rust code. Two of the eight crates are stubs until their stage. |
| `prelude/` | The declarations every VERAI program starts with. |
| `testsuite/` | The programs the tests run on: examples, error codes, programs with their output and a corpus. |
| `pilot/` | Ten AURA components written by a model to test the syntax, unedited. |
| `experiments/` | Where the measurement of stage 5 will go. |
| `STATUS.md` | The current stage and its exit criteria. |
| `DECISIONS.md` | The log of decisions, with the alternatives considered. |
| `SOUNDNESS.md` | Every soundness defect found, with its state and its regression. |
| `CLAUDE.md`, `KICKOFF_PROMPT.md` | Rules and starting prompt for AI coding agents. |

## Take part

Read [CONTRIBUTING.md](CONTRIBUTING.md), then pick one of the
[open issues](https://github.com/Yesid8/VERAI/issues), or open one if what you want to do has none.
Golden tests, documentation and regression tests are welcome at any stage.

## Licence

Not chosen yet. Until a licence file is added, no rights are granted to use, copy or modify the
contents of this repository.
