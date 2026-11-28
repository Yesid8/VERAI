**VERAI 5.0**

A Verified Core Language and Compiler-LLM Protocol

*Implementation-Ready Specification — Full Rewrite Superseding VERAI
4.1*

Version 5.0 — June 2026

*Design principle: nothing in this document is aspirational. Every rule
is implementable, every theorem is labelled with its real status, and
the plan ends in a measurement, not a vision.*

PART 0: WHY 5.0 IS A REWRITE, NOT A PATCH

VERAI 4.1 was audited in June 2026 against POPL-review standards. The
audit found three blocking defects (multi-shot continuations duplicate
affine resources; no typing rules for quantification; contradictory
arrow subtyping), seven major ones (broken Var/Let discipline, an
invalid decidability proof for the refinement fragment, three mutually
inconsistent row semantics, effectful terms in logical positions,
missing store typing, an incoherent capability system, unsound or
unprovable PPOP schemas, and an undefined notion of prefix typing at the
heart of TCLP), and a strategic incoherence: the two claimed
contributions were language-agnostic while the language itself was the
least justified part of the proposal.

VERAI 5.0 responds by changing the objective. The objective of this
document is **a specification that one competent implementor (human or
AI agent such as Claude Code) can turn into a working, tested system in
roughly six months**, and that retires the project's central empirical
bet (Conjecture C-1, generation yield) with a real measurement instead
of another year of design. Everything that does not serve that objective
has been deleted, not deferred with vague language: there is an explicit
Removed Features register in §1.4.

0.1 Design Decision Register

