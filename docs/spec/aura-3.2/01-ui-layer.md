> AURA 3.2 specification --- file 2 of 10. Index, reading order and cross-reference key: [README.md](README.md).

# PART II: THE UI LAYER OVER lambda-QER5

## 2.1 Architecture

AURA introduces no new calculus. The UI layer consists of: (i) ten effect labels declared as ordinary lambda-QER5 effects, with every operation signature in Appendix B.1; (ii) prelude datatypes and primitive functions (Signal, Machine, VNode, tokens; B.2); (iii) an elaborator from AURA surface syntax (Appendix A) to core terms (B.3); (iv) static analyses that run on the surface program --- second-class and purity checks, dependency graphs, FSM model checks, the shape and style analysis; (v) code generators for React, CSS, Storybook and Playwright; (vi) a reference runtime (2.7) that gives the prelude primitives and the UI effect handlers their meaning. Handlers for the reactive labels, dom and clock are provided by the AURA runtime; fetch, storage, navigate and telemetry handlers are provided by the host application. All ten effects are one-shot and are handled natively by the embedding (VERAI 5.1 H.5); AURA declares no multishot effect, so the gate of VERAI 5.1 rule (Let) never fires and once-only UI resources may be held across any operation.

The ten labels, in surface spelling (the core labels are the tyids in parentheses, because VERAI effect declarations take tyid labels):

| Surface label | Core label | Who handles it | Purpose |
|---|---|---|---|
| sig.read | SigRead | runtime | read a signal; allocate an instance slot during render |
| sig.write | SigWrite | runtime | schedule a signal write for the current tick |
| fsm.read | FsmRead | runtime | observe a machine's state or context |
| fsm.send | FsmSend | runtime | enqueue an event on a machine |
| dom | Dom | runtime | focus management, focus traps, live announcements |
| clock | Clock | runtime | read the tick clock |
| fetch | Fetch | host | request/response and push subscriptions |
| storage | Storage | host | key-value persistence |
| navigate | Navigate | host | navigation transactions |
| telemetry | Telemetry | host | typed event emission |

Three row abbreviations are used throughout. The **derive row** is `<sig.read>`. The **render row** is `<sig.read, fsm.read>`. The **handler row** H is the row of all ten labels. A closure with a smaller row is accepted where H is expected by ordinary row subsumption.

## 2.2 Components

A component declaration has, in this order: a props block; state declarations (signals, derived signals, machines, entry reactions); an optional mount/unmount pair; an optional a11y signature; an optional style block; an optional degradation block; one or more render clauses.

```
component Progress {
  props {
    progress  : Percentage,       -- {x: Int | 0 <= x && x <= 100}
    ariaLabel : NonEmptyStr       -- guarded type, tag a11y (B.4)
  }
  style {
    @track   { surface: track  border: edge  size: barw barh }
    @fill    { surface: accent }
    @unknown { ink: fg  text: body }
  }
  degradation {
    on refinement_failure(progress)  => fallback value (if it < 0 then 0 else 100) fail_open
    on refinement_failure(ariaLabel) => fallback render
        <p @unknown role="status">"Progress unavailable"</p> fail_closed
  }
  render =>
    <div @track role="progressbar" aria-label={ariaLabel}
         aria-valuemin={0} aria-valuemax={100} aria-valuenow={progress}>
      <div @fill/>
    </div>
}
```

A component elaborates to a core function `Record(P) -w-> VNode ! <sig.read, fsm.read>`, where Record(P) is the record of its props (a VERAI record type: right-nested pairs in declaration order). Render expressions --- interpolations, conditions, list sources, attribute values, arguments to child components --- must type-check at the render row; an expression that writes a signal, sends an event or performs any host effect in render position is UI-405. Event handlers, entry reactions and lifecycle expressions are closures; they are values during render and run later, at the handler row H. The VNode value is first-order data except for its handler closures: element name, attribute list, style reference, handler list, children (B.2). Its shape is fixed by the render syntax, which is the fact the accessibility analysis of Part V rests on: **there are no VNode-valued expressions outside render syntax in 3.2** --- no function returns a VNode except a component, and an interpolation `{e}` is text (UI-723 otherwise).

