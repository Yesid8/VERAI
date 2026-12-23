// The reference runtime of AURA 3.3, section 2.7: one stimulus per tick, from a FIFO queue.
// The numbers in comments are the steps of a tick.

import { type Clock, hostClock } from "./clock.js";
import type { Bound, FsmDef, FsmEvent, State, Timer } from "./machine.js";
import {
  type Attr, type Call, type Component, type Effect, type Element, type Handler, type Node, type Request, type Response,
  type Spec, type Tree, type VNode, type Waiting,
  Ref, focusable, itemsOf, keyPath, normal, type Normal, part, prevents, settle,
} from "./vnode.js";

/** A failure that a development build stops at (3.4, 2.7). Production never throws one. */
export class AuraTrap extends Error {
  constructor(
    readonly code: "UI-402" | "UI-501" | "UI-503",
    message: string,
  ) {
    super(`${code}: ${message}`);
    this.name = "AuraTrap";
  }
}

export type TVal = number | string | boolean | null;

export interface TelemetryRecord {
  readonly schema: string;
  readonly name: string;
  readonly fields: readonly (readonly [string, TVal])[];
}

export type Politeness = "Polite" | "Assertive";
export type ItemStep = "First" | "Last" | "Next" | "Previous";

/** What the runtime asks of the page and of the application around it. */
export interface Host {
  /**
   * The page shows this tree now. If the node with the focus is not in it, or is not focusable any more, nothing has the
   * focus. No event is told for that.
   */
  commit(tree: Tree): void;
  /** The id of the node with the focus. */
  focused(): string | null;
  focus(id: string): void;
  blur(): void;
  announce(politeness: Politeness, text: string): void;
  log(record: TelemetryRecord): void;
  request(request: Request, answer: (r: Response) => void): void;
  subscribe(url: string, message: (text: string) => void): () => void;
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
  current(): string;
  /** Starts a navigation, and returns how it ends. */
  begin(url: string): (commit: boolean) => void;
}

/** A signal, plain or derived. Only the runtime touches its fields. */
export interface Signal<T> {
  readonly name: string;
  /** The path of the instance that owns it; null in module scope. */
  readonly owner: string | null;
  /** @internal */ value: T;
  /** @internal */ readonly readers: Set<Derived<unknown>>;
}

/** @internal */
export interface Derived<T> extends Signal<T> {
  body: () => T;
  readonly reads: Set<Signal<unknown>>;
  readonly scope: Scope | null;
  readonly index: number;
  dirty: boolean;
  running: boolean;
}

/** A machine of an instance. */
export interface Machine<C> {
  readonly def: FsmDef<C>;
  /** @internal */ readonly scope: Scope;
  /** @internal */ readonly index: number;
  /** @internal */ state: State;
  /** @internal */ ctx: C;
  /** @internal The time at which each clock was 0. */ readonly zero: number[];
  /** @internal The timers and bounds spent since their clock was reset. */ readonly spent: Set<string>;
  /** @internal The length of the chain that last reset a clock. */ depth: number;
  /** @internal */ queue: FsmEvent[];
}

type Kind = "SubToken" | "TrapToken" | "NavToken";

/** A once-only token (2.3). The type system of VERAI sees that it is used once. */
export interface Token<K extends Kind = Kind> {
  readonly kind: K;
  /** @internal */ readonly holder: Set<Token>;
  /** @internal */ end: ((commit: boolean) => void) | null;
}

interface Trap {
  readonly id: string;
  readonly overlay: boolean;
}

interface Reaction {
  readonly machine: Machine<unknown>;
  when: (s: State) => boolean;
  run: () => Effect;
}

/** @internal A computation that a stimulus starts, with the tokens it was given. */
interface Computation {
  readonly owner: Scope | null;
  readonly depth: number;
  readonly tokens: Set<Token>;
  readonly reaction: Reaction | null;
  readonly done: (result: unknown) => void;
  body: Waiting<unknown> | null;
  live: boolean;
}

interface Stimulus {
  readonly owner: Scope | null;
  /** How many stimuli caused one another before this one, since the last from outside. */
  readonly depth: number;
  readonly what: string;
  /** An unmount is never dropped. */
  readonly last?: boolean;
  readonly run: () => void;
}

/** What an instance reads while it renders, or a derived signal while it is evaluated. */
interface Reader {
  readonly signals: Set<Signal<unknown>>;
  readonly machines: Set<Machine<unknown>> | null;
}

