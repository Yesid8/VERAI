# VERAI 5.1

**A Verified Core Language and Compiler-LLM Protocol**
Implementation-Ready Specification --- Revision of VERAI 5.0
Version 5.1 --- November 2026

This directory is the specification. It supersedes `VERAI_5_0_SPEC.md`. It is split into eleven files so that a contributor, human or AI agent, can load the part a task needs; together they are one document, and `veraic doc-check` treats them as one.

*Design principle, kept from 5.0: nothing in this document is aspirational. Every rule is implementable, every theorem is labelled with its real status, and the plan ends in a measurement, not a vision.*

## The goal, in three sentences

VERAI is a small functional language in which three things usually left to tests are checked by the compiler: that a resource is not used twice, that a function performs only the effects its type lists, and that a value meets the contract its type states. Its compiler speaks a typed-holes protocol, so that a code-generating model can build a program one checked increment at a time. The project is finished with this phase when that protocol has been measured against plain retry and against an existing verification-aware language, and the result published whatever it is.

## Status of this text

- **It can be run, and not checked.** Stages 0 and 1 are implemented: a lexer, a parser, a formatter, the elaboration that needs no types, the machine of Appendix B and `veraic doc-check`. Every program of Appendix E, the prelude and the rejected variants parse, and the parser agrees with a recogniser written independently from Appendix A (`tools/grammar_check.py`). The interpreter computes the values that E.2, E.4 and E.10 state. There is no checker: no verdict of Appendix E --- accepted, rejected, which code --- was produced by a tool; those were derived by hand. Regressions RV-06 and RV-16 hold the document to itself, and are green.
- **No theorem is proved.** All are [SKETCH] with a named test. The rules new in 5.1 follow published designs, but their combination here has been checked only by the authors of this document; Appendix D says which obligation is the riskiest (D.6) and which test probes it (PT-4).
- **The bibliography says what was verified** against a source in this revision and what was not (Appendix G).
- **Development is staged and has no dates** (Annex I). The order of stages is normative.

## Files

| File | Contains | Sections | Load it when |
|---|---|---|---|
| `00-decisions-and-product.md` | Why 5.1; review findings RV-01..RV-22; decisions D1..D25; consequences for AURA; product thesis; claims V1..V6; non-claims; removed features; threat model and trusted base | Part 0 (0.x), Part I (1.x) | First, always. Any question of scope or "is this claimed?" |
| `01-core-calculus.md` | Core syntax; multiplicities and usage ceilings; functions, let and the multishot gate; data; effects, handlers, continuations; references, capabilities, main; polymorphism; theorem statements | Part II (2.x), Part III (3.x) | Understanding why a rule is the way it is |
| `02-refinements.md` | phi-0; hypotheses; obligations; total functions, reflection, unfold; lemmas; encoding and solver discipline | Part IV (4.x) | Working on refinements, verai-smt, the totality check |
| `03-tclp-and-limits.md` | Hole calculus, focus and offered variables; protocol; alternatives; limitations; open problems OP-1..OP-10 | Part V (5.x), Part VI (6.x) | Working on verai-tclp; asking what the language cannot do |
| `04-grammar-and-prelude.md` | Complete surface grammar; elaboration to the core; prelude; primitive table; unchecked mode | Appendix A (A.x), Appendix P (P.x) | Writing the parser or the elaborator; checking any syntax; adding a primitive |
| `05-semantics.md` | Configurations and values; every reduction rule; instrumented semantics; row unification and kinds; traps | Appendix B (B.x) | Writing the interpreter or the row unifier |
| `06-typing-rules-and-proofs.md` | Every typing and subtyping rule; algorithmic reading; proof obligations with status | Appendix C (C.x), Appendix D (D.x) | Writing or debugging the checker |
| `07-examples.md` | Ten programs with accepted and rejected verdicts, each tagged with the stage from which it must pass | Appendix E (E.x) | Writing golden tests; learning the language |
| `08-protocol-and-diagnostics.md` | JSON schemas; state machine; an example session; cost; the complete diagnostic table | Appendix F (F.x) | Implementing the server; emitting or testing a diagnostic |
| `09-implementation-contract.md` | Kickoff protocol; workspace; data structures; contract of each crate; host interface; tests; regressions F-01..F-10 and RV-01..RV-22; Definition of Done; reference CLAUDE.md | Annex H (H.x) | Before writing any code; when a test fails |
| `10-stages-and-governance.md` | Stages 0-5 with exit criteria; working in parallel; governance; mechanisation track; the C-1 experiment; what will be claimed; bibliography; final note | Annex I (I.x), Appendix G | Planning; deciding what is in scope now |

## How to read cross-references

References are by section number. The prefix gives the file: `0.x`, `1.x` in file 00; `2.x`, `3.x` in 01; `4.x` in 02; `5.x`, `6.x` in 03; `A.x`, `P.x` in 04; `B.x` in 05; `C.x`, `D.x` in 06; `E.x` in 07; `F.x` in 08; `H.x` in 09; `I.x` and Appendix G in 10. Rule names in parentheses, such as (Let), are defined in Appendix C; reduction rules such as (op) in B.3. Diagnostic codes are all in F.5. Decisions D1..D25 and findings RV-01..RV-22 are in Part 0. Tests (PT, DT, FT) and regressions (F-nn, RV-nn) are in H.8. Open problems OP-n are in 6.2.

## Normativity (summary; full text in H.0)

Appendix C > Appendix B > Appendices A and P > Appendix F > prose of Parts II-V > Appendix E. The examples are last in authority and first in testing: an example that disagrees with a rule is a specification defect to record, never something to edit until it passes.

## What changed from 5.0, in ten lines

1. A once-only value is once-only because of its type: `affine` types, usage ceilings, no annotation needed (D13).
2. The multishot gate is a condition on sequencing, where continuations are formed; effects, not handlers, are declared multishot; row variables have kinds (D14).
3. Function and handler values capture only unrestricted variables; one-shot continuations have a type of their own (D15).
4. Pattern variables take the multiplicity their type allows, so ordinary functional code type-checks (D16).
5. Usage soundness is a claim with an instrumented semantics and a test that tries to break it (D17).
6. The surface grammar is complete: datatypes, records, n-ary dependent functions, handlers, precedence (D18).
7. Lemmas are total functions with a refined Unit result; definitions reach the solver by explicit `unfold`; the proof kernel is gone (D19).
8. `IO` and `ST` are primitive effects with reduction rules; every primitive is tabulated; Nat is a refinement of Int (D20).
9. TCLP fills one focus hole at a time and accounts for once-only variables; alternatives are specified and optional (D21). The experiment measures verified and correct code against an existing language (D22).
10. Every table is in the document (D23); the simplifier, the second evaluator and mask mode are cut (D24); the plan is stages without dates (D25).
