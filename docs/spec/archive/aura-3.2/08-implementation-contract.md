> AURA 3.2 specification --- file 9 of 10. Index, reading order and cross-reference key: [README.md](README.md).

# ANNEX H: IMPLEMENTATION CONTRACT (NORMATIVE)

## H.0 Kickoff protocol

Same discipline as VERAI 5.1 H.0, with the AURA specifics below.

**Read order.** README.md of this specification; this annex; Appendix A; Appendix B; Part II section 2.7; Appendix C; Parts II-VIII; Appendix E; Annex I.

**Normativity hierarchy** (when texts conflict): (1) Appendix A grammar and Appendix B signatures and elaboration table; (2) the reference runtime of 2.7; (3) Appendix C algorithms and tables; (4) Appendix D; (5) the prose of Parts II-VIII; (6) Appendix E. Appendix E is last in authority but first in testing: the examples are acceptance tests, and an example whose stated verdict disagrees with a higher-ranked text is a specification defect. A conflict is a deliverable: record it in DECISIONS.md, flag it in STATUS.md, never resolve it silently and never by editing the example to pass.

**Ambiguity protocol.** If a detail is unspecified: pick the simplest implementation consistent with the rules, log it in DECISIONS.md (date, one paragraph, alternatives considered), continue. Decisions that affect typing, reduction, a rule verdict or a table of Appendix C are mandatory entries.

**Hard rules.**

- Never weaken, delete or special-case a failing test to make CI pass.
- The audit regressions A-01..A-10 and the review regressions R-01..R-24 (H.3) may be modified only to strengthen them. A failure there stops the line.
- A surviving mutant (5.8) stops the line. So does an axe violation of a rule that corresponds to an AURA rule (C.8), and so does a DT-A2 discrepancy.
- No compiler output, test name, report or documentation string says that a WCAG success criterion is "satisfied", "met" or "conformed to" (D19).
- No panics in library crates; every error is a Diag with a code of Appendix D or an inherited E-code. ICE-A1 is the only internal error and it is never downgraded to a warning.
- A table of this document is never "completed" in code. If a table lacks a row the implementation needs, the row is added to the document first (D17) and `aurac doc-check` must pass.
- A row of Appendix C is changed only together with what it was checked against (H.6), and a row marked [AURA rule] is never presented as a requirement of a standard.

**Dependency preconditions.**

| AURA work | Needs from VERAI 5.1 | May start when |
|---|---|---|
| Stage P (syntax pilot) | the two specifications only | done |
| Stage S | verai-syntax, the parser | now: VERAI stage 0 has exited |
| Stage E, E-M0 and E-M1 | verai-elab, verai-types, verai-smt, verai-eval | VERAI stage 3 exits and the S-gate is green |
| Stage E, E-M2 | verai-tclp | VERAI stage 4 exits |

AURA consumes VERAI crates as path dependencies and may not fork them; a needed change is a change to the VERAI specification first (VERAI 5.1 I.4). The three changes that AURA 3.1 had to request are part of the VERAI 5.1 contract: parser extension points (its H.3), the Host trait for native primitives and handlers (its H.5), and the exported rows of checked definitions (its H.4).

## H.1 Workspace additions

