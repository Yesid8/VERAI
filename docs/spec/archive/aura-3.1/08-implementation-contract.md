> AURA 3.1 specification --- file 9 of 10. Index, reading order and cross-reference key: [README.md](README.md).

# ANNEX H: IMPLEMENTATION CONTRACT (NORMATIVE FOR PHASE 3.1)

## H.0 Kickoff protocol

Same discipline as VERAI 5.0 H.0, with the AURA specifics below.

**Read order.** README.md of this specification; this annex; Appendix A; Appendix B; Part II section 2.7; Appendix C; Parts II-VIII; Appendix E; Annex I.

**Normativity hierarchy** (when texts conflict): (1) Appendix A grammar and Appendix B signatures and elaboration table; (2) the reference runtime of 2.7; (3) Appendix C algorithms and tables; (4) Appendix D; (5) the prose of Parts II-VIII; (6) Appendix E. Appendix E is last in authority but first in testing: the examples are acceptance tests, and an example whose stated verdict disagrees with a higher-ranked text is a specification defect. A conflict is a deliverable: record it in DECISIONS.md, flag it in STATUS.md, never resolve it silently and never by editing the example to pass.

**Ambiguity protocol.** If a detail is unspecified: pick the simplest implementation consistent with the rules, log it in DECISIONS.md (date, one paragraph, alternatives considered), continue. Decisions that affect typing, reduction, a rule verdict or a table of Appendix C are mandatory entries.

**Hard rules.**

- Never weaken, delete or special-case a failing test to make CI pass.
- The audit regressions A-01..A-10 and the review regressions R-01..R-16 (H.3) may be modified only to strengthen them. A failure there stops the line.
- A surviving mutant (5.8) stops the line. So does an axe violation of a rule that corresponds to an AURA rule (C.8), and so does a DT-A2 discrepancy.
- No compiler output, test name, report or documentation string says that a WCAG success criterion is "satisfied", "met" or "conformed to" (D19).
- No panics in library crates; every error is a Diag with a code of Appendix D or an inherited E-code. ICE-A1 is the only internal error and it is never downgraded to a warning.
- A table of this document is never "completed" in code. If a table lacks a row the implementation needs, the row is added to the document first (D17) and `aurac doc-check` must pass.
- Items marked [to be verified against the source before freeze] are implementation defaults until the verification backlog (H.6) is closed; they may not be cited as claims.

**Dependency preconditions.**

| Stage | Needs from VERAI 5.0 | Earliest start |
|---|---|---|
| Stage S | verai-syntax (surface grammar, AST, pretty-printer) and verai-core (AST only) | VERAI M0 exit |
| Stage E, E-M0 and E-M1 | verai-elab, verai-types, verai-smt, verai-eval | the later of VERAI M2 exit and the S-gate |
| Stage E, E-M2 | verai-tclp | VERAI M3 exit |

AURA consumes VERAI crates as path dependencies and may not fork them; a needed change is an upstream pull request. Three upstream requests are known in advance and should be raised at S-M0 so they do not block later: (1) extension points in verai-syntax so that the added `decl`, `ty` and `expr` productions of A.2 and A.6 can be parsed by aura-syntax without copying the inherited grammar; (2) a registration interface in verai-eval for native handlers and primitives, needed by aura-ref (2.7); (3) exposure of the inferred effect row of a checked definition from verai-types, needed by DT-A3.

## H.1 Workspace additions

```
verai/                          (existing workspace)
  crates/aura-syntax            [S]  lexer, parser, surface AST, pretty-printer for Appendix A on top of
                                     verai-syntax. No semantics.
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
  crates/aura-ref               [E]  reference runtime of 2.7 as native handlers and primitives for verai-eval.
  crates/aura-tclp              [E]  UIContext serialiser over verai-tclp sessions.
  crates/aurac                       CLI: check | build | stories | tests | report | mutate | doc-check |
                                     tclp-serve, with --profile s | e.
  runtime/aura-runtime          [S]  npm package (TypeScript): instance store, tick scheduler, machines,
                                     timers with virtual clock, token issuance, guards, traps (UI-501, UI-503),
                                     test interface, soak harness.
  testsuite/aura/
    golden/                          accepted and rejected programs, at least three per diagnostic code
    examples/                        E.0..E.10 extracted from Appendix E, with their REJECTED variants
    audit/                           A-01..A-10
    review/                          R-01..R-16
    contrast/                        golden contrast set (C.1)
    mutation/                        operator definitions and expected kill table (5.8)
    axe/                             harness page and pinned configuration (C.8)
  experiments/uc1/                   PROTOCOL.md, prompts, hidden suites, harness for arms A-D (I.4)
  docs/spec/aura-3.1/                this specification; the source that `aurac doc-check` extracts from
```

