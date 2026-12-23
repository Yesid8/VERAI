# STATUS.md -- updated whenever an exit criterion changes state (VERAI 5.1 Annex I.4, AURA 3.3 Annex I.7)

## Current stage
- VERAI: **stage 3 (Prove)** -- not started. Stages 0, 1 and 2 are closed. The specification is repaired first:
  #61. What the external review found about total functions is done (D-026).
- AURA: **Stage S (standalone)** -- in progress: S-M0 is closed; S-M1 is built and waits for its 48-hour soak. The specification is AURA 3.3 since D-027.

## AURA Stage S, milestone S-M0 (surface): closed on 2026-12-23
Task: #69; decision D-028.
- [x] Parse, print, parse is a fixpoint on more than 60 programs that include E.0 to E.11:
  [fixpoint.rs](crates/aura-syntax/tests/fixpoint.rs), on 169 programs of `testsuite/aura`, on Appendix E and on `pilot/`
- [x] aura-syntax and `tools/grammar_check.py` agree on that corpus:
  [oracle_agreement.rs](crates/aura-syntax/tests/oracle_agreement.rs), and on every text got from an example by deleting one token: 11,154 texts
- [x] `aurac doc-check` green for Appendices A and D (and B): a step of CI, and [doc_check.rs](crates/aurac/tests/doc_check.rs)
- [x] Regressions A-01, A-02, A-08, A-10, R-17, R-19, R-23, R-24, R-34, and the parts of R-05 and R-12 about the grammar:
  [audit/](testsuite/aura/audit/README.md), [review/](testsuite/aura/review/README.md)
- [x] [SKILL.md](skills/aura/SKILL.md) is written; [skill.rs](crates/aurac/tests/skill.rs) checks its programs and its codes

The examples E.2, E.4, E.5, E.8, E.10 and E.11 have no error in what is checked so far, and E.1, E.3, E.6 and E.9 are
UI-190, as H.1.1 says. E.7 is UI-402, as it says. The variants whose rule belongs to a later milestone are in the list `LATER` of
[examples.rs](crates/aurac/tests/examples.rs).

## AURA Stage S, milestone S-M1 (reactivity, machines, runtime): one check left
Task: #70; decision D-029.
- [x] Regressions A-04, A-05, A-08, R-03, R-06, R-16, R-32 and R-33: [regressions.rs](crates/aurac/tests/regressions.rs)
- [x] R-11, and R-37 on aura-runtime, one test for each thing that it asks:
  [r11.test.ts](runtime/aura-runtime/test/r11.test.ts), [r37.test.ts](runtime/aura-runtime/test/r37.test.ts)
- [x] PT-A3 on aura-runtime: [pt_a3.rs](crates/aura-elab/tests/pt_a3.rs). 1,355 generated programs that are accepted, 59,404 evaluations of
  derived signals, no read outside reads(d). Of 646 that UI-407 rejects, forced, 578 read something that is not there
- [x] The soak harness runs nightly: [nightly.yml](.github/workflows/nightly.yml), half an hour. The first run, on 2026-12-23: 53 million
  events and 142,581 timers, nothing found
- [ ] 48 hours of soak before the milestone closes (H.3): `npm run soak --workspace runtime/aura-runtime -- --hours 48`. Not run yet

Register E.12: H-28 is new, and open in #73.

## VERAI stage 2 (Check): closed on 2026-12-23
Tasks: #53 (types and effects; D-022), #54 (use of resources and `veraic check`; D-024) and #55 (evidence and
the audit; D-025, pull request #60).
- [x] E.2, E.3, E.4, E.5, E.8 and E.10 give every stated verdict:
  [examples.rs](crates/verai-types/tests/examples.rs)
- [x] Every other example is accepted in mode NoRefinements
- [x] Each code of the name, usage and type groups of F.5, and E-106, has three golden tests:
  [golden.rs](crates/verai-types/tests/golden.rs)
- [x] Audit regressions F-01, F-02, F-03, F-04, F-06 and F-08 green:
  [regressions.rs](crates/verai-types/tests/regressions.rs), [usage.rs](crates/verai-types/tests/usage.rs)
  and [soundness.rs](crates/verai-eval/tests/soundness.rs)
- [x] Review regressions RV-01, RV-02, RV-03, RV-04, RV-05, RV-07, RV-10, RV-12, RV-17 and RV-18 green: where each
  one is, in [testsuite/review/](testsuite/review/README.md)
- [x] PT-1, PT-2, PT-4 and DT-2 green: [evidence/](crates/verai-eval/tests/evidence/main.rs). DT-2 compares the
  checker with a second one, written from the specification alone, on every core term of a small size (48,563)
  and on random programs. PT-3: [usage.rs](crates/verai-types/tests/usage.rs)
- [x] The test of the tests (H.8): with any of 27 safety rules switched off, DT-2 or PT-4 fails:
  [rules_off.py](tools/rules_off.py), and a job of CI
- [x] The adversarial audit ends with a round without findings: round 6, D-025. What it found needs a host, and `veraic` has none
  (H.8)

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
- Tests: 139 golden by code (E-101..E-107, E-201..E-207, W-208, E-209, E-210, E-301..E-309, W-310, E-401..E-409), 11 printed
  cores and 10 programs with their output / 4 properties (PT-1 to PT-4) / 1 differential (DT-2) / 7 audit regressions
  (F-01 to F-04, F-06, F-08, F-09) / 12 review regressions (RV-01 to RV-07, RV-10, RV-12, RV-16 to RV-18)
- AURA tests: 87 golden by code, 96 examples and variants of Appendix E / 4 audit regressions / 5 review regressions, and parts of 2
- DECISIONS delta since last update: D-028
- Soundness defects ([SOUNDNESS.md](SOUNDNESS.md)): 34, none open.
  The regressions of S-05 and S-07 are not written yet: they wait for TCLP and for the totality check. Those of S-17, S-18 and S-28 to S-30
  are programs whose verdict needs stage 3; until then a test only runs them. The others are green
- Open specification changes: #50 (cache of obligations, empty contracts, diagnostics and assumptions; stage 3), #51 (probe for
  weak contracts; stage 4)
- Open specification defects: #61 (before stage 3), #62 (before stage 4), #63 (stage 5), #65 (gaps in Appendices B to D), #66 (instances and derived signatures), #59 (`veraic check` on files without `main`)
- Benchmarks (tracked, never gated): the interpreter, built with `--release`, takes about 1.5 microseconds
  for each turn of a loop `def loop(n: Int) : Int = if n = 0 then 0 else loop(n - 1)` (4.6 s of CPU for 3
  million, on an i7-1165G7)