```
verai/                          (existing workspace)
  crates/aura-syntax            [S]  lexer, parser, surface AST, pretty-printer for Appendix A, through the
                                     extension points of verai-syntax. No semantics.
  crates/aura-theme             [S]  token tables per theme; theme agreement (UI-720); literal checks (UI-701).
  crates/aura-precheck          [S]  structural pre-checker (H.1.1). Stage S only as a gatekeeper; kept
                                     afterwards as a fast front filter.
  crates/aura-elab              [S]  surface analyses: second-class and position checks (UI-403..UI-408),
                                     read sets and dependency graphs (3.3), render-construct checks (2.6).
                                [E]  elaboration by table B.3, guard insertion, affine-only token binders,
                                     translation validation driver (ICE-A1).
  crates/aura-fsm               [S]  control graph, reachability and coverage, parallel product with budget,
                                     timed progress (4.1-4.4).
  crates/aura-a11y              [S]  style resolution (5.2), shapes (5.3), signature inference (C.7),
                                     rules R1..R12, compliance report (5.7), mutation engine (5.8).
  crates/aura-codegen           [S]  TSX client modules, CSS, stories, Playwright suites; determinism.
                                [E]  host wrappers and declaration files, degradation fixtures, guard-aware
                                     test fixtures.
  crates/aura-ref               [E]  reference runtime of 2.7 as an implementation of VERAI's Host trait.
  crates/aura-tclp              [E]  UIContext serialiser over verai-tclp sessions.
  crates/aurac                       CLI: check | build | stories | tests | report | mutate | doc-check |
                                     tclp-serve, with --profile s | e.
  runtime/aura-runtime          [S]  npm package (TypeScript): instance store, tick scheduler, machines,
                                     timers with virtual clock, token issuance, guards, traps (UI-501, UI-503),
                                     test interface, soak harness.
  testsuite/aura/
    golden/                          accepted and rejected programs, at least three per diagnostic code
    examples/                        E.0..E.11 extracted from Appendix E, with their REJECTED variants
    audit/                           A-01..A-10
    review/                          R-01..R-24
    contrast/                        golden contrast set (C.1)
    mutation/                        operator definitions and expected kill table (5.8)
    axe/                             harness page and pinned configuration (C.8)
  experiments/uc1/                   PROTOCOL.md, prompts, hidden suites, harness for arms A-D (I.4)
  docs/spec/aura-3.2/                this specification; the source that `aurac doc-check` extracts from
    tools/grammar_check.py           recogniser written from Appendix A; test oracle for aura-syntax (D30)
```

### H.1.1 The S-profile and the pre-checker

Stage S has no core checker. To build anything it needs a decision procedure for "is this program well-formed enough to analyse and generate", and that is aura-precheck: name resolution; simple types (base types, records, lists, options, functions, datatypes, guarded types by name); effect rows as label sets, sufficient for the derive row, the render row and the handler row. It is explicitly **non-normative for typing**. Its verdict is superseded by elaboration plus verai-types at Stage E, and the two are tied together by DT-A5 (H.3): every program the Stage S pipeline accepts must pass the Stage E pipeline.

The **S-profile** is the subset a Stage S build accepts. It is all of Appendix A except the constructs that need the core checker, the solver or the capability model; using one of those in a Stage S build is UI-190.

| Construct | In the S-profile? | Why |
|---|---|---|
| themes, breakpoints, components, signals, derived signals, signal props, machines (guards, timed, composite), entry reactions, mount/unmount, style, a11y blocks, all render constructs | yes | Decided by surface analyses, aura-fsm and aura-a11y. |
| `Fetch.request`, Storage, Navigate.current, Dom.focus/blur/announce, Clock, `decode`, `encode` | yes | No affine values, no solver. |
| NonEmptyStr and Url props whose argument is a literal or already has the guarded type | yes | Decided by evaluation or by type equality; no guard is inserted. |
| NonEmptyStr or Url prop given a base-typed expression | no (UI-190) | Needs guard insertion and a degradation clause. |
| Percentage and user-written refinements | no (UI-190) | phi-0. |
| SubToken, TrapToken, NavToken and the operations that return them | no (UI-190) | The affine discipline is the core checker's. |
| telemetry declarations, `emit`, Cap[Consent] | no (UI-190) | Capability model. |
| degradation blocks, `export`, `extern component` | no (UI-190) | Guard insertion and host wrappers. |
| TCLP-UI | no | Needs verai-tclp. |

What a Stage S build may claim: U2, U4 and U6 as stated; U3 with Lemma 3.2 in status [TESTED] only, because its argument uses the effect soundness of the core for function values of empty row and Stage S has only the pre-checker's rows (PT-A3 is the evidence). U1, U5 and U7 are not claimed for Stage S builds, and the compliance report of a Stage S build says so.

