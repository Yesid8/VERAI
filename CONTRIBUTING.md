# Contributing

VERAI and AURA are built by volunteers from two specifications: docs/spec/verai-5.1/ and
docs/spec/aura-3.2/. Read the README of the one you want to work on first.

## How work is organised
- **Stages, not dates.** Each specification's Annex I lists stages in order, each with exit criteria
  that are tests. STATUS.md says which stage is current and which criteria are green. Work on the
  current stage; work of a later stage waits.
- **Always open,** whatever the stage: golden tests for a diagnostic code; the audit and review
  regression tests (they can be written from the specification before the code exists);
  documentation; the Lean mechanisation track.
- **Interfaces are fixed by the specification** (Annex H), so two people can build the two sides of
  one independently.

## Rules
1. **Specification first.** A change to syntax, a typing or reduction rule, a table or a verdict is a
   pull request against docs/spec, with a DECISIONS.md entry and the tests it changes, merged before
   or together with the code. Editorial fixes need no entry.
2. **Never weaken a test to make it pass.** The regression directories may only be strengthened.
3. **An example is an acceptance test.** If an example of Appendix E and a rule disagree, that is a
   specification defect: record it, do not edit the example until it passes.
4. **Soundness defects come first.** A counterexample to a claim -- a stuck program, a double use
   that was accepted, a surviving mutant, an axe violation of a mapped rule -- is fixed in the
   specification before feature work continues.
5. **Unspecified detail:** choose the simplest implementation consistent with the rules, record it in
   DECISIONS.md (date, one paragraph, alternatives considered), continue.

## Before you open a pull request
- `cargo test --workspace` is green.
- `veraic doc-check` (and `aurac doc-check` once it exists) is green.
- If you touched the grammar or an example: the recogniser in docs/spec/<spec>/tools/ still accepts
  every example.
- STATUS.md is updated if an exit criterion changed state.

## Decisions the owners still have to take
See the list in STATUS.md (licence, merge rights, experiment baselines).