/** A component instance (2.7), and what its component calls while it renders. */
export class Scope {
  /** @internal */ readonly signals: Signal<unknown>[] = [];
  /** @internal */ readonly derived: Derived<unknown>[] = [];
  /** @internal */ readonly machines: Machine<unknown>[] = [];
  /** @internal */ readonly reactions: Reaction[] = [];
  /** @internal */ readonly waiting = new Set<Computation>();
  /** @internal */ readonly tokens = new Set<Token>();
  /** @internal */ life: { mount: () => Effect<unknown>; unmount: (held: never) => Effect } | null = null;
  /** @internal */ held: { value: unknown } | null = null;
  /** @internal */ gone = false;
  /** @internal */ call: Call;
  /** @internal */ output: VNode | null = null;
  /** @internal */ reader: Reader = { signals: new Set(), machines: new Set() };
  /** @internal */ failing = new Map<string, number>();
  private readonly keys: string[] = [];
  private readonly ranks: number[] = [];
  private readonly at = { signal: 0, derived: 0, machine: 0, reaction: 0 };

  /** @internal */
  constructor(
    readonly rt: Runtime,
    call: Call,
  ) {
    this.call = call;
  }

  get path(): string {
    return this.call.path;
  }

  /** @internal Runs the component with its slots from the first one. */
  render(call: Call): void {
    this.call = call;
    this.at.signal = this.at.derived = this.at.machine = this.at.reaction = 0;
    this.reader = { signals: new Set(), machines: new Set() };
    const before = this.failing;
    this.failing = new Map();
    this.output = this.rt.reading(this.reader, () => call.component(this, call.props as never));
    for (const [what, count] of this.failing) {
      if (count <= (before.get(what) ?? 0)) continue;
      const [component, prop, policy] = JSON.parse(what) as [string, string, string];
      const severity = policy === "fail_closed" ? "blocked" : "degraded";
      this.rt.failed.push({ component, prop, policy, severity });
    }
  }

  /** `signal x : t = e`. */
  signal<T>(name: string, init: () => T): Signal<T> {
    const i = this.at.signal++;
    return (this.signals[i] ??= { name, owner: this.path, value: init(), readers: new Set() }) as Signal<T>;
  }

  /** `derive d : t = e`. The body is evaluated again in every render, because it may mention props. */
  derive<T>(name: string, body: () => T): Signal<T> {
    const i = this.at.derived++;
    const d = (this.derived[i] ??= this.rt.derived(name, this, i)) as Derived<T>;
    d.body = body;
    this.rt.evaluate(d);
    return d;
  }

  /** `machine m : F`. */
  machine<C>(def: FsmDef<C>): Machine<C> {
    const i = this.at.machine++;
    let m = this.machines[i] as Machine<C> | undefined;
    if (!m) {
      const now = this.rt.clock.now();
      const preset = this.rt.preset(def.name, this.call.name);
      m = {
        def, scope: this, index: i, state: preset?.state ?? def.init, ctx: preset ? (preset.ctx as C) : def.ctx0, queue: [], depth: this.rt.depth,
        zero: Array.from({ length: def.clocks }, () => now), spent: new Set(),
      };
      this.machines[i] = m as Machine<unknown>;
      this.rt.timed.add(m as Machine<unknown>);
    }
    return m;
  }

  /** `on m enter P => e`. */
  onEnter<C>(m: Machine<C>, when: (s: State) => boolean, run: () => Effect): void {
    const i = this.at.reaction++;
    const r = (this.reactions[i] ??= { machine: m as Machine<unknown>, when, run });
    r.when = when;
    r.run = run;
  }

  /** `mount => e1 unmount (x) => e2`. */
  lifecycle<T>(mount: () => Effect<T>, unmount: (held: T) => Effect): void {
    this.life = { mount, unmount };
  }

  /** `<D ...>`: the site is the index of the call in this component. */
  component<P>(site: number, component: Component<P>, props: P, name = component.name): VNode {
    const keys = [...this.keys];
    const call: Call = {
      path: `${this.path}/${site}${keyPath(keys)}`, order: [...this.call.order, site, ...this.ranks],
      site, keys, component: component as Component<never>, name, props,
    };
    return { t: "instance", call };
  }