## H.2 Key algorithms (normative pointers)

Each algorithm is specified where its subject is; this list fixes the implementation choices that the parts leave open.

- **Pipeline order.** parse; themes; pre-check (S) or elaborate and core-check (E); surface analyses (second-class, rows, dependency graphs); machines; style, shapes, signatures and rules; generation. At Stage E, verai-types and verai-smt run on the elaborated output of every build before generation, and a core rejection is ICE-A1 (D26). Analyses run on the surface program, never on the core term.
- **Elaboration target.** aura-elab produces VERAI 5.1 surface syntax trees in the notation of B.3 and hands them to verai-elab, so A-normalisation, pattern compilation and instantiation inference are reused. It writes no multiplicities: VERAI 5.1 gives every binder the ceiling of its type, which is 1 exactly for the token types. Emitting core terms directly is permitted only with a DECISIONS.md entry and with DT-A3 and PT-A1 unchanged.
- **Dependency graphs (3.3).** reads(f) for module defs by least fixpoint over the def call graph; one graph per component template plus the module graph; Tarjan SCC; an SCC with more than one node or a self-edge is UI-402 with the cycle path. The graphs are stored in the build artefact for the LSP and for the runtime's topological order.
- **Machines (4.1-4.4).** BFS on the control graph; coverage by set difference; product exploration from the initial pair with the budget check before exploration (UI-607); dead pairs retained for UI-601 and UI-610. Timed progress per state: pass iff the state has an event-triggered exit, or the **minimum** of its outgoing `after` literals is at most the invariant bound (regression R-16).
- **Style and pairs (5.2, C.2).** Resolution is a single top-down pass per component, per theme and per state; pairs with a context-surface component are kept symbolic and resolved by signature inference. Breakpoint variants do not enter this pass: the rules read no property a variant may set (5.2).
- **Shapes and signatures (C.3, C.7).** Shapes are built once per component. Inference is a worklist over the component call graph: provided parts ascending from empty, required parts descending from the full domain; termination by finiteness. Declared signatures are checked against inferred ones afterwards (UI-715).
- **Contrast (C.1).** f64, comparison `ratio >= threshold - 1e-9`, DECISIONS.md entry, reported ratios rounded down to two decimals.
- **Determinism.** Stable iteration order everywhere (BTreeMap, sorted emission, no hash-order dependence, no timestamps or absolute paths in output). Snapshot tests assert bit-identical output across two runs and across the CI platforms.
- **Document mirror (D17).** `aurac doc-check` extracts from docs/spec/aura-3.2/ the grammar blocks of Appendix A, the effect and prelude blocks of B.1-B.2, the tables of B.3, B.4, C.4, C.5, C.9 and Appendix D, and the examples of Appendix E, and diffs them against the tables compiled into the crates. Any difference fails CI.

## H.3 Testing policy (delta over VERAI 5.1 H.8)

**Standing checks.**

- **Golden tests.** At least three per diagnostic code of Appendix D. Every example of Appendix E and every `REJECTED` and `WARNING` variant listed under it is a separate golden test with the stated code.
- **Axe differential (C.8).** Every program of the golden corpus is compiled, rendered headless in every theme and scanned by the pinned axe-core under the AURA configuration; zero violations. This checks what the analysis accepted that axe would not.
- **Mutation corpus (5.8).** `aurac mutate` applies every operator to every applicable site of the corpus; every mutant must be rejected with the code of its rule. A rule with no mutants on the corpus fails the check as well: a vacuous pass is not a pass. This checks what the analysis fails to reject.
- **Golden contrast set (C.1).**
- **Soak.** The runtime soak harness runs nightly in a shortened form and for 48 hours before each milestone exit; it watches UI-501, UI-503, timer drift against the declared tolerance, and instance-slot leaks.

**Property tests.**

