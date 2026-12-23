# AURA 3.3

**A Verified UI Language on the VERAI 5.1 Core**
Implementation-Ready Specification --- Revision of AURA 3.2
Version 3.3 --- December 2026

This directory is the specification. It supersedes `aura-3.2/`, `aura-3.1/` and `AURA_3_0_SPEC.md`, which are in `../archive/`. It is split into ten files so that a contributor, human or AI agent, can load the part a task needs; together they are one document, and `aurac doc-check` treats them as one. It is read together with `../verai-5.1/`, the specification of the core it elaborates into.

*Design principle, unchanged since 3.0: the product layer survives; the formal layer stands on a foundation that survived its own audit. Every artefact this document cites is in this document.*

## The goal, in three sentences

AURA is a language for user interfaces in which a named set of accessibility rules, the reachability and rendering of every interface state, and the discipline of once-only resources are decided by the compiler before the program runs. From one source it emits React components, CSS, Storybook stories and Playwright tests, with a report that says which rules were decided and under which assumptions. The project is finished with this phase when a model has been asked to write AURA through the checker and the result has been measured against the same model writing React with today's tools.

## Status of this text

- **Nothing here is implemented, and some of it has been tried.** No compiler for AURA exists, and no verdict of Appendix E was produced by a tool. What has been run: (1) the grammar, by a recogniser written from Appendix A (`tools/grammar_check.py`), on every example and on the ten components that a model wrote in the pilot of Stage P (`pilot/`); (2) the prelude and hand-written elaborations of four examples, by VERAI's own checker (`tools/elaboration/`); (3) the style rules, as pages written by hand from Part VIII, in Chrome 153 with axe-core 4.14.1 (H.6). The last two are new in 3.3 and found most of what it repairs.
- **The accessibility tables say what they were checked against** (Appendix C, Annex H.6): W3C text and MDN for some points, the web-platform-tests for contextual roles, a browser for what is painted and named, and the role data of the packages aria-query 5.3.2 and axe-core 4.14.1 for the rest. AURA's own rules are labelled so.
- **Theorems are [PROVED] by construction, [SKETCH] or [TESTED]**, each with a named executable form. None is mechanised.
- **Development is staged and has no dates** (Annex I). The order of milestones is normative.

## Files

| File | Contains | Sections | Load it when |
|---|---|---|---|
| `00-decisions-and-claims.md` | The revisions 3.0 to 3.3; findings R-01..R-42; decisions D1..D47; claims U1..U7; trusted computing base; non-claims; product thesis; threat model (1.7) | Part 0 (0.x), Part I (1.x) | First, always. Any question of scope or "is this claimed?" |
| `01-ui-layer.md` | Effect labels, components, resource tokens, the core re-check, host boundary, render constructs, reference runtime | Part II (2.x) | Working on aura-elab, aura-runtime, aura-ref, codegen |
| `02-reactivity-and-machines.md` | Second-class signals, dependency graph, UI-501 policy; machines, guards, parallel product, timed machines, Resource | Part III (3.x), Part IV (4.x) | Working on aura-elab analyses, aura-fsm, the scheduler |
| `03-accessibility.md` | Assumptions A-1..A-8, style model with state and breakpoint variants, shapes, a11y signatures, rule set R1..R12, compliance report, mutation corpus | Part V (5.x) | Working on aura-a11y, the report, the style system |
| `04-degradation-tclp-codegen-limits.md` | Degradation and telemetry; TCLP-UI and UIContext; code generation, concurrency, conformance; limitations and open problems | Parts VI-IX (6.x, Part VII, Part VIII, Part IX) | Working on boundaries, aura-tclp, aura-codegen |
| `05-grammar-and-elaboration.md` | Complete surface grammar over VERAI 5.1; the prelude extension (effects, types, primitives); elaboration table; guarded types | Appendix A (A.x), Appendix B (B.x) | Writing the parser or the elaborator; checking any syntax |
| `06-a11y-tables-and-diagnostics.md` | Contrast, pair enumeration, shape translation, element/role/attribute sets, role tables with their verification status, rule algorithms, signature inference, axe configuration, rule table; all diagnostic codes | Appendix C (C.x), Appendix D | Implementing a rule; emitting or testing a diagnostic |
| `07-examples.md` | Shared themes; eleven complete programs with accepted and rejected verdicts; the register of programs that are accepted and wrong | Appendix E (E.0..E.12) | Writing golden tests; learning the language |
| `08-implementation-contract.md` | Kickoff protocol, what is needed from VERAI, crate map, S-profile, algorithm pointers, tests, regressions A-01..A-10 and R-01..R-42, Definition of Done, CLAUDE.md addendum, verification record | Annex H (H.x) | Before writing any code; when a test fails |
| `09-plan-and-gates.md` | Stage P pilot, Stages S and E with exit criteria, the S-gate, the UC-1 experiment, what may be claimed, governance; final note | Annex I (I.x) | Planning; deciding what is in scope now |
| `tools/` | `grammar_check.py`, the recogniser for Appendix A; `verai_parse.py`, the recogniser for VERAI's Appendix A that it builds on; `elaboration/`, Appendix B as programs for `veraic check` | | Checking a new example; the oracle for aura-syntax |

