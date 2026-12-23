// The soak harness (H.3). A page with one component of every kind that the runtime has something to keep for is driven by
// random events on a virtual clock, faster than time; next to it, machines run on the clock of the host. It watches UI-501,
// UI-503, what the runtime keeps when the page goes back to empty, the freshness of derived signals (Theorem 3.4), and how
// late the timers are against the tolerance that DECISIONS.md declares (D-029).

import { setFlagsFromString } from "node:v8";
import { runInNewContext } from "node:vm";
import { type Clock, type Component, type Element, type Host, type Scope, type Token, type VNode, type Waiting, Runtime, compose, fsm, hostClock } from "../src/index.js";
import { Page } from "../src/testing.js";

// Without a collection first, what is measured is the garbage and not what is kept.
setFlagsFromString("--expose-gc");
const collect = runInNewContext("gc") as () => void;

/** Milliseconds that a timer may be late when the host itself is not. */
export const TOLERANCE = 100;

export interface Report {
  events: number;
  /** Hours of virtual time. */
  hours: number;
  opened: number;
  timers: number;
  /** The latest timer, and the latest the host was, in milliseconds. */
  late: number;
  hostLate: number;
  heap: [number, number];
  failures: string[];
}

const button = (s: Scope, n: string, onClick: () => void): VNode => s.el("button", { n, on: { onClick } }, s.text(n));

const Toast = fsm<null>({
  name: "Toast", init: "Entering", ctx: null, bounds: { Entering: 180, Visible: 4000, Leaving: 220 },
  transitions: [
    { from: "Entering", on: 180, to: "Visible", reset: true }, { from: "Visible", on: 4000, to: "Leaving", reset: true },
    { from: "Visible", on: "Dismiss", to: "Leaving", reset: true }, { from: "Leaving", on: 220, to: "Entering", reset: true },
  ],
});
const Resource = fsm<string>({
  name: "Resource", init: "Idle", ctx: "",
  transitions: [
    { from: "Idle", on: "Load", to: "Loading" }, { from: "Loading", on: "Resolve", to: "Ready", set: (_, b: string) => b },
    { from: "Loading", on: "Close", to: "Idle" }, { from: "Ready", on: "Close", to: "Idle" },
  ],
});
const Both = compose("Both", Toast, Resource, []);

function ToastOf(s: Scope): VNode {
  const m = s.machine(Toast);
  s.onEnter(m, (x) => x === "Entering", () => s.rt.dom.announce("Polite", "again"));
  return s.el("div", {}, s.text(String(s.rt.state(m))), button(s, "dismiss", () => s.rt.send(m, "Dismiss")));
}

function Loader(s: Scope): VNode {
  const m = s.machine(Both);
  const [, state] = s.rt.state(m) as [string, string];
  s.onEnter(m, (x) => x[1] === "Loading", function* (): Waiting<void> {
    s.rt.navigate.begin("https://a.example/next");
    const r = yield { method: "GET", url: "https://a.example/", headers: [], body: "" };
    s.rt.send(m, "Resolve", r.body);
  });
  return s.el("div", { n: "sheet", a: { role: "dialog", tabindex: "-1" }, on: { onKeyDown: (k: string) => k === "Escape" && s.rt.send(m, "Close") } },
    button(s, "load", () => s.rt.send(m, "Load")), button(s, "close", () => s.rt.send(m, "Close")),
    ...(state === "Ready" ? [s.el("p", {}, s.text(s.rt.ctx(m)[1]))] : []));
}

function Live(s: Scope): VNode {
  const last = s.signal("last", () => "");
  s.lifecycle(
    () => [s.rt.fetch.subscribe("https://a.example/feed", (m) => s.rt.write(last, m)), s.rt.dom.trapFocus(s.ref("box"))] as const,
    ([sub, trap]: readonly [Token<"SubToken">, Token<"TrapToken">]) => {
      s.rt.fetch.unsubscribe(sub);
      s.rt.dom.releaseFocus(trap);
    });
  return s.el("div", { n: "box" }, s.text(s.rt.read(last)), button(s, "drop", () => void s.rt.dom.trapFocus(s.ref("box"))));
}

