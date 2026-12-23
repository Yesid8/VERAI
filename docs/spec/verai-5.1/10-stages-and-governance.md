> VERAI 5.1 specification --- file 11 of 11. Index, reading order and cross-reference key: [README.md](README.md).

# ANNEX I: STAGES, GOVERNANCE AND THE EXPERIMENT (NORMATIVE)

## I.1 Principles

VERAI is built by volunteers in an open-source project. The plan is therefore a sequence of stages, not a calendar.

1. **The order is normative; dates are not.** A stage starts when the previous stage's exit criteria are green. Nothing in this document says how long a stage takes, and no stage exit depends on a date or a performance number.
2. **Every stage leaves something usable by itself.** If the project stops after any stage, what exists is a finished tool, not an unfinished compiler.
3. **Exit criteria are tests.** A stage is finished when the tests listed for it pass on the main branch. Nobody declares a stage finished.
4. **The specification leads.** A change to the language is a change to this document first (I.4).

5.0 planned 26 weeks for one implementor. That plan is withdrawn: it assumed a full-time implementor the project does not have, and a plan that is already false on its first day teaches contributors to ignore plans.

## I.2 Stages

Each stage lists what is built, what must be green to leave it, and what exists afterwards. Regression and test identifiers are those of H.8.

### Stage 0 --- Read

*Built:* verai-syntax (lexer, parser, surface AST, pretty-printer, extension points); the prelude as source; `veraic parse` and `veraic fmt`; the doc-check extractor for Appendix A and F.5.

*Exit:* every program of Appendix E parses; parse, print, parse is a fixpoint on a corpus of at least 100 programs that includes them; each lexical and syntactic code of F.5 except E-106 has three golden tests (E-106 needs the checker, and moves to stage 2); regressions RV-06 and RV-16 green.

*Afterwards:* a parser and formatter for the language, and the shared front end that AURA's own syntax crate extends (H.3). This is the only VERAI stage AURA's standalone stage depends on.

### Stage 1 --- Run

*Built:* verai-core; verai-elab without its type-directed steps (resolution, desugaring, A-normalisation, pattern compilation; record sugar and instantiation inference wait for stage 2, and instantiations, being erased, are dropped); verai-eval with the full machine of Appendix B, the instrumented semantics, the primitives of Appendix P and the host interface; `veraic run --unchecked`.

*Exit:* `runCounter` of E.2 evaluates to 2; `allSums` of E.4 to the stated list; E.10 prints its line; nested handlers for one effect bind innermost (the evaluation half of F-06); a hand-built core term that closes a handle twice traps with E-902, and division by zero traps with E-904; F-09 green.

*Afterwards:* an interpreter for a language with deep effect handlers, one-shot and multi-shot continuations and mutable references. Nothing is statically checked yet; the dynamic tags catch double consumption at run time.

### Stage 2 --- Check

*Built:* the rest of verai-elab; verai-types in mode NoRefinements: types, rows and their kinds, ceilings and usage counting, the gate, the capture rule, handlers and continuations, polymorphism, exhaustiveness, `main`; `veraic check`.

*Exit:* E.2, E.3, E.4, E.5, E.8 and E.10 give every stated verdict; every other example is accepted in mode NoRefinements; each code of the name, usage and type groups of F.5, and E-106, has three golden tests; audit regressions F-01, F-02, F-03, F-04, F-06, F-08; review regressions RV-01, RV-02, RV-03, RV-04, RV-05, RV-07, RV-10, RV-12, RV-17, RV-18; PT-1, PT-2, PT-3, PT-4 and DT-2 green, with the test of the tests (H.8); a round of AT-1 without findings, those that need a host aside (H.8).

*Afterwards:* a type-and-effect checker in which a resource cannot be used twice, including across handlers. This is the stage at which the central repair of 5.1 becomes executable, and PT-4 is its most important test.

### Stage 3 --- Prove

*Built:* verai-smt; refinement types, hypotheses and obligations; total functions, `unfold`, lemmas, `decreases`; bounded-quantifier sugar; mode Full; `veraic vc`.

*Exit:* E.1, E.6, E.7 and E.9 give every stated verdict; each code of the refinement group has three golden tests; the corpus has at least 250 programs; audit regressions F-05, F-07; review regressions RV-08, RV-09, RV-11, RV-19; the programs of testsuite/soundness/ marked for this stage (the unfolding cycle, the arguments of `unfold` outside the parameter types, a definition with the name of a symbol of the solver, a name that a rule makes, and a hypothesis outside its branch) are rejected with the code in their header; FT-1, FT-2 and DT-3 green; a round of AT-1 without findings; `verai.lock` pins the solver.

*Afterwards:* small programs with machine-checked contracts and lemmas by induction.

### Stage 4 --- Converse

*Built:* holes in the checker (rule (Hole), Definition 5.2); verai-tclp with the table of F.2; the alternatives enumerator; `veraic tclp-serve`; a reference client that drives a model, from any provider, through a session.

