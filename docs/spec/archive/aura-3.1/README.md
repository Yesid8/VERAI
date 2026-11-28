# AURA 3.1

**A Verified UI Language on the VERAI 5.0 Core**
Implementation-Ready Specification --- Revision of AURA 3.0
Version 3.1 --- November 2026

This directory is the specification. It supersedes `AURA_3_0_SPEC.md` (decision D-001, Annex I.1). It is split into ten files so that an implementor, human or AI agent, can load the part a task needs without loading the rest; together the files are one document and `aurac doc-check` treats them as one.

*Design principle, unchanged from 3.0: the product layer survives; the formal layer stands on a foundation that survived its own audit. Every artefact this document cites is in this document.*

## Status of this text

- Nothing here has been executed. No AURA implementation exists yet, so the grammar of Appendix A has not parsed the examples of Appendix E and no verdict stated there has been produced by a tool. Regressions A-02 and R-05 (Annex H.3) are the checks that will hold the document to its own claims.
- The contrast ratios printed in Appendix E.0 were computed with the formula of Appendix C.1 when this text was written.
- Material transcribed from WCAG 2.2, WAI-ARIA 1.2 and the axe-core rule documentation is marked item by item as **[verified]** or **[to be verified against the source before freeze]** in Appendix C. The unverified items are collected in Annex H.6 and must be closed before the corpus freeze at milestone S-M2.
- Theorems carry a status tag: [PROVED], [SKETCH] or [TESTED]. Most are [SKETCH] with a named executable form. None is mechanised.

## Files

| File | Contains | Sections | Load it when |
|---|---|---|---|
| `00-decisions-and-claims.md` | Why 3.1; review findings R-01..R-16; decision register D1..D27; claims U1..U7; trusted computing base; non-claims | Part 0, Part I (0.x, 1.x) | First, always. Any question of scope or "is this claimed?" |
| `01-ui-layer.md` | Effect labels, components, resource tokens, translation validation, host boundary, render constructs, reference runtime | Part II (2.x) | Working on aura-elab, aura-runtime, aura-ref, codegen |
| `02-reactivity-and-machines.md` | Second-class signals, dependency graph, UI-501 policy; machines, guards, parallel product, timed machines, Resource | Part III (3.x), Part IV (4.x) | Working on aura-elab analyses, aura-fsm, the scheduler |
| `03-accessibility.md` | Assumptions A-1..A-8, style model, shapes, a11y signatures, rule set R1..R12, compliance report, mutation corpus | Part V (5.x) | Working on aura-a11y, the report, the style system |
| `04-degradation-tclp-codegen-limits.md` | Degradation and telemetry; TCLP-UI and UIContext; code generation and conformance; limitations and open problems | Parts VI-IX (6.x, Part VII, Part VIII, Part IX) | Working on boundaries, aura-tclp, aura-codegen |
| `05-grammar-and-elaboration.md` | Complete surface grammar; effect operations; prelude; elaboration table; guarded types and tag table | Appendix A (A.x), Appendix B (B.x) | Writing the parser or the elaborator; checking any syntax |
| `06-a11y-tables-and-diagnostics.md` | Contrast, pair enumeration, shape translation, enumerated element/role/attribute sets, role tables, rule algorithms, signature inference, axe configuration, rule table; all diagnostic codes | Appendix C (C.x), Appendix D | Implementing a rule; emitting or testing a diagnostic |
| `07-examples.md` | Shared themes and ten complete programs with accepted/rejected verdicts | Appendix E (E.0..E.10) | Writing golden tests; learning the language by example |
| `08-implementation-contract.md` | Kickoff protocol, crate map, S-profile, algorithm pointers, testing policy, regressions A-01..A-10 and R-01..R-16, Definition of Done, CLAUDE.md addendum, verification backlog | Annex H (H.x) | Before writing any code; when a test fails |
| `09-plan-and-gates.md` | Stages S and E, decision D-001, milestones, S-gate and final gate, pre-registered UC-1; final note | Annex I (I.x) | Planning, STATUS.md, deciding what is in scope this milestone |

## How to read cross-references

References are by section number, not by file. The prefix tells you the file: `0.x` and `1.x` are in file 00; `2.x` in 01; `3.x` and `4.x` in 02; `5.x` in 03; `6.x` and Parts VII-IX in 04; `A.x` and `B.x` in 05; `C.x` and Appendix D in 06; `E.x` in 07; `H.x` in 08; `I.x` in 09. Diagnostic codes (`UI-nnn`, `ICE-A1`) are all defined in Appendix D. Decisions `D1..D27` and findings `R-01..R-16` are in Part 0. Test identifiers (`PT-An`, `DT-An`) and regressions (`A-nn`, `R-nn`) are in H.3. A reference to "VERAI 5.0 X" or "its X" points into `VERAI_5_0_SPEC.md`, not into this directory.

## Normativity (summary; full text in H.0)

1. Appendix A grammar; Appendix B signatures and elaboration table
2. The reference runtime of 2.7
3. Appendix C algorithms and tables
4. Appendix D
5. Prose of Parts II-VIII
6. Appendix E --- last in authority, first in testing: the examples are acceptance tests, and an example that disagrees with a higher-ranked text is a specification defect to record, never something to edit until it passes.

## What changed from 3.0, in ten lines

1. A closed style model binds tokens to nodes, so contrast has an object (D13).
2. Render bodies are abstracted to shapes and every component has an a11y signature, so rules hold across conditionals, lists and component boundaries (D14).
3. Signals are second-class and read/write are separate effects, so the acyclicity theorem is true (D15).
4. The trusted computing base is stated, emitted code is tied to the core by a differential test, and the host boundary is guarded (D16).
5. Every normative table and ten real example programs are in the document (D17).
6. Machines get guards, component binding, a parallel product with a state budget, and a corrected timed-progress algorithm (D18).
7. Accessibility is claimed at rule level, mapped to the criteria each rule supports; "satisfies WCAG" is never said (D19).
8. UC-1 gains the plain React baseline and a language-neutral metric (D20).
9. The plan has two stages; the standalone toolchain ships first (D21). Server components are out of the phase (D22).
10. Smaller fixes: UI-501 production policy, two degradation forms, mutation corpus, translation validation, a minimal useful subset (D23..D27).
