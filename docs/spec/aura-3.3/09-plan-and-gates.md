> AURA 3.3 specification --- file 10 of 10. Index, reading order and cross-reference key: [README.md](README.md).

# ANNEX I: STAGES, GATES AND THE EXPERIMENT (NORMATIVE)

## I.1 Principles, and what AURA needs from VERAI

AURA is built by volunteers in an open-source project, alongside VERAI. The plan is a sequence of milestones, not a calendar (D33).

1. **The order is normative; dates are not.** A milestone starts when the ones it depends on are finished. Nothing in this document says how long a milestone takes.
2. **Exit criteria are tests.** A milestone is finished when the tests listed for it pass on the main branch. No exit criterion contains a date, a week count or a performance threshold (regression R-23).
3. **Two stages.** Stage S (standalone) builds everything that does not need a type checker and ends in a toolchain usable by itself. Stage E (elaborated) puts that toolchain on the VERAI core and ends in the measurement.
4. **The specification leads.** A change to the language is a change to this document first (I.6).

3.1 planned 14 and 16 weeks with two implementation streams. That plan is withdrawn, like the 26 weeks of VERAI 5.0 and for the same reason.

| AURA work | Needs from VERAI 5.1 | Why |
|---|---|---|
| Stage P, the syntax pilot | nothing | It reads the two specifications. |
| Stage S | stage 0 (Read) | aura-syntax extends the VERAI parser. |
| E-M0, E-M1 | stage 3 (Prove), hence stages 1 and 2 | Elaboration targets the checker and the solver layer; aura-ref runs on the interpreter. |
| E-M2 | stage 4 (Converse) | TCLP-UI is the VERAI protocol with a UIContext. |

AURA does not depend on VERAI's stage 5. If VERAI's own measurement does not support the typed-holes protocol (VERAI 5.1 I.7), E-M0 and E-M1 are unaffected, and the owners decide whether E-M2 runs.

The milestones of AURA 3.0, to which the epics of AURA 2.1 Appendix L were mapped, translate as follows; an epic follows its milestone, and one whose milestone splits is split along the same line with a DECISIONS.md entry.

| 3.0 milestone | In 3.3 |
|---|---|
| A-M0 surface | S-M0 |
| A-M1 reactivity and FSM | S-M1 |
| A-M2 accessibility, degradation, telemetry | S-M2 (style and accessibility); E-M1 (degradation, telemetry) |
| A-M3 codegen | S-M3 (client modules, CSS, stories, tests); E-M1 (host wrappers) |
| A-M4 TCLP-UI and UC-1 | E-M2 |
| A-M5 hardening and pilot package | E-M3 |

## I.2 Milestones

Test and regression identifiers are those of H.3.

### Stage P --- syntax pilot (D30)

It is done. The report is D-014 in DECISIONS.md, what it changed is in D-015 and D-016, and the components are in `pilot/`.

*Procedure.* Write at least ten component prompts for the pilot; they are not taken from the UC-1 suite and are never added to it. Give a model the README, Appendix A and Appendix E of this specification as reference and ask for each component. Run every output through `tools/grammar_check.py`. Classify the failures by the construct involved. For each class that recurs, do one of three things and record which: change the grammar (a specification change, I.6); change the reference text or an example; or leave it, with the reason.

*Exit.* The report is an entry in DECISIONS.md (regression R-19). The pilot is not a measurement: it has no threshold and proves nothing about yield. It exists so that the cheapest lesson about the syntax is learned before a parser is written, not at the last milestone.

### Attack rounds (D45)

A round needs no compiler, and the first may run now. A few agents, or people, receive Appendices A to D and must write a component that every rule accepts and that a person with a keyboard, a screen reader or a slow connection cannot use. Every success is an entry of E.12, and one that a cheap rule could catch becomes a finding. The rounds are recorded in DECISIONS.md. One more is held with the tool at the end of S-M2, and rounds are repeated until one finds nothing new. At least one participant of the last round uses a screen reader in daily life, or the report says that nobody did: a review by models of one family has the blind spots of that family.