Components compose by call (`<Child .../>` inside a render body) and by one slot (`<slot/>`, at most one per component; children written between a component's tags are placed there). The 3.0 combinators ++ and @ are retired: a component call inside element syntax expresses both, and it keeps the shape syntactic. Components are monomorphic in 3.2.

## 2.3 Resource tokens (where multiplicity 1 actually applies)

The runtime issues affine tokens for: subscriptions (SubToken, returned by `Fetch.subscribe`, consumed by `Fetch.unsubscribe`), focus traps (TrapToken, one active trap per layer, returned by `Dom.trapFocus`, consumed by `Dom.releaseFocus`) and navigation transactions (NavToken, returned by `Navigate.begin`, consumed by `Navigate.commit` or `Navigate.cancel`). Using one twice is the core error E-301, surfaced with UI framing (UI-301: "subscription consumed twice --- did you unsubscribe in two cleanup paths?").

The three token types are declared `affine` in AURA's prelude extension (B.2). VERAI 5.1 then does the rest in the core: every binder of a token has multiplicity 1 by the ceiling rule; a second use is E-301 (framed as UI-301); every position in which a token could be copied is rejected --- a type argument, hence the content of a signal, a machine context field, a list or an option; a reference; a prop record (E-308, framed as UI-304) --- and so is capture by a function value, hence by an event handler or an entry reaction (E-307, framed as UI-306). AURA 3.1 obtained the first of these by a rule of its own in the elaborator, because VERAI 5.0 inferred multiplicities from usage; that rule is deleted (D28). A token bound and never consumed is the core warning W-310, framed as UI-302: affinity permits dropping, and the leak is made loud, not impossible. AURA adds no lint of its own, so UI-302 has the limits of W-310: a token written as `_`, or consumed on one path and dropped on another, gives no warning. Event handlers are ordinary unrestricted values; firing discipline is FSM-modelled (D2).

Tokens are created where effects may run: in mount (whose result is held by the runtime and handed to unmount), in entry reactions and in event handlers. A token created in a handler or a reaction must be consumed there, because it cannot be stored. A mount expression may return Unit, a token, or a pair of these (UI-305 otherwise); the lifecycle row of B.3 says how the runtime carries it.

## 2.4 Elaboration soundness and translation validation

**Theorem 2.4 (elaboration preserves typing).** If the elaborator accepts surface program P producing core term e, then e is well-typed in lambda-QER5 with the types and rows fixed by Appendix B. Status: [SKETCH]. Executable form: property test PT-A1 (fuzz surface programs; elaborate; run verai-types; assert acceptance) and mechanisation obligation on track T2.

**Proposition 2.5 (translation validation).** Every Stage E build runs verai-types (and, for phi-0 obligations, verai-smt) on the elaborated term before any code is generated, and fails with ICE-A1 if the core rejects it. Hence for every accepted build the elaborated term is well-typed, whether or not Theorem 2.4 holds. Status: [PROVED --- by construction of the pipeline]. Executable form: regression R-15 injects a deliberately wrong elaboration rule behind a test hook and asserts ICE-A1.

VERAI 5.1 applies the same discipline to itself: its core checker re-checks everything its own elaborator produces (VERAI 5.1 H.4). Theorem 2.4 therefore measures compiler quality (an ICE is a bug users should never see), not soundness. Stage S builds have no core checker and make no U1 claim; the obligation there is that every program a Stage S build accepts must pass the Stage E pipeline once it exists, or it is a defect of the Stage S pre-checker (Annex I.2).

## 2.5 The host boundary: export and extern

**Export.** `export component C` makes C callable from host TypeScript. The compiler emits, next to C, a guard wrapper and a declaration file. The wrapper validates every refined or guarded prop with the runtime guard derived from its type (integer ranges, NonEmptyStr, Url, Money; B.4) and routes a failure to that prop's degradation clause; every refined or guarded prop of an exported component must therefore have a clause (UI-901). Base types are the contract of the generated declaration file and are assumed to be respected by callers that pass tsc in strict mode (assumption A-8); dev builds additionally check base types and throw a descriptive error, production builds do not. Props that cannot cross the boundary are rejected on exported components (UI-905): signal props, token types, and function props whose result type is not Unit. Capability props (Cap[Consent]) are supplied by the host through the runtime API `grantConsent()`; the host is therefore inside the TCB for consent, and each exported component taking a capability is listed in the compliance report.

**Extern component.** `extern component D from "module" { props {...} a11y {...} }` imports an existing React component. Its props block gives its typing; its a11y block is mandatory (UI-106) and is *trusted*: call sites are checked against the declared signature exactly as for an AURA component, but nothing checks the declaration against the implementation. Every extern component is listed by name and module in the compliance report under "trusted, not checked" (A-7). An extern component may not receive signal props or tokens.

**Extern style.** Inside a style block, `extern style @n "class"` attaches a host CSS class to node n. Rules R1, R2, R3 and R12 are not evaluated for n and its subtree, the subtree is listed in the compliance report, and UI-722 (warning) is emitted. This is the only way host CSS reaches an AURA node.

## 2.6 Rendering constructs (the minimal useful subset)

- **Text.** A string literal child or an interpolation `{e}` with e of type Str, NonEmptyStr, Int or Bool (converted to text as in B.3). Text is always escaped by the emitted code; there is no raw-HTML construct in the language.
- **Conditional rendering.** `if e { ... } else { ... }` and `match e { | p => { ... } ... }` in child position. Conditions and scrutinees type-check at the render row. Both become alternations in the shape (5.3), so every branch is checked.
- **Keyed lists.** `for x in e key k { ... }` with e : List t and k : Int or Str, pure in x. A missing key or a key of another type is UI-102. Keys identify child instances across ticks (2.7); duplicate keys at runtime are reported once per list through telemetry and the later item is dropped (never a throw). The body becomes a repetition in the shape.
- **Slot.** `<slot/>` marks where a caller's children are placed. At most one per component (UI-724); passing children to a component without a slot is UI-724.
- **Controlled inputs.** input, textarea and select are always controlled: the element must carry both `value={e}` (or `checked={e}` for checkboxes and radios) and the matching handler (`onInput` with payload Str, `onToggle` with payload Bool). One without the other is UI-103. The handler typically writes a signal or sends an event; the next render supplies the new value.
- **Node references.** A node labelled `@n` can be referred to by the expression `@n` (type NodeRef) inside the same component: as the value of aria-labelledby, aria-describedby, aria-controls and the label attribute `for`, and as the argument of Dom operations. The generator emits unique ids; there is no user-written id attribute. What a reference means when its node is not rendered is in 2.7, and when it counts as a name or a label, in rules R7 and R8 (C.6).
- **Event attributes.** The fixed set is: onClick, onFocus, onBlur, onSubmit (payload Unit); onInput (Str); onToggle (Bool); onKeyDown (Str, the key name). The value is a function from the payload type to Unit at a row contained in H; for Unit-payload events an expression of type Unit is thunked automatically. A mismatched payload type is UI-104; an event attribute on an element that does not support it is UI-105.

## 2.7 Reference runtime (normative)

The prelude primitives and the runtime-handled effects have no meaning inside the calculus; this section gives it. The reference runtime is implemented twice --- in Rust, as an implementation of the Host trait of VERAI 5.1 H.5 (crate aura-ref: native primitives for B.2, native handlers for the ten effects of B.1), and in TypeScript (package aura-runtime) --- and DT-A2 compares the two.

**Instances.** A component instance is identified by its path from the root: the sequence of (call-site index, key) pairs. An instance owns slots, allocated in declaration order on first render and reused afterwards: one cell per signal, one cache per derived signal, one machine record (state, context, clock, event queue) per machine, and the mount result. An instance whose path is absent from a new render is unmounted: its unmount expression runs with the stored mount result, then its slots are discarded.

**Stimuli.** The runtime processes one stimulus per tick, from a FIFO queue: a DOM event (a handler closure applied to its payload), a timer expiry, the resumption of a suspended computation, a mount, or an entry reaction.

**Tick.** (1) Run the stimulus computation to completion or to its next suspension. Reads see the values current at the start of the tick. Each `x := v` is buffered; a second write to the same cell in the same tick is UI-501 (policy in 3.4). Each `send` appends to the target machine's queue. (2) Apply buffered writes. (3) For each machine with queued events, in instance-path order and FIFO order per machine: select the first transition, in declaration order, whose source is the current state, whose trigger matches the event, and whose guard evaluates to true over the context with the payload bound; apply its actions in order; record the entered state. If no transition is selected the event is dropped. For a composite machine, a synchronised event is selected only if both components select a transition (4.3). (4) Re-evaluate dirty derived signals in topological order of the static dependency graph. (5) Enqueue one entry-reaction stimulus per recorded state entry that has an `on m enter S` clause, in instance-path then declaration order. (6) Re-render every instance whose last render read a changed signal or observed a changed machine; reconcile children by path; mount and unmount as needed; append the normalised VNode tree to the trace. (7) For each machine that entered a state, cancel its pending timers and arm one timer per outgoing `after(t)` transition, due when the machine clock reaches t.

**Suspension.** `Fetch.request` suspends the running computation; the host handler later enqueues a resumption stimulus that resumes the one-shot continuation with the response. Writes after the resumption belong to the resumption's tick. A subscription callback runs as a stimulus of its own.

**References to nodes that are not rendered.** A node is rendered when it is in the VNode tree of the last render.

- An `aria-labelledby`, `aria-describedby`, `aria-controls` or `for` attribute whose node is not in the tree being rendered is omitted from its element in that render. The rules read attributes as written (R10, C.6), and R7 and R8 say when a reference counts as a name or a label.
- `Dom.focus` and `Dom.blur` on a node that is not rendered do nothing, and the runtime emits the telemetry event `aura.missing_node` (6.2).
- `Dom.trapFocus` on a node that is not rendered returns the token of a trap without effect: it confines nothing, it is not the active trap of its layer, and releasing it does nothing. The token is consumed like any other (2.3), and the runtime emits `aura.missing_node`.

An entry reaction runs after the render of the state it reacts to (steps 5 and 6 of a tick), so it can move the focus to a node which that state shows. An event handler cannot focus a node that its own write or event makes appear, because the handler runs before that render. E.10 shows the first.

**Reaction chains.** Entry reactions may send events, which may enter states with reactions. The runtime counts consecutive reaction ticks with no intervening external stimulus; exceeding the chain budget (default 100, configurable) is UI-503: a trap in dev and test builds, and in production the chain is cut and a telemetry event is emitted. Absence of such livelock is not a static claim (Part IX).

**Time.** The reference runtime and the test harness use a virtual clock; production uses the host's monotonic clock. Timer tolerance is a property of the production scheduler and is tested, not specified here (4.4).

**Trace normal form.** For DT-A2 a VNode tree is normalised by replacing each handler closure with its event name, each style reference with its emitted class name, and each generated id with its node label path.
