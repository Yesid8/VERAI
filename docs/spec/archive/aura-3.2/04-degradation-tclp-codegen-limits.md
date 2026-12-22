> AURA 3.2 specification --- file 5 of 10. Index, reading order and cross-reference key: [README.md](README.md).

# PART VI: DEGRADATION CONTRACTS AND TYPED TELEMETRY

## 6.1 Degradation

A refined or guarded value enters a component only through a prop, so the prop is where the contract lives. A guarded coercion is inserted (a) at a call site whose argument has only the base type of a refined prop --- an argument the checker can prove refined needs no guard --- and (b) in the guard wrapper of every exported component, for every refined or guarded prop (2.5). Wherever a guard is inserted, the prop must have a degradation clause (UI-901). Values produced by `decode` are not guarded this way: `decode` returns an Option and is total, so the program handles the failure by matching.

A clause names the prop, a fallback and a policy; all three are mandatory in the grammar (D24).

- **`fallback value e`**: e is an expression of the prop's *refined* type, in which `it` denotes the offending base value. The component runs normally with e in place of the prop. (3.0 said "base type"; that would hand the component body a value its typing excludes.)
- **`fallback render V`**: V is render syntax. While the failure persists the component renders V instead of its render clauses. V is an alternative of the component's shape and passes R1..R12 like any other (UI-903 groups fallback-specific failures: a value of the wrong type, or a V that the rules reject).
- **Policy.** `fail_open`: the interface keeps working with the fallback, and the telemetry severity is "degraded". `fail_closed`: the component offers no interaction until the prop is valid; it requires the render form (UI-904 with the value form), V must contain no event handlers and no component calls, and the severity is "blocked".
- **Tags.** A refinement is security-bearing or a11y-bearing by the tag table of B.4 or by a `tagged` annotation on the prop. Tagged refinements must be fail_closed (UI-902). The 2.1 loophole --- an accessibility refinement degrading open --- stays closed.

Static accessibility rules take no clause: they are decided at compile time and cannot fail at runtime (D7).

**Theorem 6.1 (No refinement panics).** With complete clauses, each guarded coercion either yields a value of the refined type or transfers to the prop's clause; both continuations are well-typed, the failure evidence is emitted on the telemetry effect as `aura.degradation` (component, prop, policy, severity), and no exception escapes. Status: [SKETCH] --- the guard is a total function into `Either`, and the elaborated match on it is exhaustive (B.3). Executable form: every clause yields a negative fixture in the generated stories and a Playwright scenario that drives the component through it; PT-A4 fuzzes guard wrappers of exported components with arbitrary JavaScript values and asserts no throw in the production build.

## 6.2 Telemetry

A telemetry block declares events as record schemas. `emit T."event" { f = e, ... }` is an expression of type Unit with effect telemetry; emitting an undeclared event (UI-801), omitting a required field (UI-802) or mismatching a type (UI-803) is a compile error --- the schema is a datatype and needs no machinery beyond the core. A field declared `pii` requires exactly one binding of type Cap[Consent] in scope at the emit site, which the elaborator passes to the generated emit function (UI-804 if none or several); capabilities flow from main or, for exported components, from the host through `grantConsent()` (2.5). Schema migrations are deferred to 3.3 (D11): v1 schemas are append-only --- adding optional fields is allowed, renames and removals are UI-805. The 2.1 migration design (forward/backward functions) is parked, not rejected.

The runtime's own events are declared in the prelude schema `Aura` and are ordinary telemetry: `aura.degradation`, `aura.double_write` (UI-501), `aura.timer_expiry` (UI-502), `aura.reaction_chain` (UI-503), `aura.duplicate_key`, `aura.missing_node` (a Dom operation on a node that is not rendered, 2.7).

# PART VII: TCLP-UI

TCLP-UI is the VERAI 5.1 TCLP v2 protocol (typed-holes sessions filled one focus hole at a time, seven message kinds, a single-source state machine) with one extension: the `focus` object of a ContextReply carries a UIContext.

```
UIContext = {
  a11y_context : { surface: token | "context", role_parent: role | "none" | "context",
                   within_presentational: bool | "context", heading_levels: [0..6] },
  token_scope  : [ { name, kind: "color" | "length" | "text" } ],          -- same in every theme
  breakpoints  : [ name ],                                                 -- declared breakpoints, narrowest first
  style_scope  : [ label ],                                                -- node labels with rules in this component
  signals      : [ { name, type, mode: "local" | "read" | "write" | "derived" } ],
  machines     : [ { name, fsm, states: [..], events: [ { name, payload? } ] } ],
  components   : [ { name, props, signature } ],                           -- callable components with a11y signatures
  position     : "child" | "expression" | "handler" | "derive",            -- which row applies to the hole
  cost_budget  : int                                                       -- AST node budget
}
```