  /** `for x in xs key k { ... }`. The site is the index of the `for` in this component. */
  keyed<T>(site: number, xs: readonly T[], key: (x: T) => string | number, body: (x: T) => readonly VNode[]): VNode {
    const seen = new Set<string>();
    const items: (readonly [string, readonly VNode[]])[] = [];
    for (const x of xs) {
      const k = String(key(x));
      if (seen.has(k)) {
        this.rt.duplicate(`${this.path}#${site}${keyPath(this.keys)}`, this.call.name, k);
        continue;
      }
      seen.add(k);
      this.keys.push(k);
      this.ranks.push(items.length);
      try {
        items.push([k, body(x)]);
      } finally {
        this.keys.pop();
        this.ranks.pop();
      }
    }
    return { t: "keyed", items };
  }

  /** `@n`; inside a `for`, the node of the same item. */
  ref(label: string): Ref {
    return new Ref(`${this.path}@${part(label)}${keyPath(this.keys)}`, this.call.name, label);
  }

  el(tag: string, spec: Spec, ...children: VNode[]): VNode {
    return { t: "element", scope: this, id: spec.n === undefined ? null : this.ref(spec.n).id, tag, spec, children };
  }

  text(text: string): VNode {
    return { t: "text", text };
  }

  /** A guard failed in this render, for a prop of `component` (6.1). */
  degraded(component: string, prop: string, policy: "fail_open" | "fail_closed"): void {
    const what = JSON.stringify([component, prop, policy, ...this.keys]);
    this.failing.set(what, (this.failing.get(what) ?? 0) + 1);
  }
}

export interface Options {
  readonly host: Host;
  readonly clock?: Clock;
  /** A production build throws no trap: it goes on, and reports. */
  readonly production?: boolean;
  /** The state in which a machine is allocated, for a test that begins in the middle; null for the initial one. */
  readonly preset?: (machine: string, component: string) => { state: State; ctx: unknown } | null;
  /** The longest chain of stimuli that cause one another (UI-503). */
  readonly chain?: number;
  /** Receives the normalised tree at the end of every tick. */
  readonly trace?: (tree: Normal) => void;
  /** Receives what each evaluation of a derived signal has read (PT-A3). */
  readonly evaluated?: (d: Signal<unknown>, reads: ReadonlySet<Signal<unknown>>) => void;
}

const byOrder = (a: readonly number[], b: readonly number[]): number => {
  for (let i = 0; i < a.length && i < b.length; i++) {
    const d = (a[i] ?? 0) - (b[i] ?? 0);
    if (d) return d;
  }
  return a.length - b.length;
};

export class Runtime {
  readonly clock: Clock;
  /** @internal */ readonly timed = new Set<Machine<unknown>>();
  /** @internal */ readonly failed: { component: string; prop: string; policy: string; severity: string }[] = [];
  /** @internal The length of the chain that the stimulus in progress ends. */ depth = 0;
  private readonly host: Host;
  private readonly o: Options;
  private readonly queue: Stimulus[] = [];
  private readonly scopes = new Map<string, Scope>();
  private readonly module = new Map<string, Signal<unknown>>();
  private moduleDerived = 0;
  private readonly writes = new Map<Signal<unknown>, { value: unknown; at: string }>();
  private readonly sent = new Set<Machine<unknown>>();
  private readonly traps: Trap[] = [];
  private repeated = new Set<string>();
  private repeating = new Set<string>();
  private root: Call | null = null;
  private tree: Tree | null = null;
  private lastNormal: Normal | null = null;
  private reader: Reader | null = null;
  private now: Computation | null = null;
  private busy = false;
  /** Whether a render took the focus away, and nothing has it since. */
  private lost = false;
  private alarm: (() => void) | null = null;

  constructor(options: Options) {
    this.o = options;
    this.host = options.host;
    this.clock = options.clock ?? hostClock();
  }

  // ---- Signals (Part III)

  /** A signal of module scope, by its qualified name. */
  global<T>(name: string, init: () => T): Signal<T> {
    let s = this.module.get(name);
    if (!s) this.module.set(name, (s = { name, owner: null, value: init(), readers: new Set() }));
    return s as Signal<T>;
  }

  /** A derived signal of module scope. */
  globalDerive<T>(name: string, body: () => T): Signal<T> {
    let s = this.module.get(name) as Derived<T> | undefined;
    if (!s) {
      s = this.derived<T>(name, null, this.moduleDerived++);
      s.body = body;
      this.module.set(name, s as Signal<unknown>);
      this.evaluate(s);
    }
    return s;
  }

