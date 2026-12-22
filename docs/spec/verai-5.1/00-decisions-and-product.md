> VERAI 5.1 specification --- file 1 of 11. Index, reading order and cross-reference key: [README.md](README.md).

# PART 0: WHY 5.1 IS A REVISION, AND WHAT IT REPAIRS

VERAI 5.0 (June 2026) rewrote VERAI 4.1 after an audit and set itself one standard: a specification that one competent implementor, human or AI agent, can turn into a working, tested system without inventing semantics. It was reviewed against that standard in November 2026 (companion document: `Revision_VERAI_5_0.md`). The review confirmed the direction and the twelve decisions D1..D12. It also found that the guarantee 5.0 presents as its central repair --- an affine resource is never used twice --- does not follow from the rules as written. Three short programs are accepted by the 5.0 rules and close the same file twice; one of them is 5.0's own example E.4, which the text says is rejected. Twenty-two findings were recorded (RV-01..RV-22): four blocking, twelve major, six minor.

**Why this is 5.1 and not 6.0.** A major version in this family marks a change of foundation. Here the calculus is still lambda-QER5: affine multiplicities over {0, 1, w}, Koka-style scoped rows, algebraic effects with handlers, quantifier-free SMT refinements, typed holes. No decision of 5.0 is reversed. What changes is that four typing rules are corrected, the surface language is completed, the unspecified proof kernel is replaced by something smaller, and the plan becomes a sequence of stages without dates. One naming consequence: the post-gate cycle that 5.0 called "5.1" is called **5.2** throughout.

**What kind of project this is.** VERAI is developed as an open-source project by volunteers, at whatever pace volunteers have. The specification is therefore written to the standard of a project seeking funding --- a stated product thesis, explicit claims and non-claims, a measurement that can falsify the thesis --- while the plan (Annex I) is a sequence of stages with exit criteria and no calendar. The order of the stages is normative. Dates are not part of this document.

This is a complete standalone specification, not a diff against 5.0. **Every artefact this document cites is in this document** (D23).

## 0.1 Review findings (November 2026)

| ID | Severity | Finding in VERAI 5.0 | Resolved by |
|---|---|---|---|
| RV-01 | Blocking | The multishot gate restricts the free variables of the handled computation, but a continuation also captures resources bound inside it. Example E.4 is accepted by rule (Handle) and double-closes. Audit finding F-01 was not closed. | D14 |
| RV-02 | Blocking | Operation clauses of a deep handler run once per performed operation but are typed once; an affine resource captured in a clause is used once per operation. | D15 |
| RV-03 | Blocking | Affinity is opt-in per binder. A resource returned in direct style can be bound at w, and let-multiplicity inference turns a double use into an inferred w. | D13 |
| RV-04 | Blocking | Pattern-bound variables always have multiplicity 1, so `match p with (x, y) => x + x` is rejected for integers. Ordinary functional code is ill-typed. | D16 |
| RV-05 | Major | No claim states that an affine value is used at most once; Theorem 3.6 is vacuous after substitution. | D17 |
| RV-06 | Major | The surface grammar does not generate the examples: no datatype declarations, pairs, unit, type parameters, parameter separators, reachable handler syntax, literals or precedence; label case is inconsistent; modules have no semantics. | D18 |
| RV-07 | Major | Inference assigns multiplicity 0 to an unused binder, and (Let) then demands a pure right-hand side: `let _ = do Counter.tick () in ...` is rejected. | D13 |
| RV-08 | Major | The proof-term kernel has no syntax, no type and no rules; reflection of total functions into a quantifier-free logic is undefined. Example E.6 cannot be implemented. | D19 |
| RV-09 | Major | Refinement subjects are restricted to base types, yet E.6 refines a list and E.7 uses a value-indexed type absent from the type grammar. | D19 |
| RV-10 | Major | Progress is stated for the empty row only; `st` and `io` are primitive labels with no handler, so the theorem covers no program that allocates or performs I/O. The signature of `main` is unspecified. | D20 |
| RV-11 | Major | No table of primitive operations: division by zero, natural subtraction, the encoding of Nat, and what may be said of a string in a predicate are undefined. | D20 |
| RV-12 | Major | The handler type is absent from the type grammar and from the core data structures and does not record the effect row of its clauses. | D15 |
| RV-13 | Major | The hole rule does not say how usage is charged or how an affine variable is split between sibling holes; Lemma 5.3 fails as stated. | D21 |
| RV-14 | Major | The `alternatives` field of CheckReply requires program synthesis with no algorithm; ranking by size favours trivial fillings; it confounds the experiment. | D21 |
| RV-15 | Major | C-1 measures well-typedness, which the TCLP arm satisfies almost by construction; it has no functional-correctness primary and no baseline in an existing language. | D22 |
| RV-16 | Major | Phantom artefacts: the diagnostic table is a delta against 4.1; congruence rules are "in code"; a non-existent Appendix I is cited; rewrite proofs are "in the repository". | D23 |
| RV-17 | Minor | "(S-Ref) via (R-Sub)" is ambiguous; read as covariant references it is unsound. | Appendix C.6 |
| RV-18 | Minor | DT-2 over "all terms up to size 30" is combinatorially infeasible. | H.8 |
| RV-19 | Minor | An erased binding requires a pure right-hand side, but pure is not total: the erased program can terminate where the original diverges. | D13, rule (Let) |
| RV-20 | Minor | Three components do not serve the phase's deliverable: the simplifier, the big-step evaluator, mask mode. | D24 |
| RV-21 | Minor | The post-gate cycle is named 5.1. | Renamed 5.2 |
| RV-22 | Minor | An invented latency threshold sits inside a Definition of Done. | H.9 (benchmark) |