function Choice(s: Scope): VNode {
  const at = s.signal("at", () => -1);
  const step = (k: string): void => {
    if (k === "ArrowDown") s.rt.dom.focusItem(s.ref("list"), "Next");
    if (k === "ArrowUp") s.rt.dom.focusItem(s.ref("list"), "Previous");
  };
  return s.el("div", { n: "list", a: { role: "listbox", "aria-label": "x" }, on: { onKeyDown: step } },
    s.keyed(0, [0, 1, 2], (i) => i, (i) => [s.el("div", {
      n: "option", a: { role: "option", tabindex: s.rt.read(at) === i ? "0" : "-1", "aria-selected": s.rt.read(at) === i },
      on: { onClick: () => s.rt.write(at, i) },
    }, s.text(String(i)))]));
}

function Sum(s: Scope): VNode {
  const { rt } = s;
  const total = rt.global("total", () => 0);
  const twice = rt.globalDerive("twice", () => rt.read(total) * 2);
  const own = s.signal("own", () => 1);
  const a = s.derive("a", () => rt.read(own) + rt.read(twice));
  const b = s.derive("b", () => (rt.read(own) % 2 ? rt.read(a) : rt.read(twice)) + rt.read(own));
  const add = (): void => {
    rt.write(own, rt.read(own) + 1);
    rt.write(total, (rt.read(total) + rt.read(own)) % 1000);
  };
  const o = rt.read(own);
  const t = rt.read(total) * 2;
  const fresh = rt.read(b) === (o % 2 ? o + t : t) + o;
  return s.el("div", {}, s.el("button", { n: "add", on: { onClick: add } }, s.text("add")), ...(fresh ? [] : [s.el("p", { n: "stale" })]),
    s.el("input", { n: "text", a: { value: String(rt.read(own)) }, on: { onInput: () => {} } }));
}

const KINDS: readonly Component<object>[] = [ToastOf, Loader, Live, Choice, Sum];

/** A component to run with the others, to see that the harness finds what is wrong with it. */
export type Extra = Component<object>;

export interface Setup {
  readonly extra?: readonly Extra[];
  /** It goes on until there have been that many. */
  readonly events?: number;
  readonly timers?: number;
  /** The clock of the machines that run in real time. */
  readonly clock?: Clock;
}