  /** @internal */
  derived<T>(name: string, scope: Scope | null, index: number): Derived<T> {
    return {
      name, owner: scope?.path ?? null, value: undefined as T, readers: new Set(), body: () => undefined as T,
      reads: new Set(), scope, index, dirty: true, running: false,
    };
  }

  read<T>(s: Signal<T>): T {
    this.reader?.signals.add(s as Signal<unknown>);
    const d = s as Derived<T>;
    if (d.running) {
      if (!this.o.production) throw new AuraTrap("UI-402", `the evaluation of \`${d.name}\` reads \`${d.name}\``);
    } else if (d.dirty) this.evaluate(d);
    return s.value;
  }

  /** `x := e`, at a place of the source. */
  write<T>(s: Signal<T>, value: T, at = "?"): void {
    if (this.isGone(s)) return;
    const first = this.writes.get(s as Signal<unknown>);
    if (first) {
      if (!this.o.production) {
        throw new AuraTrap("UI-501", `\`${s.name}\` is written twice in one tick: at ${first.at} and at ${at}`);
      }
      const component = this.scopes.get(s.owner ?? "")?.call.name ?? null;
      this.report("aura.double_write", { component, signal: s.name, first: first.at, second: at });
    }
    this.writes.set(s as Signal<unknown>, { value, at });
  }

  /** @internal */
  preset(machine: string, component: string): { state: State; ctx: unknown } | null {
    return this.o.preset?.(machine, component) ?? null;
  }

  private isGone(s: Signal<unknown>): boolean {
    return s.owner !== null && !this.scopes.has(s.owner);
  }

  /** @internal */
  reading<T>(reader: Reader, body: () => T): T {
    const before = this.reader;
    this.reader = reader;
    try {
      return body();
    } finally {
      this.reader = before;
    }
  }

  /** @internal */
  evaluate(d: Derived<never> | Derived<unknown>): boolean {
    const x = d as Derived<unknown>;
    for (const s of x.reads) s.readers.delete(x);
    x.reads.clear();
    x.running = true;
    let value: unknown;
    try {
      value = this.reading({ signals: x.reads, machines: null }, x.body);
    } finally {
      x.running = false;
      this.o.evaluated?.(x, x.reads);
    }
    for (const s of x.reads) s.readers.add(x);
    const changed = x.dirty || !Object.is(value, x.value);
    x.dirty = false;
    x.value = value;
    return changed;
  }

  // ---- Machines (Part IV)

  state<C>(m: Machine<C>): State {
    this.reader?.machines?.add(m as Machine<unknown>);
    return m.state;
  }

  ctx<C>(m: Machine<C>): C {
    this.reader?.machines?.add(m as Machine<unknown>);
    return m.ctx;
  }

  /** `send m.E(e)`. */
  send<C>(m: Machine<C>, e: string, p?: unknown): void {
    if (m.scope.gone) return;
    m.queue.push(p === undefined ? { e } : { e, p });
    this.sent.add(m as Machine<unknown>);
  }

  // ---- The operations of the effects (B.1). They belong to the computation in progress.

  readonly dom = {
    focus: (n: Ref): void => {
      if (this.rendered(n, "focus")) this.host.focus(n.id);
    },
    blur: (n: Ref): void => {
      if (this.rendered(n, "blur") && this.host.focused() === n.id) this.host.blur();
    },
    restoreFocus: (n: Ref): void => {
      if (this.rendered(n, "restoreFocus") && this.lost) this.host.focus(n.id);
    },
    focusItem: (n: Ref, step: ItemStep): void => {
      const of = this.rendered(n, "focusItem");
      if (!of || !this.tree) return;
      const items = itemsOf(this.tree, of);
      let at = this.tree.elements.get(this.host.focused() ?? "") ?? null;
      while (at && !items.includes(at)) at = at.parent;
      const i = at ? items.indexOf(at) : -1;
      const last = items.length - 1;
      const to = {
        First: 0,
        Last: last,
        Next: Math.min(i + 1, last),
        Previous: i < 0 ? last : Math.max(i - 1, 0),
      }[step];
      const item = items[to];
      if (item) this.host.focus(item.id);
    },
    trapFocus: (n: Ref): Token<"TrapToken"> => {
      const e = this.rendered(n, "trapFocus");
      if (!e) return this.token("TrapToken", () => {});
      let overlay = false;
      for (let p: Element | null = e; p; p = p.parent) overlay ||= p.spec.overlay === true;
      const trap: Trap = { id: n.id, overlay };
      this.traps.push(trap);
      return this.token("TrapToken", () => void this.traps.splice(this.traps.indexOf(trap), 1));
    },
    releaseFocus: (t: Token<"TrapToken">): void => this.end(t, false),
    announce: (politeness: Politeness, text: string): void => this.host.announce(politeness, text),
  };