### Stage S (standalone; needs VERAI stage 0)

- **S-M0: surface.** aura-syntax for all of Appendix A, through the extension points of verai-syntax; aura-theme; aura-precheck. *Exit:* parse, print, parse is a fixpoint on at least 60 programs that include E.0..E.11; aura-syntax and `tools/grammar_check.py` agree on that corpus; `aurac doc-check` green for Appendix A and Appendix D; regressions A-01, A-02, A-10, R-17, R-19, R-23, R-24, R-34 and the grammar parts of R-05 and R-12 green; `skills/aura/SKILL.md` written: the loop of check and repair, what a model must not do to pass (remove a state, weaken a prop, add an escape), the habits of React that fail, the forms that are accepted with another meaning (`_`, a dropped event, a clamp), and what to copy for each task; every program in it parses and every code it names exists.
- **S-M1: reactivity, machines, runtime.** aura-elab surface analyses (second-class and position checks, rows, dependency graphs); aura-fsm complete (guards, coverage, product with budget, timed progress); aura-runtime with tick scheduler, machines, timers on a virtual clock, traps and test interface. *Exit:* A-04, A-05, A-08, R-03, R-06, R-11, R-16, R-32, R-33 and the parts of R-37 that concern aura-runtime green; PT-A3 green on aura-runtime; the soak harness running nightly.
- **S-M2: style and accessibility.** aura-a11y complete (5.2-5.8 and Appendix C), breakpoint variants included; the compliance report; the mutation engine; the doc-tests of the verification record. A corpus of at least 200 S-profile programs, frozen for the S-gate. *Exit:* A-06, A-07, R-01, R-02, R-07, R-13, R-21, R-25, R-28 to R-31, R-39 and the analysis parts of R-18, R-27, R-38 and R-41 green; DT-A4 and PT-A6 green; an attack round with the tool that finds nothing new; golden contrast set green.
- **S-M3: generation.** aura-codegen for client modules, CSS with media queries, stories and Playwright suites; determinism snapshots; the axe harness. *Exit:* E.2, E.4, E.5, E.8, E.10 and E.11 build and their generated suites pass (PT-A2); A-09 green on the S-profile variant of E.3; R-09, R-10, R-14, R-20, R-26, R-27, R-38, R-41 and the rest of R-18 green; PT-A5 green; the axe differential at zero on the frozen corpus in every theme and breakpoint regime.

From S-M3 onwards, in parallel: writing the UC-1 prompt suite and its hidden behavioural suites (I.4). It is the long pole of the experiment and needs nothing from Stage E.

### Stage E (elaborated; needs VERAI stage 3 and a green S-gate)

- **E-M0: elaboration.** Table B.3 complete in aura-elab; the core re-check; the prelude extension of B.1 and B.2; the token operations and the lifecycle wrapping; the aura-ref skeleton on VERAI's Host trait. *Exit:* PT-A1 running; DT-A3 and DT-A5 green on the whole Stage S corpus; R-15, R-22, R-34 and R-35 green; E.6 gives its stated verdicts.
- **E-M1: refinements and boundaries.** phi-0 props; guarded types and guard insertion; both degradation forms; telemetry with Cap[Consent]; export wrappers and declaration files; extern components. *Exit:* E.1..E.11 all build with their stated verdicts; A-09 green on E.3; PT-A4 green; R-05, R-12, R-36 and R-40 green; the UC-1 prompts, hidden suites and PROTOCOL.md frozen and hash-pinned **before any generation runs**.
- **E-M2: conformance, TCLP-UI, UC-1** (needs VERAI stage 4). aura-ref complete; DT-A2; aura-tclp and DT-A1; the UC-1 harness for arms A-D; the pre-registered run. *Exit:* DT-A2 green on the golden corpus; PT-A3 green on aura-ref; A-03, R-04, R-08, R-37 and R-42 green; the measurement written up, whatever it says.
- **E-M3: hardening and release.** Diagnostics pass; an editor integration limited to hover (types, refinements, a11y signatures) and diagnostics; documentation; the auditor-facing compliance report; a release package with one worked example application. *Exit:* every A- and R-regression green; a 48-hour soak clean; a third party reproduces the UC-1 numbers from the lockfile.

