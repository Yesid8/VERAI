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

## Tareas de la etapa 0
Small pieces of the exit criteria above, sized so that different people can take them in parallel.
Interfaces are fixed by VERAI 5.1 Annex H.2 and H.3, so a task can start against them before the
tasks it uses are merged. Each task is a GitHub issue with the label `etapa-0`; to take one, follow CONTRIBUTING.md (claim the issue, open a draft PR). A task being
done does not tick an exit criterion: the criterion is ticked when its test is green in CI.

- **S0-01 Diagnostics and spans (foundation).** (#1) `Span`, `Code` (mirroring F.5, never extending it)
  and the `Diag` shape of H.2. Choosing the crate that owns them is a DECISIONS.md entry.
  Used by: every other task. Done when: the types exist, are documented, and a parse error can be
  returned as a `Diag` without a panic.
- **S0-02 Lexer (A.1).** (#2) Token stream with spans, comments, string escapes, holes, keywords and
  reserved type names. Raises E-101 and E-102. Done when: unit tests cover each token class of
  A.1 and each lexical error.
- **S0-03 Parser of types, rows and predicates (A.3, A.6).** (#3) `parse_type` and `parse_pred`, the
  surface AST nodes for them (generic in the extension node, H.3), and the type-atom hook of
  `SyntaxExt`. Done when: every type and predicate written in Appendix E and P.1 parses in a unit test.
- **S0-04 Parser of expressions and patterns (A.4, A.5).** (#4) `parse_expr` and `parse_pattern`, their
  AST nodes, the primary-expression hook of `SyntaxExt`, precedence and associativity of A.4.
  Raises E-103, E-104 (including `match` without `end`) and E-105 in expression position.
  Done when: the expression variants listed in `tools/grammar_check.py` parse in unit tests.
- **S0-05 Parser of declarations and programs (A.2).** (#5) `parse_decl` and `parse_program`, the
  declaration hook of `SyntaxExt`, multiplicity annotations on parameters and lets.
  Done when: P.1 and every block of Appendix E parse as programs (criterion 1, with S0-07).
- **S0-06 Pretty-printer and `veraic parse` / `veraic fmt`.** (#6) The inverse of the parser up to layout,
  with the printer hook for extension nodes (H.3). Done when: a property test checks that
  parse, print, parse is a fixpoint on every file of the corpus (criterion 2, half of RV-06).
- **S0-07 Extraction of examples and the prelude.** (#7) Extract E.1..E.10 from
  docs/spec/verai-5.1/07-examples.md into testsuite/examples/, each `-- REJECTED:` variant as a
  separate test with its stated code, and P.1 into prelude/prelude.verai. Examples are never edited
  to make them pass; a disagreement is a DECISIONS.md entry and a flag here. Done when: a test
  parses every example (criterion 1, the other half of RV-06).
- **S0-08 Corpus and oracle agreement.** (#8) Grow the corpus to at least 100 programs including the
  examples, and add a harness that runs `parse_program` of
  docs/spec/verai-5.1/tools/grammar_check.py (importable as a module; its command line also takes
  files and exits 1 on a failure) and verai-syntax on each file and fails on any disagreement. Done when:
  criteria 2 and 3 are green in CI.
- **S0-09 Golden tests per code (E-101..E-106).** (E-101 #10, E-102 #11, E-103 #12, E-104 #13, E-105 #14; E-106 see #15) Three triggering programs per code in
  testsuite/golden/E-10x/, each with its expected code. Six independent sub-tasks, one per code.
  Open question for E-106: at stage 0 there is no checker, so which command raises it
  (`veraic parse`, or a check stub) needs a DECISIONS.md entry before its tests are written.
  Done when: criterion 4 is green.
- **S0-10 `veraic doc-check` for Appendix A and F.5, and the link check.** (#9) Extract the grammar of
  Appendix A and the F.5 table from the spec, compare them with the mirrors in the crates, and check
  that every reference to a section, rule, theorem, test, regression or diagnostic code resolves.
  Done when: RV-16 is green (criterion 6).
- **Related issues.** #15 (spec: E-106 cannot be raised at stage 0); #16 (grammar recognisers: exit
  code 1 on failure, file arguments for the VERAI recogniser; helps S0-08).

## AURA Stage P exit criterion (AURA 3.2 Annex I.2)
- [ ] Pilot report recorded in DECISIONS.md (regression R-19) (#17)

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