| ID | Statement | From |
|---|---|---|
| PT-A1 | Fuzzed surface programs that the elaborator accepts are accepted by verai-types (Theorem 2.4). | E-M0 |
| PT-A2 | The generated Playwright suite of a program passes on that program's generated application. | S-M3 |
| PT-A3 | The read set recorded by the instrumented runtime for every derive evaluation is contained in the instances of reads(d) (Lemma 3.2). | S-M1 on aura-runtime; E-M2 also on aura-ref |
| PT-A4 | The production guard wrapper of an exported component never throws on arbitrary JavaScript values (Theorem 6.1). | E-M1 |

**Differential tests.**

| ID | Statement | From |
|---|---|---|
| DT-A1 | Re-checking a hole filling from the serialised UIContext alone gives the verdict of the in-compiler check (Theorem 7.2). | E-M2 |
| DT-A2 | Tick by tick, the normalised VNode trace of the reference runtime equals the normalised DOM rendered by the emitted code (U7). | E-M2 |
| DT-A3 | The core row of every derive thunk is exactly `<SigRead>`. | E-M0 |
| DT-A4 | The modular verdict by signatures equals the verdict of whole-program expansion to a bounded depth (Lemma 5.2). | S-M2 |
| DT-A5 | Every S-profile program accepted by the Stage S pipeline is accepted by the Stage E pipeline; a difference is a defect of aura-precheck. | E-M0 |

**Audit regressions** (findings of the June 2026 audit of AURA 2.1; kept from 3.0, with A-02 and A-10 defined here for the first time).

| ID | Asserts |
|---|---|
| A-01 | A multishot handler declaration in AURA source is a parse error; the grammar has no such production. |
| A-02 | No phantom artefacts: every reference in this specification to a part, section, appendix, theorem, lemma, test identifier, regression identifier or diagnostic code resolves to a definition inside the specification (a link check run by `aurac doc-check`). |
| A-03 | A TCLP-UI suggestion is accepted only after the server re-checks it; a filling with a tampered witness is rejected. |
| A-04 | Example E.7 is rejected with UI-402 and the cycle path. |
| A-05 | The reachable set of a composite is computed: the E.10 variant that refers to the dead pair (Closed, Loaded) is UI-601, and the note UI-610 lists exactly the three dead pairs. |
| A-06 | No solver process is spawned during a build that contains no phi-0 obligation (asserted by instrumentation); contrast is never sent to a solver. |
| A-07 | A colour literal with alpha is UI-701; every generated compliance report prints assumptions A-1..A-8 in full. |
| A-08 | A non-literal timed bound is UI-606. |
| A-09 | Double submit is prevented by the machine, not by multiplicity: the generated Playwright scenario "Submitting ignores Submit" exists and passes. At Stage S on the S-profile variant of E.3 (the form machine without telemetry and Money); at E-M1 on E.3 itself. |
| A-10 | Plan consistency: the milestone list of I.2, mirrored in machine-readable form, has no cycle in its dependencies, and every exit criterion names a test or artefact defined in this specification. |

**Review regressions** (R-01..R-16: findings of the November 2026 review of AURA 3.0; R-17..R-24: findings resolved by revision 3.2).

