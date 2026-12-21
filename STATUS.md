# STATUS.md -- updated whenever an exit criterion changes state (VERAI 5.1 Annex I.4, AURA 3.2 Annex I.7)

## Current stage
- VERAI: **stage 0 (Read)** -- every exit criterion green; stage 1 (Run) may start.
- AURA: **Stage P (syntax pilot)** may run now; Stage S may start (VERAI stage 0 is green).

## VERAI stage 0 exit criteria (VERAI 5.1 Annex I.2)
- [x] Every program of Appendix E parses with verai-syntax (`crates/verai-syntax/tests/appendix_e.rs`)
- [x] Parse, print, parse is a fixpoint on a corpus of at least 100 programs that includes them
  (`crates/verai-syntax/tests/printer.rs`; 111 programs in testsuite/corpus, testsuite/examples and
  prelude/prelude.verai)
- [x] verai-syntax agrees with docs/spec/verai-5.1/tools/grammar_check.py on that corpus
  (`crates/verai-syntax/tests/oracle_agreement.rs`)
- [x] Each lexical and syntactic code of F.5 except E-106 (E-101..E-105, E-107) has three golden
  tests (E-106 moved to stage 2: D-011, #15; `crates/veraic/tests/golden.rs`, testsuite/golden/)
- [x] Regression RV-06 green (`crates/verai-syntax/tests/appendix_e.rs` and `printer.rs`)
- [x] Regression RV-16 green (`veraic doc-check` for Appendix A and F.5, and the link check;
  `crates/veraic/tests/doc_check.rs` and a step of CI; D-012)
- [x] RV-20, RV-21, RV-22 (checks on the repository and the document; green from the first commit)

## Tareas de la etapa 0
Each task is a GitHub issue with the label `etapa-0`, and each issue is a complete capability that
can be checked, not a step (see "How big an issue is" in CONTRIBUTING.md). To take one, follow
CONTRIBUTING.md: claim the issue, then open a draft PR. Interfaces are fixed by VERAI 5.1 Annex H.2
and H.3, so a task can start against them before the tasks it uses are merged. A task being done
does not tick an exit criterion: the criterion is ticked when its test is green in CI.

- **S0-01 Diagnostics and spans.** (#1, done) `Span`, `Code` (a mirror of F.5) and the `Diag` shape
  of H.2, with a test that compares `Code` with F.5.
- **S0-02 Lexer (A.1).** (#2, done) Tokens with spans for every token class of A.1. Raises E-101,
  E-102, and E-105 for a hole named by a keyword. A test compares the keywords, the reserved type
  names and the punctuation with Appendix A.
- **S0-A Parser (A.2 to A.6).** (#3, done) The entry points, the surface AST generic in an extension node,
  and the `SyntaxExt` hooks of H.3. Raises E-103, E-104 and E-105. Done when: a test reads every
  block of Appendix E and P.1 from the specification and parses each as a program (criterion 1, and
  the first half of RV-06). Replaces the former #3, #4 and #5.
- **S0-07 Extraction of examples and the prelude.** (#7, PR #27) E.1..E.10 into testsuite/examples/, each
  `-- REJECTED:` variant as a separate test with its stated code, and P.1 into
  prelude/prelude.verai. Examples are never edited to make them pass. Stays a separate issue; if
  nobody has taken it when S0-B starts, S0-B includes it.
- **S0-B Printer, `veraic parse` / `fmt`, corpus and oracle agreement.** (#6, PR #27) The pretty-printer and
  the two commands; a corpus of at least 100 programs including Appendix E; the parse, print, parse
  fixpoint on it; a harness that runs verai-syntax and docs/spec/verai-5.1/tools/grammar_check.py
  (which takes files and exits 1 on a failure) on every corpus file and fails on any disagreement.
  Done when: criteria 2 and 3 are green in CI (and the second half of RV-06). Replaces the former #6
  and #8.
- **S0-C Golden tests per code and `veraic doc-check`.** (#9, PRs #29 and #30) Three golden tests per lexical and
  syntactic code except E-106 in testsuite/golden/, the harness that runs them, and `veraic doc-check` for
  Appendix A and F.5 with the link check. It includes resolving #15 (E-106 cannot be raised at
  stage 0). The golden tests of E-107 check the rule of #23 (D-009): the first fault from left
  to right, at the limit 1024. Done when:
  criteria 4 and 6 (RV-16) are green in CI and #15 is closed. Replaces the
  former #9 and #10 to #14.
- **Related issues.** #15 (spec: E-106 cannot be raised at stage 0; resolved by D-011, PR #29); #16
  (grammar recognisers: exit status and file arguments, done); #23 (nesting limit: enforced while
  parsing, one verdict per program, raised to 1024; D-009, PR #26); #28 (spec: E.4 mixed an
  accepted example with the rejected `leaky`; resolved by D-013, PR #31).

## AURA Stage P exit criterion (AURA 3.2 Annex I.2)
- [x] Pilot report recorded in DECISIONS.md (regression R-19) (#17; D-014, pilot/). Its proposals 1 to 5
  are applied (#34, D-015).

## Decisions reserved to the owners, still open
- [ ] Licence
- [ ] Who may merge changes to docs/spec
- [ ] C-1 baseline language (Dafny is the intended one) and the two models
- [ ] UC-1 models and baseline tool versions

## Counts
- Tests: 26 golden (E-101..E-105, E-107) / 0 property (PT) / 0 differential (DT) / 0 audit regressions /
  2 review regressions (RV-06, RV-16)
- DECISIONS delta since last update: D-004 to D-015
- Open specification defects: #33 (AURA: no style variants for selected or checked nodes), #35 (AURA: `set`
  actions and `;`; references to nodes that are not rendered)
- Benchmarks: none yet (tracked, never gated)
