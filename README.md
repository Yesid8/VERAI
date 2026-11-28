# VERAI and AURA

**Status: specification first. Nothing here runs yet.** The repository contains two complete
specifications and the files needed to start implementing them. Development is open source, done by
volunteers, in stages that have an order and no dates.

- **VERAI 5.1** is a small verified core language: a resource that must not be used twice is not
  (affine usage), a function performs only the effects its type lists (effect rows), and a value
  meets the contract its type states (refinements checked by an SMT solver). Its compiler speaks a
  typed-holes protocol, so a code-generating model can build a program one checked increment at a
  time. Specification: [docs/spec/verai-5.1/](docs/spec/verai-5.1/README.md).
- **AURA 3.2** is a language for user interfaces built on VERAI: a named set of accessibility rules,
  the reachability and rendering of every interface state, and once-only resources are decided at
  compile time, and one source emits React components, CSS, Storybook stories and Playwright tests.
  Specification: [docs/spec/aura-3.2/](docs/spec/aura-3.2/README.md).

## Where things are

| Path | What it is |
|---|---|
| `docs/spec/verai-5.1/` | The VERAI specification. Start with its README. |
| `docs/spec/aura-3.2/` | The AURA specification. Start with its README. |
| `docs/spec/*/tools/` | Small Python recognisers written from the grammars; they parse every example. |
| `docs/spec/archive/` | Superseded versions, kept for history. Not normative. |
| `docs/reviews/` | The review that led from VERAI 5.0 to 5.1. |
| `STATUS.md` | The current stage and its exit criteria, as a checklist. |
| `DECISIONS.md` | Append-only decision log. |
| `CONTRIBUTING.md` | How work is organised and the rules for changes. |
| `CLAUDE.md`, `KICKOFF_PROMPT.md` | Contract and starting prompts for AI coding agents. |

## What is honest to say today

No implementation exists. The grammars have been checked by machine against their own examples;
every other verdict in the specifications was derived by hand, and no theorem is proved. Each
specification says where it is least sure of itself, and ends in a measurement designed so that it
can fail.

## Try the one thing that runs

```
python3 docs/spec/verai-5.1/tools/grammar_check.py docs/spec/verai-5.1
python3 docs/spec/aura-3.2/tools/grammar_check.py docs/spec/aura-3.2
```

## Licence

Not chosen yet. Until a licence file is added, no rights are granted to use, copy or modify the
contents of this repository.
