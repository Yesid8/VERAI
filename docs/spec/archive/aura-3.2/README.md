# AURA 3.2

**A Verified UI Language on the VERAI 5.1 Core**
Implementation-Ready Specification --- Revision of AURA 3.1
Version 3.2 --- November 2026

This directory is the specification. It supersedes `aura-3.1/` and `AURA_3_0_SPEC.md`. It is split into ten files so that a contributor, human or AI agent, can load the part a task needs; together they are one document, and `aurac doc-check` treats them as one. It is read together with `../verai-5.1/`, the specification of the core it elaborates into.

*Design principle, unchanged since 3.0: the product layer survives; the formal layer stands on a foundation that survived its own audit. Every artefact this document cites is in this document.*

## The goal, in three sentences

AURA is a language for user interfaces in which a named set of accessibility rules, the reachability and rendering of every interface state, and the discipline of once-only resources are decided by the compiler before the program runs. From one source it emits React components, CSS, Storybook stories and Playwright tests, with a report that says which rules were decided and under which assumptions. The project is finished with this phase when a model has been asked to write AURA through the checker and the result has been measured against the same model writing React with today's tools.

## Status of this text

- **Almost nothing here has been executed.** No implementation of AURA exists. Its syntax was checked by machine in two ways. First, a recogniser written from Appendix A (`tools/grammar_check.py`, which uses `tools/verai_parse.py` for the inherited grammar) parses the eleven example programs and the prelude extension of Appendix B. That check found two grammar defects, now fixed (finding R-24). Second, a model wrote ten components from this text in the pilot of Stage P (`pilot/` in the repository), which led to more corrections of the grammar and the reference text (D-014 to D-016 in DECISIONS.md). No verdict of Appendix E was produced by a tool.
- **The accessibility tables say what they were checked against** (Appendix C, Annex H.6): W3C text for two points, the web-platform-tests for contextual roles, and the role data of the aria-query package, version 5.3.2, for the rest. Three rows are AURA's own rules and are labelled so.
- **Theorems are [PROVED] by construction, [SKETCH] or [TESTED]**, each with a named executable form. None is mechanised.
- **Development is staged and has no dates** (Annex I). The order of milestones is normative.

## Files

| File | Contains | Sections | Load it when |
|---|---|---|---|
| `00-decisions-and-claims.md` | The revisions 3.0, 3.1, 3.2; findings R-01..R-24; decisions D1..D33; claims U1..U7; trusted computing base; non-claims; product thesis | Part 0 (0.x), Part I (1.x) | First, always. Any question of scope or "is this claimed?" |
| `01-ui-layer.md` | Effect labels, components, resource tokens, translation validation, host boundary, render constructs, reference runtime | Part II (2.x) | Working on aura-elab, aura-runtime, aura-ref, codegen |
| `02-reactivity-and-machines.md` | Second-class signals, dependency graph, UI-501 policy; machines, guards, parallel product, timed machines, Resource | Part III (3.x), Part IV (4.x) | Working on aura-elab analyses, aura-fsm, the scheduler |
| `03-accessibility.md` | Assumptions A-1..A-8, style model with state and breakpoint variants, shapes, a11y signatures, rule set R1..R12, compliance report, mutation corpus | Part V (5.x) | Working on aura-a11y, the report, the style system |
| `04-degradation-tclp-codegen-limits.md` | Degradation and telemetry; TCLP-UI and UIContext; code generation, concurrency, conformance; limitations and open problems | Parts VI-IX (6.x, Part VII, Part VIII, Part IX) | Working on boundaries, aura-tclp, aura-codegen |
| `05-grammar-and-elaboration.md` | Complete surface grammar over VERAI 5.1; the prelude extension (effects, types, primitives); elaboration table; guarded types | Appendix A (A.x), Appendix B (B.x) | Writing the parser or the elaborator; checking any syntax |
| `06-a11y-tables-and-diagnostics.md` | Contrast, pair enumeration, shape translation, element/role/attribute sets, role tables with their verification status, rule algorithms, signature inference, axe configuration, rule table; all diagnostic codes | Appendix C (C.x), Appendix D | Implementing a rule; emitting or testing a diagnostic |
| `07-examples.md` | Shared themes and eleven complete programs with accepted and rejected verdicts | Appendix E (E.0..E.11) | Writing golden tests; learning the language |
| `08-implementation-contract.md` | Kickoff protocol, what is needed from VERAI, crate map, S-profile, algorithm pointers, tests, regressions A-01..A-10 and R-01..R-24, Definition of Done, CLAUDE.md addendum, verification record | Annex H (H.x) | Before writing any code; when a test fails |
| `09-plan-and-gates.md` | Stage P pilot, Stages S and E with exit criteria, the S-gate, the UC-1 experiment, what may be claimed, governance; final note | Annex I (I.x) | Planning; deciding what is in scope now |
| `tools/` | `grammar_check.py`, the recogniser for Appendix A; `verai_parse.py`, the recogniser for VERAI's Appendix A that it builds on | | Checking a new example; the oracle for aura-syntax |

## How to read cross-references

References are by section number. The prefix gives the file: `0.x`, `1.x` in file 00; `2.x` in 01; `3.x`, `4.x` in 02; `5.x` in 03; `6.x` and Parts VII-IX in 04; `A.x`, `B.x` in 05; `C.x` and Appendix D in 06; `E.x` in 07; `H.x` in 08; `I.x` in 09. Diagnostic codes `UI-nnn` and `ICE-A1` are in Appendix D; codes `E-nnn` are VERAI's (VERAI 5.1 F.5). Decisions D1..D33 and findings R-01..R-24 are in Part 0. Tests (`PT-An`, `DT-An`) and regressions (`A-nn`, `R-nn`) are in H.3. A reference written "VERAI 5.1 X" points into `../verai-5.1/`.

## Normativity (summary; full text in H.0)

Appendix A and Appendix B > the reference runtime of 2.7 > Appendix C > Appendix D > prose of Parts II-VIII > Appendix E. The examples are last in authority and first in testing: an example that disagrees with a rule is a specification defect to record, never something to edit until it passes.

## What changed from 3.1

1. The foundation is VERAI 5.1. Tokens are affine types of the core; AURA's own token rule is gone; Appendix B is rewritten in 5.1 syntax (D28).
2. Layout, padding and gaps may vary with the viewport through declared breakpoints; nothing a rule reads may (D29).
3. The grammar was parsed against its examples, which exposed two defects: field lists now take commas, and keywords cannot be names. A pilot put the syntax in front of a model before the grammar freezes (D30).
4. Synchronous rendering of signal-driven updates is a recorded limitation (D31).
5. The accessibility tables were checked; the backlog became a record, with four corrections (D32).
6. The plan has milestones in order and no dates; gates are tests; what the experiment allows the project to claim is fixed in advance (D33).
