> AURA 3.1 specification --- file 10 of 10. Index, reading order and cross-reference key: [README.md](README.md).

# ANNEX I: MILESTONE PLAN AND GATES (NORMATIVE FOR PHASE 3.1)

## I.1 Shape, and the decision it rests on

Two stages and two tracks. **Stage S** (standalone, 14 weeks) builds everything that does not need the core checker and ends in a toolchain that is usable by itself. **Stage E** (elaborated, 16 weeks) puts that toolchain on the VERAI 5.0 core and ends in the measurement and the gate. Track T1 is implementation (S-M0..S-M3, E-M0..E-M3). Track T2 is mechanisation --- the Theorem 2.4 bridge, acyclicity (3.3), timed progress (4.4), signature exactness (Lemma 5.2) --- parallel, non-blocking, defect-reporting.

**Decision D-001 (amends D-000).** The repository decision log said that AURA must not be implemented until VERAI M2 exit. AURA 3.0 inherited that as a blanket precondition and finding R-09 showed its cost: four of the seven crates do not use the checker. On 23 November 2026 the owner confirmed that the rule may change, the project being in planning with nothing implemented. The amended rule, to be the entry D-001 of DECISIONS.md: *Stage S of AURA 3.1 may start at VERAI M0 exit; Stage E starts at the later of VERAI M2 exit and a green S-gate; docs/spec/aura-3.1/ supersedes AURA_3_0_SPEC.md.* The VERAI M0 kickoff instruction "do not touch anything of AURA" stays true as written, because Stage S starts after M0.

**What Stage S depends on.** verai-syntax and the verai-core AST, which are the M0 deliverables of VERAI 5.0. Nothing else. Regression R-09 keeps it that way.

**Calendar.** The figures below are plan arithmetic on the week numbers of VERAI 5.0 Annex I; they are not estimates validated by anything.

| | AURA 3.0 plan | AURA 3.1, two implementation streams | AURA 3.1, one stream |
|---|---|---|---|
| AURA work starts | VERAI week 18 | VERAI week 5 | VERAI week 18 |
| First usable artefact | week 45 (the gate) | week 18 (S-gate) | week 31 (S-gate) |
| Final gate | week 45 | week 34 | week 47 |

The two-stream column assumes a second implementation stream is available while VERAI M1 and M2 run. If it is not, Stage S simply runs after VERAI M2 and before Stage E: the final gate moves two weeks later than under 3.0, and the standalone toolchain still arrives sixteen weeks before the gate instead of at it. Either way the order of work is the same and nothing in Annex H changes.

**Dependency on the VERAI gate.** VERAI 5.0 conditions its own continuation on its C-1 measurement at M3 (week 22). Stage S does not depend on that outcome. Stage E milestones E-M0 and E-M1 need only M2 artefacts, which exist whatever C-1 says. E-M2 needs verai-tclp. If VERAI stops after a failed C-1, Stage E continues through E-M1 on the frozen M2 artefacts and the owner decides whether E-M2 (TCLP-UI and UC-1) runs at all.

**Epics.** The AURA 2.1 Appendix L epics keep the mapping 3.0 gave them, translated milestone by milestone:

| 3.0 milestone | Becomes in 3.1 |
|---|---|
| A-M0 surface | S-M0 |
| A-M1 reactivity and FSM | S-M1 |
| A-M2 accessibility, degradation, telemetry | S-M2 (style and accessibility); E-M1 (degradation, telemetry) |
| A-M3 codegen | S-M3 (client modules, CSS, stories, tests); E-M1 (host wrappers) |
| A-M4 TCLP-UI and UC-1 | E-M2 |
| A-M5 hardening and pilot package | E-M3 |

An epic that 3.0 mapped to a milestone which now splits is split along the same line, and the split is recorded in DECISIONS.md. Work with no 3.0 counterpart (style model, shapes and signatures, mutation engine, aura-precheck, aura-ref, guards and products in aura-fsm) is new and is listed in the milestones below.

## I.2 Milestones

### Stage S (weeks counted from VERAI M0 exit)