Each decision below is normative for the rest of the document and is
traceable to an audit finding (F-01..F-10).

  - **D1 (resolves F-03, F-04). The substructural discipline is affine,
    and says so.** Multiplicities are usage upper bounds: 0 = not usable
    at runtime, 1 = usable at most once, w = unrestricted. Under the
    at-most semantics the order 0 \<= 1 \<= w is total and sound
    (dropping is always allowed), arrow subtyping has one consistent
    variance, and Var/Let admit standard weakening. What is given up
    relative to exact linearity: leak prevention (a file handle can be
    silently dropped). Double-use is still prevented, which is the
    safety-relevant half. This is the same trade Rust makes.

  - **D2 (resolves F-01). Handlers are at-most-once by default;
    multi-shot is gated.** A handler clause receives its continuation k
    at multiplicity 1 (resume at most once: covers both resumable and
    exception-like handlers) unless the handler is declared multishot,
    in which case k has multiplicity w and the Handle rule requires the
    handled computation to be typed in an w-restricted context (no free
    affine-1 bindings can be captured). This closes the double-close
    counterexample from the audit by construction.

  - **D3 (resolves F-06). One row semantics: Koka-style scoped simple
    rows.** Rows are multisets of effect labels with an optional tail
    variable; duplicate labels are permitted and bind innermost;
    equivalence permutes distinct labels only. The unification algorithm
    in Appendix B.4 is the published Leijen algorithm, restated
    completely. Effect containment is stated over label occurrences, not
    set membership.

  - **D4 (resolves F-02). Quantification is in the system, with rules.**
    Dependent function types Pi(x:0 t). s exist only at multiplicity 0
    (types may depend only on erased values), which is the clean
    fragment of Atkey 2018. Type and row polymorphism is prenex (rank-1)
    with explicit instantiation in the core and a value restriction on
    generalisation. All rules are in Appendix C; nothing is left to the
    reader.

  - **D5 (resolves F-05). The refinement fragment phi-0 is
    quantifier-free.** Atoms over linear integer arithmetic,
    uninterpreted functions, and algebraic datatypes; Boolean
    connectives; bounded quantifiers are surface sugar admitted only
    with compile-time literal bounds, expanded at VC generation.
    Decidability is then the textbook decidability of QF\_UFDTLIA — no
    novel claim, nothing to misprove. Everything richer requires an
    explicit proof term.

  - **D6 (resolves F-07). Logical positions are pure by construction.**
    The core language is elaborated to A-normal form before refinement
    checking; refinement subjects, path-condition scrutinees, and
    predicate arguments are variables or literals. Store typing (Sigma)
    is part of every metatheory statement.

  - **D7 (resolves F-08). Capabilities are simplified to what is
    sound.** A capability is an ordinary unforgeable value of type
    Cap\[p\], introduced only as parameters of main and propagated by
    ordinary argument passing at multiplicity w. There is no runWithCap
    term, no grantCap, and no revoke in 5.0. Forge-freeness is then a
    corollary of ordinary type soundness plus the absence of
    introduction forms.

  - **D8 (resolves F-09). PPOP is removed.** 5.0 ships a fixed internal
    simplifier with four rewrites (beta-value, pure let inlining, dead
    pure let elimination, constant folding), each with a one-page
    contextual-equivalence proof obligation in Appendix D. There is no
    autonomous optimisation protocol, no audit chain, no schema
    catalogue. If Conjecture C-3 ever acquires evidence, PPOP can return
    as a 5.x extension.

  - **D9 (resolves F-10). TCLP is rebuilt on a defined object: typed
    holes.** Partial programs are terms of an explicit hole calculus
    (Part V), so the protocol invariant ('the accumulated partial term
    is well-typed') is a real judgement, and the soundness theorem is
    provable by induction. The phrase proof-carrying is retired; the
    accurate term is witness-checked. Logit masking is specified as an
    optional, explicitly over-approximate mode; the baseline mode is
    commit-boundary checking.

  - **D10. The SMT solver is pinned and distrusted appropriately.** cvc5
    (pinned version recorded in the project lockfile) is the reference
    back-end; UNKNOWN and timeout are failures; proof certificates are
    requested and stored when the solver provides them. Soundness claims
    are stated relative to the solver, as in 4.1, but the trust boundary
    is now operationally enforced.

  - **D11. Scope cuts.** No FFI, no concurrency, no self-hosting, no
    content-addressed modules, no borrow regions, no coinduction, no LSP
    beyond diagnostics-and-hover, no package registry in 5.0. Int and
    Nat are arbitrary precision. Each cut is listed with its rationale
    in §1.4.

  - **D12. Implementation host is Rust; mechanisation target is Lean 4
    (parallel, non-blocking track).** The compiler is never written in
    VERAI in this phase. Self-hosting is explicitly recognised as a
    vanity milestone and removed from the critical path.

PART I: OBJECTIVE, CLAIMS, AND NON-CLAIMS

1.1 What VERAI 5.0 Is

VERAI 5.0 is the specification of a small, formally specified functional
language — core calculus lambda-QER5 with affine quantities, Koka-style
row-polymorphic algebraic effects, and quantifier-free SMT-backed
refinements — together with (i) a reference type checker and interpreter
architecture detailed to the level that an AI coding agent can implement
it module by module (Annex H), (ii) a typed-holes protocol (TCLP v2)
connecting the checker to a generating LLM (Part V), and (iii) a 26-week
milestone plan whose central deliverable is a measurement of Conjecture
C-1, not a compiler ecosystem (Annex I). The document is layered
deliberately: Parts 0-VI and Appendices A-G are the language
specification (stable); Annexes H and I are the implementation contract
for the current phase (operational, revisable per sprint). **Both
annexes are normative for phase 5.0**: an implementing agent executes
them as written and records any forced deviation in the project decision
log (§H.0).

1.2 The Claims

  - **Claim V1 (Type and effect soundness).** If 0Gamma | Sigma |- e : t
    \! \<\> then e either diverges or evaluates to a value; it does not
    get stuck. Stated with store typing; proof obligations in Appendix
    D; mechanisation is milestone-gated, not assumed.

  - **Claim V2 (Effect containment, occurrence form).** A well-typed
    term cannot reach a configuration performing an operation of effect
    label E with no enclosing handler for that occurrence unless E
    occurs in its row. Appendix D, Theorem D.3.

  - **Claim V3 (Refinement acceptance soundness, relative).** Accepted
    phi-0 obligations are valid in QF\_UFDTLIA, assuming solver
    soundness on that logic; the fragment is quantifier-free so the
    decidability of the validity problem is standard.

  - **Claim V4 (TCLP session soundness).** Every state of a TCLP session
    is a well-typed term of the hole calculus, and a session reaching
    Done yields a hole-free well-typed term. Provable because the hole
    calculus exists (Part V); Theorem 5.6.

1.3 The Conjectures (unchanged, but now scheduled)

C-1 (constrained generation yield), C-2 (feedback loop improvement)
remain conjectures. The difference from 4.1 is scheduling: C-1 is
measured at milestone M3 (week 22), with the metric, corpus, and
analysis pre-registered in §I.4, and the project's continuation decision
is explicitly conditioned on the result. C-3 (optimisation value) is out
of scope with PPOP.

1.4 Removed Features Register

Removed, with reasons, relative to 4.1: **PPOP** (two of twelve schemas
unsound/unprovable; value conjecture untested; D8). **Capability
revocation and runWithCap** (incoherent introduction/forgeability; D7).
**Borrow-by-region** (unsound under captured continuations without an
escape analysis nobody has designed yet). **Concurrency and async**
(requires a memory model the project cannot validate in this phase;
nothing in M0-M4 needs it). **FFI** (a trusted-axiom mechanism deserves
design attention it cannot get this phase; interpreter built-ins cover
I/O for experiments). **Content-addressed modules, package registry,
build bundles** (ecosystem features without an ecosystem). **TACM as a
subsystem** (an AST size metric remains as a one-paragraph utility
function for TCLP ranking; the calibration apparatus is deleted).
**Self-hosting** (D12). **Coinduction** (totality in 5.0 is structural
recursion plus a well-founded combinator). Every removal is reversible
in a 5.x once the core has evidence.

PART II: THE CORE CALCULUS lambda-QER5

2.1 Syntax

The core is presented in A-normal form: computations are sequenced by
let, and all elimination forms take atoms (variables or literals) where
logical reasoning needs purity. The surface language (Appendix A)
elaborates into this core; the elaboration is specified in §H.3.

m ::= 0 | 1 | w multiplicities

eps ::= \<\> | \<L | eps\> | r effect rows (L a label, r a row var)

t ::= B | t -m-\> t \! eps | Pi(x:0 t). t types

| forall a. t | forall r. t prenex polymorphism

| (t, t) | t + t | {x:B | phi} pairs, sums, refinements (base-typed)

| Ref t | Cap\[p\] | List t | D tbar refs, capabilities, datatypes

B ::= Int | Nat | Bool | Str | Unit base types

a ::= x | lit atoms

v ::= lit | lam(x:m t). e | (v,v) | inl v | inr v

| handler{...} | loc | cap\[p\] | Lam a. e | Lam r. e values

e ::= a | v | a a | a \[t\] | a \[eps\] application, instantiation

| let x:m = e in e | if a then e else e

| match a with {C xbar -\> e ...}

| do L.op a | handle e with a

| new a | get a | put a a references (effect st)

| a by pf proof-term ascription

phi ::= atom | phi /\\ phi | phi \\/ phi | \~phi | phi -\> phi
(quantifier-free)

Conventions: 0Gamma is Gamma with every multiplicity replaced by 0.
Gamma1 + Gamma2 and m\*Gamma are the pointwise semiring operations
(Definition 2.2). Rows \<L1, L2 | r\> are multisets of labels with
optional tail; \<\> is closed and empty.

2.2 Multiplicities (affine reading)

Semiring (M, +, \*, 0, 1) on M = {0, 1, w}:

\+: 0+m=m 1+1=w w+m=w (commutative)

\*: 0\*m=0 1\*m=m w\*w=w w\*1=w w\*0=0

Usage order (total): 0 \<= 1 \<= w

**Definition 2.1 (meaning of a declared multiplicity).** A binder x:m t
promises that x is used at most m times at runtime: m=0 forbids runtime
use entirely (x may appear in types and refinement predicates), m=1
permits at most one use, m=w is unrestricted. This at-most reading is
what makes 0 \<= 1 \<= w sound: weakening (using fewer than promised) is
always allowed. The exactly-once reading of 4.1 — under which 0 and 1
are rightly incomparable but the published rules silently violated the
discipline — is abandoned, deliberately and visibly (D1).

**Definition 2.2 (context operations).** Contexts are maps from
variables to (m, t) pairs. Gamma1 + Gamma2 requires identical type
assignments and adds multiplicities; m \* Gamma scales every
multiplicity. **Lemma 2.3:** both distribute as in any module over a
semiring; proof is pointwise.

2.3 Typing judgements

Judgements: Gamma | Sigma |- e =\> t \! eps (synthesis) and Gamma |
Sigma |- e \<= t \! eps (checking), where Sigma is a store typing (Loc
-\> t) that is empty for source programs and grows during evaluation.
Subtyping Gamma |- t1 \<: t2 and row subsumption eps1 \<= eps2 are
auxiliary. The algorithmic checker (Annex H) implements these rules by
bottom-up usage counting: it computes, for each variable, the number of
uses (valued in M) and checks usage \<= declaration; the declarative
rules below are the specification it is tested against.

Representative rules; the complete set, including every congruence case,
is Appendix C and is normative.

(Var) m \>= 1

\------------------------------------

0Gamma, x:m t | Sigma |- x =\> t \! \<\>

(Weaken) Gamma | Sigma |- e =\> t \! eps

\------------------------------------ (any m', y fresh)

Gamma, y:m' s | Sigma |- e =\> t \! eps

(Abs) Gamma, x:m t1 | Sigma |- e \<= t2 \! eps

\----------------------------------------------------

Gamma | Sigma |- lam(x:m t1). e \<= (t1 -m-\> t2 \! eps) \! \<\>

(App) Gamma1 | Sigma |- f =\> t1 -m-\> t2 \! eps

Gamma2 | Sigma |- a \<= t1 \! \<\> (a an atom: pure)

\----------------------------------------------------

Gamma1 + m\*Gamma2 | Sigma |- f a =\> t2 \! eps

(Let) Gamma1 | Sigma |- e1 =\> t1 \! eps

Gamma2, x:m t1 | Sigma |- e2 \<= t2 \! eps

m = 0 implies eps(e1) = \<\> (erased bindings are pure)

\----------------------------------------------------

m\*Gamma1 + Gamma2 | Sigma |- let x:m = e1 in e2 \<= t2 \! eps

Notes the audit demanded. (App): the argument is an atom in ANF, hence
pure, so the side condition that effects of an erased (m=0) argument
would be discarded cannot arise; in the surface language the elaborator
let-binds effectful arguments first. (Let): the conclusion scales Gamma1
by m — this is what makes closure capture sound: binding a lambda at w
forces every resource it captures to w. (Abs): the lambda value itself
is pure; the latent row lives inside the arrow type. (Var)/(Weaken):
affine weakening is explicit, not smuggled.

2.4 Quantification (the rules 4.1 did not have)

(TyAbs) Gamma | Sigma |- v \<= t \! \<\> v a value a not in Gamma

\------------------------------------------------ (value restriction)

Gamma | Sigma |- Lam a. v \<= forall a. t \! \<\>

(TyApp) Gamma | Sigma |- x =\> forall a. t \! \<\>

\------------------------------------------------

Gamma | Sigma |- x \[s\] =\> t\[s/a\] \! \<\>

(PiIntro) Gamma, x:0 t | Sigma |- v \<= s \! \<\> v a value

\------------------------------------------------

Gamma | Sigma |- lam(x:0 t). v \<= Pi(x:0 t). s \! \<\>

(PiElim) Gamma1 | Sigma |- f =\> Pi(x:0 t). s Gamma2 |- a \<= t

\------------------------------------------------

Gamma1 + 0\*Gamma2 | Sigma |- f a =\> s\[a/x\] \! \<\>

Decisions made explicit: type variables and row variables are bound at
multiplicity 0 (they are erased; this is Atkey's fragment). Dependency
is only on 0-multiplicity values, so substitution into types never moves
runtime resources, and the erased argument a in (PiElim) costs 0\*Gamma2
= 0. Polymorphism is prenex; generalisation happens only at let with a
value right-hand side (value restriction), which is required because the
language has st. Row generalisation follows the same rule with r in
place of a. Higher-rank effect polymorphism remains out (it was Open
Problem 2 in 4.1 and stays an open problem, now honestly outside the
grammar).

2.5 Effects and handlers

effect E { op\_i : t\_i -\> s\_i } declares label E with operations

(Do) (op : ta -\> tb) in E

Gamma | Sigma |- a \<= ta \! \<\>

\------------------------------------------------

Gamma | Sigma |- do E.op a =\> tb \! \<E | eps\>

Handler clause typing (kappa is the handler discipline, 1 or w):

return(x:1 t) -\> er with Gamma\_r, x:1 t |- er \<= t' \! eps

op(x:1 ta, k:kappa (tb -1-\> t' \! eps)) -\> eo

with Gamma\_o, x:1 ta, k:kappa ... |- eo \<= t' \! eps

\=\> Gamma\_r + Gamma\_o |- handler{...} \<= Hnd\[kappa\](E, t, t') \!
\<\>

(Handle) Gamma1 | Sigma |- e =\> t \! \<E | eps\>

Gamma2 | Sigma |- h \<= Hnd\[kappa\](E, t, t') \! \<\>

kappa = w implies Gamma1 restricted to {0, w} (D2 gate)

\------------------------------------------------

Gamma1 + Gamma2 | Sigma |- handle e with h =\> t' \! eps

The continuation k is an ordinary affine (kappa=1) or unrestricted
(kappa=w) function value; deep handler semantics (the handler reinstalls
around the resumed continuation) is fixed in Appendix B. With kappa=1, k
may be invoked zero times (exception-like) or once (resumable) — the
affine reading gives both for free, which is why 4.1's three-way {0,1,w}
clause discipline collapses to two. With kappa=w the (Handle) side
condition forbids any affine-1 binding in the context of the handled
computation, so the continuation can never capture an at-most-once
resource: the audit's double-close counterexample is now ill-typed, with
error code E-305 (Appendix F). This restriction is coarse — it excludes
some safe programs — and that is the accepted price of a soundness
property we can actually prove (the refinement of the gate to a
per-capture analysis is future work, listed in §6.2).

2.6 References and the store

Ref t is an unrestricted (w) value; allocation, read, and write are
operations of the built-in effect label st. Store typing Sigma assigns
types to locations; the rules (in Appendix C) are the TAPL chapter-13
rules adapted to rows: new a : Ref t \! \<st|eps\>; get r : t \!
\<st|eps\>; put r a : Unit \! \<st|eps\>. There is no concurrency in
5.0, so no memory model is claimed (D11). The standard library provides
a State\[t\] handler implementing st by parameter-passing for code that
wants pure state.

PART III: METATHEORY

This Part states the theorems with the side conditions the audit found
missing. Proof sketches are Appendix D; full proofs are the deliverable
of the mechanisation track (Annex I, track T2). Until T2 reports, these
are **proof obligations**, and the document refuses to call them more
than that.

3.1 Statements

  - **Theorem 3.1 (Progress).** If 0Gamma | Sigma |- e =\> t \! \<\> and
    sigma : Sigma, then e is a value or there exist e', sigma', Sigma'
    \>= Sigma with (e, sigma) -\> (e', sigma').

  - **Theorem 3.2 (Preservation, with store).** If Gamma | Sigma |- e
    =\> t \! eps, sigma : Sigma, and (e, sigma) -\> (e', sigma'), then
    there exists Sigma' \>= Sigma with Gamma | Sigma' |- e' =\> t \! eps
    and sigma' : Sigma'.

  - **Theorem 3.3 (Effect containment, occurrences).** If Gamma | Sigma
    |- e =\> t \! eps and (e, sigma) -\>\* (K\[do E.op v\], sigma')
    where K contains no handler frame for E enclosing the hole, then E
    occurs in eps.

  - **Theorem 3.4 (Substitution).** If Gamma1, x:m t1 | Sigma |- e \<=
    t2 \! eps and Gamma2 | Sigma |- v \<= t1 \! \<\>, then Gamma1 +
    m\*Gamma2 | Sigma |- e\[v/x\] \<= t2 \! eps. This is the lemma whose
    4.1 analogue was false; it is provable now because Var/Weaken/Let
    implement the affine discipline they claim.

  - **Theorem 3.5 (Erasure).** Let e0 be e with all 0-multiplicity
    binders and their arguments replaced by a unit placeholder. If (e,
    sigma) -\> (e', sigma') then (e0, sigma0) -\> (e0', sigma0') or e0 =
    e0' (zero or one step — the correction the audit required).

  - **Theorem 3.6 (Multi-shot safety).** If a handler with kappa=w is
    well-typed, then no affine-1 binding occurs free in the captured
    continuation at any (op) step under it. Proof: the (Handle) gate
    plus Preservation; this is the formal content of D2.

3.2 Non-theorems

Unchanged from 4.1 and restated to keep the honesty: no completeness of
refinement checking, no decidability of full type inference (the checker
is sound and incomplete), no termination of general programs, no
compiled-code correctness. New non-theorem, owed to D1: **no leak
freedom** — affine values may be dropped; programs needing must-use
discipline should encode it with a result-token pattern (Appendix E.5
shows the idiom).

PART IV: REFINEMENTS AND SMT DISCHARGE

4.1 The fragment phi-0, quantifier-free this time

**Definition 4.1 (phi-0).** Predicates are quantifier-free formulas
over: linear integer/natural arithmetic atoms (equality, ordering,
multiplication by literal constants only), Boolean literals and
connectives, datatype constructor tests and selector equations, and
applications of user functions that have been registered as
uninterpreted (their defining equations are NOT assumed unless the
function is total and explicitly reflected, §4.4). Refinement types {x:B
| phi} are restricted to base-typed subjects.

**Theorem 4.2 (Decidability).** Validity of phi-0 obligations is
decidable: the encoding (§4.3) lands in QF\_UFDTLIA, whose decidability
is standard. This replaces 4.1's Theorem 7.2, whose proof reduced a
quantified fragment to a quantifier-free logic; under D5 the fragment is
quantifier-free by construction and the theorem is boring — which is the
point.

**Bounded quantifiers** (forall i in \[a,b). phi) are surface sugar,
admitted only when a and b are integer literals at elaboration time; the
elaborator expands them to finite conjunctions. Symbolic bounds — the
case that sank 4.1's proof and its own sorted-list example — produce
error E-506 with a fix-it suggesting a recursive Boolean predicate plus
reflection, or a proof term.

4.2 Purity by ANF

Because the core is in A-normal form, every position that reaches the
logic (refinement subject, if scrutinee, predicate argument) is an atom.
The path rule is now sound by construction:

(R-Path) Gamma |- x =\> Bool \! \<\> (x a variable)

Gamma, \[x = true\] |- e1 \<= t \! eps

Gamma, \[x = false\] |- e2 \<= t \! eps

\------------------------------------------

Gamma |- if x then e1 else e2 \<= t \! eps

(R-Intro) Gamma |- a \<= B \! \<\> Gamma |=SMT phi\[a/x\]

\------------------------------------------

Gamma |- a \<= {x:B | phi} \! \<\>

(R-Sub) Gamma |=SMT phi1 -\> phi2

\------------------------------------------

Gamma |- {x:B | phi1} \<: {x:B | phi2}

Gamma |=SMT phi is discharged by encoding the refinements and path
conditions of Gamma as hypotheses, asserting the negation of phi, and
calling the solver: UNSAT discharges, SAT yields a counter-model
rendered in diagnostics (E-505), UNKNOWN and timeout are failures
(E-502). Multiplicities never appear in the encoding; 0-multiplicity
variables MAY appear in predicates — that is what they are for, and 5.0
(unlike 4.1) has the Var-0-in-predicate rule to permit it (Appendix C,
rule R-Var0).

4.3 Encoding, solver discipline, trust

The VC encoder emits SMT-LIB 2.6, logic QF\_UFDTLIA, one (check-sat) per
obligation, with named assertions so unsat cores map back to source
spans. Solver: cvc5, version pinned in verai.lock; the lockfile records
solver hash, so reproducible builds reproduce verification verdicts —
closing the audit's gap where only PPOP pinned the solver. Proof
certificates are requested (--produce-proofs) and stored alongside the
build; checking them with an independent checker is milestone T2-b,
optional but specified, and until then the solver is in the TCB and the
documentation says so in exactly those words.

4.4 Proof terms and totality

Out-of-fragment properties use a by pf ascription, where pf inhabits
Proof(phi) via a small Curry-Howard kernel (conjunction pairing,
implication abstraction, induction principles generated per datatype).
Proof terms are checked by the core checker without SMT. Totality: a
definition marked total must be structurally recursive on a declared
argument or use the provided well-founded fix combinator; only total
functions may be reflected into the logic or used in proof terms.
Coinduction is out (D11). The totality checker is syntactic and
specified as an algorithm in §H.6 — it is one of the easiest modules and
one of the most important, since an admitted non-terminating proof term
breaks everything.

PART V: TCLP v2 — TYPED HOLES AND THE COMPILER-LLM PROTOCOL

5.1 The hole calculus (the object 4.1 forgot to define)

Extend the core with holes: e ::= ... | ?h, where each hole h carries a
goal (Gamma\_h, t\_h, eps\_h) recorded in a hole context Delta. The
judgement Delta; Gamma | Sigma |- e \<= t \! eps types partial terms;
the rule for holes is:

(Hole) (h : Gamma\_h |- t\_h \! eps\_h) in Delta Gamma\_h \<= Gamma

\---------------------------------------------------------

Delta; Gamma | Sigma |- ?h \<= t\_h \! eps\_h

**Definition 5.1 (partial program).** A TCLP session state is a pair (e,
Delta) with Delta; 0Gamma0 |- e \<= t0 \! eps0 for the session goal.
**Definition 5.2 (refinement step).** Filling hole h with a partial term
d (which may itself contain fresh holes Delta') is admissible iff
Delta', Delta - h; Gamma\_h |- d \<= t\_h \! eps\_h. **Lemma 5.3:**
admissible filling preserves well-typedness of the session state. This
is the induction engine that makes the protocol theorem provable; it
follows Hazel-style typed structure editing, cited in Appendix I.

5.2 Protocol

Six message kinds as in 4.1 (GenerationRequest, ContextReply,
CandidateChunk, CheckReply, Commit, Done), JSON envelopes in Appendix F,
but with two semantic changes. First, a CandidateChunk is a proposed
filling of a named hole, not an undefined text prefix; the server parses
it into a partial term or rejects with E-101..E-203. Second, CheckReply
returns: the verdict; on failure the failed rule, expected goal, and
unsat core or counter-model when SMT was involved; and up to N
alternative admissible fillings ranked by AST-size cost, each one a
filling the server has already checked (witness-checked, not
proof-carrying — the server is trusted, the term, not a hash, is
returned, and the client MAY re-submit it verbatim). The state machine
and transition table (Appendix F.2) are regenerated from a single source
of truth in the implementation so the 4.1 diagram/table divergence
cannot recur; invariant I-1 (Commit only after WellTyped on the same
hole) is machine-checked in the server.

**Theorem 5.6 (Session soundness).** Every reachable session state is
well-typed in the hole calculus; a session reaching Done has empty Delta
and yields a closed well-typed term. Proof: induction on protocol steps
using Lemma 5.3; the final whole-program re-check remains as defence in
depth against implementation bugs, and is now labelled as such rather
than as part of the argument.

5.3 Generation modes, stated without optimism

Baseline mode (normative): commit-boundary checking — the LLM proposes
hole fillings as text, the server checks them. This works against any
LLM API in 2026 and is the mode used for the C-1 experiment, so the
project's central measurement does not depend on logit access. Mask mode
(optional): for engines exposing per-step logit processors (open-weight
serving stacks), the server provides a token mask computed from the
parser/typing state. The mask is **explicitly over-approximate**: exact
masking is equivalent to deciding inhabitation of the goal type, which
is undecidable for this calculus; the specification therefore requires
only that the mask never excludes a token that begins some admissible
filling (no false negatives), and §H.7 gives the grammar-level
approximation actually computed. The 4.1 analogy to LR table lookup is
retracted. Refinement obligations are deferred to commit boundaries in
both modes; latency budgets are configuration, not specification.

5.4 What TCLP does not do

Unchanged in substance from 4.1 §9.8 and kept short: TCLP guarantees
well-typedness of what is committed, nothing about intent, asymptotics,
or refinement-level correctness beyond what phi-0 catches at boundaries.
The honest one-line pitch for the whole project: TCLP turns 'the model
compiles its code eventually' into 'every committed increment
type-checks, with typed feedback in between' — and whether that is worth
anything is exactly Conjecture C-1, measured at M3.

PART VI: LIMITATIONS AND OPEN PROBLEMS

6.1 Known costs of the 5.0 decisions

Affine, not linear: no leak freedom (the idiom in E.5 partially
compensates). The D2 multi-shot gate is coarse: it rejects safe programs
where the captured affine resource is fully used before the first
resume. Prenex polymorphism excludes higher-rank effect abstractions.
phi-0 without symbolic-bound quantifiers pushes sortedness-style
invariants to reflected predicates plus proof terms — heavier for users,
honest about what the solver can decide. No FFI means no real workloads
beyond the experiment corpus in this phase.

6.2 Open problems carried forward

OP-1: a per-capture analysis to refine the D2 gate (likely a modal or
frame-typing discipline; publishable if solved). OP-2: lifetimes/regions
sound under captured continuations. OP-3: higher-rank effect
polymorphism (unchanged from 4.1). OP-4: principled symbolic-bound
quantifier support via the array property fragment with enforced guard
syntax. OP-5: exact masking complexity bounds for mask mode. Each is
research; none blocks the milestones of Annex I.

6.3 Document map

What follows: Appendices A-G are the formal core of the specification
(grammar, semantics, typing rules, proof obligations, examples, protocol
schemas, bibliography) — stable across the phase. Annexes H and I are
the implementation contract and the milestone plan — normative for phase
5.0, revised by sprint, and designed to be handed to an AI coding agent
together with the repository's CLAUDE.md (whose required content is
fixed in §H.0).

APPENDIX A: SURFACE GRAMMAR (ASCII-FIRST)

The surface syntax is ASCII; Unicode forms (w as omega, \<\> brackets,
etc.) are accepted as aliases by the lexer but never required. This
kills the 4.1 ambiguity where the grammar mixed notations.

ident ::= letter (letter | digit | '\_' | '\\'')\*

tyid ::= upper (letter | digit)\*

mult ::= '0' | '1' | 'w'

ty ::= btype | ty '-' mult '-\>' ty ('\!' row)?

| '(' ty ',' ty ')' | ty '+' ty

| '{' ident ':' btype '|' pred '}'

| 'forall' tyvar+ '.' ty | 'Pi' '(' ident ':' '0' ty ')' '.' ty

| 'Ref' ty | 'Cap' '\[' ident '\]' | 'List' ty | tyid ty\*

btype ::= 'Int' | 'Nat' | 'Bool' | 'Str' | 'Unit'

row ::= '\<' '\>' | '\<' label (',' label)\* ('|' ident)? '\>'

pred ::= patom | pred '&&' pred | pred '||' pred | '\!' pred | pred
'=\>' pred

| 'forall' ident 'in' '\[' expr ',' expr ')' '.' pred (literal bounds
only)

patom ::= expr cmp expr | 'true' | 'false' | '(' pred ')'

cmp ::= '=' | '\!=' | '\<' | '\<=' | '\>' | '\>='

expr ::= ident | literal | expr expr | expr '\[' ty '\]'

| 'fn' '(' param (',' param)\* ')' ('-\>' ty)? '=\>' expr

| 'let' ident (':' mult? ty)? '=' expr 'in' expr

| 'if' expr 'then' expr 'else' expr

| 'match' expr 'with' ('|' pat '=\>' expr)+ 'end'

| 'do' tyid '.' ident expr | 'handle' expr 'with' expr

| 'new' expr | 'get' expr | 'put' expr expr

| expr 'by' expr | '(' expr ')' | expr binop expr

param ::= ident ':' mult? ty

pat ::= ident | literal | '(' pat ',' pat ')' | tyid pat\* | '\_'

handler ::= 'handler' ('multishot')? '{' 'return' ident '=\>' expr

(';' ident '(' ident ',' ident ')' '=\>' expr)\* '}'

decl ::= 'export'? 'total'? 'def' ident '(' param\* ')' (':' ty ('\!'
row)?)? '=' expr

| 'type' tyid tyvar\* '=' ty

| 'effect' tyid '{' (ident ':' ty '-\>' ty)\* '}'

| 'module' modpath | 'import' modpath ('(' identlist ')')?

APPENDIX B: OPERATIONAL SEMANTICS

B.1 Configurations and frames

Configuration: (e, K, sigma) K a stack of frames, sigma : Loc -\> v

F ::= AppArg(f) | LetBody(x, m, e2) | IfBranch(e1, e2)

| MatchArms(arms) | DoArg(L.op) | HandleFrame(h)

| PutLoc(l) | BinopL/R(...)

B.2 Reduction rules (complete)

(beta) (fn(x:m t) =\> e) v , K, sigma -\> e\[v/x\], K, sigma

(let-v) let x:m = v in e2 , K, sigma -\> e2\[v/x\], K, sigma

(if-t/f) if true/false then e1 else e2 -\> e1 / e2

(match) match (Ci vbar) with arms -\> ei\[vbar/xbar\]

(tyapp) (Lam a. v)\[t\] -\> v\[t/a\] (likewise rows)

(pi-app) (fn(x:0 t) =\> v) a -\> v\[a/x\] (a erased at runtime)

(ret) handle v with h , K -\> h.return(v), K

(op) handle E\_ctx\[do E.op v\] with h , K, sigma

\-\> h.op(v, k), K, sigma

where E\_ctx contains no HandleFrame for label E around the hole,

and k = fn(y) =\> handle E\_ctx\[y\] with h (deep handler)

(resume) k v proceeds as ordinary application of the closure k

(new) new v, K, sigma -\> l, K, sigma\[l := v\] (l fresh)

(get) get l, K, sigma -\> sigma(l), K, sigma

(put) put l v, K, sigma -\> unit, K, sigma\[l := v\]

(by) a by pf -\> a (proofs erase)

Congruence: each frame F pushes on K when its redex position is not a

value and pops filling the hole when it becomes one. Full table in code,

crate verai-eval, rendered to docs by \`veraic doc-rules\` (single
source).

Note on (op): the captured continuation k reinstalls the handler (deep
semantics). The runtime tags k with kappa; a kappa=1 closure sets a
consumed flag on first call and traps on reuse (E-902 runtime assertion)
— unreachable if the checker is correct, kept as defence in depth.

B.3 Stuckness

A configuration is stuck iff the expression is not a value, no rule
applies, and K is empty or its top frame cannot be filled. Theorem 3.1
asserts well-typed closed terms at empty row are never stuck; the PT-2
property test probes this continuously.

B.4 Row unification (Leijen-style, complete)

unify(\<\>, \<\>) = ok

unify(r, eps) = bind r := eps if r not in tails(eps), else fail (occurs)

unify(eps, r) = symmetric

unify(\<L|eps1\>, eps2) =

rewrite eps2 to the form \<L|eps2'\> by:

\- if L occurs in the explicit labels of eps2 (first occurrence,

duplicates respected positionally): rotate it to the front;

\- else if tail(eps2) is a row variable r: bind r := \<L|r'\> (r'
fresh),

yielding eps2' with tail r';

\- else fail (label absent from closed row).

then unify(eps1, eps2').

Equivalence: rows are equal up to permutation of DISTINCT labels;

duplicate labels keep relative order (innermost-handler discipline).

Subsumption eps1 \<= eps2 iff every label occurrence of eps1 maps

injectively into eps2 and tails unify after rewriting.

APPENDIX C: TYPING RULES (NORMATIVE, COMPLETE)

Rules already displayed in Parts II, IV, V are normative as displayed:
(Var), (Weaken), (Abs), (App), (Let), (TyAbs), (TyApp), (PiIntro),
(PiElim), (Do), (Handle), handler clause typing, (R-Path), (R-Intro),
(R-Sub), (Hole). The remainder:

(Const) lit : B per signature 0Gamma | Sigma |- lit =\> B \! \<\>

(Loc) Sigma(l) = t 0Gamma | Sigma |- l =\> Ref t \! \<\>

(Pair) Gamma1 |- a1 \<= t1 \! \<\> Gamma2 |- a2 \<= t2 \! \<\>

\-\> Gamma1+Gamma2 |- (a1,a2) =\> (t1,t2) \! \<\>

(MatchPair) Gamma1 |- a =\> (t1,t2) \! \<\>

Gamma2, x:1 t1, y:1 t2 |- e \<= s \! eps

\-\> Gamma1+Gamma2 |- match a with (x,y) =\> e \<= s \! eps

(Inl/Inr) Gamma |- a \<= t1 \! \<\> -\> Gamma |- inl a =\> t1+t2 \! \<\>
(sym.)

(MatchSum) Gamma1 |- a =\> t1+t2 \! \<\>

Gamma2, x:1 t1 |- e1 \<= s \! eps Gamma2, y:1 t2 |- e2 \<= s \! eps

\-\> Gamma1+Gamma2 |- match a with inl x=\>e1 | inr y=\>e2 \<= s \! eps

(MatchData) as MatchSum, binders at the multiplicities declared by the

constructor signature (default 1).

(New) Gamma |- a \<= t \! \<\> -\> Gamma |- new a =\> Ref t \!
\<st|eps\>

(Get) Gamma |- a \<= Ref t \! \<\> -\> Gamma |- get a =\> t \!
\<st|eps\>

(Put) Gamma1 |- a1 \<= Ref t \! \<\> Gamma2 |- a2 \<= t \! \<\>

\-\> Gamma1+Gamma2 |- put a1 a2 =\> Unit \! \<st|eps\>

(By) Gamma |- a \<= B \! \<\> Gamma |- pf \<= Proof(phi\[a/x\]) \! \<\>

\-\> Gamma |- a by pf \<= {x:B | phi} \! \<\>

(R-Var0) x:0 {y:B|phi} or x:0 B in Gamma =\> x may occur in predicates

and types; never in runtime positions (else E-302).

(R-Elim) Gamma |- a =\> {x:B|phi} \! eps -\> Gamma |- a =\> B \! eps

(Sub) Gamma |- e =\> t' \! eps' t' \<: t eps' \<= eps

\-\> Gamma |- e \<= t \! eps

Subtyping:

(S-Refl) t \<: t

(S-Arrow) t1' \<: t1 t2 \<: t2' eps \<= eps' m \<= m' (usage order)

\-\> t1 -m-\> t2 \! eps \<: t1' -m'-\> t2' \! eps'

Gloss, fixed: a function that uses its argument at most m times

may be used where a budget of m' \>= m uses is offered.

(S-Pair/S-Sum) componentwise. (S-Ref) via (R-Sub). No S-Trans rule:

transitivity is a derived property (checker is syntax-directed).

Totality side-conditions: as Part IV §4.4 / Annex H §H.6.

APPENDIX D: PROOF OBLIGATIONS AND SKETCHES

Status labels are explicit: \[SKETCH\] = argued on paper here; \[T2\] =
to be mechanised; nothing is labelled proved until T2 reports.

  - **D.1 Progress \[SKETCH, T2\].** Induction on typing. The Do case at
    empty row is vacuous as in 4.1; the Handle case uses the frame
    decomposition of B.2(op), which is now stated as a lemma (unique
    decomposition of E\_ctx) rather than assumed.

  - **D.2 Preservation \[SKETCH, T2\].** Induction on reduction, using
    Substitution (Thm 3.4) and store extension Sigma' \>= Sigma for
    (new). The (op) case requires the continuation typing lemma: if the
    configuration decomposes as handle E\_ctx\[do E.op v\] with h, then
    k = fn(y) =\> handle E\_ctx\[y\] with h checks at tb -1-\> t' \! eps
    in the ambient context, with kappa=w additionally using the D2 gate
    to ensure no affine-1 binding occurs free in E\_ctx. This lemma is
    stated in full (D.2.1) — it was the silent hole at the centre of
    4.1.

  - **D.3 Effect containment \[SKETCH, T2\].** Occurrence-based
    induction on -\>\*; the only row-relevant steps are (op) and (ret),
    and both preserve the invariant that unhandled occurrences are
    listed in the row.

  - **D.4 Refinement soundness \[SKETCH\].** Relative to solver
    soundness on QF\_UFDTLIA, as Claim V3. The encoding correctness
    obligation (Gamma encoding agrees with the operational semantics of
    atoms) is discharged by construction for atoms — this is what ANF
    buys.

  - **D.5 TCLP session soundness \[SKETCH\].** Induction on protocol
    steps via Lemma 5.3; mechanisable cheaply because the hole calculus
    is small.

D.6 The four simplifier rewrites

Each rewrite states its premises checked at apply time; contextual
equivalence arguments are one page each in the repository
(docs/rewrites/), and CI fails if a rewrite file lacks its proof
document.

  - **RW-1 beta-value:** (fn(x:m t) =\> e) v \~ e\[v/x\]. Premise: none
    beyond typing. By (beta) and determinism.

  - **RW-2 pure let inline:** let x:m = v in e \~ e\[v/x\], v a value.
    By (let-v).

  - **RW-3 dead pure let:** let x:m = e1 in e2 \~ e2 when x not free in
    e2 and e1 : t \! \<\> and e1 total-marked or a value. Premise
    excludes diverging e1 (the 4.1 S-8 missed this).

  - **RW-4 constant fold:** literal binop literal \~ literal result, per
    the arbitrary-precision Int/Nat semantics fixed in §2.1 (the
    overflow ambiguity of 4.1 S-10 does not exist here).

APPENDIX E: EXAMPLE PROGRAMS (ALL MUST PASS AT M2)

\-- E.1 safe division (path refinement)

def safeDiv(n: Int, d: {d: Int | d \!= 0}) : Int = n / d

def use(x: Int, y: Int) : Int =

if y = 0 then 0 else safeDiv(x, y) -- branch carries y \!= 0

\-- E.2 counter effect, at-most-once handler

effect Counter { tick : Unit -\> Unit; read : Unit -\> Nat }

def prog() : Nat \! \<Counter\> =

let \_ = do Counter.tick () in

let \_ = do Counter.tick () in do Counter.read ()

\-- E.3 affine file token (double-use rejected: E-301)

def good(cap: w Cap\[IO\]) : Unit \! \<io\> =

let h:1 = openFile("a.txt", cap) in closeFile(h)

\-- closeFile(h); closeFile(h) -- would be E-301

\-- E.4 multishot gate (the audit counterexample, now ill-typed: E-305)

effect Choice { pick : List Int -\> Int }

\-- handle (let h:1 = openFile(...) in ...) with multishotHandler --
E-305

\-- E.5 must-use idiom under affinity (leak made loud, not impossible)

def withFile(cap: w Cap\[IO\], f: (FileH -1-\> (Int, CloseTok) \!
\<io\>))

: Int \! \<io\> = ... -- caller must surrender a CloseTok to finish

\-- E.6 sortedness via reflected predicate + proof term (phi-0 honest)

total def sorted(xs: List Int) : Bool = match xs with ...

def insert(x: Int, xs: {l: List Int | sorted(l) = true})

: {l: List Int | sorted(l) = true} = ... by insertPreservesSorted(x, xs)

\-- E.7 erased index in a predicate (R-Var0 at work)

def index(n: 0 Nat, xs: Vec n Int, i: {k: Nat | k \< n}) : Int = ...

\-- E.8 polymorphic effect row (rank-1)

def twice\[a, r\](f: (Unit -1-\> a \! r)) : (a, a) \! r = (f (), f ())

APPENDIX F: TCLP SCHEMAS AND DIAGNOSTIC CODES

F.1 Envelope and payloads

{ "id": uuid, "session": uuid, "kind": K, "payload": {...} }

K in { GenerationRequest, ContextReply, CandidateChunk, CheckReply,

Commit, Done, Error }

ContextReply.payload: { holes: \[ { id, expected\_type, effect\_row,

context: \[ {name, type, mult} \], cost\_budget } \] }

CandidateChunk.payload: { hole: id, text: string }

CheckReply.payload: { hole: id, status: WellTyped|IllTyped,

diagnostic?: { code, rule, expected, actual, span, countermodel? },

alternatives?: \[ { term\_text, new\_holes: \[...\], cost } \] }

Commit.payload: { hole: id, choice: self|alt\_index }

F.2 State machine (single source of truth)

INIT --GenerationRequest--\> CONTEXT

CONTEXT --ContextReply--\> AWAIT

AWAIT --CandidateChunk--\> CHECK

CHECK --CheckReply(WellTyped)--\> COMMITTABLE

CHECK --CheckReply(IllTyped)--\> AWAIT

COMMITTABLE --Commit--\> (Delta empty ? FINAL : CONTEXT)

FINAL --Done--\> END any state --Error--\> END

Invariant I-1: Commit only from COMMITTABLE, for the checked hole.

Invariant I-2: Done only from FINAL after whole-term re-check.

F.3 Diagnostic codes (delta from 4.1)

The 4.1 code table is retained where still meaningful, with these
changes: E-304 (omega-context required) retired; **E-305 added**: affine
binding crosses a multishot handler boundary (finding F-01). **E-506
added**: bounded quantifier with non-literal bounds (finding F-05).
**E-507**: totality check failed. E-6xx capability codes reduce to E-601
(capability parameter missing). E-9xx PPOP codes retired with PPOP;
E-902 reused for the one-shot runtime trap. Every code maps to at least
three golden tests (§H.8).

APPENDIX G: BIBLIOGRAPHY (LOAD-BEARING ONLY)

Atkey 2018 (QTT); McBride 2016; Bernardy et al. 2018 (Linear Haskell —
the at-most precedent); Leijen 2014, 2017 (rows, Koka); Plotkin-Power
2003; Kammar-Lindley-Oury 2013; Pierce-Turner 2000 and
Dunfield-Krishnaswami 2013 (bidirectional); Rondon-Kawaguchi-Jhala 2008
and Vazou et al. 2014 (refinements); Barrett et al. 2022 (cvc5); Barbosa
et al. 2022 (cvc5 proofs/Alethe); Omar et al. 2017-2019 (Hazel typed
holes — the basis of Part V); Brady 2021 (Idris 2); Swamy et al. 2016
(F\*); Lattner-Adve 2004 (LLVM, future phases); Pierce 2002 (TAPL ch.
13, store typing). The 40-entry list of 4.1 remains valid background;
this list is what the proofs actually lean on.

ANNEX H: IMPLEMENTATION CONTRACT (NORMATIVE FOR PHASE 5.0)

This annex is written to be executed by an AI coding agent (Claude
Code). It fixes the kickoff protocol, the workspace layout, the
responsibility and public interface of each crate, the core data
structures, the key algorithms, and the acceptance tests. Where the
agent has discretion, the text says so; everything else is normative.

H.0 Kickoff protocol for the implementing agent

  - **Read order:** this annex first; then Appendix C (the rules you
    implement); then Appendix B (the machine you implement); then Parts
    II-V for rationale. Examples in Appendix E are executable acceptance
    criteria, not illustrations.

  - **Normativity hierarchy when texts conflict:** Appendix C rules \>
    Appendix B rules \> Part II-V prose \> examples. Any conflict found
    is itself a deliverable: record it in DECISIONS.md with the chosen
    resolution and flag it in the next status report.

  - **Ambiguity protocol:** if a needed detail is unspecified, choose
    the simplest implementation consistent with the rules, record the
    choice in DECISIONS.md (dated, one paragraph, alternatives
    considered), and continue. Never silently invent semantics for
    typing or reduction — those two domains require a DECISIONS.md
    entry.

  - **Test integrity:** never weaken, delete, or special-case a failing
    test to make CI pass. A failing audit-regression test (F-01..F-10)
    is a stop-the-line event.

  - **Repository must contain a CLAUDE.md** with: build/test commands,
    crate map, the normativity hierarchy above, the ambiguity protocol,
    and the current milestone's Definition of Done. A reference
    CLAUDE.md ships with this specification.

H.1 Workspace layout (Rust, cargo workspace)

verai/

CLAUDE.md agent contract (see H.0)

DECISIONS.md append-only decision log

crates/verai-syntax lexer (logos), recursive-descent parser, surface
AST,

spans, pretty-printer. No semantic knowledge.

crates/verai-core core AST (ANF, holes), substitution, de Bruijn

internally, named printing.

crates/verai-elab surface -\> core: ANF transform, let-multiplicity

inference, bounded-quantifier expansion, desugaring.

crates/verai-types bidirectional checker: usage accounting, row unifier,

subtyping, hole contexts Delta. Pure (no I/O).

crates/verai-smt VC generation, SMT-LIB emission, cvc5 driver,

unsat-core mapping, certificate storage.

crates/verai-eval small-step interpreter + big-step fast path,

tested for agreement.

crates/verai-simplify the four rewrites RW-1..RW-4 + premise checks.

crates/verai-tclp JSON-RPC server; sessions; state machine from a

declarative const table (single source of truth).

crates/veraic CLI: check | run | repl | vc | tclp-serve | bench.

testsuite/ golden files, one directory per error code.

experiments/c1/ the C-1 harness (Annex I, §I.4).

H.2 Core data structures (normative shapes)

Field names and exact derives are agent discretion; the shapes, and the
law tests on them, are not.

pub enum Mult { Zero, One, Many } // semiring of Def 2.2

impl Mult { fn add(self, o: Mult) -\> Mult; // 1+1 = Many, Many absorbs

fn mul(self, o: Mult) -\> Mult; // 0 absorbs, 1 identity

fn leq(self, o: Mult) -\> bool } // usage order 0\<=1\<=w

pub struct Row { pub labels: Vec\<Label\>, // multiset; duplicates
legal,

pub tail: Option\<RowVar\> } // relative order of dups kept

pub enum Type {

Base(BaseTy),

Arrow { arg: Box\<Type\>, m: Mult, ret: Box\<Type\>, row: Row },

Forall(TyVar, Box\<Type\>), ForallRow(RowVar, Box\<Type\>),

Pi { x: Var, dom: Box\<Type\>, cod: Box\<Type\> }, // x at Mult::Zero
only

Pair(Box\<Type\>, Box\<Type\>), Sum(Box\<Type\>, Box\<Type\>),

Refined { base: BaseTy, x: Var, pred: Pred },

RefCell(Box\<Type\>), Cap(Perm), Data(DataId, Vec\<Type\>),

}

pub enum Atom { Var(Var), Lit(Lit) }

pub enum Term { // A-normal form (Part II §2.1)

Atom(Atom), Lam { x: Var, m: Mult, ty: Type, body: Box\<Term\> },

App { f: Atom, a: Atom }, TyApp { f: Atom, arg: TyOrRow },

Let { x: Var, m: Mult, rhs: Box\<Term\>, body: Box\<Term\> },

If { c: Atom, t: Box\<Term\>, e: Box\<Term\> },

Match { scrut: Atom, arms: Vec\<Arm\> },

Do { label: Label, op: OpName, arg: Atom },

Handle { body: Box\<Term\>, handler: Atom },

New(Atom), Get(Atom), Put(Atom, Atom),

By { a: Atom, pf: Atom }, Hole(HoleId),

}

pub struct Usage(FxHashMap\<Var, Mult\>); // add/scale via semiring

pub struct Ctx { bindings: Vec\<(Var, Mult, Type)\> } // ordered,
shadowing

pub struct Delta(FxHashMap\<HoleId, Goal\>); // Goal = (Ctx, Type, Row)

pub struct Diag { code: Code, span: Span, msg: String,

notes: Vec\<Note\>, countermodel: Option\<Model\> }

// checker public API (crate verai-types):

pub fn infer(ctx:\&Ctx, d:\&mut Delta, st:\&Sigma, e:\&Term)

\-\> Result\<(Type, Row, Usage), Diag\>;

pub fn check(ctx:\&Ctx, d:\&mut Delta, st:\&Sigma, e:\&Term, ty:\&Type,
row:\&Row)

\-\> Result\<Usage, Diag\>;

pub fn subtype(ctx:\&Ctx, smt:\&mut dyn SmtOracle, t1:\&Type, t2:\&Type)

\-\> Result\<(), Diag\>;

pub fn row\_unify(r1:\&Row, r2:\&Row, s:\&mut RowSubst) -\> Result\<(),
Diag\>;

Law tests (mandatory, property-based): Mult add/mul satisfy the semiring
axioms exhaustively (27 cases each, just enumerate); Usage add/scale
distribute; row\_unify is symmetric on success and respects the B.4
specification on a generated corpus.

H.3 Elaboration contract

Surface to core: (1) desugar; (2) ANF-transform — every non-atomic
argument, scrutinee, and refinement subject is let-bound; (3) infer let
multiplicities by usage counting with a w default unless usage is 0 or 1
(the inferred value is reported in hover); (4) expand literal-bound
quantifiers (non-literal bounds: E-506); (5) insert TyApp/row
instantiations solved by unification. The elaborator must be total and
must produce core terms that type-check whenever it does not error:
property test PT-1 fuzzes surface terms and asserts the implication.

H.4 Interpreter

Small-step machine over (e, K, sigma) with the frames of Appendix B.1;
handler capture reifies the continuation as a closure tagged with kappa;
kappa=1 closures set a consumed flag on first resume and trap with E-902
on reuse (defence in depth; unreachable if the checker is sound).
Big-step evaluator is the fast path; differential test DT-1 runs both on
the whole golden corpus and asserts identical observables. Built-ins:
console I/O and a clock behind effect label io and a Cap\[IO\] parameter
to main. No FFI (D11).

H.5 SMT layer

One obligation = one cvc5 invocation: (set-logic QF\_UFDTLIA), named
assertions (vc\_\<file\>\_\<line\>\_\<n\>), default timeout 2 s, memory
cap, results cached by obligation hash. UNKNOWN/timeout/crash = E-502,
never acceptance (fuzz test FT-2 kills the solver mid-query and asserts
E-502). Counter-models map back to source bindings for E-505.
Certificates stored under target/vc/ when produced. Solver binary hash
pinned in verai.lock.

H.6 Totality checker

Syntactic: build the call graph; for each total function require
lexicographic structural descent on declared arguments (subterm ordering
from match) or use of fix\_wf with a phi-0-provable measure decrease.
Reject with E-507 otherwise. No coinduction. Target \~600 lines; do not
be clever.

H.7 TCLP server

JSON-RPC methods: tclp/start, tclp/context, tclp/candidate, tclp/commit,
tclp/done, tclp/abort; payload schemas in Appendix F.1. Sessions are
persistent checker states (core term + Delta + caches). The transition
table of Appendix F.2 is a const array; the state-machine interpreter
and the rendered docs both derive from it, so diagram/table divergence
(a 4.1 defect) is structurally impossible. Mask mode: token-level
legality against the lexer/parser automaton plus a cheap type-shape
filter (expected base type vs literal token class, in-scope identifier
filter); the code carries a comment, quoted by the docs, stating the
approximation. The C-1 experiment uses baseline mode only.

H.8 Testing policy

  - Golden corpus: at least 250 programs at M2, each annotated with
    expected verdict (accept, or a specific error code) and, when
    running, expected output. Every diagnostic code in Appendix F.3 has
    at least 3 triggering programs.

  - Property tests: PT-1 (elaborator soundness, §H.3); PT-2 (generated
    well-typed terms never get stuck in 10k steps — a cheap Progress
    probe); PT-3 (usage maps respect semiring laws under random context
    splits).

  - Differential tests: DT-1 (small-step vs big-step); DT-2 (checker vs
    a slow, direct transcription of the declarative rules of Appendix C
    on all terms up to size 30 — the rule-faithfulness oracle).

  - Audit regression directory: one named test per finding F-01..F-10
    demonstrating the 5.0 behaviour (F-01: double-close program fails
    with E-305; F-03: arrow-variance test; F-05: symbolic-bound
    quantifier fails with E-506; etc.). These tests may never be
    weakened (H.0).

H.9 Definition of Done (per crate) and conventions

A crate is done when: public API documented (rustdoc, all items); no
clippy warnings at the workspace pedantic baseline; tests listed for it
in H.8 green; fuzz/property tests run in CI at reduced iterations; and a
SPEC\_MAP.md in the crate maps each public function to the spec rule(s)
it implements — the traceability artefact that lets a reviewer (or the
mechanisation track) audit rule-by-rule. All diagnostics flow through
the single Diag type; no panics in library crates (Result everywhere);
unsafe code is forbidden in all crates except (potentially) verai-eval,
and there only with a DECISIONS.md entry.

ANNEX I: MILESTONE PLAN AND RESEARCH GATE (NORMATIVE FOR PHASE 5.0)

I.1 Tracks

Track T1 (critical path): the implementation, milestones M0-M4. Track T2
(parallel, non-blocking): mechanisation of Parts II-III in Lean 4 — T2-a
core soundness, T2-b SMT certificate checker. T2 informs but does not
block T1; if T2-a finds a calculus bug it is a spec defect with priority
over features. There is no Phase B and no multi-year vision in this
document: what happens after week 26 is decided by the I.3 gate, on
data.

I.2 Milestones with Definition of Done

  - **M0 (weeks 1-4): syntax.** verai-syntax, verai-core,
    pretty-printer. DoD: parse-print-parse fixpoint on 100 programs;
    corpus seed of 50 programs; CI green.

  - **M1 (weeks 5-11): types and evaluation.** verai-elab, verai-types
    (no refinements), verai-eval; rows, handlers with the D2 gate,
    polymorphism, store. DoD: DT-1/DT-2 green; audit regressions F-01,
    F-02, F-03, F-04, F-06 green; examples E.2, E.3, E.8 pass.

  - **M2 (weeks 12-17): refinements.** verai-smt, phi-0, proof terms,
    totality. DoD: golden corpus at 250+; examples E.1-E.8 verify; F-05,
    F-07 regressions green; VC latency p95 \< 200 ms on corpus; C-1
    protocol document frozen (I.4) before any generation runs.

  - **M3 (weeks 18-22): TCLP and the C-1 measurement.** verai-tclp, hole
    calculus in checker, experiment harness. DoD: Theorem 5.6 invariants
    machine-checked in the server; the pre-registered C-1 run is
    complete and written up, whatever it says.

  - **M4 (weeks 23-26): hardening and report.** Diagnostics quality
    pass, hover/diagnostics LSP-lite, docs, technical report with the
    C-1 result and T2 status. DoD: a third party can clone, build, and
    reproduce the C-1 numbers from the lockfile.

I.3 The gate

Decision rule, fixed now to prevent motivated reasoning later: if C-1
shows the pre-registered effect (I.4), the project earns a 5.1 design
cycle (candidate features: FFI, regions done right, PPOP revival,
capability enrichment). If it does not, the honest options are: ship the
checker+TCLP as a library experiment for an existing language, or stop.
The language does not proceed to a multi-year programme on vibes; that
was the 4.1 disease.

I.4 Pre-registered C-1 experiment

Population: 120 function-synthesis tasks (types, rows, phi-0 contracts)
stratified easy/medium/hard, frozen at M2, hash-pinned. Conditions: (A)
unconstrained single-shot generation into VERAI surface syntax; (B)
naive retry loop with raw error text, budget 6 attempts; (C) TCLP
baseline mode, same token budget as B. Models: at least two distinct
frontier models via API. Metrics: well-typed yield (primary),
contract-satisfying yield, tokens to first success, distinct-error
progress ratio (the C-2 anti-loop metric). Analysis: paired per-task
comparison, bootstrap CIs. Success threshold, pre-registered: C improves
well-typed yield over B by \>= 15 percentage points absolute with
non-overlapping 95% CIs, on both models. Full protocol in
experiments/c1/PROTOCOL.md, written at M2, before any generation runs.

I.5 Reporting

Weekly STATUS.md commit: milestone burn-down, DECISIONS.md delta, test
counts (golden/property/regression), open spec defects. The status file
is part of the repository history, so the project's narrative is
auditable after the fact — the same discipline the spec demands of its
own claims.

FINAL NOTE

VERAI 5.0 is smaller than 4.1 in every dimension except the ones that
matter: every rule needed to implement it is written down, every theorem
is labelled with its real status, the one unsound interaction is
excluded by a visible gate rather than hidden by omission, and the
project's continuation is conditioned on a pre-registered measurement
scheduled 22 weeks out. If C-1 fails, this document will have cost six
months instead of six years. If it succeeds, there is finally a reason
to write 5.1.
