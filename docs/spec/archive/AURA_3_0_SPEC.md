**AURA 3.0**

A Verified UI Language on the VERAI 5.0 Core

*Implementation-Ready Specification — Full Rewrite Superseding AURA 2.1*

Version 3.0 — June 2026

*Design principle: the product layer of 2.1 survives; the formal layer
is rebuilt on a foundation that survived its own audit. Every artefact
this document cites is in this document.*

PART 0: WHY 3.0 IS A REWRITE, NOT A PATCH

AURA 2.1 was audited in June 2026 (companion document:
Auditoria\_AURA\_2\_1). Three blocking findings: (A-01) its formal
foundation, VERAI 4.1, had itself been audited, found unsound in its
central claim, and replaced by VERAI 5.0 — every subsystem AURA 2.1
inherits verbatim (exact-once multiplicities, multi-shot handlers, PPOP,
TACM, witness-hash TCLP) was retired or rebuilt; (A-02) every formal
appendix AURA 2.1 cites (grammar, typing rules, composition-law proofs)
does not exist in the document, and Parts XV-XVIII are missing entirely;
(A-03) TCLP-UI accepted LLM suggestions on a hash without re-checking,
placing the LLM inside the trusted base of a language that advertises
XSS-by-construction. Seven further major findings covered an undefinable
acyclicity theorem, a false claim that FSM composition preserves
reachability, an unfounded decidability claim built on undecidable
string theories, an unstated assumption set behind contrast soundness, a
category error using multiplicities as event-firing discipline, and an
impossible 6-month window between research and three production pilots.

What the audit also found: the product layer of AURA 2.1 is the
strongest in the family — honest self-assessment, compiler cost model,
typed telemetry, Storybook/Playwright co-generation, degradation
contracts, a public benchmark commitment, and Jira-ready epics. AURA 3.0
therefore keeps the product and rebuilds the formality: it is a UI layer
**elaborated into the VERAI 5.0 core (lambda-QER5)**, never an extension
of it, and every formal artefact it cites is inside this document.