## How to read cross-references

References are by section number. The prefix gives the file: `0.x`, `1.x` in file 00; `2.x` in 01; `3.x`, `4.x` in 02; `5.x` in 03; `6.x` and Parts VII-IX in 04; `A.x`, `B.x` in 05; `C.x` and Appendix D in 06; `E.x` in 07; `H.x` in 08; `I.x` in 09. Diagnostic codes `UI-nnn` and `ICE-A1` are in Appendix D; codes `E-nnn` are VERAI's (VERAI 5.1 F.5). Decisions D1..D47 and findings R-01..R-42 are in Part 0. Entries of the register are `H-nn` (E.12). Tests (`PT-An`, `DT-An`) and regressions (`A-nn`, `R-nn`) are in H.3. A reference written "VERAI 5.1 X" points into `../verai-5.1/`.

## Normativity (summary; full text in H.0)

Appendix A and Appendix B > the reference runtime of 2.7 > Appendix C > Appendix D > prose of Parts II-VIII > Appendix E. The examples are last in authority and first in testing: an example that disagrees with a rule is a specification defect to record, never something to edit until it passes.

## What changed from 3.2

Part 0, section 0.5, has the findings and the decisions. In short:

1. **What is checked is what is painted.** Combinations of states, a reset of the browser's own styles, ink written on each text, field text, marks and progress bars (D34).
2. **Names and labels.** White space and hidden text are not names; a label names one node; a content model and tables of attributes and roles per element (D35, D36).
3. **Composition.** Signatures say which composite a group is in and check what goes into a slot (D37).
4. **Reactivity.** Claim U3 was false and is repaired by a wider UI-407 (D38).
5. **Elaboration.** The prelude separates what source may name; table B.3 is checked by VERAI's checker; a core rejection has an owner (D39, D40, D41).
6. **Runtime.** Requests are cancelled with their state or component; initial timers, nested lists, bubbling events and focus are specified (D42).
7. **Keyboard and focus.** Every composite is reachable, `Dom.focusItem` and `Dom.restoreFocus` exist, and warnings point at controls that do nothing (D43, D44).
8. **What a verdict does not say.** A threat model with a reading list, the register E.12, permission for escapes, a report that begins with what the program owes (D45).
9. **Evidence for each build,** and diagnostics that list what would pass (D46, D47).

**For a program written for 3.2:** `<progress>` becomes a `div` with role progressbar and `fill`; a checkbox, a radio and every field need an `ink`; a prop used in an ARIA attribute cannot be `fail_open`; an extern part needs an entry in `aura.json`; a `ul` contains only its items. The ten components of the pilot still parse.
