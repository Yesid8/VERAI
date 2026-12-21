# STATUS.md -- updated whenever an exit criterion changes state (VERAI 5.1 Annex I.4, AURA 3.2 Annex I.7)

## Current stage
- VERAI: **stage 1 (Run)** -- in progress. Stage 0 is closed.
- AURA: **Stage S (standalone)** -- not started; it may start, because VERAI stage 0 is closed. Stage P is
  done.

## VERAI stage 1 exit criteria (VERAI 5.1 Annex I.2)
- [ ] `runCounter` of E.2 evaluates to 2
- [ ] `allSums` of E.4 evaluates to the stated list
- [ ] E.10 prints its line
- [ ] Nested handlers for one effect bind innermost (the evaluation half of F-06)
- [ ] A hand-built core term that closes a handle twice traps with E-902, and division by zero traps
  with E-904
- [ ] Audit regression F-09 green

Tasks: S1-A Core and elaboration (#41, PR #44); S1-B Machine, primitives, host and `veraic run` (#42,
depends on S1-A), which closes the stage.

## VERAI stage 0 (Read): closed on 2026-12-17
Every exit criterion is green in CI. Tasks: #1, #2, #3, #6, #7 and #9; pull requests #18, #19, #22, #26,
#27, #29 and #30; decisions D-004 to D-012.
- Appendix E parses: [appendix_e.rs](crates/verai-syntax/tests/appendix_e.rs)
- Parse, print, parse is a fixpoint on 111 programs: [printer.rs](crates/verai-syntax/tests/printer.rs)
- The parser agrees with the independent recogniser:
  [oracle_agreement.rs](crates/verai-syntax/tests/oracle_agreement.rs)
- Golden tests for E-101 to E-105 and E-107: [golden.rs](crates/veraic/tests/golden.rs) (E-106 is for
  stage 2, D-011)
- RV-06: the first two above. RV-16: [doc_check.rs](crates/veraic/tests/doc_check.rs) and a step of CI.
  RV-20, RV-21 and RV-22 are checks on the repository, green from the first commit.

## AURA Stage P (syntax pilot): done on 2026-12-21
Nine of ten first attempts parsed; the failure was a defect of the grammar. Report: D-014 (regression
R-19). What it changed: D-015 and D-016. Components: [pilot/](pilot/README.md).

## Decisions reserved to the owners, still open
- [ ] Licence
- [ ] Who may merge changes to docs/spec
- [ ] C-1 baseline language (Dafny is the intended one) and the two models
- [ ] UC-1 models and baseline tool versions

## Counts
- Tests: 35 golden by code (E-101..E-105, E-107, E-201, E-202) and 11 printed cores / 0 property (PT) / 0 differential (DT) / 0 audit regressions /
  2 review regressions (RV-06, RV-16)
- DECISIONS delta since last update: D-004 to D-017
- Open specification changes: #43 (threat model and contract preservation)
- Open specification defects: #33 (AURA: no style variants for selected or checked nodes), #38 (AURA: an
  expanded combobox whose list is not rendered)
- Benchmarks: none yet (tracked, never gated)
