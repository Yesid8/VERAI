> AURA 3.3 specification --- file 3 of 10. Index, reading order and cross-reference key: [README.md](README.md).

# PART III: REACTIVITY

## 3.1 Signals are second-class

A signal is introduced by a declaration and referred to only by name:

```
signal count : Int = 0                    -- component or module scope
derive label : Str = show(read count)     -- derived signal; body at the derive row
... read count ...                        -- expression of type Int, effect sig.read
... count := read count + 1 ...           -- expression of type Unit, effect sig.write
<Stepper signal value = count/>           -- bind the child's signal prop `value` to `count`
```

A signal name may occur in exactly four positions: after `read`; on the left of `:=`; on the right of a signal-prop binding in a component call; and in its own declaration. Any other occurrence --- as an argument, in a record or list, as a result, as an ordinary prop --- is UI-404. A signal is therefore never a value in the surface language: it has no type that a variable could hold, and no closure can capture "the signal", only mention `read x` or `x := e` by name. Signal declarations are not expressions: they cannot occur under a conditional, in a loop or inside a function body, so the set of signals of a component template is finite and known statically. Per-item state in a list is obtained by giving each item a component instance (2.7), never by creating signals dynamically.

**Signal props.** A component declares `signal p : read t` or `signal p : write t` in its props block. Mode read permits `read p`; mode write permits `read p` and `p := e`. A call site binds p to a signal in scope: a plain signal for either mode, a derived signal or a read-mode prop for mode read only (UI-406 otherwise), and of exactly the type t (E-401 otherwise): a signal of type Percentage does not bind to a prop `write Int`, through which it could be given 200. Inside the callee, p is a signal name like any other.

**Closures that mention signals** may escape: as event handlers, as function props, and as the content of a signal or a record. This is harmless to the dependency analysis for every position except one, and that one is excluded (UI-407). In a derive body, and in every module-level def that a derive body reaches, no signal may be read, and no prop mentioned, whose type **contains** a function type with a non-empty effect row, at any depth: inside a record, a list, an option or a datatype. Such a value may read signals that the body does not name. A derive body may call module-level defs freely, and may write and call functions of its own; their reads are counted where they are written (3.3).

3.2 excluded only free variables that are functions, which left a way around. With `signal f : (Unit -w-> Int ! <sig.read>)`, `derive d : Int = apply(read f) + 1` has the static reads { f }; a handler may then write `f := fn(u: Unit) => read d`, and evaluating d reads d. The program passed every rule of 3.2, and its elaboration passes VERAI's checker (finding R-32).

**Honest note on the core.** The elaborated term does contain signal values: `signal x : t = e` elaborates to an unrestricted binding of prelude type `Signal t`, and the runtime keeps a mutable cell behind it (B.2, 2.7). Second-classness is a property of the surface program, enforced by aura-elab before elaboration; the core type system does not know it. What the core does enforce is the read/write split, because `sigRead` and `sigWrite` carry different effect labels and a derive thunk is checked against the closed row `<SigRead>`.

## 3.2 Effects and ticks

`read` performs sig.read; `:=` performs sig.write; a derive body is checked at the derive row `<sig.read>` and anything else in it is UI-403 (in particular a write, a send, or any host effect). Raw reference operations of the core (new, get, put), direct `do` on the four reactive labels and on Telemetry, a handler (or a type `Hnd`) for one of these five, and the primitives and types that B.2 marks "elaborator only" are not available in AURA source (UI-408): signals are the only mutable state a component has, and the reactive labels enter rows only through the prelude signatures of B.2.

The runtime processes one stimulus per tick (2.7): writes are buffered and applied together, machine events are processed, derived signals re-evaluate in topological order, entry reactions are queued, affected instances re-render. Within a stimulus computation, reads see the values current at the start of the tick.

## 3.3 The static dependency graph

For each derived signal d, reads(d) is the set of signal names x such that `read x` occurs anywhere in d's body --- under any branch, inside any lambda written in the body --- together with reads(f) for every module-level def f referenced in the body, where reads(f) is defined the same way and closed over the def call graph (least fixpoint). The graph of a component template has one node per signal, derived signal and signal prop of the template plus the module-scope signals it mentions, and an edge from each s in reads(d) to d. The module graph is built the same way from module-scope declarations. Each graph is checked by Tarjan's SCC algorithm; any SCC with more than one node, or a self-edge, is UI-402 with the cycle path and the restructuring hint (split the conditional into two derived signals).