- **S-M0 (wk 1-3): surface.** aura-syntax for all of Appendix A; aura-theme; aura-precheck; the three upstream requests of H.0 raised. DoD: parse-print-parse fixpoint on 60 programs; E.0..E.10 parse; `aurac doc-check` green for Appendix A and Appendix D; regressions A-01, A-02, A-10 and the grammar parts of R-05 and R-12 green.
- **S-M1 (wk 4-7): reactivity, machines, runtime.** aura-elab surface analyses (second-class and position checks, rows, dependency graphs); aura-fsm complete (guards, coverage, product with budget, timed progress); aura-runtime with tick scheduler, machines, timers on a virtual clock, traps and test interface. DoD: A-04, A-05, A-08, R-03, R-06, R-11, R-16 green; PT-A3 green on aura-runtime; soak harness running nightly.
- **S-M2 (wk 8-11): style and accessibility.** aura-a11y complete (5.2-5.8 and Appendix C); compliance report; mutation engine. Verification backlog H.6 closed. Corpus of at least 200 S-profile programs, frozen for the S-gate. DoD: A-06, A-07, R-01, R-02, R-07, R-13 green; DT-A4 green; golden contrast set green.
- **S-M3 (wk 12-14): generation.** aura-codegen for client modules, CSS, stories and Playwright suites; determinism snapshots; axe harness. DoD: E.2, E.4, E.5, E.8 and E.10 build and their generated suites pass (PT-A2); A-09 green on the S-profile variant of E.3; R-09, R-10, R-14 green; axe differential at zero on the frozen corpus in every theme.

In parallel from S-M3: authoring of the UC-1 prompt suite and its hidden behavioural suites (I.4). This is the long pole of the experiment and it does not need Stage E.

### Stage E (weeks counted from the later of VERAI M2 exit and a green S-gate)

- **E-M0 (wk 1-4): elaboration.** Table B.3 complete in aura-elab; translation validation; affine-only token binders and the token operations; aura-ref skeleton on the verai-eval registration interface. DoD: PT-A1 running; DT-A3 and DT-A5 green on the whole Stage S corpus; R-15 green; E.6 gives its stated verdicts.
- **E-M1 (wk 5-8): refinements and boundaries.** phi-0 props; guarded types and guard insertion; both degradation forms; telemetry with Cap[Consent]; export wrappers and declaration files; extern components. DoD: E.1..E.10 all build with their stated verdicts; A-09 green on E.3; PT-A4 green; R-05 and R-12 green; UC-1 prompts, hidden suites and PROTOCOL.md frozen and hash-pinned **before any generation runs**.
- **E-M2 (wk 9-12): conformance, TCLP-UI, UC-1.** aura-ref complete; DT-A2; aura-tclp and DT-A1; the UC-1 harness for arms A-D; the pre-registered run. DoD: DT-A2 green on the golden corpus; PT-A3 green on aura-ref; A-03, R-04, R-08 green; the measurement written up, whatever it says.
- **E-M3 (wk 13-16): hardening and pilot package.** Diagnostics pass; LSP-lite (hover types, refinements and a11y signatures; diagnostics); documentation; the auditor-facing compliance report; the pilot-readiness package for one design partner. DoD: every A- and R-regression green; 48-hour soak clean; a third party reproduces the UC-1 numbers from the lockfile.

## I.3 Gates

**S-gate (end of S-M3). Fixed now.** Stage E does not start on a red S-gate. Conditions: (i) axe differential at zero violations over the frozen corpus in every theme; (ii) the mutation kill table complete, with at least one mutant per rule; (iii) E.2, E.4, E.5, E.8 and E.10 build and their generated suites pass; (iv) a demonstration to at least one prospective design partner has been held and written up. Condition (iv) asks that the demonstration happen and be recorded, not that the partner like it; what they say goes into the write-up and into DECISIONS.md.

What exists after a green S-gate is a toolchain worth having without the rest: a checker for the S-profile, the compliance report, and the React, CSS, Storybook and Playwright generators. It takes AURA source. It is not a linter for existing React code; that would be a different product and is not in this plan.

**Final gate (end of E-M3). Fixed now.** AURA earns a 3.2 cycle (pilots, telemetry migrations, the server/client study of AOP-6, second-target studies) iff: (i) UC-1 shows arm C superior to arm B by the pre-registered margin **and** non-inferior to arm D on the primary metric, for both models; (ii) the axe differential holds at zero, the mutation kill table is complete and DT-A2 is green, over the frozen corpus; (iii) at least one regulated-vertical design partner signs an evaluation letter of intent on the pilot package.