*Exit:* the session of F.3 reproduces message for message; each protocol code has three golden tests; audit regression F-10; review regressions RV-13, RV-14; PT-5 and PT-6 green; the reference client completes at least one task of each difficulty class against a real model (a smoke test, not a measurement).

*Afterwards:* a protocol server any tool can use to generate checked VERAI code hole by hole.

### Stage 5 --- Measure

*Built:* the C-1 tasks, hidden tests and protocol, frozen before any generation; the harness for the five arms; the pre-registered run; a written report.

*Exit:* RV-15 green; the run complete for all arms and both models; the report published with all arms, whatever the result; a third party reproduces the numbers from the lockfile and the pinned task set.

*Afterwards:* evidence for or against the thesis of 1.1, and the basis for I.7.

### Always open

Work that belongs to no single stage and needs no permission: golden tests for any code; the review and audit regression tests, which can be written against the specification before the code they test exists; documentation and tutorials; diagnostics quality; an editor integration limited to diagnostics and hover; the mechanisation track (I.5).

RV-20, RV-21 and RV-22 are checks on the repository and the document themselves and are green from the first commit.

## I.3 Working in parallel

Within a stage the crates are independent enough to be built by different people: the interfaces of H.2 and H.4 are fixed by this document, so a contributor can write against them before the other side exists. Tests can always be written ahead of code. The only hard ordering is between stages, and its reason is practical: a checker with nothing to run is hard to trust, and a prover on top of an untested checker is worse.

AURA relates to these stages as follows. AURA's standalone stage needs stage 0 only. AURA's elaborated stage needs stage 3, and its protocol work needs stage 4. It is also the first with a host that adds something to the interpreter, so it does not close without a round of AT-1 on that host that finds nothing (H.5, H.8), whatever the rounds of the VERAI stages found with other hosts. Neither project waits for stage 5 of the other.

## I.4 Governance

- **Specification first.** A change to syntax, a typing rule, a reduction rule, a table or a verdict is a pull request against `docs/spec/verai-5.1/`, with a DECISIONS.md entry and the tests it changes, merged before or together with the code. Editorial fixes need no entry.
- **Versioning.** A revision that keeps every accepted program accepted and every verdict of Appendix E unchanged is a patch (5.1.x). Anything else waits for 5.2, which is opened by the result of stage 5 or by a soundness defect, whichever comes first.
- **Soundness defects have priority.** A counterexample to a claim of 1.3 --- from PT-2, PT-4, FT-1, the mechanisation track or a reader --- is fixed in the specification before any feature work continues.
- **Record of soundness defects.** `SOUNDNESS.md`, at the root of the repository, is append-only and has one entry for each soundness defect found: the claim it breaks, its state and its regression. An entry is added when the defect is found, whoever finds it. `veraic doc-check` checks that every entry names a regression that exists (RV-16).
- **Decision log and status.** DECISIONS.md is append-only. STATUS.md is updated whenever an exit criterion changes state: current stage, criteria green and red, DECISIONS delta, test counts, open specification defects, benchmark figures.
- **Decisions reserved to the project owners,** recorded in DECISIONS.md before the first public release: the licence; who may merge to the specification; whether the baseline language of I.6 is the one named there.

## I.5 Mechanisation track (parallel, non-blocking)

In Lean 4, in order of value: **M-a** usage soundness, Theorem 3.6, with the frame typing of D.2 --- the claim with the least precedent and the most to gain from a machine check; **M-b** Progress, Preservation, Effect containment, Substitution (3.1-3.4); **M-c** an independent checker for the solver's certificates. The track informs the stages and never blocks them. A calculus bug it finds is a soundness defect in the sense of I.4.

## I.6 Pre-registered C-1 experiment

**Tasks.** 120 function-synthesis tasks, stratified into easy, medium and hard. A task consists of: a statement in natural language; a **given signature with its contract**, written by the task authors in each language of the experiment and frozen; and **hidden tests**, input-output pairs that an accepted program must satisfy and that no model sees. A task is admitted only if two reviewers agree that its contracts in the two languages say the same thing; tasks that cannot be stated equivalently are excluded before the freeze and the exclusions are reported. Tasks, contracts, tests and protocol are hash-pinned before any generation runs.

**Arms.** Same tasks, same models, same token budget per task, fixed in the protocol.

| Arm | Language | Loop |
|---|---|---|
| A | VERAI | one attempt |
| B | VERAI | retry with the raw diagnostics of `veraic check`, at most six attempts |
| C | VERAI | TCLP, alternatives off |
| C+ | VERAI | TCLP, alternatives on |
| D | an existing verification-aware language with an SMT back end | retry with the raw output of its verifier, at most six attempts |