  readonly fetch = {
    subscribe: (url: string, message: (text: string) => Effect): Token<"SubToken"> => {
      const owner = this.now?.owner ?? null;
      const close = this.host.subscribe(url, (text) => {
        if (t.end) this.outside(owner, "a message of a subscription", () => (t.end ? message(text) : undefined));
      });
      const t = this.token("SubToken", close);
      return t;
    },
    unsubscribe: (t: Token<"SubToken">): void => this.end(t, false),
  };

  readonly navigate = {
    current: (): string => this.host.current(),
    begin: (url: string): Token<"NavToken"> => this.token("NavToken", this.host.begin(url)),
    commit: (t: Token<"NavToken">): void => this.end(t, true),
    cancel: (t: Token<"NavToken">): void => this.end(t, false),
  };

  readonly storage = {
    getItem: (k: string): string | null => this.host.getItem(k),
    setItem: (k: string, v: string): void => this.host.setItem(k, v),
    removeItem: (k: string): void => this.host.removeItem(k),
  };

  /** `Clock.now`. */
  time(): number {
    return Math.floor(this.clock.now());
  }

  /** `emit`. */
  log(record: TelemetryRecord): void {
    this.host.log(record);
  }

  private token<K extends Kind>(kind: K, end: (commit: boolean) => void): Token<K> {
    const holder = this.now?.tokens ?? new Set<Token>();
    const t: Token<K> = { kind, holder, end };
    holder.add(t);
    return t;
  }

  private end(t: Token, commit: boolean): void {
    const end = t.end;
    t.end = null;
    t.holder.delete(t);
    end?.(commit);
  }

  private release(tokens: Set<Token>): void {
    for (const t of [...tokens].reverse()) this.end(t, false);
    tokens.clear();
  }

  private rendered(n: Ref, operation: string): Element | null {
    const e = this.tree?.elements.get(n.id) ?? null;
    if (!e) this.report("aura.missing_node", { component: n.component, node: n.label, operation });
    return e;
  }

  /** @internal */
  duplicate(list: string, component: string, key: string): void {
    if (!this.repeated.has(list) && !this.repeating.has(list)) this.report("aura.duplicate_key", { component, key });
    this.repeating.add(list);
  }

  private report(name: string, fields: Record<string, TVal>): void {
    this.host.log({ schema: "Aura", name, fields: Object.entries(fields) });
  }

  // ---- Stimuli

  /** Shows a component as the root. */
  start<P>(component: Component<P>, props: P, name = component.name): void {
    this.root = { path: "", order: [], site: 0, keys: [], component: component as Component<never>, name, props };
    this.outside(null, "the first render", () => undefined);
  }

  /** Takes the root away: every instance is unmounted. */
  stop(): void {
    this.root = null;
    this.outside(null, "the end", () => undefined);
  }

  /**
   * An event of the page at a node. It reaches the handlers of the node and then of its ancestors, each in its own tick,
   * and all of them have run when this returns, unless the runtime itself caused the event.
   */
  event(id: string, name: string, payload?: unknown): { readonly prevented: boolean } {
    const at = this.tree?.elements.get(id);
    if (!at) return { prevented: false };
    const own = name === "onFocus" || name === "onBlur";
    const depth = this.busy ? this.depth + 1 : 0;
    for (let e: Element | null = at; e; e = own ? null : e.parent) {
      const handler: Handler | undefined = e.spec.on?.[name];
      if (handler) this.push(this.computed(e.scope, `${name} of ${e.scope.call.name}`, depth, () => handler(payload)));
    }
    this.drain();
    return { prevented: prevents(at, name, payload) };
  }

  /** The page tells that the focus has moved, or that nothing has it. */
  focusMoved(): void {
    this.lost = false;
  }