export async function soak(seconds: number, seed: number, { extra = [], events = 0, timers = 0, clock = hostClock() }: Setup = {}): Promise<Report> {
  const kinds = [...KINDS, ...extra];
  let state = seed >>> 0 || 1;
  const below = (n: number): number => {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return (state >>> 0) % n;
  };
  const report: Report = { events: 0, hours: 0, opened: 0, timers: 0, late: 0, hostLate: 0, heap: [0, 0], failures: [] };
  const fail = (what: string): void => {
    if (report.failures.length < 20 && !report.failures.includes(what)) report.failures.push(what);
  };

  let next = 0;
  const page = new Page().show((s: Scope) => {
    const items = s.signal("items", () => [] as readonly { id: number; kind: number }[]);
    const list = s.rt.read(items);
    const set = (n: string, to: () => readonly { id: number; kind: number }[]): VNode => button(s, n, () => s.rt.write(items, to()));
    return s.el("div", {},
      set("open", () => (list.length < 12 ? [...list, { id: next++, kind: below(kinds.length) }] : list)),
      set("shut", () => list.filter((_, i) => i !== below(list.length || 1))),
      set("turn", () => [...list].reverse()),
      set("clear", () => []),
      s.keyed(0, list, (x) => x.id, (x) => [s.component(x.kind, kinds[x.kind] as Component<object>, {})]));
  }, {});
  const empty = JSON.stringify({ ...page.runtime.sizes(), readers: 0 });

  const KEYS = ["Tab", "ArrowDown", "ArrowUp", "Escape", " ", "Enter", "a"];
  const step = (): void => {
    report.events++;
    const what = below(100);
    const buttons = ["load", "close", "dismiss", "add", "drop", "option", "sheet", "text"];
    const any = (es: Element[]): Element | undefined => es[below(es.length || 1)];
    if (what < 12) {
      page.click("open");
      report.opened++;
    } else if (what < 18) page.click("shut");
    else if (what < 22) page.click("turn");
    else if (what < 50) {
      const e = any(page.all(buttons[below(buttons.length)] as string));
      if (e) page.click(e);
    } else if (what < 62) page.press(KEYS[below(KEYS.length)] as string);
    else if (what < 70) page.asked[below(page.asked.length || 1)]?.answer(200, "body");
    else if (what < 75) page.subscriptions[below(page.subscriptions.length || 1)]?.send(String(below(100)));
    else {
      const ms = below(3000);
      page.advance(ms);
      report.hours += ms / 3_600_000;
    }
    if (page.maybe("stale")) fail("a derived signal is not fresh (Theorem 3.4)");
    if (report.events % 500 === 0) {
      page.click("clear");
      const sizes = JSON.stringify({ ...page.runtime.sizes(), readers: 0 });
      if (sizes !== empty) fail(`the empty page keeps ${sizes}, and it began with ${empty}`);
      if ((page.runtime.sizes()["readers"] ?? 0) > 1) fail("derived signals of discarded instances are still readers");
      if (page.subscriptions.some((x) => !x.closed)) fail("a subscription outlives its component");
      if (page.navigations.some((x) => x.end === "open")) fail("a navigation outlives its component");
      for (const kept of [page.asked, page.subscriptions, page.navigations, page.announced, page.telemetry]) kept.length = 0;
    }
    for (const r of page.telemetry) fail(`${r.name} ${JSON.stringify(r.fields)}`);
  };

  // Machines on the clock of the host. With each of their timers, the host sets two, for the same moment and for just
  // after: a timer of the runtime may be later than the worse of them by the tolerance, and never early. One alone would not
  // do, because the process may stop between it and ours.
  const Tick = fsm<null>({ name: "Tick", init: "A", ctx: null,
    transitions: [{ from: "A", on: 250, to: "B", reset: true }, { from: "B", on: 250, to: "A", reset: true }] });
  interface Due {
    readonly at: number;
    ours: number | null;
    host: number | null;
  }
  const dues = new WeakMap<Scope, { state: string; due: Due }>();
  const compare = (d: Due): void => {
    if (d.ours === null || d.host === null) return;
    report.timers++;
    report.late = Math.max(report.late, d.ours);
    report.hostLate = Math.max(report.hostLate, d.host);
    if (d.ours - d.host > TOLERANCE) fail(`a timer was ${d.ours.toFixed(1)} ms late, and one of the host ${d.host.toFixed(1)}`);
  };
  const arm = (zero: number): Due => {
    const d: Due = { at: zero + 250, ours: null, host: null };
    let first = 0;
    setTimeout(() => {
      first = clock.now() - d.at;
    }, d.at - clock.now()).unref();
    setTimeout(() => {
      d.host = Math.max(0, first, clock.now() - d.at - 5);
      compare(d);
    }, d.at + 5 - clock.now()).unref();
    return d;
  };
  const real = new Runtime({ clock, host: Object.create(new Page()) as Host });
  function One(s: Scope): VNode {
    const m = s.machine(Tick);
    const state = String(s.rt.state(m));
    const last = dues.get(s);
    if (last?.state !== state) {
      if (last) {
        // The clock of the machine was reset when the timer fired.
        last.due.ours = (m.zero[0] ?? 0) - last.due.at;
        // By the time of this process, whatever the clock of the runtime says.
        const early = last.due.at - performance.now();
        if (early > 0) fail(`a timer fired ${early.toFixed(1)} ms early`);
        compare(last.due);
      }
      dues.set(s, { state, due: arm(m.zero[0] ?? 0) });
    }
    return s.text(state);
  }
  real.start(((s: Scope) => s.el("div", {}, s.keyed(0, Array.from({ length: 20 }, (_, i) => i), (i) => i, () => [s.component(0, One, {})]))), {}, "Real");

  const end = clock.now() + seconds * 1000;
  let warm = false;
  try {
    while ((clock.now() < end || report.events < events || report.timers < timers) && report.failures.length === 0) {
      const slice = clock.now() + 5;
      while (clock.now() < slice) step();
      if (!warm && clock.now() > end - seconds * 750) {
        warm = true;
        collect();
        report.heap[0] = process.memoryUsage().heapUsed / 1e6;
      }
      await new Promise((r) => setTimeout(r, 1));
    }
  } catch (e) {
    fail(e instanceof Error ? e.message : String(e));
  }
  real.stop();
  collect();
  report.heap[1] = process.memoryUsage().heapUsed / 1e6;
  if (warm && report.heap[1] > report.heap[0] * 1.5 + 5) fail(`the heap grew from ${report.heap[0].toFixed(1)} to ${report.heap[1].toFixed(1)} MB`);
  return report;
}
