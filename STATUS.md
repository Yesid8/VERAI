# STATUS.md -- updated whenever an exit criterion changes state (VERAI 5.1 Annex I.4, AURA 3.2 Annex I.7)

## Current stage
- VERAI: **stage 0 (Read)** -- not started.
- AURA: **Stage P (syntax pilot)** may run now; Stage S waits for VERAI stage 0.

## VERAI stage 0 exit criteria (VERAI 5.1 Annex I.2)
- [ ] Every program of Appendix E parses with verai-syntax
- [ ] Parse, print, parse is a fixpoint on a corpus of at least 100 programs that includes them
- [ ] verai-syntax agrees with docs/spec/verai-5.1/tools/grammar_check.py on that corpus
- [ ] Each lexical and syntactic code of F.5 (E-101..E-106) has three golden tests
- [ ] Regression RV-06 green
- [ ] Regression RV-16 green (`veraic doc-check` for Appendix A and F.5, and the link check)
- [x] RV-20, RV-21, RV-22 (checks on the repository and the document; green from the first commit)

## AURA Stage P exit criterion (AURA 3.2 Annex I.2)
- [ ] Pilot report recorded in DECISIONS.md (regression R-19)

## Decisions reserved to the owners, still open
- [ ] Licence
- [ ] Who may merge changes to docs/spec
- [ ] C-1 baseline language (Dafny is the intended one) and the two models
- [ ] UC-1 models and baseline tool versions

## Counts
- Tests: 0 golden / 0 property / 0 differential / 0 audit regressions / 0 review regressions
- DECISIONS delta since last update: D-001, D-002, D-003
- Open specification defects: none reported
- Benchmarks: none yet (tracked, never gated)