### H.1.1 The S-profile and the pre-checker

Stage S has no core checker. To build anything it needs a decision procedure for "is this program well-formed enough to analyse and generate", and that is aura-precheck: name resolution; simple types (base types, records, lists, options, functions, datatypes, guarded types by name); effect rows as label sets, sufficient for the derive row, the render row and the handler row. It is explicitly **non-normative for typing**. Its verdict is superseded by elaboration plus verai-types at Stage E, and the two are tied together by DT-A5 (H.3): every program the Stage S pipeline accepts must pass the Stage E pipeline.

The **S-profile** is the subset a Stage S build accepts. It is all of Appendix A except the constructs that need the core checker, the solver or the capability model; using one of those in a Stage S build is UI-190.

| Construct | In the S-profile? | Why |
|---|---|---|
| themes, components, signals, derived signals, signal props, machines (guards, timed, composite), entry reactions, mount/unmount, style, a11y blocks, all render constructs | yes | Decided by surface analyses, aura-fsm and aura-a11y. |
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
- **Elaboration target.** aura-elab produces VERAI surface AST in the notation of B.3 and hands it to verai-elab, so ANF conversion and literal-bound expansion are reused. Binders that B.3 annotates (w for signals and machines, 1 for token types and the unmount parameter) carry explicit multiplicities, so VERAI's usage-based inference does not apply to them. Emitting core AST directly is permitted only with a DECISIONS.md entry and with DT-A3 and PT-A1 unchanged.
- **Dependency graphs (3.3).** reads(f) for module defs by least fixpoint over the def call graph; one graph per component template plus the module graph; Tarjan SCC; an SCC with more than one node or a self-edge is UI-402 with the cycle path. The graphs are stored in the build artefact for the LSP and for the runtime's topological order.
- **Machines (4.1-4.4).** BFS on the control graph; coverage by set difference; product exploration from the initial pair with the budget check before exploration (UI-607); dead pairs retained for UI-601 and UI-610. Timed progress per state: pass iff the state has an event-triggered exit, or the **minimum** of its outgoing `after` literals is at most the invariant bound (regression R-16).
- **Style and pairs (5.2, C.2).** Resolution is a single top-down pass per component, per theme and per state; pairs with a context-surface component are kept symbolic and resolved by signature inference.
- **Shapes and signatures (C.3, C.7).** Shapes are built once per component. Inference is a worklist over the component call graph: provided parts ascending from empty, required parts descending from the full domain; termination by finiteness. Declared signatures are checked against inferred ones afterwards (UI-715).
- **Contrast (C.1).** f64, comparison `ratio >= threshold - 1e-9`, DECISIONS.md entry, reported ratios rounded down to two decimals.
- **Determinism.** Stable iteration order everywhere (BTreeMap, sorted emission, no hash-order dependence, no timestamps or absolute paths in output). Snapshot tests assert bit-identical output across two runs and across the CI platforms.
- **Document mirror (D17).** `aurac doc-check` extracts from docs/spec/aura-3.1/ the grammar blocks of Appendix A, the effect and prelude blocks of B.1-B.2, the tables of B.3, B.4, C.4, C.5, C.9 and Appendix D, and the examples of Appendix E, and diffs them against the tables compiled into the crates. Any difference fails CI.

## H.3 Testing policy (delta over VERAI 5.0 H.8)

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
| A-10 | Plan arithmetic: the milestone table of I.2, mirrored in machine-readable form, has contiguous week ranges that sum to the stated stage lengths, and every Definition of Done item names a test or artefact defined in this specification. |