**Lemma 3.2 (over-approximation).** In any execution, the set of signals read while evaluating d's thunk is contained in the set of instances of reads(d). Status: [SKETCH]. Argument: by 3.1 every runtime read is the execution of an occurrence of `read x` for a declared name x. The occurrences that can execute during d's thunk are those written in the body, those in module defs transitively referenced, and those inside function values that come from outside the body. A value enters the body only through a prop, through a signal it reads, or as the result of a def, whose own values enter in the same three ways; by UI-407 none of them contains a function with a non-empty row, and a function of empty row performs no SigRead by the core's effect soundness. So the last group is empty. Executable form: PT-A3 instruments the reference runtime to record the read set of every derive evaluation on fuzzed programs, whose signals include some that hold functions and records of functions, and asserts containment; DT-A3 asserts, at Stage E, that the labels in the core row of each derive thunk are exactly `<SigRead>`.

**Theorem 3.3 (Acyclicity).** If every template graph and the module graph are acyclic, no evaluation of derived signals at runtime can encounter a cycle. Status: [SKETCH]. Argument: an edge of the instance-level graph is either inside one instance (a copy of a template edge), from module scope into an instance, or from an instance to a descendant through a signal-prop binding. There is no edge from a descendant to an ancestor, because a child exposes no signal upward and a derive body cannot write (UI-403). A cycle would therefore lie inside one instance or inside module scope, where the template or module graph forbids it; Lemma 3.2 transfers the conclusion to runtime read sets. Executable form: regressions A-04, R-03 and R-32; PT-A3. The cost is unchanged from 3.0: programs that are dynamically acyclic but statically cyclic are rejected.

**Theorem 3.4 (Freshness).** Within a tick, re-evaluation in the order module graph, then instances in path order (ancestors first), each in topological order of its template graph, reads only values already updated in this tick. Status: [SKETCH]; standard glitch-freedom argument over the acyclic instance graph of Theorem 3.3, using that derive bodies do not write. Mechanisation-tracked. Executable form: the nightly soak test and DT-A2.

## 3.4 The single-writer invariant and its failure policy

A second write to the same signal within one tick is UI-501. It is a runtime invariant, not a static guarantee, and its policy is fixed (D23): in dev and test builds the runtime traps, naming both write sites; in production builds the later write wins (stimulus computations are sequential, so "later" is well-defined), the tick continues, and the telemetry event `aura.double_write` is emitted with component, signal and both source locations. Production code never throws for UI-501. The generated Playwright suites run against the dev build, so a double write fails tests before it reaches production.

# PART IV: STATE MACHINES, INCLUDING TIMED

## 4.1 Model

A base machine declares finite states (the first is initial), events with an optional payload type, an optional context record with initial values, an optional clock, and transitions. A transition is `Source -Trigger-> Target when guard { actions }`; the guard and the action block are optional.

- **Guards** are Bool expressions over the context fields (by bare name) and the payload binder of the trigger. They must be pure and total: empty effect row, calling only total defs (UI-604).
- **Actions** are `set field = e` (e pure and total, over the context and the payload) and `reset c` for the declared clock. They run in order.
- **Priority** is declaration order: for the current state and event, the first transition whose guard holds is taken; if none holds, the event is dropped, in silence. Dropping is what prevents a double submission (D2), and it is also how a person presses a button and nothing happens, so the compiler says where it can occur: when a control rendered in state S can send E, and S has no transition on E or has only guarded ones, the note UI-616 names the state, the event and the control. The remedy, when one is wanted, is a last transition without a guard, which declaration order makes the "otherwise" case (E.3). A transition that can never be selected because an earlier unguarded transition has the same source and trigger is the warning UI-611.

The **control graph** has the states as nodes and one edge per transition, ignoring guards. A state is **graph-reachable** if it is reachable from the initial state in the control graph. Graph reachability over-approximates real reachability: a state that is graph-reachable may never be entered because a guard is never true. The specification uses "reachable" in this sense only, and says so wherever it matters.

