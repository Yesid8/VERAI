# CLAUDE.md -- VERAI 5.1 and AURA 3.3 reference implementation

You are implementing VERAI 5.1 per docs/spec/verai-5.1/ (start with README.md, then
09-implementation-contract.md). AURA 3.3 is in docs/spec/aura-3.3/ and builds on VERAI.
The current stage and its exit criteria are in STATUS.md. This is an open-source project built by
volunteers: stages have an order and no dates.

## What this project is
VERAI: a small verified core language -- affine usage with type-driven ceilings, Koka-style effect
rows with one-shot and multishot effects, quantifier-free SMT refinements with lemma functions, and
TCLP v2, a typed-holes JSON-RPC protocol between the checker and a code-generating model.
AURA: a UI language elaborated into VERAI -- accessibility rules, state machines and once-only
resources decided at compile time; emits React, CSS, Storybook stories and Playwright tests.
Rust workspace; one npm package for the AURA runtime (from AURA Stage S).

## Normativity when texts conflict (VERAI)
Appendix C > Appendix B > Appendices A and P > Appendix F > prose of Parts II-V > Appendix E.
Appendix E examples are acceptance tests: never edit an example to make it pass.
A conflict is a deliverable: DECISIONS.md entry, flag in STATUS.md.
(AURA's hierarchy is in its Annex H.0.)

## Hard rules
- Never weaken, delete or special-case a failing test.
- A soundness defect gets an entry in SOUNDNESS.md, with a regression, in the pull request that repairs it.
- testsuite/audit/F-01..F-10 and testsuite/review/RV-01..RV-22 may only be strengthened.
- A PT-4 counterexample (trap E-902 on an accepted program) is stop-the-line: it is a hole in the type system.
- Never complete a spec table in code. Change the spec first; `veraic doc-check` must pass.
- The core checker re-checks elaborator output; a core rejection there is E-903, fix the elaborator.
- Solver UNKNOWN / timeout / crash is E-502, never acceptance. Solver hash pinned in verai.lock.
- No panics in library crates; all errors are Diag with a code from Appendix F.5.
- Do not start work of a later stage before the current stage's exit criteria are green.
- A change to syntax, a rule, a table or a verdict is a change to docs/spec first (VERAI Annex I.4).
- The pull request that closes a stage updates README.md: what works, what does not exist yet, and the
  commands it shows, each one run and its output copied.

## Merging your own pull requests (while the owner is the only collaborator)
- When a PR you opened has CI green, do the following without asking:
  - mark it ready for review;
  - merge it with squash;
  - delete its branch (remote and local);
  - update the local main.
- Exception: if the PR changes anything under docs/spec/ or adds an entry to DECISIONS.md, do not
  merge it. Explain the decision to the owner in a few lines and wait for their answer.
- This rule ends when a second collaborator joins the project.

## Commands
cargo build --workspace
cargo test --workspace
cargo run -p veraic -- parse FILE | fmt FILE | check FILE... | run --unchecked FILE... | doc-check
python3 docs/spec/verai-5.1/tools/grammar_check.py docs/spec/verai-5.1     # grammar oracle
Still to come: vc FILE and run FILE (stage 3), tclp-serve (stage 4).

## Crate map (VERAI)
verai-syntax (A)  verai-core (2.1)  verai-elab (A.7)  verai-types (C, B.5, 4.4)
verai-smt (4.7)   verai-eval (B, P, H.5)  verai-tclp (Part V, F)  veraic (CLI)
verai-smt and verai-tclp are stubs until their stage.

## First things to test when something is weird
- Mult laws (exhaustive) and Usage add / max / scale.
- The gate: E.4 `leaky` must be E-305.
- Capture: E.5 `bad` must be E-307.
- Ceilings: E.3 double close must be E-301 with no annotation in the source.
- A-normal form: every operand, scrutinee and condition is an atom after elaboration.

## AURA 3.3 (docs/spec/aura-3.3/, start with README.md)
Stage P (the syntax pilot) is done. Stage S is in progress (STATUS.md). Stage E may start when
VERAI stage 3 and the S-gate are green. Stage S depends on verai-syntax and on no other VERAI crate.
Normativity: Appendix A/B > reference runtime 2.7 > Appendix C > Appendix D > Parts II-VIII > Appendix E.

Hard rules (in addition to the VERAI rules):
- testsuite/aura/audit/A-01..A-10 and testsuite/aura/review/R-01..R-42 may only be strengthened.
- A surviving mutant, an axe violation of a mapped rule, or a DT-A2 discrepancy is stop-the-line.
- Never write that a WCAG success criterion is satisfied, met or conformed to. Rules "support" criteria.
- A row of AURA Appendix C changes only together with what it was checked against (H.6).
- A core rejection for names, types or effects is ICE-A1: fix the elaborator, never the check.
- A program that is accepted and fails somebody goes to the register E.12 first. An entry is never removed.
- Tokens are VERAI affine types. Do not add an AURA-side multiplicity rule.

Crate map (AURA): aura-syntax (A, D)  aura-theme (5.1)  aura-precheck (H.1.1)
  aura-elab (3.1-3.3)  aura-fsm (Part IV)  aurac (CLI, doc-check)  runtime/aura-runtime (2.7; TypeScript)

AURA commands:
  cargo run -p aurac -- check FILE... [--profile s] | fmt FILE | doc-check
  python3 docs/spec/aura-3.3/tools/grammar_check.py docs/spec/aura-3.3
  docs/spec/aura-3.3/tools/elaboration/check.sh   # Appendix B against `veraic check`; needs cargo build --release
  npm ci; npm test --workspace runtime/aura-runtime     # the runtime; `npm run soak ... -- SECONDS` for the soak
  npm run build --workspace runtime/aura-runtime        # before cargo test, or PT-A3 is skipped
  Still to come: report FILE and mutate DIR (S-M2); build FILE (S-M3)