**Review regressions** (findings of the November 2026 review of AURA 3.0).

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
| R-09 | The Stage S feature set of aurac has neither verai-types nor verai-smt in its dependency tree. |
| R-10 | Every emitted component module begins with the client directive; no emitted file uses a server-only API. |
| R-11 | Double write: the dev build traps naming both write sites; the production build keeps the later write, emits `aura.double_write` and does not throw. |
| R-12 | A degradation clause without a policy tag is a parse error; the E.1 variants give UI-902 and UI-904. |
| R-13 | The mutation kill table is complete for every rule, and every rule has at least one mutant on the corpus. |
| R-14 | The E.8 variants give UI-102, UI-602, UI-717 and UI-405; an input without its handler is UI-103. |
| R-15 | With a deliberately wrong elaboration rule injected behind a test hook, the build fails with ICE-A1 and generates nothing. |
| R-16 | A state with exits after(100ms) and after(500ms) under invariant c <= 200ms is accepted; with only after(500ms) it is UI-605. |

## H.4 Definition of Done

Per crate, identical to VERAI 5.0 H.9: rustdoc complete, clippy clean, SPEC_MAP.md tracing public functions to sections of this specification, Diag-only errors, no panics in libraries, the tests of H.3 that apply to the crate green.

The npm package aura-runtime additionally requires: TypeScript strict; zero runtime dependencies; the virtual-clock test interface; the nightly soak harness. Its size is tracked as a benchmark with a target of 6 kB gzipped for the signal and machine core, inherited from 3.0 as a target and not as a measurement; exceeding it requires a DECISIONS.md entry, not a redesign.

The specification itself has a Definition of Done: `aurac doc-check` green (regressions A-02 and R-05), and the verification backlog of H.6 empty at S-M2.

## H.5 CLAUDE.md addendum (agent contract)

The repository CLAUDE.md is the VERAI 5.0 reference file plus the following block, added when Stage S starts.

```
## AURA 3.1 (docs/spec/aura-3.1/, start with README.md)

Stage S is active from VERAI M0 exit; Stage E from VERAI M2 exit and a green S-gate.
Normativity: Appendix A/B > reference runtime 2.7 > Appendix C > Appendix D > Parts II-VIII > Appendix E.
Appendix E examples are acceptance tests: never edit an example to make it pass.

Hard rules (in addition to the VERAI rules):
- testsuite/aura/audit/A-01..A-10 and testsuite/aura/review/R-01..R-16 may only be strengthened.
- A surviving mutant, an axe violation of a mapped rule, or a DT-A2 discrepancy is stop-the-line.
- Never write that a WCAG success criterion is satisfied, met or conformed to. Rules "support" criteria.
- Never complete a spec table in code. Add the row to the spec, then make `aurac doc-check` pass.
- Stage S crates must not depend on verai-types or verai-smt (R-09).
- A core rejection of an elaborated program is ICE-A1: fix the elaborator, never the check.

Commands:
  cargo run -p aurac -- check FILE [--profile s|e]
  cargo run -p aurac -- build FILE          # TSX + CSS + stories + tests
  cargo run -p aurac -- report FILE         # compliance report (Markdown + JSON)
  cargo run -p aurac -- mutate DIR          # mutation kill table
  cargo run -p aurac -- doc-check           # spec mirrors and link check
  npm test --workspace runtime/aura-runtime
```

## H.6 Verification backlog

Appendix C marks what was checked against a public source and what was not. The unverified items below are implementation defaults. Each must be closed before the corpus freeze at S-M2 by a doc-test that cites the source, or the dependent rule is reported as "implementation default, unverified" in every compliance report until it is.

| Item | Where | Affects |
|---|---|---|
| Linearisation constant 0.04045 against the current WCAG 2.2 text | C.1 | R1, R2, R3 (no verdict on 8-bit colours depends on it) |
| Exemption of inactive components from text contrast | C.2 | R1 reporting of disabled variants |
| Implicit roles of the element set (HTML-AAM) | C.4 | R5, R6, R7, R8, R10 |
| Required ARIA attributes per role (WAI-ARIA 1.2) | C.4 | R10 |
| Nesting requirement when group is the role parent | C.5 | R5 |
| Required owned elements for menubar, tablist, radiogroup, tree, table, grid, rowgroup, row, and group under menu | C.5 | R6 |
| Presentational-children roles | C.5 | R9 |
| Roles to which AURA extends the accessible-name requirement | C.5 | R7 (stricter than the mapped axe rules by design) |
| Roles that take their name from content | C.5 | R7 |