## 0.2 Design Decision Register

D1..D12 are the 5.0 decisions, restated and amended where a finding requires it. D13..D25 are new. Each decision is normative for the rest of the document.

- **D1 (resolves F-03, F-04; amended by D13, D16). The substructural discipline is affine.** Multiplicities are usage upper bounds: 0 = not usable at runtime, 1 = at most once, w = unrestricted. The order 0 <= 1 <= w is total. What is given up relative to exact linearity is leak prevention. What 5.1 adds is that the bound 1 is no longer left to the programmer where it matters: it is forced by the type of the value (D13).
- **D2 (resolves F-01; rewritten by D14, D15).** Resuming a continuation more than once is permitted only for effects declared `multishot`, and code that may perform such an effect cannot hold a once-only value across the operation. The 5.0 formulation of the gate (a side condition on the handled expression's free variables) is withdrawn as unsound.
- **D3 (resolves F-06). One row semantics: Koka-style scoped rows.** Unchanged. Rows are multisets of labels with an optional tail variable; duplicates are permitted and bind innermost. Row variables now have one of two kinds (D14).
- **D4 (resolves F-02; amended by D18). Quantification is in the system, with rules.** Polymorphism is prenex and is introduced only by top-level `def` with explicit type and row parameters; 5.0's let-generalisation is cut (D24). Function types are dependent: the type of a later parameter, and the result type, may mention earlier parameters inside refinement predicates. 5.0 restricted dependency to erased (multiplicity 0) parameters, which made it impossible to state that a result is at least its argument without a ghost parameter; occurrences inside predicates cost no usage, so the restriction was unnecessary.
- **D5 (resolves F-05; amended by D19). The refinement fragment phi-0 is quantifier-free.** Unchanged in substance. Refinement subjects are extended from base types to first-order datatypes. Everything richer is proved by lemma functions (D19), not by a proof-term kernel.
- **D6 (resolves F-07). Logical positions are pure by construction.** Unchanged: the core is in A-normal form.
- **D7 (resolves F-08; amended by D20). Capabilities are ordinary unforgeable values.** Unchanged. `main` receives them as parameters; its signature is now fixed.
- **D8 (resolves F-09; extended by D24). PPOP is removed.** In 5.1 the internal simplifier is removed as well.
- **D9 (resolves F-10; amended by D21). TCLP is built on typed holes.** Unchanged in substance; hole typing now accounts for once-only resources, and mask mode is cut.
- **D10. The SMT solver is pinned and distrusted appropriately.** Unchanged. cvc5, version and binary hash in the lockfile; UNKNOWN, timeout and crash are failures.
- **D11 (extended by D24). Scope cuts.** No FFI, no concurrency, no self-hosting, no content-addressed modules, no borrow regions, no coinduction, no package registry. Integers are arbitrary precision.
- **D12. Implementation host is Rust; mechanisation target is Lean 4, parallel and non-blocking.** Unchanged.
- **D13 (resolves RV-03, RV-07, RV-19). Usage ceilings.** Every type has a usage ceiling, 1 or w. Types declared `affine`, and the type of one-shot continuations, have ceiling 1; structures containing them inherit it. A binder's multiplicity may not exceed the ceiling of its type, and an unannotated binder gets exactly the ceiling. Multiplicity 0 is never inferred; it is written, requires a pure and total right-hand side, and is refused at a type of ceiling 1. Type variables range over types of ceiling w only, and `Ref t` requires ceiling w.
- **D14 (resolves RV-01). Control-flow linearity at sequencing.** The one-shot or multi-shot discipline belongs to the effect declaration, not to the handler. The gate moves to rule (Let): if the bound computation may perform a multishot effect, the rest of the computation may use no binder of multiplicity 1. Row variables are of kind one-shot (the default) or multishot, and a one-shot variable cannot be instantiated with a row containing a multishot label. The design follows Tang, Hillerström, Lindley and Morris, *Soundly Handling Linearity* (POPL 2024), restricted to what an affine, prenex system needs.
- **D15 (resolves RV-02, RV-12). Closures and handlers capture only unrestricted variables; continuations have their own type.** A function value or handler value may not capture a binder of multiplicity 1. A handler has type `Hnd(E, t, t', eps)`, recording the row of its clauses. The continuation of a one-shot effect has type `Cont[1](tb, t', eps)`, of ceiling 1, and is eliminated by `resume`; it cannot be duplicated by returning it, storing it or closing over it.
- **D16 (resolves RV-04). Pattern binders take the ceiling of their type.** A variable bound by a pattern, a handler clause or a return clause has the multiplicity given by the ceiling of its type: unrestricted for ordinary data, 1 for once-only values. Constructor fields carry no multiplicity annotations.
- **D17 (resolves RV-05). Usage soundness is a claim.** Claim V5 states that no once-only value is consumed twice, over an instrumented semantics in which such values carry tags. The 5.0 runtime trap for reused continuations becomes the general executable form of the claim.
- **D18 (resolves RV-06). The surface language is complete.** Appendix A is a full grammar: lexical structure, datatype declarations, records, pairs, n-ary dependent functions, explicit type and row parameters, handlers, operator precedence. Every example of Appendix E is generated by it.
- **D19 (resolves RV-08, RV-09). Lemmas instead of a proof kernel.** A lemma is a total function whose result type is a refined Unit. Calling it adds its conclusion to the hypotheses; induction is structural recursion; the definition of a total function reaches the solver only as ground instances introduced by `unfold`. There is no Proof type and no `by` ascription.
- **D20 (resolves RV-10, RV-11). Primitive effects and a primitive table.** `IO` and `ST` are primitive labels with reduction rules and no handler. Progress is stated for rows contained in {IO, ST}. Appendix P tabulates every primitive with its type; division demands a non-zero divisor; Nat is a refinement of Int, not a base type.
- **D21 (resolves RV-13, RV-14). TCLP: one focus hole, specified alternatives.** Holes are filled leftmost-first; the once-only variables offered to the focus hole are those the committed program has not used. Alternatives are produced by a specified depth-one enumerator, are optional, and are measured as a separate experimental arm.
- **D22 (resolves RV-15). C-1 measures correct, verified code against a baseline that matters.** The primary metric requires acceptance with the given contract unmodified and passing hidden tests. A fifth arm runs the same tasks in an existing verification-aware language.
- **D23 (resolves RV-16). Completeness rule.** Every normative table is in this document in full: grammar, primitives, reduction rules, typing rules, diagnostic codes, protocol schemas, example programs. Crates mirror the tables; `veraic doc-check` diffs the mirrors against the document.
- **D24 (resolves RV-20). Cut register, addendum 5.1.** Removed relative to 5.0: the simplifier and its rewrite proofs; the big-step evaluator; TCLP mask mode; the proof-term kernel and `by`; `fix_wf`; let-generalisation; module and import syntax; built-in sum types (a prelude datatype replaces them); user-written multiplicities on constructor fields; Nat as a base type.
- **D25. Stages without dates; open governance.** Annex I defines six stages, each with an exit criterion and an artefact that is useful by itself. A change to the language is a change to this document first.

## 0.3 Decisions this revision had to take beyond the review

Writing the rules out in full exposed issues the review did not list. They are resolved here and flagged so that the project owners can overrule them.

1. **Dependent function types over runtime parameters** (in D4). Without them a contract cannot relate a result to an argument.
2. **N-ary functions.** Functions take a parameter list, not curried single arguments. Currying would force an inner closure to capture earlier parameters, which D15 forbids for once-only values.
3. **The review's fix for RV-02 was not sufficient.** Scaling the clause context by w protects against re-running a clause, but a once-only value can also escape inside a returned closure or a returned continuation. D15 (no capture of 1-bound variables; continuations of ceiling 1) closes all three routes with one rule.
4. **Non-exhaustive matches are errors** (E-207). 5.0 never said so, and Progress depends on it.
5. **`unfold` checks the preconditions of the function it unfolds.** Otherwise an instance outside the domain on which termination was proved can be inconsistent.
6. **Constructors are applied with parentheses**, `Cons(h, t)`, in expressions, patterns and declarations, like function calls. 5.0 used juxtaposition in patterns and nothing in expressions.
7. **Effect operations take exactly one argument** and are monomorphic; effects have no type parameters.
8. **Primitive preconditions are checked at runtime** when a program is run without refinement checking (stages 1 and 2 of Annex I), and trap with E-904. With refinement checking the trap is unreachable.

## 0.4 Consequences for AURA 3.1

AURA 3.1 elaborates into the 5.0 surface. Under 5.1 the following change, and are to be applied as an AURA 3.2 revision; none alters AURA's design.

| AURA 3.1 text | Under VERAI 5.1 |
|---|---|
| Token types "affine-only by elaboration" (2.3) | Declared `affine type` in the prelude; AURA's rule is deleted. |
| Three upstream requests (H.0) | Part of the 5.1 contract: parser extension points (H.3), native primitives and handlers (H.5), exported rows (H.4). |
| Record sugar and `e1 ; e2` added in A.6 | In the VERAI grammar (A.4, A.5); AURA inherits them. |
| `T + B` as the result of `guard_T` | `Either T B` from the prelude. |
| Constructor juxtaposition (`Some p`, `TInt Int`) | `Some(p)`, `TInt(Int)`. |
| Core labels and unary arrows `t -w-> s ! eps` | Still valid: the unary arrow is kept as sugar (A.3). |
| Handlers one-shot throughout | Unchanged; AURA declares no multishot effect, so the D14 gate never fires. |

# PART I: PRODUCT, CLAIMS, NON-CLAIMS

## 1.1 What VERAI is, and for whom

VERAI is a small functional language whose compiler can talk to a code-generating model in types. It has three parts that are meant to be used together and are each small enough to be understood completely:

1. **A core calculus, lambda-QER5**, in which three properties that are usually tested are instead checked: a value that must not be duplicated is not duplicated (affine usage); a function performs only the effects its type lists (effect rows); a value satisfies the arithmetic and structural contract its type states (refinements discharged by an SMT solver).
2. **A typed-holes protocol, TCLP v2**, through which a model proposes a program one hole at a time and receives, for each proposal, a verdict from the checker, the expected goal, and a counter-example when a contract fails.
3. **A reference implementation in Rust**, specified crate by crate so that contributors, human or AI agent, can build it in independent pieces.

The protocol fixes a division of work: the person reads the signatures, and the model writes the bodies. A session cannot change a signature, a contract or a `decreases` measure (Claim V6).

The product thesis, in one sentence: **when code is written by a model, the useful place for a type system is inside the generation loop, and a language designed for that loop from the start can make every committed increment checked rather than hoped for.** VERAI is the smallest language on which that thesis can be tested honestly. AURA, the verified UI language specified separately, is the first application built on it.

Who it is for, in the order the stages of Annex I serve them: people who want to learn how an effect-and-refinement type checker is built, from a specification that leaves nothing out (stages 0-3); researchers and tool builders who want a small, fully specified target for checker-in-the-loop generation (stages 4-5); and, if the measurement of stage 5 supports the thesis, teams that need generated code with machine-checked contracts.

What it is not: a general-purpose language competing with Rust, Haskell or OCaml; a proof assistant; a product with users today. Section 1.5 lists the non-claims.

## 1.2 Where it stands among existing work

Each ingredient exists elsewhere, and the document says so because the project's value does not depend on pretending otherwise. Affine ownership is Rust's. Row-polymorphic effects with handlers are Koka's. SMT-backed refinement types are Liquid Haskell's and F*'s; verification-aware programming with a solver in the loop is Dafny's. Typed holes with checker-computed fits exist in GHC and, as a calculus, in Hazel. Combining once-only resources with multi-shot handlers soundly is recent published work (D14).

What VERAI contributes is the combination at a size one contributor can hold in their head, with the protocol as a first-class part of the language rather than an editor feature, and a specification complete enough to implement from. Whether that combination is worth having is Conjecture C-1, and the plan ends by measuring it against a baseline in one of the languages named above (I.6).

## 1.3 Claims

- **Claim V1 (Type and effect soundness).** A closed program accepted by the checker, whose row is contained in the primitive row {IO, ST}, never reaches a stuck configuration: it diverges, terminates with a value, or stops at a defined trap. With refinement checking enabled, the traps E-902 and E-904 are unreachable. Theorems 3.1 and 3.2.
- **Claim V2 (Effect containment).** A well-typed term cannot perform an operation of a user effect E outside a handler for E unless E occurs in its row. Theorem 3.3.
- **Claim V3 (Refinement acceptance soundness, relative).** An accepted phi-0 obligation is valid in QF_UFDTLIA, assuming the pinned solver is sound on that logic. Theorem 4.2.
- **Claim V4 (TCLP session soundness).** Every reachable state of a TCLP session is a well-typed partial program, and a session reaching Done yields a hole-free well-typed program. Theorem 5.4.
- **Claim V5 (Usage soundness).** In the instrumented semantics, no tagged value is consumed more than once: no affine resource is passed twice to a consuming primitive, no affine datatype value is matched twice, no one-shot continuation is resumed twice. Theorem 3.6.
- **Claim V6 (Contract preservation).** In a TCLP session that reaches Done, every declaration of the final program has exactly the signature, the contract and the `decreases` measure that it had in the GenerationRequest. Theorem 5.5.

Every theorem carries a status tag in Appendix D. In 5.1 all are [SKETCH] with a named executable form; none is mechanised.

## 1.4 Conjectures

**C-1 (generation yield).** Generating through TCLP yields more programs that are both verified against a given contract and correct on hidden tests than a retry loop over raw diagnostics, at equal budget. **C-2 (feedback quality).** Typed feedback reduces repeated errors within a session. Both are measured at stage 5 by a pre-registered protocol (I.6). Nothing in the language depends on either being true. What the project says publicly about its thesis depends on the result, and I.7 fixes in advance what will be said in each case.

## 1.5 Non-claims

No completeness of refinement checking. No decidability of type inference; the checker is sound and incomplete, and definitions carry full signatures. No termination of general programs; only functions marked `total` are checked for termination. No leak freedom: an affine value may be dropped. No correctness of compiled code; there is no compiler, only an interpreter. No claim that the interpreter is fast. No claim about any property the types do not state: intent, complexity, security beyond capability passing.

## 1.6 Removed Features Register

Carried from 5.0, with the reasons given there: PPOP; capability revocation and `runWithCap`; borrow-by-region; concurrency and async; FFI; content-addressed modules, package registry and build bundles; TACM as a subsystem (an AST size function remains for ranking, F.4); self-hosting; coinduction.

Added by 5.1 (D24): the simplifier with its four rewrites and proof obligations (the interpreter does not need it and the experiment does not measure it); the big-step evaluator and the differential test between evaluators (one evaluator, specified completely, is enough); TCLP mask mode (the experiment never used it and its approximation was unspecified); the proof-term kernel, `Proof(phi)` and `by` (replaced by lemmas, D19); `fix_wf` (replaced by a `decreases` clause); let-generalisation (polymorphism is declared on `def`); `module` and `import` (a program is a list of files in one namespace; a module system is a 5.x topic); built-in sum types (the prelude datatype `Either`); multiplicity annotations on constructor fields (D16); Nat as a base type (D20). Every removal is reversible in a 5.x once the core has evidence.

## 1.7 Threat model and trusted base

This section gathers what the rest of the document says about trust, so that a reader can tell what a verdict is worth without reading all of it.

**What "accepted" guarantees.** A program accepted by `veraic check` satisfies Claims V1, V2, V3 and V5. Accepted without refinement obligations (mode NoRefinements, P.5), it satisfies V2, V5 and the part of V1 that does not concern refinements: E-904 can still occur, and nothing is said of V3. A program that a TCLP session returns in Done also satisfies V4 and V6. Three conditions hold for all of them. The claims are about the program that was checked, run by the interpreter of this document. They rest on theorems that are argued and tested, and not proved (Appendix D). And they assume that the trusted base below is correct.

**What is trusted.** A defect in any of these can make a verdict wrong:

- the pinned SMT solver (D10, V3), and the encoding of obligations into its logic (4.7);
- the core checker: the rules of Appendix C as implemented, the totality check included;
- the cache of obligations (H.6): an entry that does not belong to the query is an obligation nobody proved;
- the interpreter, and the primitives of Appendix P: their types are taken as declared;
- the primitives and handlers that a host adds (H.5), which the embedding must list, and the `World` that it gives to the primitives of P.4. The interpreter checks the outermost form of what a host gives, that a run goes on in its own machine, and the row of a run that a host starts. It takes the host's word for the rest of the general rule of H.5: what is inside a value and in the store, the refinements, that a tag is not given twice, the row of a function that the host keeps, and that the host does by itself only what its labels say;
- for V4 and V6, the TCLP server (5.2).

**The elaborator is not trusted for these claims.** The core checker checks the program that the elaborator produces, and never takes its word; a rejection there is E-903. What that check cannot see is whether the core program says what the source says. If the parser or the elaborator read a contract wrongly, the checker would verify a different contract. Tests stand guard there: the independent recogniser of Appendix A, the printed cores of the examples, and the results of running them.

**The adversary** is whoever writes the bodies: in practice, a model, which may be wrong or may look for a shortcut. It may propose any text. It cannot change a signature or a contract (V6), introduce an assumption (a `primitive` is accepted only in the prelude and in the extension of a host, A.2), or create a capability (F-08). It can satisfy a weak contract with a body that is of no use. What a person has to read is therefore:

- the signatures of the program, contracts included;
- the aliases that those signatures use;
- the total functions that the contracts name, with their bodies, because a contract means what they compute (4.4). If the request leaves a hole in one of those bodies, the model writes part of the contract.

Someone who controls the solver, the server, the host or the files of the project is outside this model.

**What is not claimed** is in 1.5 and 6.1. In particular, a verdict says nothing about what the contract does not say.

**When a claim fails.** Every soundness defect found, in this version or an earlier one, is an entry of `SOUNDNESS.md` at the root of the repository, with its state and the regression that keeps it from coming back (I.4).