  /** The node inside which the focus stays, when a trap is active: that of the overlay, if it has one. */
  trapped(): string | null {
    const active = (overlay: boolean): Trap | undefined =>
      this.traps.filter((t) => t.overlay === overlay && this.tree?.elements.has(t.id)).at(-1);
    return (active(true) ?? active(false))?.id ?? null;
  }

  private push(s: Stimulus): void {
    this.queue.push(s);
  }

  private outside(owner: Scope | null, what: string, body: () => Effect<unknown>): void {
    if (owner?.gone) return;
    this.push(this.computed(owner, what, 0, body));
    this.drain();
  }

  private computed(
    owner: Scope | null, what: string, depth: number, body: () => Effect<unknown>,
    more: { reaction?: Reaction; done?: (result: unknown) => void } = {},
  ): Stimulus {
    const c: Computation = {
      owner, depth, tokens: new Set(), reaction: more.reaction ?? null, done: more.done ?? (() => {}), body: null, live: true,
    };
    const run = (): void => {
      this.now = c;
      const r = body();
      if (r !== null && typeof r === "object" && Symbol.iterator in r && "next" in r) {
        c.body = r as Waiting<unknown>;
        this.resume(c);
      } else this.finish(c, r);
    };
    return { owner, depth, what, run };
  }

  /** (1) Runs a computation to its end or to its next wait. */
  private resume(c: Computation, response?: Response): void {
    this.now = c;
    const body = c.body as Generator<Request, unknown, Response | undefined>;
    const r = body.next(response);
    if (r.done) return this.finish(c, r.value);
    c.owner?.waiting.add(c);
    let answered = false;
    this.host.request(r.value, (response) => {
      if (answered || !c.live) return;
      answered = true;
      this.push({
        owner: c.owner, depth: 0, what: "a response", run: () => {
          if (!c.live) return;
          c.owner?.waiting.delete(c);
          this.resume(c, response);
        },
      });
      this.drain();
    });
  }

  private finish(c: Computation, result: unknown): void {
    c.live = false;
    // What the program dropped, or gave to the mount result, is released when the instance ends.
    if (c.owner) for (const t of c.tokens) c.owner.tokens.add(t);
    c.done(result);
  }

  private cancel(c: Computation): void {
    c.live = false;
    c.body = null;
    c.owner?.waiting.delete(c);
    this.release(c.tokens);
  }

  private drain(): void {
    if (this.busy) return;
    this.busy = true;
    try {
      for (;;) {
        for (let s = this.queue.shift(); s; s = this.queue.shift()) this.tick(s);
        const due = this.nextTimer(true);
        if (!due) break;
        const { machine, timer } = due;
        machine.spent.add(spentKey(timer));
        if (!("e" in timer)) {
          this.report("aura.timer_expiry", {
            component: machine.scope.call.name, machine: machine.def.name, state: JSON.stringify(machine.state), ms: timer.ms,
          });
          continue;
        }
        this.push({
          owner: machine.scope, depth: timer.ms > 0 ? 0 : machine.depth + 1, what: `a timer of ${machine.def.name}`,
          run: () => this.send(machine, timer.e),
        });
      }
    } catch (e) {
      this.queue.length = 0;
      this.writes.clear();
      for (const m of this.sent) m.queue = [];
      this.sent.clear();
      throw e;
    } finally {
      this.busy = false;
      this.now = null;
      this.depth = 0;
    }
    // (7) One alarm, for the first of the timers.
    this.alarm?.();
    const next = this.nextTimer(false);
    this.alarm = next ? this.clock.at(next.at, () => this.drain()) : null;
  }

  private nextTimer(due: boolean): { machine: Machine<unknown>; timer: Timer | Bound; at: number } | null {
    const now = this.clock.now();
    let best: { machine: Machine<unknown>; timer: Timer | Bound; at: number } | null = null;
    for (const machine of this.timed) {
      const { def, state, zero, spent } = machine;
      for (const timer of [...def.timers(state), ...def.bounds(state)]) {
        const at = (zero[timer.clock] ?? 0) + timer.ms;
        if ((due && at > now) || spent.has(spentKey(timer))) continue;
        // At the same time, the timers come before the bounds, and then the order is that of the instances.
        const d = best === null ? -1 : at - best.at || Number(!("e" in timer)) - Number(!("e" in best.timer));
        if (d < 0 || (d === 0 && best && inOrder(machine, best.machine) < 0)) best = { machine, timer, at };
      }
    }
    return best;
  }

