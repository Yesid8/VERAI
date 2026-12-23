// State machines (Part IV, FsmDef of B.2). A definition is data and pure functions: it holds no state.

/** A state: a name, or a pair of states in a composite. */
export type State = string | readonly [State, State];

/** An event with its payload. The events of `after` transitions have names that no source can write. */
export interface FsmEvent {
  readonly e: string;
  readonly p?: unknown;
}

/** The state entered, the new context, and the clocks to reset, by number. */
export type Step<C> = readonly [State, C, readonly number[]];

export interface Timer {
  readonly clock: number;
  readonly ms: number;
  readonly e: string;
}

export interface Bound {
  readonly clock: number;
  readonly ms: number;
}

export interface FsmDef<C = unknown> {
  readonly name: string;
  readonly init: State;
  readonly ctx0: C;
  readonly clocks: number;
  /** Every event it takes, those of its timers included. */
  readonly events: ReadonlySet<string>;
  delta(s: State, e: FsmEvent, c: C): Step<C> | null;
  /** The timers of a state, in declaration order. */
  timers(s: State): readonly Timer[];
  /** The invariants of a state. */
  bounds(s: State): readonly Bound[];
}

/** One transition as it is written: `from -on-> to when when { set; reset }`. */
export interface Transition<C> {
  readonly from: string;
  /** The name of the event, or the milliseconds of `after`. */
  readonly on: string | number;
  readonly to: string;
  readonly when?: (c: C, p: never) => boolean;
  /** The actions `set`, applied in order. */
  readonly set?: (c: C, p: never) => C;
  readonly reset?: boolean;
}

export interface Fsm<C> {
  readonly name: string;
  readonly init: string;
  readonly ctx: C;
  readonly transitions: readonly Transition<C>[];
  /** The invariants: state, milliseconds. */
  readonly bounds?: Readonly<Record<string, number>>;
}

/** A base machine. It has the clock 0, whether or not it uses it. */
export function fsm<C>(m: Fsm<C>): FsmDef<C> {
  const rows = m.transitions.map((t, i) => ({
    ...t,
    e: typeof t.on === "number" ? `${m.name}$after${i}` : t.on,
  }));
  const timers = new Map<string, Timer[]>();
  for (const t of rows) {
    if (typeof t.on !== "number") continue;
    const list = timers.get(t.from) ?? [];
    list.push({ clock: 0, ms: t.on, e: t.e });
    timers.set(t.from, list);
  }
  const none: readonly Timer[] = [];
  return {
    name: m.name,
    init: m.init,
    ctx0: m.ctx,
    clocks: 1,
    events: new Set(rows.map((t) => t.e)),
    delta(s, { e, p }, c) {
      const t = rows.find((t) => t.from === s && t.e === e && (!t.when || t.when(c, p as never)));
      return t ? [t.to, t.set ? t.set(c, p as never) : c, t.reset ? [0] : []] : null;
    },
    timers: (s) => timers.get(s as string) ?? none,
    bounds: (s) => {
      const ms = m.bounds?.[s as string];
      return ms === undefined ? [] : [{ clock: 0, ms }];
    },
  };
}

/** `A || B sync { ... }` (4.3). The clocks of B follow those of A. */
export function compose<A, B>(name: string, a: FsmDef<A>, b: FsmDef<B>, sync: readonly string[]): FsmDef<readonly [A, B]> {
  const both = new Set(sync);
  const shift = <T extends Bound>(xs: readonly T[]): T[] => xs.map((x) => ({ ...x, clock: x.clock + a.clocks }));
  return {
    name,
    init: [a.init, b.init],
    ctx0: [a.ctx0, b.ctx0],
    clocks: a.clocks + b.clocks,
    events: new Set([...a.events, ...b.events]),
    delta(s, e, [ca, cb]) {
      const [sa, sb] = s as readonly [State, State];
      const inA = both.has(e.e) || a.events.has(e.e);
      const inB = both.has(e.e) || !inA;
      const x = inA ? a.delta(sa, e, ca) : ([sa, ca, []] as const);
      const y = inB ? b.delta(sb, e, cb) : ([sb, cb, []] as const);
      if (!x || !y) return null;
      return [[x[0], y[0]], [x[1], y[1]], [...x[2], ...y[2].map((c) => c + a.clocks)]];
    },
    timers: (s) => [...a.timers((s as [State, State])[0]), ...shift(b.timers((s as [State, State])[1]))],
    bounds: (s) => [...a.bounds((s as [State, State])[0]), ...shift(b.bounds((s as [State, State])[1]))],
  };
}

/** `m is P`: a name, `_`, or a pair of patterns. */
export function matches(s: State, p: State): boolean {
  if (p === "_") return true;
  if (typeof p === "string" || typeof s === "string") return s === p;
  return matches(s[0], p[0]) && matches(s[1], p[1]);
}