0.1 Design Decision Register

  - **D1 (resolves A-01). Foundation is VERAI 5.0, by elaboration.**
    Signals, FSMs, components, and VDOM are datatypes and effect labels
    of lambda-QER5; AURA surface syntax elaborates into core terms. AURA
    inherits VERAI 5.0's decision register wholesale: affine
    multiplicities (at-most semantics, 0 \<= 1 \<= w), one-shot handlers
    with the D2 multishot gate, quantifier-free phi-0, typed-holes TCLP
    v2, no PPOP, no TACM. VERAI theorems apply to AURA programs because
    AURA programs ARE core terms after elaboration; the only new proof
    obligation is that elaboration is type-preserving (Theorem 2.4).

  - **D2 (resolves A-09). Multiplicity is for resource tokens; firing
    discipline is for FSMs.** Multiplicity-1 values: subscription
    tokens, focus-trap tokens, route-transaction tokens — things that
    must not be duplicated. Double-submit prevention is modelled where
    it semantically lives: the form FSM (state Submitting ignores Submit
    events), with a generated Playwright test asserting it.
    Single-writer-per-tick is a runtime invariant of the scheduler with
    a trap and a soak test, not a static multiplicity. The 2.1
    conflation is retired.

  - **D3 (resolves A-06). Accessibility by evaluation and tree checking,
    SMT only where it pays.** Design tokens are compile-time literals,
    so WCAG 2.2 contrast (1.4.3, 1.4.11) is checked by evaluating the
    relative-luminance formula — no solver, no custom theories. Heading
    order (1.3.1), ARIA nesting and name-role-value (4.1.2), and
    focus-visible (2.4.7) are syntactic checks over the typed VDOM tree.
    SMT is used only for integer refinements on props (Percentage,
    bounded counts), which live inside VERAI 5.0's phi-0. String
    theories are out entirely.

  - **D4 (resolves A-04). Static dependency over-approximation for
    signals.** A derived signal's read set is computed by the elaborator
    as the union over all branches (conditional reads count in every
    branch). Acyclicity is checked on this over-approximated graph; the
    theorem becomes provable, at the cost of rejecting some
    dynamically-acyclic programs (documented with diagnostic UI-402 and
    a restructuring hint).

  - **D5 (resolves A-05). Reachability is re-checked on composed
    machines.** FSMs are finite; product, sum, and sequential
    composition trigger reachability and UI-coverage checks on the
    composite. 'Preserved by construction' is retracted.

  - **D6 (resolves A-08). Timed FSMs with literal bounds; static theorem
    separated from runtime promise.** Clock bounds must be literal
    durations (aligning with VERAI 5.0's literal-bound philosophy). The
    static theorem (5.7): every non-terminal timed state has an outgoing
    transition satisfiable within its invariant — decidable by interval
    arithmetic on literals. Scheduler conformance (firing within bound
    +/- tolerance) is a runtime test obligation in the generated
    Playwright suite, stated as such and never called a theorem. Spring
    physics and gesture libraries are out of 3.0.

  - **D7 (resolves A-07, and the V3 contradiction). Two refinement
    regimes, explicitly.** Static a11y refinements (contrast, structure)
    are decided entirely at compile time over literal tokens — they
    never reach runtime, so no degradation policy applies and the
    soundness claim is unconditional modulo the assumption set A-1..A-5
    (Part V). Dynamic-data refinements (Percentage from a fetch) are
    runtime-guarded with mandatory typed DegradationContracts;
    fail-open/fail-closed is declared per refinement. No a11y-bearing
    refinement may be fail-open — the 2.1 loophole is closed.

  - **D8. TCLP-UI is TCLP v2 plus a UIContext.** Sessions are
    typed-holes sessions of VERAI 5.0 Part V; the ContextReply payload
    is extended with UIContext (ARIA ancestry, token scope, FSM state,
    viewport, cost budget). The receiver re-checks every suggestion;
    witnesses are terms, not hashes. Theorem 11.6 of 2.1 is replaced by
    the inherited session-soundness theorem plus Theorem 7.2 (UIContext
    faithfulness).

  - **D9. Co-generation is a first-class compiler output.** One
    Storybook story per reachable FSM state; one Playwright scenario per
    transition (timing-aware for timed FSMs); refinement fixtures
    (satisfying witness, boundary, negative-through-degradation) derived
    from SMT models where SMT is involved and from literal evaluation
    otherwise. This is AURA's most marketable artefact and it is fully
    deterministic — no research risk.

  - **D10. One target: React 19. One profile: strict.** No portable
    subset narrative, no Vue/Svelte/Solid/SwiftUI/Flutter until a 3.x
    earns them. Codegen contract in Part VIII: TSX under TypeScript
    strict, signals via useSyncExternalStore, FSMs as reducers,
    deterministic bit-identical output, source maps to AURA source.

  - **D11. Cut register.** Removed relative to 2.1: PPOP-UI and TACM-UI
    (foundation retired; cost metric is plain AST node count),
    multi-target compilation, marketplace and content-addressing,
    telemetry schema migrations (3.1 candidate; v1 schemas are
    append-only), i18n strict profile (Translation/Money/Length remain
    as ordinary library types), gesture/physics stdlib,
    WebRTC/WebTransport, shared-memory concurrency, the 'strict superset
    of 2.0' claim (a migration guide replaces it). Every cut is
    reversible with evidence.

  - **D12. Plan with a gate, not a vision.** Annex I defines a 28-week
    phase starting from VERAI 5.0's M2 artefacts, ending in a
    pre-registered measurement (UC-1, UI generation yield) plus an
    axe-core zero-structural-violations check over the generated corpus.
    Thresholds are fixed when the corpus freezes, not invented in the
    spec — the 2.1 benchmark numbers (55%/65%) are retracted as
    unfounded.

PART I: OBJECTIVE, CLAIMS, NON-CLAIMS

1.1 What AURA 3.0 is

AURA 3.0 is a domain-specific language for user interfaces whose
checkable properties — accessibility of the static structure, acyclic
reactivity, FSM coverage, resource-token discipline, telemetry schema
conformance, and typed degradation — are decided before the program
runs, and whose compiler emits React 19 code plus Storybook stories plus
Playwright tests from a single source. It is implemented as a front-end
to the VERAI 5.0 toolchain: AURA reuses the lambda-QER5 checker, the
phi-0 SMT layer, and the TCLP v2 server as crates, adding UI-specific
elaboration, accessibility evaluation, and code generation. This
document is layered like VERAI 5.0: Parts 0-IX and Appendices A-E are
the specification; Annexes H and I are the normative implementation
contract and milestone plan for the current phase.

1.2 Claims

  - **U1 (Soundness by elaboration).** Elaborated AURA programs are
    well-typed lambda-QER5 terms; VERAI 5.0 Claims V1-V3 therefore
    apply. New obligation: Theorem 2.4 (elaboration preserves typing),
    tested by the PT-A1 property test and mechanisation-tracked.

  - **U2 (Static accessibility).** A program accepted by the Part V
    checks satisfies the listed WCAG 2.2 AA criteria (1.4.3, 1.4.11,
    1.3.1 heading order, 2.4.6, 2.4.7, 4.1.2) on its compile-time-known
    structure, under assumptions A-1..A-5. Criteria outside the list are
    explicitly not claimed and are flagged for human audit.

  - **U3 (Acyclic reactivity, over-approximated).** The static
    dependency graph (D4) is acyclic; hence no runtime read cycle
    exists. Theorem 3.3.

  - **U4 (FSM coverage).** Every reachable state of every (composed) FSM
    has a rendering clause; unreachable states are compile errors.
    Theorem 4.2.

  - **U5 (No refinement panics).** With complete degradation contracts,
    runtime refinement failure transfers to typed fallback and emits
    telemetry; it never throws. Theorem 6.1.

  - **U6 (Static timed progress).** Every non-terminal timed state has
    an exit satisfiable within its literal invariant. Theorem 4.4.
    Scheduler conformance is a test obligation, not a claim.

1.3 Conjectures

UC-1 (UI generation yield): TCLP-UI improves the rate at which an LLM
produces accepted AURA components versus naive retry, by enough to
justify the toolchain. UC-2 (maintenance economics): co-generated
stories/tests reduce UI test-maintenance cost. UC-1 is measured at
milestone A-M4 with a pre-registered protocol (Annex I §I.4); UC-2 is
observational during pilots. Nothing in this document depends on either
being true; the gate (D12) depends on UC-1.

PART II: THE UI LAYER OVER lambda-QER5

2.1 Architecture

AURA introduces no new calculus. The UI layer consists of: (i) effect
labels {react, fsm, dom, fetch, storage, navigate, telemetry, clock}
declared as ordinary lambda-QER5 effects with operation signatures fixed
in Appendix B; (ii) library datatypes Signal\[t\], Fsm\[S,E\], VNode,
Comp; (iii) an elaborator from AURA surface syntax (Appendix A) to core
terms; (iv) static analysis passes (dependency graph, FSM model checks,
accessibility evaluation) that run on elaborated programs; (v) code
generators (React, Storybook, Playwright). Handlers for
react/fsm/dom/clock are provided by the AURA runtime;
fetch/storage/navigate/telemetry handlers are provided by the host
application. All handlers obey VERAI 5.0 handler typing — one-shot
(kappa=1) throughout; AURA defines no multishot handler, so the D2 gate
is never exercised in 3.0 and linear UI resources can flow freely
through component code.

2.2 Components

component Progress {

props {

progress : Percentage -- {x: Int | 0 \<= x && x \<= 100}

ariaLabel : NonEmptyStr

onChange? : (Percentage -1-\> Cmd \! \<react\>)

}

degradation {

on refinement\_failure(progress) =\> fallback ProgressUnknown --
fail-open, cosmetic

}

render =\> \<div role="progressbar" aria-label={ariaLabel}

aria-valuenow={progress}\> ... \</div\>

}

A component elaborates to a core function Props -w-\> VNode \! row,
where Props is a record (pairs in the core; record sugar in Appendix B)
and row lists exactly the effects the body performs. The VNode value is
a tree datatype carrying element name, attribute map, ARIA metadata, and
children; the accessibility passes of Part V run over this tree.
Composition is function composition plus two combinators, sibling (++)
and wrap (@), which are ordinary library functions on VNode with
QuickCheck-style algebraic law tests (associativity of ++, identity of
the empty node) — laws are tested, not claimed as proved, until the
mechanisation track picks them up.

2.3 Resource tokens (where multiplicity 1 actually applies)

The runtime issues affine tokens for: subscriptions (SubToken, returned
by subscribe, consumed by unsubscribe), focus traps (TrapToken, one
active trap per layer), and navigation transactions (NavToken). These
are multiplicity-1 values of the core; using one twice is the core error
E-301, surfaced with UI framing (UI-301: 'subscription consumed twice —
did you unsubscribe in two cleanup paths?'). Event handlers are ordinary
w-values; firing discipline is FSM-modelled (D2). This is the honest
version of AURA 2.1's resource story.

2.4 Elaboration soundness

**Theorem 2.4.** If the elaborator accepts surface program P producing
core term e, then e is well-typed in lambda-QER5 with the type and row
derived from P's declarations. Status: \[SKETCH\] + property test PT-A1
(fuzz surface programs; elaborate; run the VERAI 5.0 checker; assert
acceptance) + mechanisation obligation on track T2. The 2.1 pattern of
claiming inherited theorems without connecting them is replaced by this
single explicit bridge.

PART III: REACTIVITY

3.1 Signals and ticks

Signal\[t\] wraps a core Ref t behind the react effect: read :
Signal\[t\] -\> t \! \<react\>, write : Signal\[t\] -\> t -\> Unit \!
\<react\>, derive : (Unit -1-\> t \! \<react\>) -\> Signal\[t\]. The
runtime processes writes in ticks: all writes scheduled in a tick are
applied, then derived signals re-evaluate in topological order of the
static graph, then effects flush. Single-writer-per-tick is a runtime
invariant: a second write to the same cell in one tick traps with UI-501
and is reported via telemetry; the soak test in Annex H §H.8 watches for
it. It is not a static guarantee, and the specification says so plainly.

3.2 The static dependency graph

For each derived signal d, the elaborator computes reads(d): the set of
signals whose read operation occurs anywhere in d's body, taking the
union across conditional branches (D4). Edges run from each s in
reads(d) to d. **Theorem 3.3 (Acyclicity).** If the program is accepted,
this graph is acyclic; consequently no runtime evaluation of derived
signals can encounter a cycle, because runtime read sets are subsets of
static read sets (over-approximation lemma 3.2). Programs that are
dynamically acyclic but statically cyclic are rejected with UI-402 plus
the cycle path; the restructuring idiom (split the conditional into two
derived signals) is in the diagnostic.

**Theorem 3.4 (Freshness).** Within a tick, topological re-evaluation
over an acyclic graph reads only values already updated this tick. Proof
is the standard glitch-freedom argument and is mechanisation-tracked;
the 48-hour soak test remains as the empirical check.

PART IV: STATE MACHINES, INCLUDING TIMED

4.1 FSM model

Fsm\[S,E\]: S and E finite sum types; transition function delta : S \* E
-\> Option S given by exhaustive match (totality enforced by the core's
match checking). **Theorem 4.2 (Reachability + coverage).** The checker
computes the reachable set from the initial state by fixpoint (finite,
trivial); every declared state must be reachable and every reachable
state must have a render clause. Composition (product, sum, sequence)
produces a new Fsm value and **re-runs the check on the composite** (D5)
— the composite's reachable set is computed, not assumed. Unreachable
composite states are UI-601 errors listing the dead state pairs.

4.2 Timed extension

fsm ToastLifecycle {

states { Hidden, Entering, Visible, Leaving }

events { Show, Dismiss }

clock c

transitions {

Hidden -Show-\> Entering { reset c }

Entering -after(180ms)-\> Visible { reset c }

Visible -after(4000ms)-\> Leaving { reset c }

Visible -Dismiss-\> Leaving { reset c }

Leaving -after(220ms)-\> Hidden

}

invariants { Entering: c \<= 180ms; Visible: c \<= 4000ms; Leaving: c
\<= 220ms }

}

Bounds are literal durations (D6); non-literal bounds are UI-606 errors.
**Theorem 4.4 (Static timed progress).** For every non-terminal timed
state s with invariant c \<= B, some outgoing transition has a guard
satisfiable at a clock value \<= B — checked by interval arithmetic over
literals (after(t) satisfiable iff t \<= B; event-guarded exits always
satisfiable). Scheduler conformance — the runtime fires after(t) within
t plus a declared tolerance — is a generated-test obligation (each timed
transition yields a Playwright check, Part VI of Annex H), reported as
test results, never as a theorem. This is the separation AURA 2.1's
Theorem 20.4 conflated.

PART V: ACCESSIBILITY, BY EVALUATION

5.1 Assumption set (stated first, on purpose)

A-1: design tokens are compile-time literals and are not mutated at
runtime outside the declared theme set (each theme is checked
independently). A-2: colors are opaque; alpha-composited text/background
pairs are rejected (UI-701) unless the composed literal color is
declared. A-3: no image or video layers under text nodes whose contrast
is claimed (UI-702 if structurally detectable; otherwise A-3 is the
user's responsibility, flagged at the declaration site). A-4: user-agent
forced-colors and high-contrast modes override rendering and are out of
scope of the static claim. A-5: the claim covers the compile-time-known
VDOM structure; structure built from dynamic data inherits checks
through its component types, not through whole-program analysis. U2 is
true modulo A-1..A-5; AURA 3.0 prints this assumption list in the
compliance report it generates for auditors, because an unstated
assumption in a compliance artefact is a liability, not a
simplification.

5.2 The three check families

  - **Contrast (WCAG 1.4.3, 1.4.11):** for each (foreground, background)
    token pair reachable in the VDOM, evaluate the WCAG 2.2
    relative-luminance ratio (formula transcribed in Appendix C) and
    compare against the threshold for the text size class. Pure
    arithmetic on literals; no SMT; counterexample reports the computed
    ratio.

  - **Structure (1.3.1, 2.4.6, 4.1.2, 2.4.7):** tree checks over the
    typed VDOM — heading levels do not skip downward; ARIA roles respect
    the required-ancestry table (Appendix C.3, transcribed from the ARIA
    1.2 spec); interactive elements have accessible names; focusable
    elements carry visible focus styling from the token set. Linear-time
    tree walks.

  - **Prop refinements:** integer refinements (Percentage, bounded
    counts) discharge through VERAI 5.0's phi-0 layer unchanged. Strings
    carry only NonEmptyStr (length \>= 1, decided by evaluation for
    literals and by runtime guard + degradation for dynamic data) — no
    string theory enters any solver (D3).

**Theorem 5.3 (Static accessibility).** A program passing the three
families satisfies the listed criteria on its static structure under
A-1..A-5. The proof is by construction of each check against the cited
WCAG formula or ARIA table; the mechanisation-relevant part is the
contrast formula transcription, which has a golden test against the W3C
sample data. The 2.1 claims of PSPACE oracles and custom SMT theories
are retired — there was never a reason for them.

PART VI: DEGRADATION CONTRACTS AND TYPED TELEMETRY

6.1 Degradation

Every prop whose refinement can be violated by dynamic data (anything
crossing fetch/storage/parse boundaries) must declare a degradation
clause: a total function from the failure evidence to a value of the
prop's base type, plus a policy tag fail\_open or fail\_closed.
Static-only refinements (a11y, Part V) take no clause — they cannot fail
at runtime (D7). **Theorem 6.1 (No refinement panics).** With complete
clauses, the guarded coercion inserted at each boundary either yields a
refined value or transfers to the clause; both paths are well-typed, so
no exception escapes. The failure evidence is emitted on the telemetry
effect with the component, prop, and policy — degradations are
observable by design. Fail-open is forbidden for refinements tagged
security (URL, Money, CSP) and for any a11y-bearing refinement; the
compiler enforces the tag table (Appendix D).

6.2 Telemetry

A telemetry block declares events as record schemas with refined fields.
emit is an operation of the telemetry effect; emitting an undeclared
event, omitting a required field, or mismatching a type is a compile
error (the schema is just a datatype — this needs no machinery beyond
the core). PII-typed fields require a CapConsent value in scope at the
emit site, following VERAI 5.0's capability model (caps flow from main;
no runtime forging). Schema migrations are deferred to 3.1 (D11): v1
schemas are append-only — adding optional fields is allowed, renames and
removals are compile errors pointing at the deferral note. The 2.1
migration design (forward/backward functions) is good and is parked, not
rejected.

PART VII: TCLP-UI

TCLP-UI is the VERAI 5.0 TCLP v2 protocol (typed-holes sessions, six
message kinds, single-source state machine) with one extension:
ContextReply carries a UIContext object — aria\_ancestry (roles from
VDOM root to the hole), token\_scope (design tokens lexically visible),
fsm\_context (states of enclosing FSMs), viewport (rem, dpr, safe-area),
cost\_budget (AST node budget). **Theorem 7.1 (Session soundness)** is
inherited verbatim from VERAI 5.0 Theorem 5.6 — AURA holes are core
holes. **Theorem 7.2 (UIContext faithfulness):** the serialized
UIContext determines the same accessibility-check outcomes as the full
compiler state for the hole's subtree; tested by round-trip differential
(serialize, re-check, compare verdicts) on the golden corpus. Every
suggestion is re-checked by the receiver; nothing is accepted on a hash
(D8, closing audit finding A-03). Constrained decoding remains the
optional over-approximate mask mode of the host protocol; the UC-1
experiment uses baseline mode.

PART VIII: CODE GENERATION (REACT 19, STORIES, TESTS)

  - **Runtime module:** TSX under TypeScript strict; signals lower to
    useSyncExternalStore against the AURA runtime store; FSMs lower to
    reducers; effect rows partition components into server (fetch-only)
    and client ('use client') automatically, with the split recorded in
    generated comments. Output is deterministic and bit-identical for
    identical input + compiler version; source maps point to AURA
    source. Bundle-size targets are tracked as benchmarks (Annex I), not
    specified as guarantees.

  - **Stories module:** one story per reachable FSM state; prop fixtures
    per refinement — satisfying witness, boundary witness (from SMT
    model or literal evaluation), and a negative witness that exercises
    the degradation clause. Storybook 8 compatible.

  - **Test module:** one Playwright scenario per FSM transition: mount
    in pre-state, fire event (or await literal bound + declared
    tolerance for timed transitions), assert post-state and the
    structure checks of Part V on the rendered DOM via axe-core. The
    generated suite is the empirical counterpart of U2/U6 and is part of
    the gate (Annex I).

PART IX: LIMITATIONS AND OPEN PROBLEMS

Known costs: the D4 over-approximation rejects some valid reactive
graphs; literal-only timed bounds exclude data-driven durations
(workaround: select among literal-bounded FSMs); a11y claims cover
structure, not content quality (cognitive accessibility, caption
quality, announcement quality remain human work, listed for audit);
single target. Open problems: AOP-1 dynamic-duration timed FSMs with
symbolic-bound decidability (depends on VERAI OP-4); AOP-2 multi-target
equivalence (the old C-3, still empirical); AOP-3 telemetry migrations
(parked design exists); AOP-4 fine-grained dependency tracking to relax
D4 (incremental computation literature applies); AOP-5 whole-app a11y
analysis across dynamic composition (A-5 relaxation). None blocks Annex
I.

APPENDIX A: SURFACE GRAMMAR (ASCII)

AURA 3.0 surface syntax extends the VERAI 5.0 surface grammar (its
Appendix A) with the productions below; everything not listed is
inherited. The grammar is the artefact AURA 2.1 cited and never shipped.

decl ::= ... (VERAI 5.0)

| componentDecl | fsmDecl | telemetryDecl | themeDecl

componentDecl ::= 'component' tyid '{' propsBlock degradation?
renderClause+ '}'

propsBlock ::= 'props' '{' (ident '?'? ':' ty)\* '}'

degradation ::= 'degradation' '{' ('on' 'refinement\_failure' '(' ident
')'

'=\>' ('fallback' expr) policy?)\* '}'

policy ::= 'fail\_open' | 'fail\_closed'

renderClause ::= 'render' ('when' statePat)? '=\>' vnode

vnode ::= '\<' tag attr\* '\>' (vnode | '{' expr '}' | text)\* '\</' tag
'\>'

| '\<' tag attr\* '/\>'

attr ::= ident '=' (strLit | '{' expr '}')

fsmDecl ::= 'fsm' tyid '{' 'states' '{' tyid,\* '}' 'events' '{' tyid,\*
'}'

('clock' ident)? 'transitions' '{' transition\* '}'

('invariants' '{' (tyid ':' clockCmp)\* '}')? '}'

transition ::= tyid '-' trigger '-\>' tyid ('{' 'reset' ident '}')?

trigger ::= tyid | 'after' '(' durLit ')' -- durLit: literal only
(UI-606)

telemetryDecl ::= 'telemetry' tyid '{' ('event' strLit '{' (ident '?'?
':' ty)\* '}')\* '}'

themeDecl ::= 'theme' tyid '{' (ident ':' tokenLit)\* '}' -- tokenLit:
literal colors/sizes

signal sugar: 'signal' x '=' e | 'derive' x '=' e | x ':=' e

APPENDIX B: ELABORATION (NORMATIVE TABLE)

Each surface construct elaborates to lambda-QER5. Representative
entries; the complete table lives in crate aura-elab with one doc-tested
entry per production (single source of truth, rendered to docs by 'aurac
doc-elab').

component C { props P; render =\> V }

\~\> def C : Record(P) -w-\> VNode \! row(V) (row inferred from V's
operations)

signal x = e \~\> let x:w = Signal.new(e) : Signal\[t\] \! \<react\>

derive d = e \~\> let d:w = Signal.derive(fn() =\> e) -- reads(e)
recorded

x := e \~\> Signal.write(x, e) : Unit \! \<react\>

fsm F {...} \~\> def F : Fsm\[S\_F, E\_F\] (delta as total match; timed

transitions register (state, bound, target) literals)

vnode literal \~\> VNode constructor calls; ARIA metadata recorded in
the node

telemetry T {...} \~\> datatype per event + emit\_T : Event\_T -\> Unit
\! \<telemetry\>

effect labels: react, fsm, dom, fetch, storage, navigate, telemetry,
clock

declared as lambda-QER5 effects; operation signatures fixed here (full
list

in crate aura-elab/src/effects.rs, doc-tested).

APPENDIX C: ACCESSIBILITY ALGORITHMS

  - **C.1 Contrast.** Relative luminance L = 0.2126 R + 0.7152 G +
    0.0722 B over linearized sRGB channels (c \<= 0.04045 ? c/12.92 :
    ((c+0.055)/1.055)^2.4); ratio = (L1 + 0.05)/(L2 + 0.05), L1 the
    lighter. Thresholds: 4.5 normal text, 3.0 large text (\>= 18.66px
    bold or 24px) and non-text UI components. Golden test against the
    W3C sample table is mandatory (Annex H).

  - **C.2 Heading order.** In-order traversal collecting heading levels;
    a heading may be at most one level deeper than the last open level;
    violations report the path. Landmarks reset scope per ARIA 1.2.

  - **C.3 ARIA ancestry and name-role-value.** Required-context table
    transcribed from ARIA 1.2 (option-\>listbox, tab-\>tablist,
    row-\>table/grid, etc.; full table in crate aura-a11y, doc-tested
    against the spec text). Interactive roles require an accessible name
    resolved from aria-label, aria-labelledby, or content per the
    accname algorithm restricted to static structure. Nested interactive
    elements (button in button, link in button) rejected.

  - **C.4 Focus visibility.** Every focusable element's token set must
    include a focus-state style whose contrast against its surroundings
    passes C.1 at the 3.0 threshold.

APPENDIX D: DIAGNOSTIC CODES (UI RANGE)

UI-301..349 resource tokens (301 token consumed twice; 302 token dropped

warning — affine leak hint; 303 trap token across layers)

UI-401..449 reactivity (402 static cycle, with path + split hint)

UI-501..549 runtime invariants surfaced statically where possible

(501 double-write trap is RUNTIME, listed for greppability)

UI-601..649 FSM (601 unreachable composite state; 602 missing render

clause; 606 non-literal timed bound)

UI-701..749 accessibility (701 alpha pair; 702 media under text; 703

contrast fail with computed ratio; 704 heading skip; 705

ARIA context violation; 706 missing accessible name; 707

focus style missing)

UI-801..849 telemetry (801 undeclared event; 802 missing field; 803 type

mismatch; 804 PII without CapConsent; 805 schema rename — see

deferral note D11)

UI-901..949 degradation (901 missing clause for dynamic refined prop;
902

fail\_open on security/a11y-tagged refinement)

Core errors (E-xxx) pass through with UI-flavoured framing. Every code:

\>= 3 golden tests (inherited policy, VERAI 5.0 §H.8).

APPENDIX E: EXAMPLE PROGRAMS (ACCEPTANCE SET)

\-- E.1 Progress (refined prop + degradation) \[Part II §2.2\]

\-- E.2 ToastLifecycle (timed FSM, Theorem 4.4) \[Part IV §4.2\]

\-- E.3 Checkout form: FSM gates double-submit (D2); telemetry
CheckoutFlow

\-- with Money\[USD\] and PII gating; generated Playwright asserts the

\-- Submitting state ignores Submit.

\-- E.4 Listbox with options: ARIA ancestry checks (C.3) reject option

\-- outside listbox; story per state.

\-- E.5 Theme pair (light/dark): every (fg,bg) pair passes C.1 in BOTH

\-- themes or compile fails with the failing theme named.

\-- E.6 Subscription lifecycle: SubToken affine; double-unsubscribe is

\-- UI-301; missing unsubscribe is UI-302 warning.

\-- E.7 Static cycle rejected: derive a = if c then read b else 0;

\-- derive b = read a =\> UI-402 with split hint.

\-- E.8 Server/client split: fetch-only product card compiles to RSC;

\-- interactive gallery compiles to 'use client'.

ANNEX H: IMPLEMENTATION CONTRACT (NORMATIVE FOR PHASE 3.0)

H.0 Kickoff protocol

Identical discipline to VERAI 5.0 §H.0 (read order, normativity
hierarchy: Appendix B elaboration \> Appendix C algorithms \> prose \>
examples; DECISIONS.md for ambiguities; test integrity absolute;
audit-regression tests named A-01..A-10 may never be weakened). The
repository CLAUDE.md is the VERAI 5.0 reference file plus the AURA
addendum (crate map below, axe-core policy, runtime-package commands).
**Dependency precondition:** AURA work starts only when the VERAI 5.0
workspace has reached its M2 exit (checker + phi-0 + interpreter green);
AURA consumes verai-types, verai-smt, verai-core, verai-tclp as path
dependencies and may not fork them — needed changes are upstream PRs.

H.1 Workspace additions

verai/ (existing workspace)

crates/aura-syntax AURA surface lexer/parser/AST (extends verai-syntax

conventions; no semantics)

crates/aura-elab surface -\> lambda-QER5 (Appendix B table, doc-tested);

dependency-graph extraction (reads sets, D4)

crates/aura-a11y token table, contrast evaluation, tree checks

(Appendix C); compliance-report emitter (A-1..A-5

printed in every report)

crates/aura-fsm reachability/coverage fixpoint; timed static progress

(interval arithmetic on literals); composition

crates/aura-codegen React TSX emitter + stories emitter + Playwright

emitter (deterministic; snapshot-tested)

crates/aura-tclp UIContext serializer over verai-tclp sessions

crates/aurac CLI: check | build | stories | tests | report | tclp-serve

runtime/aura-runtime npm package (TypeScript): signal store, tick
scheduler

{sync, layout, idle, timed}, FSM driver, token issuance;

double-write trap (UI-501); soak-test harness

testsuite/aura/ golden corpus; audit regressions A-01..A-10;

axe-differential fixtures

experiments/uc1/ UC-1 harness (shares c1 infrastructure)

H.2 Key algorithms (normative)

  - Dependency graph: reads(d) computed during elaboration by walking
    the derive body; branch union; map stored in the build artefact for
    the LSP. Cycle check: Tarjan SCC; any SCC with \>1 node or a
    self-edge is UI-402.

  - FSM checks: BFS fixpoint for reachability; render-clause coverage by
    set difference; composition materializes the composite transition
    function and re-runs both. Timed progress: per timed state, max over
    outgoing 'after' literals compared against the invariant bound;
    event exits always satisfy.

  - Contrast: exact rational arithmetic or f64 with epsilon 1e-9 and a
    DECISIONS.md entry — golden tests against W3C samples decide
    acceptability. Tree checks: single traversal carrying (heading
    level, role-ancestry stack, focusable flag).

  - Codegen determinism: stable iteration order everywhere (BTreeMap,
    sorted emission); snapshot tests assert bit-identical output across
    two runs and across platforms in CI.

H.3 Testing policy (delta over VERAI 5.0 §H.8)

  - Axe differential: every program in the golden corpus is compiled,
    rendered headless, and scanned by axe-core; structural rule
    violations must be zero. This is the continuous empirical check on
    U2 — if axe finds what the type system missed, that is a spec
    defect, stop-the-line.

  - PT-A1 (elaboration soundness): fuzz surface programs, elaborate, run
    verai-types, assert acceptance (Theorem 2.4's executable form).
    PT-A2: generated Playwright suites pass on their own generated apps
    (self-consistency). DT-A1: UIContext round-trip produces identical
    check verdicts (Theorem 7.2's executable form).

  - Audit regressions: A-01 (a multishot handler declaration in AURA
    source is rejected — none exists in the grammar; the test asserts
    the parse error), A-03 (TCLP suggestion accepted only after server
    re-check; a tampered witness is rejected), A-04 (E.7 cycle), A-05
    (composite with dead state pair fails UI-601), A-06 (no SMT process
    spawned during a contrast-only build — asserted by instrumentation),
    A-07 (alpha pair rejected UI-701), A-08 (non-literal bound UI-606),
    A-09 (double-submit prevented by FSM test, not by multiplicity —
    assertion on the generated Playwright spec).

H.4 Definition of Done

Per crate, identical to VERAI 5.0 §H.9 (rustdoc complete, clippy clean,
SPEC\_MAP.md tracing public functions to spec sections, Diag-only
errors, no panics in libraries). The npm runtime package additionally
requires: TypeScript strict, zero runtime dependencies, \< 6 kB gzipped
for the signal+FSM core (benchmarked, with a DECISIONS.md entry if
exceeded), and the soak harness in CI nightly.

ANNEX I: MILESTONE PLAN AND GATE (NORMATIVE FOR PHASE 3.0)

I.1 Shape

28 weeks, starting at VERAI 5.0 M2 exit. Track T1: implementation
(A-M0..A-M5). Track T2: mechanisation additions (Theorem 2.4 bridge;
acyclicity 3.3; timed progress 4.4) — parallel, non-blocking,
defect-reporting. The AURA 2.1 Appendix L epics map onto these
milestones (E1-\>A-M0/A-M1, E2-\>A-M1, E3-\>A-M3, E4-\>A-M2, E5-\>A-M3,
E6-\>A-M2, E7-\>A-M4, E8-\>T2, E9-\>A-M5, E10-\>post-gate); the epic
content survives, the impossible schedule does not.

I.2 Milestones

  - **A-M0 (wk 1-4): surface.** aura-syntax + aura-elab skeleton;
    parse-print-parse on 60 programs. DoD: PT-A1 running against
    verai-types on the seed corpus.

  - **A-M1 (wk 5-10): reactivity + FSM.** Dependency graphs, cycle
    check, FSM checks (incl. composition re-check), timed static
    progress; aura-runtime npm package with scheduler + traps. DoD:
    regressions A-04, A-05, A-08 green; soak harness running.

  - **A-M2 (wk 11-16): accessibility + degradation + telemetry.**
    aura-a11y complete (C.1-C.4), compliance report, degradation
    insertion, telemetry schemas + CapConsent. DoD: A-06, A-07 green;
    axe differential at zero on corpus; corpus \>= 200 programs.

  - **A-M3 (wk 17-21): codegen.** React emitter + RSC/client split;
    stories + Playwright emitters; determinism snapshots. DoD: E.1-E.8
    build and their generated suites pass; A-09 green.

  - **A-M4 (wk 22-25): TCLP-UI + UC-1.** UIContext serializer; DT-A1;
    UC-1 harness; run the pre-registered UC-1 protocol. DoD: measurement
    written up, whatever it says; A-03 green.

  - **A-M5 (wk 26-28): hardening + pilot package.** Diagnostics pass,
    LSP-lite (hover types/refinements, diagnostics), docs, the
    auditor-facing compliance-report polish, pilot-readiness package for
    one design partner. DoD: third party reproduces the UC-1 numbers
    from the lockfile.

I.3 Gate

Fixed now: AURA earns a 3.1 cycle (pilots, telemetry migrations, second
target studies) iff (i) UC-1 meets its pre-registered threshold, (ii)
the axe differential holds at zero structural violations over the frozen
corpus, and (iii) at least one regulated-vertical design partner signs
an evaluation letter of intent on the pilot package. Otherwise the
honest options are: ship aura-a11y + co-generation as a standalone
linter/generator for plain React (the components with independent
value), or stop. No multi-year roadmap exists in this document; Phases
B/C/96-month horizons of 2.1 are retracted.

I.4 Pre-registered UC-1 experiment

Population: the 40-prompt UI suite of AURA 2.1 Part XXIV, kept (it was
good), extended to 60 prompts, frozen and hash-pinned at A-M3.
Conditions: (A) one-shot generation of AURA source; (B) naive retry with
raw diagnostics, 6-attempt budget; (C) TCLP-UI baseline mode, same
budget. Two frontier models. Metrics: accepted-component yield (primary:
passes full check including a11y), axe-clean yield, tokens to first
success, distinct-error progress ratio. Thresholds: fixed in
experiments/uc1/PROTOCOL.md when the corpus freezes — the 2.1 numbers
(55%/65%) are retracted as invented; the protocol document, not this
spec, owns the constants. Analysis: paired per-prompt, bootstrap CIs,
both models must clear.

FINAL NOTE

AURA 3.0 keeps what AURA 2.1 got right — the product thesis that
verified UI pays first in regulated verticals, the compiler-economics
discipline, co-generated tests as the adoption hook — and replaces
everything 2.1 borrowed from a retired foundation or asserted without
artefacts. The accessibility layer no longer pretends to need exotic
solver theories; the timed layer no longer calls a scheduler promise a
theorem; the LLM layer no longer trusts hashes. The phase ends in 28
weeks with a measurement and a gate. If UC-1 fails, the a11y checker and
the test generator survive as tools worth having; if it passes, AURA has
earned the right to grow.
