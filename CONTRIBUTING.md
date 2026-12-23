# Contributing

VERAI and AURA are built by volunteers from two specifications: docs/spec/verai-5.1/ and
docs/spec/aura-3.3/. Read the README of the one you want to work on first.

## The workflow, in six steps

1. **Pick an issue.** Every piece of work is a GitHub issue. Issues of the current stage carry its
   label (for example `etapa-0`); `good first issue` marks the easy ones. If what you want to do has
   no issue, open one first.
2. **Claim it.** Comment "I take this" and wait until a maintainer assigns it to you. One owner per
   issue. If it is already assigned, pick another, or offer to help in a comment.
3. **Branch.** From an up-to-date `main`, name the branch after the task: `s0-02-lexer`.
4. **Open a draft pull request the same day,** even if it is almost empty, with "Closes #N" in its
   description ("Part of #N" if it delivers only part of the issue; see below). A draft PR is how everyone else sees that the work is in progress.
5. **Make it green.** Keep the PR small and focused on its issue. When `cargo test --workspace` and
   CI pass and the checklist of the PR template is ticked, mark the PR "Ready for review".
6. **Review and merge.** A maintainer reviews and merges (squash). Nobody pushes to `main` directly.

If you claimed a task and cannot continue, say so in the issue: releasing a task is normal and
helps. A claimed issue with no activity for three weeks may be reassigned after asking its owner.

## How big an issue is
An issue is a complete capability with its tests, not a step towards one. That includes the test
that compares it with the specification: a parser is done when a test reads the examples from the
document and parses them; a mirrored table is done when a test reads the table from the document
and compares it. A piece of work that cannot be checked on its own (a type without its user, a
half of a parser) is not an issue: it belongs to the issue whose capability it serves. Its
**Done when** names that test, and the test is green in CI.

A large issue may be delivered in several pull requests. Each one says "Part of #N" and is green on
its own; the one that makes the **Done when** test green says "Closes #N".

## How work is organised
- **Stages, not dates.** Each specification's Annex I lists stages in order, each with exit criteria
  that are tests. STATUS.md says which stage is current and which criteria are green. Work on the
  current stage; work of a later stage waits.
- **Always open,** whatever the stage: golden tests for a diagnostic code; the audit and review
  regression tests (they can be written from the specification before the code exists);
  documentation; the Lean mechanisation track.
- **Interfaces are fixed by the specification** (Annex H), so two people can build the two sides of
  one independently.
- **Maintainers** are listed in `.github/CODEOWNERS`. They assign issues, review and merge.

## Labels
| Label | Meaning |
|---|---|
| `etapa-0`, `etapa-1`, ... | Belongs to that stage of VERAI |
| `aura` | Belongs to AURA |
| `task` | A piece of implementation work |
| `spec` | A defect in, or change to, the specification |
| `good first issue` | Small, self-contained, needs little context |
| `blocked` | Waits for another issue; the comment says which |

## Rules
1. **Specification first.** A change to syntax, a typing or reduction rule, a table or a verdict is a
   pull request against docs/spec, with a DECISIONS.md entry and the tests it changes, merged before
   or together with the code. Editorial fixes need no entry. Open a `spec` issue to discuss it first.
2. **Never weaken a test to make it pass.** The regression directories may only be strengthened.
3. **An example is an acceptance test.** If an example of Appendix E and a rule disagree, that is a
   specification defect: open a `spec` issue, do not edit the example until it passes.
4. **Soundness defects come first.** A counterexample to a claim -- a stuck program, a double use
   that was accepted, a surviving mutant, an axe violation of a mapped rule -- is fixed in the
   specification before feature work continues.
5. **Unspecified detail:** choose the simplest implementation consistent with the rules, record it in
   DECISIONS.md (date, one paragraph, alternatives considered), continue.

## Working with an AI coding agent
Agents are welcome and follow the same rules. Point the agent at CLAUDE.md, give it one issue, and
review what it produces before you mark the PR ready: you are the author of the PR, not the agent.
Read what it wrote in DECISIONS.md; that is where it records what the specification did not settle.

## Before you mark a pull request ready
- `cargo test --workspace` is green.
- `npm test --workspace runtime/aura-runtime` is green, if the PR touches `runtime/`.
- `cargo run -p veraic -- doc-check` and `cargo run -p aurac -- doc-check` are green.
- If you touched the grammar or an example: the recogniser in docs/spec/<spec>/tools/ still accepts
  every example.
- STATUS.md is updated if an exit criterion changed state.
- If the pull request closes a stage, README.md is updated too: what works, what does not exist yet, and
  the commands it shows, each one run and its output copied.

## Decisions the owners still have to take
See the list in STATUS.md (licence, merge rights, experiment baselines).