**Theorem 4.2 (Reachability and coverage).** For an accepted program: (a) every declared state of every base machine is graph-reachable (UI-601 otherwise); (b) for every machine bound to a component with state-indexed render clauses, every graph-reachable state matches at least one clause (UI-602); (c) every render clause, every state test and every entry reaction matches at least one graph-reachable state (UI-601). Consequently every state the machine can actually enter has a rendering. Status: [SKETCH] --- BFS over a finite graph, plus the inclusion of real reachability in graph reachability. Executable form: golden tests per code; regressions A-05 and R-06.

## 4.2 Machines in components

```
machine form : CheckoutForm                 -- state declaration: one machine instance per component instance
... send form.Submit ...                    -- Unit, effect fsm.send; payload form: send form.EditEmail(v)
... form is Submitting ...                  -- Bool, effect fsm.read (state test in expressions)
... form.ctx.attempts ...                   -- context field read, effect fsm.read
render when form in Failed => ...           -- state-indexed render clause
on form enter Submitting => e               -- entry reaction, run at the handler row H
```

Render clauses are tried in order; a clause without `when` matches every state. A component may bind several machines; its `when` clauses must all test the same one (UI-602 otherwise, since no clause then covers the states of the other), and the others are tested with `m is S` inside the body. (The expression form uses `is` because `in` already closes a let in the inherited expression grammar; the clause form keeps `when m in S`.) Like signal names, machine names are not values: they occur only in the positions shown above (UI-404), and a child component acts on a parent's machine through a function prop that sends the event. Entry reactions are where a machine's side effects live: the machine itself stays a finite, pure object the checker can explore, and the reaction is ordinary effectful code that typically ends by sending the next event. Reactions run as stimuli of their own (2.7 step 5).

**Two things a clause can hide.** Coverage (Theorem 4.2) says that every state has a rendering, not that it has one of its own.

- **UI-615, note: states that look the same.** Two or more graph-reachable states are told apart by no clause pattern and no `is` test. The note lists the groups. A component on `Resource` with the single clause `render => <p @msg>{res.ctx.body}</p>` covers Failed and shows a failure as an empty success; the note then says that Idle, Loading, Ready and Failed look the same. Use of the context does not count as telling states apart, because that program uses it.
- **UI-617, warning: the focus is lost.** A transition leads from a state whose rendering has a focusable node `@n` (or one without a label) to a state whose rendering has none with that label, and no reaction on entering the second performs `Dom.focus`, `Dom.restoreFocus`, `Dom.focusItem` or `Dom.trapFocus`. A person who works with the keyboard is then put back at the start of the page. The rendering of a state is its clause, with each `if` on an `is` test resolved for that state; what depends on another condition may be there, before and after. A node without a label counts as kept when the same node of the source is in both renderings, and a component call counts as focusable when its component can render a focusable node. When the label stays, the runtime keeps the focus (2.7). The warning is given once per state entered.

## 4.3 Parallel composition

`fsm C = A || B sync { E1, ..., En }` is the only composition form in 3.3.

- **States** are pairs (a, b); the initial state is the pair of initial states. Nested composition nests pairs.
- **Events** are the union of the two event sets. Every event listed in sync must be declared in both machines with the same payload type (UI-608). An event name declared in both machines but not listed is rejected (UI-609): shared names synchronise or do not exist.
- **Semantics.** A synchronised event is taken only if both components select a transition for it in their current states; then both move in the same step. Otherwise the event is dropped by both. An unsynchronised event moves the one component that declares it and leaves the other in place. Timed transitions of each component fire independently.
- **Context and clocks.** The composite context is the disjoint union of the component contexts and each component keeps its own clock: a reset, a timer or a bound always concerns the clock of the component that declares it (B.2, B.3), so a step of one component never restarts or loses a timer of the other; a field or clock name declared in both is UI-614.
- **Budget.** If the number of states of A times the number of states of B exceeds the composite state budget (default 4096, configurable per project) the declaration is rejected with UI-607 before any exploration.
- **Reachability is computed, not assumed (D5).** The checker explores the product control graph from the initial pair: unsynchronised and timed transitions interleave, synchronised transitions require both edges, guards are treated as possibly true, and `after` transitions as always enabled. This is the untimed abstraction; it over-approximates the timed behaviour, and is stated as such. Pairs not reached are **dead pairs**.

