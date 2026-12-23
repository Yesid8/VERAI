> AURA 3.3 specification --- file 2 of 10. Index, reading order and cross-reference key: [README.md](README.md).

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
    @track   { surface: track  border: edge  fill: accent  size: barw barh }
    @unknown { ink: fg  text: body }
  }
  degradation {
    on refinement_failure(progress)  => fallback render
        <p @unknown role="status">"Progress unavailable"</p> fail_closed
    on refinement_failure(ariaLabel) => fallback render
        <p @unknown role="status">"Progress unavailable"</p> fail_closed
  }
  render =>
    <div @track role="progressbar" aria-label={ariaLabel}
         aria-valuemin={0} aria-valuemax={100} aria-valuenow={progress}/>
}
```

A component elaborates to a core function `Record(P) -w-> VNode ! <sig.read, fsm.read>`, where Record(P) is the record of its props (a VERAI record type: right-nested pairs in declaration order). Render expressions --- interpolations, conditions, list sources, attribute values, arguments to child components --- must type-check at the render row; an expression that writes a signal, sends an event or performs any host effect in render position is UI-405. Event handlers, entry reactions and lifecycle expressions are closures; they are values during render and run later, at the handler row H. The VNode value is first-order data except for its handler closures: element name, attribute list, style reference, handler list, children (B.2). Its shape is fixed by the render syntax, which is the fact the accessibility analysis of Part V rests on: **there are no VNode-valued expressions outside render syntax in 3.3** --- no function returns a VNode except a component, and an interpolation `{e}` is text (UI-723 otherwise).

Components compose by call (`<Child .../>` inside a render body) and by one slot (`<slot/>`, at most one per component; children written between a component's tags are placed there). The 3.0 combinators ++ and @ are retired: a component call inside element syntax expresses both, and it keeps the shape syntactic. Components are monomorphic in 3.3.

## 2.3 Resource tokens (where multiplicity 1 actually applies)

The runtime issues affine tokens for: subscriptions (SubToken, returned by `Fetch.subscribe`, consumed by `Fetch.unsubscribe`), focus traps (TrapToken, one active trap per layer, returned by `Dom.trapFocus`, consumed by `Dom.releaseFocus`) and navigation transactions (NavToken, returned by `Navigate.begin`, consumed by `Navigate.commit` or `Navigate.cancel`). Using one twice is the core error E-301, surfaced with UI framing (UI-301: "subscription consumed twice --- did you unsubscribe in two cleanup paths?").

The three token types are declared `affine` in AURA's prelude extension (B.2). VERAI 5.1 then does the rest in the core: every binder of a token has multiplicity 1 by the ceiling rule; a second use is E-301 (framed as UI-301); every position in which a token could be copied is rejected --- a type argument, hence the content of a signal, a machine context field, a list or an option; a reference; a prop record (E-308, framed as UI-304) --- and so is capture by a function value, hence by an event handler or an entry reaction (E-307, framed as UI-306). AURA 3.1 obtained the first of these by a rule of its own in the elaborator, because VERAI 5.0 inferred multiplicities from usage; that rule is deleted (D28). A token bound and never consumed is the core warning W-310, framed as UI-302: affinity permits dropping, and the leak is made loud, not impossible. AURA adds no lint of its own, so UI-302 has the limits of W-310: a token written as `_`, or consumed on one path and dropped on another, gives no warning. Event handlers are ordinary unrestricted values; firing discipline is FSM-modelled (D2).

Tokens are created where effects may run: in mount (whose result is held by the runtime and handed to unmount), in entry reactions and in event handlers. A token created in a handler or a reaction must be consumed there, because it cannot be stored. A mount expression may return Unit, a token, or a pair of these (UI-305 otherwise); the lifecycle row of B.3 says how the runtime carries it.

## 2.4 Elaboration soundness and the core re-check

**Theorem 2.4 (elaboration preserves typing).** If the elaborator accepts surface program P producing core term e, then e is well-typed in lambda-QER5 with the types and rows fixed by Appendix B. Status: [SKETCH]. Executable form: property test PT-A1 (fuzz surface programs; elaborate; run verai-types; assert acceptance) and mechanisation obligation on track T2.

**Proposition 2.5 (core re-check).** Every Stage E build runs verai-types (and, for phi-0 obligations, verai-smt) on the elaborated term before any code is generated, and generates nothing if the core rejects it. Hence for every accepted build the elaborated term is well-typed, whether or not Theorem 2.4 holds. Status: [PROVED --- by construction of the pipeline]. Executable form: regression R-15 injects a deliberately wrong elaboration rule behind a test hook and asserts ICE-A1.

**Whose fault a rejection is (D40).** Some rejections are the author's: only the core counts uses of a token, and only the solver sees a refinement fail. As in VERAI (D-022, point 10), the group of the core code decides. A code of the usage or refinement groups (E-3xx, E-5xx) is an error of the program and is reported with its AURA framing, for example UI-301 for a subscription consumed twice. A code of any other group --- names, types, effects --- is a defect of the elaborator, because the surface analyses should have found it first, and is ICE-A1. Neither is ever an acceptance.

**What the re-check does not see.** It says that the core term is well-typed, not that the term means what the source says. A wrong row of B.3 that produces a well-typed term passes it. That gap is covered by tests only: DT-A2 and the checks of Part VIII on each build. (3.2 called this step translation validation, a name that usually promises more.)

VERAI 5.1 applies the same discipline to itself: its core checker re-checks everything its own elaborator produces (VERAI 5.1 H.4). Theorem 2.4 therefore measures compiler quality (an ICE is a bug users should never see), not soundness. Stage S builds have no core checker and make no U1 claim; the obligation there is that every program a Stage S build accepts must pass the Stage E pipeline once it exists, or it is a defect of the Stage S pre-checker (Annex I.2).

## 2.5 The host boundary: export and extern

**Export.** `export component C` makes C callable from host TypeScript. The compiler emits, next to C, a guard wrapper and a declaration file. The wrapper validates every refined or guarded prop with the runtime guard derived from its type (B.2; a type that contains a refinement or a guarded type is guarded to its full depth) and routes a failure to that prop's degradation clause; every refined or guarded prop of an exported component must therefore have a clause (UI-901). Base types are the contract of the generated declaration file and are assumed to be respected by callers that pass tsc in strict mode (assumption A-8); dev builds additionally check base types and throw a descriptive error, production builds do not. TypeScript cannot say that an `Int` is a whole number, so the declaration file says it in a comment, dev builds check it, and A-8 assumes it. Props that cannot cross the boundary are rejected on exported components (UI-905): signal props, token types, and function props whose result type is not Unit or whose parameter is not Unit or a base type. Capability props (Cap[Consent]) are supplied by the host through the runtime API `grantConsent()`; the host is therefore inside the TCB for consent, and each exported component taking a capability is listed in the compliance report.

**Extern component.** `extern component D from "module" { props {...} a11y {...} }` imports an existing React component. Its props block gives its typing; its a11y block is mandatory (UI-106) and is *trusted*: call sites are checked against the declared signature exactly as for an AURA component, but nothing checks the declaration against the implementation. Every extern component is listed by name and module in the compliance report under "trusted, not checked" (A-7). An extern component may not receive signal props or tokens.

**Extern style.** Inside a style block, `extern style @n "class"` attaches a host CSS class to node n. Rules R1, R2, R3 and R12 are not evaluated for n and its subtree, the subtree is listed in the compliance report, and UI-722 (warning) is emitted. This is the only way host CSS reaches an AURA node.

**Escapes are granted by the project (D45).** Three constructs let a program keep a verdict while something is not checked or not told: an extern component, an extern style, and a `fail_open` clause. The file that uses one is not enough to allow it. The project file `aura.json`, which the build reads and no tool of AURA writes, lists what is allowed:

```
{ "allow": { "extern_component": ["@acme/datepicker"],
             "extern_style":     ["Hero.banner"],
             "fail_open":        ["Booking.seats"] } }