### Always open

Golden tests for any diagnostic code; the regression tests, which can be written against this specification before the code they test exists; mutation operators; documentation; the mechanisation of Theorems 2.4, 3.3 and 4.4 and of Lemma 5.2 (track T2, parallel and non-blocking, as in 3.1).

## I.3 The S-gate

Stage E does not start on a red S-gate. Conditions, all of them tests or artefacts: (i) the axe differential at zero violations over the frozen corpus, in every theme and breakpoint regime; (ii) the mutation kill table complete, with at least one mutant per rule; (iii) E.2, E.4, E.5, E.8, E.10 and E.11 build and their generated suites pass; (iv) a tagged public release of the Stage S toolchain, with a written walkthrough of E.2 and E.4 from source to passing tests.

What exists after a green S-gate is worth having without the rest: a checker for the S-profile, the compliance report, and the React, CSS, Storybook and Playwright generators. It takes AURA source. It is not a linter for existing React code; that would be a different product and is not in this plan.

## I.4 Pre-registered UC-1 experiment

**Population.** The 40-prompt UI suite of AURA 2.1 Part XXIV, extended to 60 prompts. Each prompt has a **hidden behavioural suite**: Playwright tests written from the prompt text alone, locating elements by accessible role and name so that the same suite runs against the output of any arm. The suites are written and reviewed before any generation, are never shown to a model, and are frozen and hash-pinned together with the prompts at E-M1. No prompt of the Stage P pilot is in the suite.

**Arms.** Same prompts, same two models with pinned identifiers, same attempt budget of six.

| Arm | Language | Feedback between attempts |
|---|---|---|
| A | AURA | none (one attempt) |
| B | AURA | raw diagnostics of `aurac check` |
| C | AURA | TCLP-UI (VERAI 5.1 protocol, alternatives off) |
| D | React and TypeScript | raw output of tsc (strict), eslint-plugin-jsx-a11y (pinned version, recommended configuration) and axe on the rendered component |

Every arm receives an in-context reference of the same token budget: the AURA language reference for arms A-C, an equivalent reference to the harness conventions for arm D. For AURA it is `skills/aura/SKILL.md` as it stands at the freeze.

**Primary metric.** A prompt is a success for an arm iff its final component (a) is accepted by the arm's own toolchain, (b) is axe-clean under the configuration of C.8, and (c) passes the hidden behavioural suite. The metric is defined without reference to AURA so that arm D is measured by the same rule.

**Secondary metrics.** Axe violations per accepted component before axe feedback is applied; the outcome of the focus and keyboard scenarios of the hidden suite (the counterpart of R3 and R11 for arm D); attempts and tokens to first success; distinct-error progress ratio.

**Thresholds.** The superiority margin for C over B and the non-inferiority margin for C against D are fixed in `experiments/uc1/PROTOCOL.md` at the freeze. This specification owns no constants; the 55% and 65% of AURA 2.1 stay retracted.

**Analysis.** Paired per prompt; bootstrap confidence intervals of the paired differences; superiority test for C against B; non-inferiority test for C against D; both models must clear. All four arms are reported whatever the result.

**Threats to validity, stated in advance.** (1) Novelty: the models have seen React during training and have not seen AURA. The reference budget equalises documentation, not experience; the confound is reported, not removed, and it is the reason the comparison with arm D is non-inferiority rather than superiority. (2) Authorship: the prompts and hidden suites are written by the project; writing the suites from the prompt text, freezing them before generation and requiring third-party reproduction limit the bias without eliminating it. (3) Oracle coverage: axe covers part of R1..R12, so "axe-clean" is weaker for arm D than "accepted" is for arms A-C; the secondary metrics are there to show the difference. (4) Cost: equal attempt budgets are not equal token budgets; tokens are reported per arm.