Arm D is the baseline that matters for the product thesis: the same job done today without VERAI. Dafny is the intended language, being closest in workflow; the owners may substitute another before the freeze, with a DECISIONS.md entry. Every arm receives an in-context language reference of the same token budget.

**Models and sampling.** At least two models from different providers, with pinned identifiers. The number of independent runs per task and arm, and the sampling settings, are fixed in the protocol.

**Primary metric.** A run succeeds iff its final program (a) is accepted by its toolchain, (b) has the given signature and contract unmodified, checked mechanically, and (c) passes every hidden test. 5.0 used well-typed yield, which the TCLP arms satisfy almost by construction (RV-15).

**Secondary metrics.** The verified-but-wrong rate (accepted with the contract intact, failing a hidden test), which measures how much the contracts leave unsaid; tokens to first success; the distinct-error progress ratio, the measure for C-2; the difference between C and C+, which isolates the enumerator.

**Thresholds.** The superiority margin of C over B and the non-inferiority margin of C against D are fixed in `experiments/c1/PROTOCOL.md` at the freeze. This specification owns no constants. The 15 points of 5.0 referred to a different metric and is withdrawn.

**Analysis.** Paired per task; bootstrap confidence interval of the paired difference; superiority test for C against B; non-inferiority test for C against D; both models must clear. All five arms are reported whatever the result.

**Threats to validity, stated in advance.** (1) Novelty: the models have seen the baseline language in training and have never seen VERAI; the reference budget equalises documentation, not experience, which is why the comparison with D is non-inferiority. (2) Authorship: tasks and tests are written by the project; freezing before generation and third-party reproduction limit the bias without removing it. (3) Equivalence of contracts across languages rests on review, not proof. (4) Hidden tests are finite; passing them is evidence of correctness, not correctness.

## I.7 What the project will say, fixed in advance

The project does not stop or continue on the result; volunteers decide that for themselves. What the result decides is what the project's own description may claim.

| Result | What may be claimed | What follows |
|---|---|---|
| C superior to B and non-inferior to D, both models | The thesis of 1.1 is supported on this task set. | A 5.2 design cycle may open; candidates: modules, OP-6, OP-7, an FFI, constrained decoding. AURA's protocol work proceeds on evidence. |
| C superior to B, inferior to D | The protocol helps; the new language costs more than it returns for generation. | The protocol is worth porting to an existing language. VERAI remains the core of AURA and a reference implementation, with no generation claim. |
| C not superior to B | Typed-holes generation did not help on this task set. | No generation claim is made. The checker stands as a teaching and reference implementation and as AURA's core. |

In every case the report says which case occurred, in its first paragraph.

# APPENDIX G: BIBLIOGRAPHY (LOAD-BEARING ONLY)

Verified against the source during this revision:

- Tang, Hillerström, Lindley, Morris. *Soundly Handling Linearity.* Proc. ACM Program. Lang. 8 (POPL), 2024. The basis of D14.

Carried from 5.0 as cited there, not re-verified in this revision: Atkey 2018 (quantitative type theory); McBride 2016; Bernardy et al. 2018 (Linear Haskell, the at-most reading); Leijen 2014, 2017 (rows, Koka; B.5); Plotkin and Power 2003; Kammar, Lindley and Oury 2013 (handlers); Pierce and Turner 2000, Dunfield and Krishnaswami 2013 (bidirectional checking); Rondon, Kawaguchi and Jhala 2008, Vazou et al. 2014 (refinement types); the cvc5 system description and its proof-production paper, 2022; Omar et al. 2017-2019 (Hazel, typed holes; Part V); Brady 2021 (Idris 2); Swamy et al. 2016 (F*); Pierce 2002 (store typing).

Added by this revision from the authors' knowledge, to be checked against the sources before the specification is published outside the project: Mazurak, Zhao and Zdancewic 2010 (kinds for linearity; OP-6); Tov and Pucella 2011 (practical affine types); Vazou et al. 2018 (refinement reflection; the precedent for 4.4 and 4.5); Leino 2010 (Dafny; I.6); the GHC typed-holes facility with valid hole fits (1.2).

# FINAL NOTE

VERAI 5.0 said that every rule needed to implement it was written down and that its one unsound interaction was excluded by a visible gate. Both sentences were nearly true, and the distance between nearly and true is what 5.1 covers. The gate now sits where continuations are actually formed. A once-only value is once-only because of its type, not because someone remembered to say so. The grammar generates the examples. The proof kernel that was promised and never written is replaced by something that needs no new machinery. And for the first time the property the language is named for has a theorem, and a test that tries to break it.

None of this has been run. The rules of this document were derived and checked by hand, and the document says where it is least sure of itself: Appendix D, obligation D.6. The first contributors will find mistakes here. The process for that is in I.4, and it starts with the specification.

The goal is stated plainly in 1.1 and measured in I.6: a language small enough to hold in one head, in which generated code is checked as it is written. The stages get there one usable piece at a time, at the pace of the people building it.