```

A use that is not listed is UI-191. So a model, or a hurried author, that meets UI-703 cannot make it go away with `extern style` alone: a person sees the change to `aura.json`. In a TCLP-UI session that file is outside what the model may change (1.7).

**What the host page owes.** A development build reads the computed background, opacity and filter of the ancestors of the AURA root when it mounts an exported component, and warns when the surface it finds is not one the component admits (A-6).

## 2.6 Rendering constructs (the minimal useful subset)

- **Text.** A string literal child or an interpolation `{e}` with e of type Str, NonEmptyStr, Int or Bool (converted to text as in B.3). Text is always escaped by the emitted code; there is no raw-HTML construct in the language.
- **Conditional rendering.** `if e { ... } else { ... }` and `match e { | p => { ... } ... }` in child position. Conditions and scrutinees type-check at the render row. Both become alternations in the shape (5.3), so every branch is checked.
- **Keyed lists.** `for x in e key k { ... }` with e : List t and k : Int or Str, pure in x. A missing key or a key of another type is UI-102. Keys identify child instances across ticks (2.7), and inside a nested `for` the key of the outer one counts as well; duplicate keys at runtime are reported once per list through telemetry, when they begin and not again while they last, and the later item is dropped (never a throw). The body becomes a repetition in the shape.
- **Slot.** `<slot/>` marks where a caller's children are placed. At most one per component (UI-724); passing children to a component without a slot is UI-724.
- **Controlled inputs.** input, textarea and select are always controlled: the element must carry both `value={e}` (or `checked={e}` for checkboxes and radios) and the matching handler (`onInput` with payload Str, `onToggle` with payload Bool). One without the other is UI-103. The handler typically writes a signal or sends an event; the next render supplies the new value.
- **Node references.** A node labelled `@n` can be referred to by the expression `@n` (type NodeRef) inside the same component: as the value of aria-labelledby, aria-describedby, aria-controls and the label attribute `for`, and as the argument of Dom operations. The generator emits unique ids; there is no user-written id attribute. **A label that is referred to names one node (D35):** in every tree the component can render, at most one node carries it (UI-732). It may appear in several alternatives, as `@close` does in E.10. Inside a `for`, `@n` is the node `@n` of the same item, and a reference from outside a `for` to a node inside it is UI-732. A label used only for style may be repeated freely. What a reference means when its node is not rendered is in 2.7, and when it counts as a name or a label, in rules R7 and R8 (C.6).
- **Event attributes.** The fixed set is: onClick, onFocus, onBlur, onSubmit (payload Unit); onInput (Str); onToggle (Bool); onKeyDown (Str, the key name). The value is a function from the payload type to Unit at a row contained in H; for Unit-payload events an expression of type Unit is thunked automatically. A mismatched payload type is UI-104. Which element takes which: onClick, onFocus, onBlur and onKeyDown any element; onSubmit only `form`; onInput only `textarea`, `select` and an `input` that is not a checkbox or radio; onToggle only an `input` that is one. Anything else is UI-105.

## 2.7 Reference runtime (normative)

The prelude primitives and the runtime-handled effects have no meaning inside the calculus; this section gives it. The reference runtime is implemented twice --- in Rust, as an implementation of the Host trait of VERAI 5.1 H.5 (crate aura-ref: native primitives for B.2, native handlers for the ten effects of B.1), and in TypeScript (package aura-runtime) --- and DT-A2 compares the two.

**Instances.** A component instance is identified by its path from the root: the sequence of (call-site index, key path) pairs, where the key path is the sequence of the keys of all the `for`s that enclose the call in its component. Two items of two inner lists are therefore two instances even when their own keys are equal. An instance owns slots, allocated in declaration order on first render and reused afterwards: one cell per signal, one cache per derived signal, one machine record (state, context, clocks, event queue) per machine, and the mount result.

An instance exists while its `Instance` node is in the tree of the last render. The children given to a slot are evaluated before the callee decides where to place them; slots that this allocates for an instance that is then not in the tree are discarded, and its mount expression does not run. An instance whose path is absent from a new render is **unmounted**.

**Instance-path order** compares the pairs of two paths from the root: first the call-site index, then the positions that the items had in their lists in the last render, not the texts of the keys; a path comes before those that continue it, so an ancestor comes before its descendants.

When an instance renders again with other props, its derived signals are evaluated again before its body runs, since a derive body may mention props; and the latest closures of its reactions and of its unmount expression replace the earlier ones.

**Stimuli.** The runtime processes one stimulus per tick, from a FIFO queue: a DOM event (a handler closure applied to its payload), a timer expiry, the resumption of a suspended computation, a mount, an unmount, or an entry reaction. When an instance is unmounted, its stimuli still in the queue are dropped, except the unmount itself. Only an instance with a `mount` expression has a mount and an unmount stimulus; after a render, the unmounts are enqueued before the mounts, each group in instance-path order.

**DOM events.** An event reaches the handler of the node where it happened and then those of its ancestors, outwards, each as a stimulus of its own, hence each in its own tick; onFocus and onBlur reach only the node itself. The queue is drained before the browser's event ends: that is what lets a controlled input keep what was typed. A `form` never submits by itself (the default action of submit is always prevented), and a `button` without `type` has type "button". The default action of some keys is prevented, and only when the event happened **on the element itself** and not on something inside it, so that a dialog that listens for Escape does not stop anyone from typing a space in its fields: on an element that is not natively focusable and has onKeyDown, those are Space, the arrows, Home, End, PageUp and PageDown; on a natively focusable item of a composite, the arrows, Home and End. No other default action is touched.

**Tick.** (1) Run the stimulus computation to completion or to its next suspension. Reads see the values current at the start of the tick. Each `x := v` is buffered; a second write to the same cell in the same tick is UI-501 (policy in 3.4). Each `send` appends to the target machine's queue. (2) Apply buffered writes. (3) For each machine with queued events, in instance-path order and FIFO order per machine: select the first transition, in declaration order, whose source is the current state, whose trigger matches the event, and whose guard evaluates to true over the context with the payload bound; apply its actions in order; record the entered state. If no transition is selected the event is dropped. For a composite machine, a synchronised event is selected only if both components select a transition (4.3). (4) Re-evaluate dirty derived signals in topological order of the static dependency graph. (5) Enqueue one entry-reaction stimulus per recorded state entry that has an `on m enter S` clause, in instance-path order; for one instance by machine, then in the order in which the states were entered, then in the order of the clauses. (6) Re-render every instance whose last render read a changed signal or observed a changed machine; reconcile children by path; enqueue the mounts and unmounts that follow; append the normalised VNode tree to the trace; emit `aura.degradation` once for each guard that began to fail in this render (6.1). (7) Bring the timers of each machine into line with its state, as follows.

**Timers.** The timers of a machine are, at every moment, those that its definition lists for its current state, each due when its clock reads its literal. A clock starts at 0 when the machine is allocated, so the timers of the **initial** state run from the first render, although that state is not entered and starts no reaction. A transition resets the clocks its actions name. In a composite each component keeps its own clock: a step of one component does not restart, and does not lose, a timer of the other. A timer fires at most once for each reset of its clock: one that came due with its guard false is spent.

**Focus across a render.** When the focused node is not in the new tree, and the new tree has a focusable node with the same label in the same instance (with the same keys, inside a `for`), the focus moves to that node at the end of step 6, before any reaction runs. Otherwise the focus is lost unless a reaction moves it; UI-617 warns where that can happen. A node that is still in the tree and is no longer focusable, a button that became `disabled` for example, has lost the focus in the same way. None of this is an event: no onFocus and no onBlur runs for it. Whether a DOM node is reused or replaced between two renders is not otherwise specified, and no program can observe it.

**Unmounting.** It is a stimulus: the unmount expression runs with the stored mount result, and then the slots are discarded. It may read the signals and machines of its instance; what it writes or sends to them is dropped. If the mount expression is still suspended there is no result: the mount computation is cancelled (below) and the unmount expression does not run. An unmount expression that waits is cut at that wait. At the end the runtime releases every token that the instance was given and did not consume, those that the program dropped included (UI-302 says where): nobody can hold them any more.

**Suspension and cancellation (D42).** `Fetch.request` suspends the running computation; the host handler later enqueues a resumption stimulus that resumes the one-shot continuation with the response. Writes after the resumption belong to the resumption's tick. A subscription callback runs as a stimulus of its own.

A suspended computation has an owner, and does not outlive it:

- the owner is the instance whose handler, mount or reaction started it; when that instance is unmounted the computation is cancelled;
- a computation started by a reaction `on m enter P` is also cancelled when m leaves the states of P, and when m enters one of them again, which starts the reaction afresh. If m has done so before the reaction got its turn in the queue, the reaction runs and is cut at its first wait.

In a composite a step of either component enters a pair, so it restarts a reaction on `(P, _)` also when only the other component moved (E.12, H-28).

A cancelled computation is never resumed. Its continuation is dropped, a response that arrives later is ignored, and the tokens it held are released by the runtime (`unsubscribe`, `releaseFocus`, `cancel`). Cancelling does not undo a request that the server has received. The core allows it: a one-shot continuation may be dropped, and a host resumes it at most once (VERAI 5.1 H.5). Without this rule the answer to a request could arrive in a later opening of the same dialog and be shown as the answer to the second (E.12, H-06). One consequence to know: a reaction that itself sends the event that leaves its state, and then waits again, is cut at that wait.

**References to nodes that are not rendered.** A node is rendered when it is in the VNode tree of the last render.

- An `aria-labelledby`, `aria-describedby`, `aria-controls` or `for` attribute whose node is not in the tree being rendered is omitted from its element in that render. The rules read attributes as written (R10, C.6), and R7 and R8 say when a reference counts as a name or a label.
- A combobox whose `aria-controls` is omitted for that reason has `aria-expanded="false"` in that render, whatever its expression says: nothing is expanded when the list is not there. ARIA 1.2 requires `aria-controls` while the combobox is expanded, and axe-core reports it.
- `Dom.focus` and `Dom.blur` on a node that is not rendered do nothing, like the other focus operations, and the runtime emits the telemetry event `aura.missing_node` (6.2).
- `Dom.trapFocus` on a node that is not rendered returns the token of a trap without effect: it confines nothing, it is not the active trap of its layer, and releasing it does nothing. The token is consumed like any other (2.3), and the runtime emits `aura.missing_node`.

An entry reaction runs after the render of the state it reacts to (steps 5 and 6 of a tick), so it can move the focus to a node which that state shows. An event handler cannot focus a node that its own write or event makes appear, because the handler runs before that render. E.10 shows the first.

**Focus operations.** The argument of `Dom.focus` and `Dom.restoreFocus` is the reference of a focusable node (C.4), since a browser ignores the call on any other (UI-733). A message that should receive the focus carries `tabindex="-1"`, which C.6 allows on a node that is not interactive.

`Dom.restoreFocus @n` focuses `@n` if a render removed the node that had the focus and nothing has taken the focus since; otherwise it does nothing. It is for changes that the person did not ask for, such as a notice that goes away by itself: `Dom.focus` there would take the focus from someone who is typing somewhere else. E.2 uses it.

`Dom.focusItem (@n, step)` serves composites whose items are other components, which `@m` cannot reach. The items of `@n` are the rendered nodes whose role R5 places in the composite `@n` and whose role parent is `@n`, or a group, row or rowgroup inside it, in document order and whatever component they belong to. First and Last focus the first and the last; Next and Previous the neighbour of the item that has the focus or contains it, and stop at the ends; with no item focused, Next is First and Previous is Last. With no items it does nothing. E.4 uses it.

**A composite is always reachable.** When a composite that is not itself a tab stop has items in the tree and `tabindex` is "-1" on all of them, which can happen when they have the conditional form and no condition holds, the runtime renders the first item with "0". A tablist in which no tab is selected yet is an example.

**Focus traps.** The layer of a trap is that of its node: overlay if the node or an ancestor has `layer: overlay`, flow otherwise. The active trap of a layer is the newest one not released; releasing it makes the one before active again.

**Reaction chains.** Entry reactions may send events, which may enter states with reactions. The runtime gives each stimulus a length: 0 if it comes from outside (an event that the person causes, a timer, a response, a message of a subscription), and one more than that of the tick that caused it if it is a reaction, a mount, an unmount, an event caused by a Dom operation, or a timer of 0 ms. A length over the chain budget (default 100, configurable) is UI-503: a trap in dev and test builds, and in production the chain is cut and a telemetry event is emitted. Stimuli that one tick causes side by side do not add up: a list of 300 rows that each load when they are mounted is not a chain. Absence of such livelock is not a static claim (Part IX).

**Time.** The reference runtime and the test harness use a virtual clock; production uses the host's monotonic clock. Timer tolerance is a property of the production scheduler and is tested, not specified here (4.4).

**Trace normal form.** For DT-A2 a VNode tree is normalised by replacing each handler closure with its event name, each style reference with its emitted class name, and each generated id with its node label path.