## I.5 What the project will say, fixed in advance

Volunteers decide for themselves whether to keep building. What the result of UC-1 decides is what the project's own description may claim, and it is decided here so that it cannot be decided afterwards. In every row the technical conditions also hold: the axe differential at zero, the mutation kill table complete, DT-A2 green.

| Result | What may be claimed | What follows |
|---|---|---|
| C superior to B and non-inferior to D, both models | Generating AURA through the checker yields accessible, behaviourally correct components at least as reliably as generating React with today's tools, with the rules decided rather than sampled. | The post-gate cycle may open: telemetry migrations, the server/client study (AOP-6), viewport-dependent tokens (AOP-5), concurrent rendering (AOP-11). |
| C superior to B, inferior to D | The checker in the loop helps, and the new language costs more in generation than it returns. | AURA is described as a language for people to write, with no generation claim; or the rule set and generators are offered for hand-written AURA only. |
| C not superior to B | Typed-holes generation did not help for interfaces on this prompt set. | TCLP-UI is dropped from the description. The Stage S toolchain stands as it is. |

The report states which row applies, in its first paragraph.

## I.6 Governance

The rules of VERAI 5.1 I.4 apply to this specification, with `aurac doc-check` in place of `veraic doc-check`: a change to syntax, a rule, a table or a verdict is a change to `docs/spec/aura-3.3/` first, with a DECISIONS.md entry and the tests it changes; a change that keeps every verdict of Appendix E is made in place, and one that repairs a false claim or a rule that cannot be implemented is a revision with its own number, as 3.3 is; new features wait for the post-gate cycle; a counterexample to a claim of 1.2 --- a surviving mutant, an axe violation of a mapped rule, a DT-A2 discrepancy --- is fixed in the specification before feature work continues. A row of Appendix C changes only together with the record of what it was checked against (H.6).

Decisions reserved to the project owners, recorded in DECISIONS.md before the first public release: the licence; who may merge to the specification; and the two models and the baseline tool versions of UC-1.

## I.7 Reporting

STATUS.md is updated whenever an exit criterion changes state, as in VERAI 5.1: current milestone, criteria green and red, DECISIONS.md delta, test counts (golden, property, differential, audit regressions, review regressions, mutants killed and surviving), open specification defects, benchmark figures. Benchmarks are tracked, never gated.

# FINAL NOTE

AURA 3.0 was right about the architecture: a UI layer elaborated into a core that survived its own audit, accessibility decided by evaluation, a scheduler promise kept apart from a theorem, a model whose suggestions are re-checked. AURA 3.1 supplied the four objects 3.0 reasoned about without defining, and put every table in the document. AURA 3.2 moved to a foundation whose own central guarantee had since been repaired, let layout answer to the viewport without letting anything a rule depends on do so, and stopped pretending to know how long volunteers take.

AURA 3.3 is the first revision that came from running things. The style rules were painted in a browser, and the browser did not paint what the analysis had resolved. The elaboration table was given to VERAI's checker, which now exists, and eight of its forms did not type-check. Claim U3 was attacked with a function hidden in a signal, and fell. None of these had been seen by reading, and three earlier reviews had read. The lesson of 3.2 was that a small program finds in the grammar what a reader does not; the lesson of 3.3 is that this holds for every table in the document, and that each of them should have something that runs against it as soon as something can.

The other half of the revision came from looking at a neighbour. Rattle, a systems language published in December 2026 whose programs are proved correct down to the machine code, keeps in its own documentation a list of the ways in which a proved contract can say less than it seems to. AURA had no such list, and several of its own examples belonged on it. They are repaired, and the list is E.12.

The goal is unchanged and is stated in 1.6: interfaces whose accessibility rules, states and tests are decided by a compiler, from one source, with a report that says exactly what was decided and under which assumptions. Stage S gets there for people who write the source. Stage E asks whether a model can.