| ID | Asserts |
|---|---|
| R-01 | Contrast has an object: a text node with no resolvable ink or text style is UI-708, and every build containing a text node reports at least one R1 pair per theme. |
| R-02 | Rules are evaluated on every alternative and across component boundaries: the E.4 variants give UI-712 and UI-711; a violation inside the else-branch of a conditional is rejected; DT-A4 is green. |
| R-03 | The E.7 variants give UI-403 and UI-404; a derive body calling a function prop of non-empty row is UI-407; PT-A3 is green. |
| R-04 | DT-A2 is green on the golden corpus; PT-A4 is green; the E.9 wrapper given `seats = 150` renders with 8 and emits `aura.degradation`; DatePicker appears in the report under "trusted, not checked". |
| R-05 | `aurac doc-check` is green for every mirrored table; every example of Appendix E parses with aura-syntax and yields its stated verdicts. |
| R-06 | A state that is graph-reachable only through a guarded transition is accepted and requires a render clause; the E.10 variants give UI-608 and UI-609; a product over the budget is UI-607 before exploration. |
| R-07 | No generated report contains "satisfies", "meets" or "conforms to WCAG"; R4 is labelled best practice in every report and diagnostic. |
| R-08 | The UC-1 harness refuses to run unless all four arms are configured, the hidden suites are present and the protocol hash matches the pinned value. |
| R-09 | The Stage S feature set of aurac has no VERAI crate in its dependency tree other than verai-syntax. |
| R-10 | Every emitted component module begins with the client directive; no emitted file uses a server-only API. |
| R-11 | Double write: the dev build traps naming both write sites; the production build keeps the later write, emits `aura.double_write` and does not throw. |
| R-12 | A degradation clause without a policy tag is a parse error; the E.1 variants give UI-902 and UI-904. |
| R-13 | The mutation kill table is complete for every rule, and every rule has at least one mutant on the corpus. |
| R-14 | The E.8 variants give UI-102, UI-602, UI-717 and UI-405; an input without its handler is UI-103. |
| R-15 | With a deliberately wrong elaboration rule injected behind a test hook, the build fails with ICE-A1 and generates nothing. |
| R-16 | A state with exits after(100ms) and after(500ms) under invariant c <= 200ms is accepted; with only after(500ms) it is UI-605. |
| R-17 | aura-syntax contains no copy of a VERAI production: it reaches the expression, type and pattern grammars only through the extension points of verai-syntax. |
| R-18 | The E.11 variants give UI-725 and UI-726; evaluating the rules separately in each breakpoint regime gives the same verdicts as the single analysis on every corpus program; the emitted media queries contain only flex-direction, padding and gap. |
| R-19 | The report of the syntax pilot (I.2, Stage P) is recorded in DECISIONS.md before S-M0 is declared finished. |
| R-20 | No emitted module uses a transition or deferred-value API; the compliance report and the generated README list synchronous rendering among the known limitations. |
| R-21 | `aurac doc-check` compares every row of C.4 and C.5 marked "checked: aria-query" with the pinned version of that package and fails on any difference. |
| R-22 | The E.6 variants give UI-301, UI-304, UI-305 and UI-306; the prelude extension of B.1 and B.2 parses with verai-syntax and declares the three token types affine; no AURA crate assigns a multiplicity. |
| R-23 | No exit criterion in Annex H or Annex I contains a date, a week count or a performance threshold. |
| R-24 | A props, context or telemetry field list without commas is a parse error; a keyword used as a prop, label or field name is a parse error; `tools/grammar_check.py` and aura-syntax agree on every corpus program. |

## H.4 Definition of Done

Per crate, identical to VERAI 5.1 H.9: rustdoc complete, clippy clean, SPEC_MAP.md tracing public functions to sections of this specification, Diag-only errors, no panics in libraries, the tests of H.3 that apply to the crate green.

The npm package aura-runtime additionally requires: TypeScript strict; zero runtime dependencies; the virtual-clock test interface; the nightly soak harness. Its size is tracked as a benchmark with a target of 6 kB gzipped for the signal and machine core, inherited from 3.0 as a target and not as a measurement; exceeding it requires a DECISIONS.md entry, not a redesign.

The specification itself has a Definition of Done: `aurac doc-check` green (regressions A-02 and R-05), and the verification record of H.6 kept current (regression R-21).

## H.5 CLAUDE.md addendum (agent contract)

The repository CLAUDE.md is the VERAI 5.1 reference file (VERAI 5.1 H.10) plus the following block, added when Stage S starts.