If the gate is not met, the honest options are these. If (ii) and (iii) hold and (i) fails only on non-inferiority to arm D, the language costs more in generation yield than its checks give back: AURA can be positioned for human-authored interfaces in regulated verticals with no LLM claim, or stopped. If (i) fails on superiority to arm B, TCLP-UI is dropped and the rest is judged without it. If (ii) fails, nothing ships until it holds. In every case the Stage S toolchain survives as a standalone tool. No multi-year roadmap exists in this document.

## I.4 Pre-registered UC-1 experiment

**Population.** The 40-prompt UI suite of AURA 2.1 Part XXIV, extended to 60 prompts. Each prompt has a **hidden behavioural suite**: Playwright tests written from the prompt text alone, locating elements by accessible role and name so that the same suite runs against the output of any arm. The suites are written and reviewed before any generation, are never shown to a model, and are frozen and hash-pinned together with the prompts at E-M1.

**Arms.** Same prompts, same two frontier models with pinned versions, same attempt budget of six.

| Arm | Language | Feedback between attempts |
|---|---|---|
| A | AURA | none (one attempt) |
| B | AURA | raw diagnostics of `aurac check` |
| C | AURA | TCLP-UI, baseline mode |
| D | React and TypeScript | raw output of tsc (strict), eslint-plugin-jsx-a11y (pinned version, recommended configuration) and axe on the rendered component |

Every arm receives an in-context reference of the same token budget: the AURA language reference for arms A-C, an equivalent reference to the harness conventions for arm D.

**Primary metric.** A prompt is a success for an arm iff its final component (a) is accepted by the arm's own toolchain, (b) is axe-clean under the configuration of C.8, and (c) passes the hidden behavioural suite. The metric is defined without reference to AURA so that arm D is measured by the same rule.

**Secondary metrics.** Axe violations per accepted component before axe feedback is applied; the outcome of the focus and keyboard scenarios of the hidden suite (the counterpart of R3 and R11 for arm D); attempts and tokens to first success; distinct-error progress ratio.

**Thresholds.** The superiority margin for C over B and the non-inferiority margin for C against D are fixed in experiments/uc1/PROTOCOL.md at the freeze. This specification owns no constants; the 55% and 65% of AURA 2.1 stay retracted.

**Analysis.** Paired per prompt; bootstrap confidence intervals; superiority test for C against B; non-inferiority test for C against D; both models must clear. All four arms are reported whatever the result.

**Threats to validity, stated in advance.** (1) Novelty: the models have seen React during training and have not seen AURA. The reference budget equalises documentation, not experience; the confound is reported, not removed, and it is the reason the comparison with arm D is non-inferiority rather than superiority. (2) Authorship: the prompts and hidden suites are written by the team that built AURA; writing the suites from the prompt text, freezing them before generation and requiring third-party reproduction limit the bias without eliminating it. (3) Oracle coverage: axe covers part of R1..R12, so "axe-clean" is weaker for arm D than "accepted" is for arms A-C; the secondary metrics are there to show the difference. (4) Cost: equal attempt budgets are not equal token budgets; tokens are reported per arm.

## I.5 Reporting

Weekly STATUS.md commit, as in VERAI 5.0 I.5: milestone burn-down, DECISIONS.md delta, test counts (golden, property, differential, audit regressions, review regressions, mutants killed and surviving), open specification defects, and the state of the verification backlog until it is empty.

# FINAL NOTE

AURA 3.0 was right about the architecture: a UI layer elaborated into a core that survived its own audit, accessibility decided by evaluation instead of by exotic solver theories, a scheduler promise kept apart from a theorem, an LLM whose suggestions are re-checked instead of trusted. AURA 3.1 changes none of that. It supplies the four objects that 3.0 reasoned about without defining --- a style model, a shape with its context, a signal that is not a value, and a stated relation between the term the theorems are about and the code that ships --- writes out every table 3.0 pointed at, restates the accessibility claim at the level where it can be true, and puts the parts with independent value first in the plan.

The costs are real and are listed in Part IX: a closed style model, second-class signals, product-only composition and rule-level claims are all smaller than what 3.0 appeared to offer. They are the size of what can be checked. The phase now has two exits instead of one: after Stage S there is a toolchain that stands without the rest, and after Stage E there is a measurement against the baseline that matters. If UC-1 fails, the checker and the generators remain tools worth having; if it passes, AURA has earned the right to grow.
