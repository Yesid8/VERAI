# STATUS.md -- updated whenever an exit criterion changes state (VERAI 5.1 Annex I.4, AURA 3.2 Annex I.7)

## Current stage
- VERAI: **stage 2 (Check)** -- not started. Stages 0 and 1 are closed.
- AURA: **Stage S (standalone)** -- not started; it may start, because VERAI stage 0 is closed. Stage P is
  done.

## VERAI stage 2 exit criteria (VERAI 5.1 Annex I.2)
- [ ] E.2, E.3, E.4, E.5, E.8 and E.10 give every stated verdict
- [ ] Every other example is accepted in mode NoRefinements
- [ ] Each code of the name, usage and type groups of F.5, and E-106, has three golden tests
- [ ] Audit regressions F-01, F-02, F-03, F-04, F-06 and F-08 green
- [ ] Review regressions RV-01, RV-02, RV-03, RV-04, RV-05, RV-07, RV-10, RV-12, RV-17 and RV-18 green
- [ ] PT-1, PT-2, PT-3, PT-4 and DT-2 green

The issues of the stage are not written yet. #49 holds three proposals for the specification that belong to it.

## VERAI stage 1 (Run): closed on 2026-12-21
Tasks: #41 (pull request #44) and #42 (pull request #45); decisions D-017 and D-018. Tests, unless
another file is named: [exit_criteria.rs](crates/verai-eval/tests/exit_criteria.rs)
- [x] `runCounter` of E.2 evaluates to 2
- [x] `allSums` of E.4 evaluates to the stated list
- [x] E.10 prints its line; also from the command line, [run.rs](crates/veraic/tests/run.rs)
- [x] Nested handlers for one effect bind innermost (the evaluation half of F-06)
- [x] A hand-built core term that closes a handle twice traps with E-902, and division by zero traps
  with E-904
- [x] Audit regression F-09 green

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
- Tests: 35 golden by code (E-101..E-105, E-107, E-201, E-202), 11 printed cores and 8 programs with their
  output / 0 property (PT) / 0 differential (DT) / 1 audit regression (F-09) and half of F-06 /
  2 review regressions (RV-06, RV-16)
- DECISIONS delta since last update: D-019, D-020, D-021
- Soundness defects ([SOUNDNESS.md](SOUNDNESS.md)): 8, none open. The regressions of 7 of them wait for the
  checker or for TCLP; that of S-08 is green
- Open specification changes: #49 (repeated names in contracts, resources never consumed, adversarial audit;
  stage 2), #50 (cache of obligations, empty contracts, diagnostics and assumptions; stage 3), #51 (probe for
  weak contracts; stage 4)
- Open specification defects: #33 (AURA: no style variants for selected or checked nodes), #38 (AURA: an
  expanded combobox whose list is not rendered)
- Benchmarks (tracked, never gated): the interpreter, built with `--release`, takes about 1.5 microseconds
  for each turn of a loop `def loop(n: Int) : Int = if n = 0 then 0 else loop(n - 1)` (4.6 s of CPU for 3
  million, on an i7-1165G7)