```
## AURA 3.2 (docs/spec/aura-3.2/, start with README.md)

Stage S may start when VERAI stage 0 is green; Stage E when VERAI stage 3 and the S-gate are green.
Stage S depends on verai-syntax and on no other VERAI crate.
Normativity: Appendix A/B > reference runtime 2.7 > Appendix C > Appendix D > Parts II-VIII > Appendix E.
Appendix E examples are acceptance tests: never edit an example to make it pass.

Hard rules (in addition to the VERAI rules):
- testsuite/aura/audit/A-01..A-10 and testsuite/aura/review/R-01..R-24 may only be strengthened.
- A surviving mutant, an axe violation of a mapped rule, or a DT-A2 discrepancy is stop-the-line.
- Never write that a WCAG success criterion is satisfied, met or conformed to. Rules "support" criteria.
- Never complete a spec table in code. Add the row to the spec, then make `aurac doc-check` pass.
- A row of Appendix C changes only together with what it was checked against (H.6).
- A core rejection of an elaborated program is ICE-A1: fix the elaborator, never the check.
- Tokens are VERAI affine types. Do not add an AURA-side multiplicity rule.

Commands:
  cargo run -p aurac -- check FILE [--profile s|e]
  cargo run -p aurac -- build FILE          # TSX + CSS + stories + tests
  cargo run -p aurac -- report FILE         # compliance report (Markdown + JSON)
  cargo run -p aurac -- mutate DIR          # mutation kill table
  cargo run -p aurac -- doc-check           # spec mirrors and link check
  python3 docs/spec/aura-3.2/tools/grammar_check.py docs/spec/aura-3.2   # grammar oracle
  npm test --workspace runtime/aura-runtime
```

## H.6 Verification record

AURA 3.1 listed nine transcribed items that had not been checked against a source. They were checked for this revision (D32). The role data came from the npm package aria-query, version 5.3.2, queried mechanically for AURA's role and element sets; the two WCAG points were read on the W3C site. This is a record, not a backlog: every row of Appendix C now says what it was checked against, and regression R-21 turns the comparison with aria-query into a doc-test pinned to that version.

| Item | Where | Result |
|---|---|---|
| Linearisation constant 0.04045 | C.1 | Confirmed: it is the value of the current WCAG 2.2 definition; 0.03928 was printed before May 2021. |
| Inactive components and text contrast | C.2 | Confirmed: SC 1.4.3 sets no contrast requirement for text of an inactive user interface component. |
| Implicit roles of the element set | C.4 | Confirmed, with one correction and three conditions. Correction: an input of type password has no role. Conditions made explicit: form and section have their roles only when named; header and footer only outside main, nav and section. |
| Required ARIA attributes per role | C.4 | Corrected: combobox also requires aria-controls; option and treeitem require aria-selected; menuitemcheckbox and menuitemradio require aria-checked. Read again on 21 December 2026 for combobox and aria-controls: WAI-ARIA 1.2 (Recommendation of 6 June 2023) requires it; the working draft of WAI-ARIA 1.3 of 4 June 2026 only supports it, and requires aria-expanded alone. AURA keeps the requirement as a rule of its own, on the attribute as written (R10). |
| Required context roles | C.5 | Confirmed, with one disagreement between sources recorded there (option) and one row where AURA is stricter (rowheader). |
| Required owned elements | C.5 | Confirmed for every row. |
| Presentational-children roles | C.5 | Confirmed: the list is exact for AURA's role set. |
| Roles that require an accessible name | C.5 | Corrected: tree, grid and tabpanel added to R7. Table, columnheader and rowheader are marked in the role data and deliberately not enforced; the report flags them. Menu, tab and form are in R7 on other grounds, stated in C.5. |
| Roles that take their name from content | C.5 | Confirmed; gridcell added. |

Four items are AURA's own rules and are labelled so: the nesting requirement for a group that is a role parent; the name requirement for tab and form; the stricter context for rowheader; and aria-controls on a combobox, which WAI-ARIA 1.3 is to stop requiring. A secondary source was used for the role data. Where it disagreed with the web-platform-tests the disagreement is recorded, and before the specification is published outside the project the rows marked [checked: aria-query 5.3.2] should be read once against the WAI-ARIA 1.2 text itself.
