# VERAI and AURA

VERAI is a small programming language in which the compiler checks three things usually left to
tests: that a resource is not used twice, that a function performs only the effects its type lists,
and that a value meets the contract its type states. It is meant for code written by a model as much
as by a person: the plan includes a protocol in which the model fills one checked gap at a time.

AURA is a language for user interfaces built on VERAI. Accessibility rules, the states of an
interface and once-only resources are to be decided at compile time, and one source is to produce
React components, CSS, stories and tests.

**Status.** The syntax of VERAI is finished: you can parse and format programs. You cannot run or
check them yet. AURA has a specification and a tested grammar, and no compiler.

| | Done | Next |
|---|---|---|
| VERAI | Stage 0, Read | Stage 1, Run |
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

**`veraic doc-check`** checks the specification against the code, and every cross-reference in it:

```
$ cargo run -q -p veraic -- doc-check
doc-check: the mirrors of Appendix A and F.5 equal docs/spec/verai-5.1, and every reference in it resolves
```

Parsing is not checking: a program that uses a file twice, or returns text where its type says a
number, parses today.

## What does not exist yet

| What | Arrives in |
|---|---|
| Running programs, unchecked (`veraic run --unchecked`) | VERAI stage 1 |
| Checking types, effects and once-only resources (`veraic check`) | VERAI stage 2 |
| Verifying contracts with a solver (`veraic vc`) | VERAI stage 3 |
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
python3 docs/spec/aura-3.2/tools/grammar_check.py docs/spec/aura-3.2
```

## What is honest to say today

- What the tests cover is syntax, names and the translation to the core language: the parser, the
  formatter, the elaborator, their error codes, and the consistency of the VERAI specification.
- No theorem is proved. They are sketches, each with a named test that is not written yet. The only
  statement that AURA marks as proved holds by the construction of a compiler that does not exist yet.
- Every verdict about types, effects, contracts and accessibility in the specifications was derived by
  hand. No tool has confirmed one.
- Whether any of this helps a model write better code is not known. Both plans end in a measurement
  designed so that it can fail.

## Where things are

| Path | What it is |
|---|---|
| `docs/spec/verai-5.1/`, `docs/spec/aura-3.2/` | The specifications. Start with their READMEs. |
| `docs/spec/*/tools/` | The independent grammar checkers, in Python. |
| `docs/spec/archive/` | Superseded versions, kept for history. |
| `docs/reviews/` | Reviews, in Spanish: the one that led to VERAI 5.1, and a comparison with Rattle. |
| `crates/` | The Rust code. Four of the eight crates are stubs until their stage. |
| `prelude/` | The declarations every VERAI program starts with. |
| `testsuite/` | The programs the tests run on: examples, error codes and a corpus. |
| `pilot/` | Ten AURA components written by a model to test the syntax, unedited. |
| `experiments/` | Where the measurement of stage 5 will go. |
| `STATUS.md` | The current stage and its exit criteria. |
| `DECISIONS.md` | The log of decisions, with the alternatives considered. |
| `CLAUDE.md`, `KICKOFF_PROMPT.md` | Rules and starting prompt for AI coding agents. |

## Take part

Read [CONTRIBUTING.md](CONTRIBUTING.md), then pick one of the
[open issues](https://github.com/Yesid8/VERAI/issues), or open one if what you want to do has none.
Golden tests, documentation and regression tests are welcome at any stage.

## Licence

Not chosen yet. Until a licence file is added, no rights are granted to use, copy or modify the
contents of this repository.