**Theorem 7.1 (Session soundness)** is inherited verbatim from VERAI 5.1 Theorem 5.4, with the status it has there --- AURA holes in expression position are core holes. Holes in child position are filled with render syntax; the server parses the filling, re-runs the shape analysis of the enclosing component and elaborates before answering. **Theorem 7.2 (UIContext faithfulness):** for a hole in child position, the serialised UIContext determines the same accessibility verdict for any filling as the full compiler state does. Status: [TESTED]. Executable form: DT-A1 --- serialise, re-check each filling from the UIContext alone, compare verdicts with the in-compiler check, on the golden corpus. Faithfulness is plausible by construction, since the a11y context of 5.4 is exactly what the rules consult; the test is what is claimed.

Every suggestion is re-checked by the receiver; nothing is accepted on a hash (D8, closing audit finding A-03). VERAI 5.1 has no mask mode, so TCLP-UI has none. UC-1 uses the protocol as specified, with alternatives off. The viewport field of 3.0 stays removed: no rule depends on the viewport, and by D29 none can.

# PART VIII: CODE GENERATION (REACT 19 CLIENT, CSS, STORIES, TESTS)

- **Component module.** One TSX file per component under TypeScript strict, beginning with the `'use client'` directive (D22: there is no server output in this phase). The component function obtains its instance from the runtime (stable across renders); signals and machine observations are read through useSyncExternalStore against the instance store; render clauses lower to a switch on machine state; conditionals and matches lower to expressions; keyed lists lower to map with the key; controlled inputs lower to value/checked plus the handler; event attributes lower to React handlers that enqueue a stimulus on the runtime rather than running user code inline; node references lower to useId; mount/unmount lower to an effect whose cleanup calls the unmount expression with the stored result (under React's development double-invocation each mount result is consumed by its own unmount, so the affine discipline is preserved). Entry reactions and timers are run by the runtime, never by React effects, so their order is the reference order of 2.7. Text is emitted as JSX text; the generator never emits raw-HTML injection.
- **CSS module.** One CSS file per component and one theme file per program. Class names are `aura-<Component>-<label>`; tokens are custom properties `--aura-<token>`; each theme is a block `[data-aura-theme="<Theme>"] { ... }` on the AURA root; properties map as in the table of 5.2; state variants map to `:hover`, `:focus-visible`, `:active`, and `:disabled, [aria-disabled="true"]`. Rules and declarations are emitted in sorted order. A breakpoint variant becomes one media query on the viewport width, for the half-open interval of its regime, containing only `flex-direction`, `padding` and `gap`.
- **Host boundary.** For each exported component: a wrapper module and a declaration file. Sketch of the wrapper's shape (illustrative; the property that matters is that a failed guard reaches the clause and never throws):

```
'use client';
export function Booking(host: BookingHostProps) {
  const seats = guardIntRange(host.seats, 1, 8);              // { ok: true, value } | { ok: false, raw }
  const title = guardNonEmptyStr(host.title);
  if (!title.ok) { rt.degrade('Booking', 'title', 'fail_closed'); return <Booking$fallback$title/>; }
  const seats1 = seats.ok ? seats.value
                          : (rt.degrade('Booking', 'seats', 'fail_open'), Booking$fallbackValue$seats(seats.raw));
  return <Booking$core seats={seats1} title={title.value}/>;
}
```

- **Stories module.** One story per graph-reachable state of each bound machine (per reached pair for composites, within the budget); prop fixtures per refinement --- satisfying witness, boundary witness, and a negative witness that exercises the degradation clause --- from the SMT model where phi-0 is involved and from literal evaluation otherwise. Storybook 8 compatible. When breakpoints are declared, each story carries one viewport parameter per regime.
- **Test module.** One Playwright scenario per transition: mount in the pre-state through the runtime's test interface, fire the event (or advance the virtual clock to the literal bound for timed transitions, and separately check the real scheduler against the declared tolerance), assert the post-state, and scan the rendered DOM with axe-core under the AURA axe configuration (C.8), at one viewport width per breakpoint regime. For a guarded transition the context fixture is a satisfying assignment of the guard when the guard is in phi-0 (Stage E); at Stage S a guard that the initial context does not satisfy yields a scenario marked fixme, and the count of such scenarios is reported. Rules without an axe counterpart get their own generated checks: a focus scenario per focusable node (R3) and a keyboard activation scenario per non-native interactive node (R11).
- **Determinism.** Output is bit-identical for identical input and compiler version, across runs and platforms; source maps point to AURA source. Bundle-size targets are tracked as benchmarks (Annex H.4), not specified as guarantees.

**Concurrency (D31).** Signals and machine observations are read from a store outside React through useSyncExternalStore. React treats an update of such a store as synchronous: it cannot be marked as a transition, and a store change that arrives during a transition makes React restart that update as a blocking one. Signal-driven rendering in AURA is therefore synchronous. That is what keeps the output of a tick consistent and DT-A2 simple, and it is the right trade for this phase. It also means that transitions, deferred values and Suspense-based deferral are not available for signal-driven updates, and that a host which wraps AURA components in a transition will see them update outside it. The generator emits none of those APIs (regression R-20). A store that cooperates with concurrent rendering is open problem AOP-11.

**Conformance (U7).** DT-A2 runs every program of the golden corpus twice against the same scripted stimulus sequence: the elaborated core term on verai-eval with the reference runtime, and the emitted code in a headless browser with the virtual clock. After each tick the normalised VNode tree (2.7) must equal the normalised rendered DOM. Status: [TESTED]; it is a statement about the corpus, the scripts and the compiler version, and the report gives all three. A discrepancy is a stop-the-line defect of the generator or of one of the two runtimes. DT-A2 needs elaborated terms and therefore starts at E-M2. Stage S output is covered by PT-A2 (generated suites pass on their own generated applications), the generated Playwright scenarios and the axe differential; U7 is not claimed for Stage S builds.

# PART IX: LIMITATIONS AND OPEN PROBLEMS

**Known costs carried over from 3.0.** The D4 over-approximation rejects some valid reactive graphs. Literal-only timed bounds exclude data-driven durations (workaround: select among literal-bounded machines). Accessibility rules cover structure and styling, not content quality. Single target.

**Costs introduced by 3.1.** Second-class signals (D15) rule out signal-valued data structures, signal factories and higher-order reactive combinators; per-item state requires a component per item. The closed style model (D13) cannot express gradients, images behind text, opacity, transforms or free positioning; a design that needs them must use extern style and lose the colour and size rules for that subtree, visibly. Product-only composition (D18) has no hierarchical or sequential machines; a wizard is one flat machine or a product. Guards make reachability an over-approximation: a state the checker calls reachable may be dead, and a required render clause may be dead code. Monomorphic components and non-generic machines force some duplication. R12 implements one of the five exceptions of the target-size criterion and R2 demands boundaries the criterion does not, so some conforming designs are rejected. Client-only output (D22) gives up server rendering. Entry-reaction livelock is caught only at runtime (UI-503). The conformance of emitted code is tested on a corpus, not proved.

**Costs introduced by 3.2.** Layout, padding and gaps may vary with the viewport; text styles, target sizes and colours may not (D29). A token cannot be a prop, and a mount expression may return only tokens (D28). Signal-driven updates render synchronously (D31). Tree, grid and tabpanel now need an accessible name (D32). Field lists take commas, and keywords of VERAI or AURA cannot be used as names (D30).

**Open problems.** AOP-1 dynamic-duration timed machines with symbolic-bound decidability (depends on VERAI OP-4). AOP-2 multi-target equivalence. AOP-3 telemetry migrations (parked design exists). AOP-4 fine-grained dependency tracking to relax D4. AOP-5 viewport-dependent text, size and colour tokens, and the spacing exception of the target-size criterion (layout, padding and gaps are covered by D29). AOP-6 the server/client split: it needs a serialisation-boundary rule --- a type-level predicate Serializable that excludes function values, tokens, signals and machines from props crossing from server to client, with only read-row fetches on the server side --- and a conformance story for streamed output. AOP-7 first-class signals with read sets tracked in types (region- or effect-indexed), which would lift D15. AOP-8 hierarchical, sequential and generic machines. AOP-9 guard-aware reachability by bounded model checking of guards in phi-0. AOP-10 a proved, rather than tested, relation between core semantics and emitted code. AOP-11 a signal store that cooperates with React's concurrent rendering without giving up per-tick consistency. None blocks Annex I.