  private tick(s: Stimulus): void {
    if (s.owner?.gone && !s.last) return;
    if (s.depth > (this.o.chain ?? 100)) {
      if (!this.o.production) {
        throw new AuraTrap("UI-503", `${s.depth} stimuli caused one another, and ${s.what} is the next`);
      }
      this.report("aura.reaction_chain", { stimulus: s.what, length: s.depth });
      if (!s.last) return;
    }
    this.depth = s.depth;
    s.run();
    this.now = null;

    // (2) The writes.
    const changed = new Set<Signal<unknown>>();
    const dirty = new Set<Derived<unknown>>();
    const mark = (x: Signal<unknown>): void => {
      for (const d of x.readers) {
        if (dirty.has(d)) continue;
        dirty.add(d);
        mark(d as Signal<unknown>);
      }
    };
    for (const [x, { value }] of this.writes) {
      if (Object.is(x.value, value) || this.isGone(x)) continue;
      x.value = value;
      changed.add(x);
      mark(x);
    }
    this.writes.clear();

    // (3) The events of the machines, and (5) the reactions to what was entered.
    const moved = new Set<Machine<unknown>>();
    const reactions: Stimulus[] = [];
    for (const m of [...this.sent].sort(inOrder)) {
      const events = m.queue;
      m.queue = [];
      for (const e of events) if (this.step(m, e, reactions)) moved.add(m);
    }
    this.sent.clear();

    // (4) The derived signals: reading one that is not up to date evaluates it first.
    const order = [...dirty].sort((a, b) =>
      a.scope && b.scope ? byOrder(a.scope.call.order, b.scope.call.order) || a.index - b.index
        : a.scope ? 1 : b.scope ? -1 : a.index - b.index);
    const before = new Map(order.map((d) => [d, d.value]));
    for (const d of order) d.dirty = true;
    for (const d of order) if (d.dirty) this.evaluate(d);
    for (const [d, value] of before) if (!Object.is(d.value, value)) changed.add(d as Signal<unknown>);

    for (const r of reactions) this.push(r);
    this.render(changed, moved);
  }

  private step(m: Machine<unknown>, e: FsmEvent, reactions: Stimulus[]): boolean {
    const to = m.def.delta(m.state, e, m.ctx);
    if (!to) return false;
    const [state, ctx, resets] = to;
    m.state = state;
    m.ctx = ctx;
    const now = this.clock.now();
    for (const c of resets) {
      m.zero[c] = now;
      m.depth = this.depth;
      for (const k of m.spent) if (k.startsWith(`${c}:`)) m.spent.delete(k);
    }
    // Every transition leaves a state or enters it again, so what a reaction of this machine waits for is cancelled.
    for (const c of m.scope.waiting) if (c.reaction?.machine === m) this.cancel(c);
    this.entries.set(m, (this.entries.get(m) ?? 0) + 1);
    const entry = this.entries.get(m);
    for (const r of m.scope.reactions) {
      if (r.machine !== m || !r.when(state)) continue;
      const s = this.computed(m.scope, `a reaction of ${m.scope.call.name}`, this.depth + 1, () => r.run(), { reaction: r });
      const run = s.run;
      reactions.push({
        ...s,
        run: () => {
          run();
          // The machine had already moved on: like a wait after the event that leaves the state.
          if (this.entries.get(m) !== entry) {
            for (const c of m.scope.waiting) if (c.reaction === r) this.cancel(c);
          }
        },
      });
    }
    return true;
  }
  private readonly entries = new WeakMap<Machine<unknown>, number>();