Dead pairs are normal: synchronisation exists to exclude combinations. They are therefore not errors in themselves --- 3.0's wording would have rejected every useful product. The rule is: a render clause or state test whose pattern matches only dead pairs is UI-601, with the dead pairs listed; coverage (UI-602) is required for reached pairs only; `aurac check` prints the dead pairs of every composite as the note UI-610. Patterns over pairs are `(P, Q)` with `_` as wildcard.

## 4.4 Timed machines

```
fsm ToastLifecycle {
  states { Hidden, Entering, Visible, Leaving }
  events { Show, Dismiss }
  clock c
  transitions {
    Hidden   -Show->          Entering { reset c }
    Entering -after(180ms)->  Visible  { reset c }
    Visible  -after(4000ms)-> Leaving  { reset c }
    Visible  -Dismiss->       Leaving  { reset c }
    Leaving  -after(220ms)->  Hidden
  }
  invariants { Entering: c <= 180ms; Visible: c <= 4000ms; Leaving: c <= 220ms }
}
```

A machine has at most one clock. `after(t)` fires when the clock reaches t while the machine is in the source state. A **timed state** is one with an invariant or an outgoing `after` transition. Rules: bounds are literal durations (UI-606); every transition entering a timed state resets the clock (UI-612) --- without this the clock value on entry is unknown and no static statement about `after` is possible; an invariant or `after` without a declared clock is UI-612 as well. The initial state may be a timed state: its clock starts at 0 with the machine (2.7).

**Theorem 4.4 (Static timed progress).** For every state s with invariant c <= B, some outgoing transition is satisfiable at a clock value not exceeding B. Decision procedure: let T be the set of literals of the outgoing `after` transitions of s. The state passes iff s has an event-triggered exit, or T is non-empty and **min(T) <= B**. A state with an invariant and no exit at all fails. Failure is UI-605. Status: [SKETCH] --- interval arithmetic on literals, using UI-612 for the clock value 0 on entry, and 2.7 for the initial state. Executable form: regressions A-08 and R-16 (a state with exits after(100ms) and after(500ms) under invariant c <= 200ms is accepted; with only after(500ms) it is rejected). An `after(t)` with t > B can never fire and is the warning UI-611.

"Satisfiable" is not "taken". A guarded `after` exit may find its guard false, and an event exit needs the event to arrive. When the only exits within the bound are event-triggered, the invariant is not enforceable by the machine; this is the warning UI-613, and at runtime the expiry is reported as UI-502 through telemetry while the machine stays in the state. Scheduler conformance --- the production runtime fires `after(t)` within t plus the project's declared tolerance --- is a generated-test obligation (one Playwright check per timed transition, Part VIII), reported as test results and never as a theorem. The tolerance is a project configuration constant recorded in DECISIONS.md, not a number this specification owns.

**Timed products.** In a composite each component keeps its clock and its invariants; Theorem 4.4 is checked per component, on the component's own declaration; composite reachability runs on the untimed abstraction of 4.3. No claim is made about joint timing of the components.

## 4.5 Standard-library machine: Resource

Asynchronous data follows one pattern in 3.3: a Resource machine, an entry reaction that performs the fetch, and state-indexed rendering of the loading states.

```
fsm Resource {
  states { Idle, Loading, Ready, Failed }
  events { Load, Resolve(Str), Reject(Str) }
  context { body : Str = "", error : Str = "" }
  transitions {
    Idle    -Load->       Loading
    Loading -Resolve(b)-> Ready   { set body = b }
    Loading -Reject(e)->  Failed  { set error = e }
    Ready   -Load->       Loading
    Failed  -Load->       Loading
  }
}
```

The payload is the raw response body; decoding into typed data is done with the prelude `decode` (B.2) in the reaction, before it answers, so that a body that cannot be read is a failure and not an empty success (E.8). Generic (type-parameterised) machines are not in 3.3. Because every reachable state needs a render clause (U4), a component using Resource has a rendering for loading and for failure, and is told when one of them is not its own (UI-615). Example E.8.