  /** (6) Renders what read something that changed, and brings the page into line. */
  private render(changed: ReadonlySet<Signal<unknown>>, moved: ReadonlySet<Machine<unknown>>): void {
    const stale = (s: Scope): boolean => {
      for (const x of s.reader.signals) if (changed.has(x)) return true;
      for (const m of s.reader.machines ?? []) if (moved.has(m)) return true;
      return false;
    };
    const call = this.root;
    const top = this.scopes.get("");
    const same = this.tree && call && top?.call === call;
    if (same && !(changed.size || moved.size)) return this.record();
    if (same && ![...this.scopes.values()].some(stale)) return this.record();

    const elements = new Map<string, Element>();
    const alive = new Set<string>();
    const mounts: Scope[] = [];
    this.repeating = new Set();
    const instance = (c: Call, parent: Element | null): Node => {
      let s = this.scopes.get(c.path);
      const fresh = !s;
      if (!s) this.scopes.set(c.path, (s = new Scope(this, c)));
      if (fresh || s.call !== c || stale(s)) s.render(c);
      alive.add(c.path);
      if (fresh && s.life) mounts.push(s);
      const tree = resolve(s.output as VNode, parent, `${c.path}#`);
      return { t: "instance", path: c.path, site: c.site, keys: c.keys, tree };
    };
    const resolve = (v: VNode, parent: Element | null, at: string): Node => {
      switch (v.t) {
        case "text":
          return v;
        case "instance":
          return instance(v.call, parent);
        case "keyed":
          return {
            t: "keyed",
            items: v.items.map(([k, xs]) => [k, xs.map((x, i) => resolve(x, parent, `${at}(${part(k)})${i}`))] as const),
          };
        case "element": {
          let id = v.id ?? at;
          while (elements.has(id)) id += "~";
          const attrs: Record<string, Attr> = { ...v.spec.a };
          const e: Element = { t: "element", id, tag: v.tag, scope: v.scope, spec: v.spec, attrs, parent, children: [] };
          elements.set(id, e);
          v.children.forEach((c, i) => e.children.push(resolve(c, e, `${at}.${i}`)));
          return e;
        }
      }
    };
    const root: Node = call ? instance(call, null) : { t: "text", text: "" };
    settle(elements);

    const ended = [...this.scopes.values()].filter((s) => !alive.has(s.path)).sort((a, b) => byOrder(a.call.order, b.call.order));
    const focused = this.host.focused();
    this.repeated = this.repeating;
    this.tree = { root, elements };
    this.host.commit(this.tree);
    if (focused !== null) {
      const now = elements.get(focused);
      if (!now || !focusable(now)) this.lost = true;
    }
    for (const s of ended) this.unmount(s);
    for (const s of mounts.sort((a, b) => byOrder(a.call.order, b.call.order))) {
      const mount = (s.life as NonNullable<Scope["life"]>).mount;
      this.push(this.computed(s, `the mount of ${s.call.name}`, this.depth + 1, mount, {
        done: (value) => {
          s.held = { value };
        },
      }));
    }
    for (const f of this.failed.splice(0)) this.report("aura.degradation", f);
    this.lastNormal = null;
    this.record();
  }

  private record(): void {
    if (this.o.trace && this.tree) this.o.trace((this.lastNormal ??= normal(this.tree.root)));
  }

  private unmount(s: Scope): void {
    s.gone = true;
    this.scopes.delete(s.path);
    for (const c of [...s.waiting]) this.cancel(c);
    for (const m of s.machines) this.timed.delete(m);
    const end = (): void => {
      for (const c of [...s.waiting]) this.cancel(c);
      this.release(s.tokens);
      for (const d of s.derived) for (const x of d.reads) x.readers.delete(d);
    };
    const { life, held } = s;
    if (!life || !held) return end();
    const c = this.computed(s, `the unmount of ${s.call.name}`, this.depth + 1, () => life.unmount(held.value as never));
    this.push({
      ...c,
      last: true,
      run: () => {
        c.run();
        end();
      },
    });
  }

  /** What the runtime keeps, for the soak harness: it must not grow while the page does not. */
  sizes(): Record<string, number> {
    let slots = 0;
    let waiting = 0;
    let tokens = 0;
    for (const s of this.scopes.values()) {
      slots += s.signals.length + s.derived.length + s.machines.length + s.reactions.length;
      waiting += s.waiting.size;
      tokens += s.tokens.size;
    }
    let readers = 0;
    for (const s of this.module.values()) readers += s.readers.size;
    return {
      instances: this.scopes.size, slots, waiting, tokens, readers, machines: this.timed.size, traps: this.traps.length,
      queue: this.queue.length,
    };
  }
}

const spentKey = (t: Timer | Bound): string => ("e" in t ? `${t.clock}:${t.e}` : `${t.clock}:=${t.ms}`);

const inOrder = (a: Machine<unknown>, b: Machine<unknown>): number =>
  byOrder(a.scope.call.order, b.scope.call.order) || a.index - b.index;
