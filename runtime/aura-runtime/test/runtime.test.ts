// The reference runtime of 2.7, paragraph by paragraph. R-11 and R-37 are in their own files.

import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";
import {
  AuraTrap, type Effect, type Element, type Host, type Normal, type Scope, type Token, type VNode, type Waiting, Runtime, compose, fsm, matches,
} from "../src/index.js";
import { Page } from "../src/testing.js";
import { Resource, Toast, get } from "./machines.js";

const button = (s: Scope, n: string, onClick: () => Effect): VNode => s.el("button", { n, on: { onClick } }, s.text(n));
const trap = (code: string) => (e: unknown): boolean => e instanceof AuraTrap && e.code === code;

// ---- Ticks

test("a computation reads the values of the start of its tick, and derived signals follow without a glitch", () => {
  const seen: number[][] = [];
  const evaluated: string[] = [];
  const page = new Page({ evaluated: (d) => evaluated.push(d.name) }).show((s: Scope) => {
    const a = s.signal("a", () => 1);
    const b = s.derive("b", () => s.rt.read(a) + 1);
    const c = s.derive("c", () => s.rt.read(a) * 10 + s.rt.read(b));
    return s.el("div", {}, button(s, "go", () => {
      s.rt.write(a, 5);
      seen.push([s.rt.read(a), s.rt.read(b), s.rt.read(c)]);
    }), s.el("p", { n: "c" }, s.text(String(s.rt.read(c)))));
  }, {});
  page.click("go");
  assert.deepEqual(seen, [[1, 2, 12]]);
  assert.equal(page.text("c"), "56");
  evaluated.length = 0;
  page.click("go");
  assert.deepEqual(evaluated, [], "writing the same value changes nothing");
});

test("only what read something that changed renders again", () => {
  const renders: string[] = [];
  function Leaf(s: Scope, p: { n: string }): VNode {
    renders.push(p.n);
    const x = s.signal("x", () => 0);
    return button(s, p.n, () => s.rt.write(x, s.rt.read(x) + 1));
  }
  const page = new Page().show((s: Scope) => s.el("div", {}, s.component(0, Leaf, { n: "l" }), s.component(1, Leaf, { n: "r" })), {});
  page.click("l"); // nobody reads x while rendering
  assert.deepEqual(renders, ["l", "r"]);
});

test("signals of module scope are shared, and a derived one follows", () => {
  function Shared(s: Scope): VNode {
    const n = s.rt.global("n", () => 1);
    const d = s.rt.globalDerive("d", () => s.rt.read(n) * 2);
    return button(s, `b${s.rt.read(d)}`, () => s.rt.write(n, s.rt.read(n) + 1));
  }
  const page = new Page().show((s: Scope) => s.el("div", {}, s.component(0, Shared, {}), s.component(1, Shared, {})), {});
  page.click("b2");
  assert.equal(page.text(), "b4 b4");
});

test("a signal prop is the signal of the caller", () => {
  function Stepper(s: Scope, p: { value: ReturnType<typeof s.signal<number>> }): VNode {
    const twice = s.derive("twice", () => s.rt.read(p.value) * 2);
    return s.el("div", {}, button(s, "up", () => s.rt.write(p.value, s.rt.read(p.value) + 1)), s.text(`twice ${s.rt.read(twice)}`));
  }
  const page = new Page().show((s: Scope) => {
    const count = s.signal("count", () => 0);
    return s.el("div", {}, s.component(0, Stepper, { value: count }), s.text(`count ${s.rt.read(count)}`));
  }, {});
  page.click("up");
  assert.equal(page.text(), "up twice 2 count 1");
});

// ---- Instances

test("children given to a slot that is not placed are not mounted; placed later, they start afresh", () => {
  const life: string[] = [];
  function Inner(s: Scope): VNode {
    const n = s.signal("n", () => 0);
    s.lifecycle(() => void life.push("mount"), () => void life.push("unmount"));
    return button(s, `in${s.rt.read(n)}`, () => s.rt.write(n, s.rt.read(n) + 1));
  }
  function Fold(s: Scope, p: { children: readonly VNode[] }): VNode {
    const open = s.signal("open", () => false);
    return s.el("div", {}, button(s, "fold", () => s.rt.write(open, !s.rt.read(open))), ...(s.rt.read(open) ? p.children : []));
  }
  const page = new Page().show((s: Scope) => s.component(0, Fold, { children: [s.component(1, Inner, {})] }), {});
  assert.deepEqual(life, []);
  page.click("fold");
  page.click("in0");
  assert.deepEqual(life, ["mount"]);
  page.click("fold");
  page.click("fold");
  assert.ok(page.node("in0"));
  assert.deepEqual(life, ["mount", "unmount", "mount"]);
});

test("the key of a list identifies the instance, whatever its position; other keys never give the same one", () => {
  function Item(s: Scope, p: { x: string }): VNode {
    const n = s.signal("n", () => 0);
    return s.el("button", {
      n: p.x, on: { onClick: () => s.rt.write(n, s.rt.read(n) + 1) },
    }, s.text(`${p.x}:${s.rt.read(n)}`));
  }
  const page = new Page().show((s: Scope) => {
    const xs = s.signal("xs", () => ["a", "b", "a,b", "a b"]);
    return s.el("div", {}, button(s, "turn", () => s.rt.write(xs, [...s.rt.read(xs)].reverse())),
      s.keyed(0, s.rt.read(xs), (x) => x, (x) => [s.component(0, Item, { x })]));
  }, {});
  page.click("a");
  page.click("a,b");
  page.click("a,b");
  page.click("turn");
  assert.equal(page.text(), "turn a b:0 a,b:2 b:0 a:1");

  // ["a", "b,c"] and ["a,b", "c"] are different paths.
  const two = new Page().show((s: Scope) => s.el("div", {}, s.keyed(0, ["a", "a,b"], (x) => x, (x) =>
    [s.keyed(1, x === "a" ? ["b,c"] : ["c"], (y) => y, () => [s.component(0, Item, { x: "i" })])])), {});
  two.click(two.all("i")[0] as Element);
  assert.equal(two.text(), "i:1 i:0");
});

test("a later item with a repeated key is dropped, and reported once per list", () => {
  const page = new Page().show((s: Scope) => {
    const n = s.signal("n", () => 0);
    return s.el("div", {}, button(s, "again", () => s.rt.write(n, s.rt.read(n) + 1)), s.text(String(s.rt.read(n))),
      s.keyed(0, [["k", "first"], ["k", "second"], ["k", "third"]] as const, (x) => x[0], (x) => [s.text(x[1])]));
  }, {});
  page.click("again");
  assert.equal(page.text(), "again 1 first");
  assert.equal(page.events("aura.duplicate_key").length, 1);
});

test("the unmount expression gets the mount result, may read its signals, and its writes to them are dropped", () => {
  const seen: unknown[] = [];
  function Child(s: Scope, p: { gone: (n: number) => void }): VNode {
    const n = s.signal("n", () => 7);
    const m = s.machine(Resource);
    s.lifecycle(() => s.rt.dom.trapFocus(s.ref("me")), (t: Token<"TrapToken">) => {
      seen.push(s.rt.read(n), s.rt.state(m));
      s.rt.write(n, 8);
      s.rt.send(m, "Load");
      s.rt.dom.releaseFocus(t);
      p.gone(s.rt.read(n));
    });
    return s.el("div", { n: "me" });
  }
  const page = new Page().show((s: Scope) => {
    const on = s.signal("on", () => true);
    const last = s.signal("last", () => 0);
    return s.el("div", {}, button(s, "off", () => s.rt.write(on, false)), s.text(String(s.rt.read(last))),
      ...(s.rt.read(on) ? [s.component(0, Child, { gone: (x) => s.rt.write(last, x) })] : []));
  }, {});
  page.click("off");
  assert.deepEqual(seen, [7, "Idle"]);
  assert.equal(page.text(), "off 7");
  assert.equal(page.runtime.trapped(), null);
});

test("a mount that still waits is cancelled, and the unmount expression does not run", () => {
  const seen: string[] = [];
  function Child(s: Scope): VNode {
    s.lifecycle(function* (): Waiting<void> {
      seen.push((yield get("https://a.example/")).body);
    }, () => void seen.push("unmount"));
    return s.text("child");
  }
  const page = new Page().show((s: Scope) => {
    const on = s.signal("on", () => true);
    return s.el("div", {}, button(s, "off", () => s.rt.write(on, false)), ...(s.rt.read(on) ? [s.component(0, Child, {})] : []));
  }, {});
  page.click("off");
  page.asked[0]?.answer(200, "late");
  assert.deepEqual(seen, []);
});

test("the stimuli of an unmounted instance are dropped from the queue", () => {
  const seen: string[] = [];
  function Child(s: Scope, p: { close: () => void }): VNode {
    return s.el("div", { on: { onClick: () => void seen.push("outer") } }, button(s, "x", p.close));
  }
  const page = new Page().show((s: Scope) => {
    const on = s.signal("on", () => true);
    return s.rt.read(on) ? s.component(0, Child, { close: () => s.rt.write(on, false) }) : s.text("closed");
  }, {});
  page.click("x");
  assert.equal(page.text(), "closed");
  assert.deepEqual(seen, []);
});

test("a token that the program dropped is released when its instance ends", () => {
  function Child(s: Scope): VNode {
    return s.el("div", { n: "box" }, button(s, "hold", () => {
      s.rt.dom.trapFocus(s.ref("box"));
      s.rt.fetch.subscribe("https://a.example/feed", () => {});
    }));
  }
  const page = new Page().show((s: Scope) => {
    const on = s.signal("on", () => true);
    return s.el("div", {}, button(s, "off", () => s.rt.write(on, false)), ...(s.rt.read(on) ? [s.component(0, Child, {})] : []));
  }, {});
  page.click("hold");
  assert.equal(page.runtime.trapped(), "/0@box");
  page.click("off");
  assert.equal(page.runtime.sizes()["traps"], 0);
  assert.equal(page.subscriptions[0]?.closed, true);
});

test("a second answer to one request does not answer the next one", () => {
  const seen: string[] = [];
  const page = new Page().show((s: Scope) => button(s, "go", function* (): Waiting<void> {
    seen.push((yield get("https://a.example/1")).body);
    seen.push((yield get("https://a.example/2")).body);
  }), {});
  page.click("go");
  page.asked[0]?.answer(200, "one");
  page.asked[0]?.answer(200, "one again");
  assert.deepEqual(seen, ["one"]);
  page.asked[1]?.answer(200, "two");
  assert.deepEqual(seen, ["one", "two"]);
});

test("a derived signal depends on what its last evaluation read", () => {
  const evaluated: string[] = [];
  const page = new Page({ evaluated: (d) => evaluated.push(d.name) }).show((s: Scope) => {
    const on = s.signal("on", () => true);
    const x = s.signal("x", () => 0);
    s.derive("d", () => (s.rt.read(on) ? s.rt.read(x) : -1));
    return s.el("div", {}, button(s, "off", () => s.rt.write(on, false)), button(s, "x", () => s.rt.write(x, s.rt.read(x) + 1)));
  }, {});
  page.click("x");
  page.click("off");
  page.click("x");
  assert.deepEqual(evaluated, ["d", "d", "d"]);
});

// ---- Machines

interface Limit {
  readonly tries: number;
}
const Login = fsm<Limit>({
  name: "Login", init: "Ready", ctx: { tries: 0 },
  transitions: [
    { from: "Ready", on: "Try", to: "Ready", when: (c, p: string) => c.tries < 2 && p !== "ok", set: (c) => ({ tries: c.tries + 1 }) },
    { from: "Ready", on: "Try", to: "In", when: (_, p: string) => p === "ok" },
    { from: "Ready", on: "Try", to: "Blocked" },
  ],
});

test("the first transition whose guard holds is taken, and an event that none takes is dropped", () => {
  const page = new Page().show((s: Scope) => {
    const m = s.machine(Login);
    return s.el("div", {}, button(s, "bad", () => s.rt.send(m, "Try", "no")), button(s, "ok", () => s.rt.send(m, "Try", "ok")),
      s.el("p", { n: "at" }, s.text(`${String(s.rt.state(m))} ${s.rt.ctx(m).tries}`)));
  }, {});
  page.click("bad");
  page.click("bad");
  assert.equal(page.text("at"), "Ready 2");
  page.click("bad");
  assert.equal(page.text("at"), "Blocked 2");
  page.click("ok");
  assert.equal(page.text("at"), "Blocked 2");
});

const Dialog = fsm({ name: "Dialog", init: "Closed", ctx: null,
  transitions: [{ from: "Closed", on: "Open", to: "Opened" }, { from: "Opened", on: "Close", to: "Closed" }] });
const Loader = fsm({ name: "Loader", init: "Idle", ctx: null, transitions: [
  { from: "Idle", on: "Open", to: "Busy" }, { from: "Busy", on: "Finish", to: "Loaded" },
  { from: "Busy", on: "Close", to: "Idle" }, { from: "Loaded", on: "Close", to: "Idle" },
] });
const Details = compose("DetailsDialog", Dialog, Loader, ["Open", "Close"]);

/** E.10. */
function DetailsDialog(s: Scope, p: { wait: boolean }): VNode {
  const d = s.machine(Details);
  s.onEnter(d, (x) => matches(x, ["Opened", "Busy"]), () => {
    s.rt.dom.focus(s.ref("close"));
    if (!p.wait) s.rt.send(d, "Finish");
  });
  s.onEnter(d, (x) => matches(x, ["Closed", "_"]), () => s.rt.dom.focus(s.ref("open")));
  const now = s.rt.state(d);
  if (matches(now, ["Closed", "_"])) return s.el("div", {}, button(s, "open", () => s.rt.send(d, "Open")));
  const text = matches(now, ["Opened", "Busy"]) ? "Loading" : "Loaded";
  return s.el("div", { n: "sheet", a: { role: "dialog" }, overlay: true }, s.text(text), button(s, "close", () => s.rt.send(d, "Close")));
}

test("E.10: a synchronised event needs both components, and a reaction moves the focus to what its state shows", () => {
  const page = new Page().show(DetailsDialog, { wait: false });
  assert.equal(page.active, null, "a machine does not enter its initial state");
  page.click("open");
  assert.equal(page.active, "close", "and the button keeps the focus from Busy to Loaded");
  assert.equal(page.text(), "Loaded close");
  page.press("Enter");
  assert.equal(page.active, "open");
  const d = Details.delta(["Closed", "Busy"], { e: "Open" }, [null, null]);
  assert.equal(d, null);
});

test("a reaction whose machine moved on before it ran does not wait", () => {
  const seen: string[] = [];
  const page = new Page().show((s: Scope) => {
    const m = s.machine(Resource);
    s.onEnter(m, (x) => x === "Loading", function* (): Waiting<void> {
      s.rt.navigate.begin("https://a.example/n");
      seen.push((yield get("https://a.example/")).body);
    });
    return s.el("div", { on: { onClick: () => s.rt.send(m, "Close") } }, button(s, "go", () => s.rt.send(m, "Load")));
  }, {});
  page.click("go");
  assert.equal(page.navigations[0]?.end, "cancelled");
  page.asked[0]?.answer(200, "late");
  assert.deepEqual(seen, []);
});

test("E.12, H-28: a step of the other component starts the reaction again, and the payment is requested twice", () => {
  const Payment = fsm({ name: "Payment", init: "Ready", ctx: null,
    transitions: [{ from: "Ready", on: "Pay", to: "Paying" }, { from: "Paying", on: "Done", to: "Paid" }] });
  const Notice = fsm({ name: "Notice", init: "Shown", ctx: null, transitions: [{ from: "Shown", on: "Hide", to: "Hidden" }] });
  const Checkout = compose("Checkout", Payment, Notice, []);
  const page = new Page().show((s: Scope) => {
    const c = s.machine(Checkout);
    s.onEnter(c, (x) => matches(x, ["Paying", "_"]), function* (): Waiting<void> {
      yield get("https://a.example/pay");
      s.rt.send(c, "Done");
    });
    return s.el("div", {}, s.text(matches(s.rt.state(c), ["Paid", "_"]) ? "Paid" : "Not paid yet"),
      button(s, "pay", () => s.rt.send(c, "Pay")), button(s, "hide", () => s.rt.send(c, "Hide")));
  }, {});
  page.click("pay");
  page.click("hide");
  assert.equal(page.asked.length, 2, "what the register says; #73 asks whether it should be so");
  page.asked[0]?.answer(200, "");
  assert.equal(page.text(), "Not paid yet pay hide");
  page.asked[1]?.answer(200, "");
  assert.equal(page.text(), "Paid pay hide");
});

// ---- Timers

test("ToastLifecycle: every timer fires at its literal, and Dismiss before it", () => {
  const page = new Page().show((s: Scope) => {
    const m = s.machine(Toast);
    return s.el("div", {}, button(s, "show", () => s.rt.send(m, "Show")), button(s, "dismiss", () => s.rt.send(m, "Dismiss")),
      s.el("p", { n: "at" }, s.text(String(s.rt.state(m)))));
  }, {});
  const at = (ms: number): string => (page.advance(ms), page.text("at"));
  page.click("show");
  assert.deepEqual([at(179), at(1), at(3999), at(1), at(219), at(1)],
    ["Entering", "Visible", "Visible", "Leaving", "Leaving", "Hidden"]);
  page.click("show");
  page.advance(1000);
  page.click("dismiss");
  assert.deepEqual([at(219), at(1), at(100000)], ["Leaving", "Hidden", "Hidden"]);
  assert.deepEqual(page.events("aura.timer_expiry"), []);
  // One advance that passes three timers gives the same as three.
  page.click("show");
  assert.equal(at(180 + 4000 + 220), "Hidden");
});

test("a timer that came due with its guard false is spent, and fires after the next reset", () => {
  const Gate = fsm<{ open: boolean }>({
    name: "Gate", init: "Wait", ctx: { open: false },
    transitions: [
      { from: "Wait", on: 100, to: "Done", when: (c) => c.open },
      { from: "Wait", on: "Open", to: "Wait", set: () => ({ open: true }) },
      { from: "Wait", on: "Again", to: "Wait", reset: true },
    ],
  });
  const page = new Page().show((s: Scope) => {
    const m = s.machine(Gate);
    return s.el("div", {}, button(s, "open", () => s.rt.send(m, "Open")), button(s, "again", () => s.rt.send(m, "Again")),
      s.el("p", { n: "at" }, s.text(String(s.rt.state(m)))));
  }, {});
  page.advance(100);
  page.click("open");
  page.advance(1000);
  assert.equal(page.text("at"), "Wait");
  page.click("again");
  page.advance(100);
  assert.equal(page.text("at"), "Done");
});

test("UI-502: an invariant that expires is reported once, and the machine stays", () => {
  const Held = fsm({ name: "Held", init: "Open", ctx: null, transitions: [{ from: "Open", on: "Go", to: "Shut" }], bounds: { Open: 300 } });
  const page = new Page().show((s: Scope) => s.text(String(s.rt.state(s.machine(Held)))), {});
  page.advance(299);
  assert.equal(page.events("aura.timer_expiry").length, 0);
  page.advance(5000);
  assert.deepEqual(page.events("aura.timer_expiry").map((r) => r.fields.slice(1)), [[["machine", "Held"], ["state", '"Open"'], ["ms", 300]]]);
  assert.equal(page.text(), "Open");
});

test("the clock of the host fires a timer, not before its literal", async () => {
  const Short = fsm({ name: "Short", init: "A", ctx: null, transitions: [{ from: "A", on: 30, to: "B" }] });
  const shown: [string, number][] = [];
  const page = new Page();
  const start = performance.now();
  const host: Host = Object.assign(Object.create(page) as Host, {
    commit: () => void shown.push([String(shown.length), performance.now() - start]),
  });
  const rt = new Runtime({ host });
  rt.start((s: Scope) => s.text(String(s.rt.state(s.machine(Short)))), {}, "Short");
  await new Promise((r) => setTimeout(r, 200));
  assert.equal(shown.length, 2);
  assert.ok((shown[1]?.[1] ?? 0) >= 30);
  rt.stop();
});

test("a composite of composites keeps every clock apart", () => {
  const one = (n: string, ms: number): ReturnType<typeof fsm<null>> => fsm<null>({ name: n, init: `${n}0`, ctx: null,
    transitions: [{ from: `${n}0`, on: ms, to: `${n}1`, reset: true }, { from: `${n}1`, on: ms, to: `${n}0`, reset: true }] });
  const All = compose("All", compose("AB", one("A", 100), one("B", 250), []), one("C", 400), []);
  const page = new Page().show((s: Scope) => s.text(String(s.rt.state(s.machine(All)))), {});
  const at = (ms: number): string => (page.advance(ms), page.text());
  // A turns every 100 ms, B every 250 and C every 400.
  assert.deepEqual([at(100), at(150), at(150), at(100), at(300)],
    ["A1,B0,C0", "A0,B1,C0", "A0,B1,C1", "A1,B0,C1", "A0,B1,C0"]);
});

// ---- Chains

test("UI-503: the budget is 100", () => {
  const Down = fsm<number>({ name: "Down", init: "S", ctx: 0, transitions: [
    { from: "S", on: "Set", to: "S", set: (_, n: number) => n }, { from: "S", on: "Go", to: "S", when: (c) => c > 0, set: (c) => c - 1 }] });
  const page = new Page().show((s: Scope) => {
    const m = s.machine(Down);
    s.onEnter(m, () => true, () => s.rt.send(m, "Go"));
    return s.el("div", {}, button(s, "99", () => s.rt.send(m, "Set", 99)), button(s, "100", () => s.rt.send(m, "Set", 100)));
  }, {});
  page.click("99"); // 100 reactions, and the last one enters nothing
  assert.throws(() => page.click("100"), trap("UI-503"));
});

test("UI-503: a chain of reactions traps in development, and in production is cut and reported", () => {
  const Loop = fsm({ name: "Loop", init: "A", ctx: null, transitions: [
    { from: "A", on: "Go", to: "B" }, { from: "B", on: "Go", to: "C" }, { from: "C", on: "Go", to: "B" }] });
  const C = (s: Scope): VNode => {
    const m = s.machine(Loop);
    s.onEnter(m, (x) => x !== "A", () => s.rt.send(m, "Go"));
    return s.el("div", {}, button(s, "go", () => s.rt.send(m, "Go")), s.text(String(s.rt.state(m))));
  };
  assert.throws(() => new Page().show(C, {}).click("go"), trap("UI-503"));
  const page = new Page({ production: true }).show(C, {});
  page.click("go");
  assert.equal(page.events("aura.reaction_chain").length, 1);
});

test("UI-503 counts what causes one another: 300 rows that load at once are not a chain", () => {
  function Row(s: Scope): VNode {
    const m = s.machine(Resource);
    s.lifecycle(() => s.rt.send(m, "Load"), () => {});
    s.onEnter(m, (x) => x === "Loading", () => s.rt.send(m, "Resolve", "ok"));
    return s.text(String(s.rt.state(m)));
  }
  const rows = Array.from({ length: 300 }, (_, i) => i);
  const page = new Page().show((s: Scope) => s.el("div", {}, s.keyed(0, rows, (i) => i, () => [s.component(0, Row, {})])), {});
  assert.equal(page.text(), rows.map(() => "Ready").join(" "));
});

test("UI-503: a loop through the focus, through mounts, or through after(0ms) is a chain too", () => {
  const focus = (s: Scope): VNode => s.el("div", {},
    s.el("button", { n: "a", on: { onFocus: () => s.rt.dom.focus(s.ref("b")) } }),
    s.el("button", { n: "b", on: { onFocus: () => s.rt.dom.focus(s.ref("a")) } }));
  assert.throws(() => new Page().show(focus, {}).click("a"), trap("UI-503"));

  function Child(s: Scope, p: { flip: () => void }): VNode {
    s.lifecycle(p.flip, p.flip);
    return s.text("");
  }
  const mounts = (s: Scope): VNode => {
    const on = s.signal("on", () => true);
    return s.el("div", {}, ...(s.rt.read(on) ? [s.component(0, Child, { flip: () => s.rt.write(on, !s.rt.read(on)) })] : []));
  };
  assert.throws(() => new Page().show(mounts, {}), trap("UI-503"));
  const page = new Page({ production: true }).show(mounts, {});
  assert.equal(page.events("aura.reaction_chain").length, 1);

  const Zero = fsm({ name: "Zero", init: "A", ctx: null,
    transitions: [{ from: "A", on: 0, to: "B", reset: true }, { from: "B", on: 0, to: "A", reset: true }] });
  assert.throws(() => new Page().show((s: Scope) => s.text(String(s.rt.state(s.machine(Zero)))), {}), trap("UI-503"));
});

// ---- Focus

test("restoreFocus moves the focus only when a render took it away", () => {
  const Note = (s: Scope): VNode => {
    const m = s.machine(Toast);
    s.onEnter(m, (x) => x === "Hidden", () => s.rt.dom.restoreFocus(s.ref("open")));
    return s.el("div", {}, button(s, "open", () => s.rt.send(m, "Show")),
      s.el("input", { n: "other", a: { value: "" }, on: { onInput: () => {} } }),
      ...(s.rt.state(m) === "Hidden" ? [] : [button(s, "dismiss", () => {})]));
  };
  const page = new Page().show(Note, {});
  page.click("open");
  page.click("dismiss");
  page.advance(10000);
  assert.equal(page.active, "open");
  page.click("open");
  page.click("other");
  page.advance(10000);
  assert.equal(page.active, "other", "somebody types somewhere else");
  page.click("open");
  page.click("dismiss");
  page.advance(180 + 4000 + 219);
  page.click("other");
  page.blur();
  page.advance(1);
  assert.equal(page.active, null, "what was lost was taken since");
});

test("focusItem moves among the items of a composite, whose nodes are in other components", () => {
  function Option(s: Scope, p: { id: string }): VNode {
    return s.el("div", { n: p.id, a: { role: "option", tabindex: "-1", "aria-selected": false } }, s.text(p.id));
  }
  const page = new Page().show((s: Scope) => {
    const step = (k: string): void => {
      const to = { ArrowDown: "Next", ArrowUp: "Previous", Home: "First", End: "Last" } as const;
      if (k in to) s.rt.dom.focusItem(s.ref("list"), to[k as keyof typeof to]);
    };
    return s.el("div", {},
      s.el("div", { n: "list", a: { role: "listbox", tabindex: "0" }, on: { onKeyDown: step } },
        s.component(0, Option, { id: "a" }),
        s.el("div", { a: { role: "group" } }, s.el("span", {}, s.keyed(0, ["b", "c"], (x) => x, (x) => [s.component(1, Option, { id: x })]))),
        s.el("div", { n: "wide", a: { role: "option", tabindex: "-1" } }, s.el("button", { n: "inner" })),
        s.el("div", { a: { role: "dialog" } }, s.component(2, Option, { id: "stranger" }))),
      s.el("div", { n: "none", a: { role: "listbox", tabindex: "0" }, on: { onKeyDown: () => s.rt.dom.focusItem(s.ref("none"), "First") } }));
  }, {});
  const go = (k: string): string | null => (page.press(k), page.active);
  page.click("list");
  assert.deepEqual(["ArrowDown", "ArrowDown", "ArrowDown", "ArrowDown", "ArrowDown", "ArrowUp", "Home", "ArrowUp", "End"].map(go),
    ["a", "b", "c", "wide", "wide", "c", "a", "a", "wide"]);
  page.click("inner");
  assert.equal(go("ArrowUp"), "c", "the item that contains the focus counts");
  page.click("list");
  assert.equal(go("ArrowUp"), "wide", "with no item focused, Previous is Last");
  page.click("none");
  assert.equal(go("a"), "none");
});

test("a trap keeps Tab inside, the one of the overlay wins, and releasing it gives the one before", () => {
  const traps: Token<"TrapToken">[] = [];
  const page = new Page().show((s: Scope) => {
    const hold = (n: string) => (): void => void traps.push(s.rt.dom.trapFocus(s.ref(n)));
    const box = (n: string, overlay = false): VNode =>
      s.el("div", { n, overlay }, button(s, `${n}1`, hold(n)), button(s, `${n}2`, () => s.rt.dom.releaseFocus(traps.pop() as Token<"TrapToken">)));
    return s.el("div", {}, box("flow"), box("over", true), box("late"));
  }, {});
  page.click("flow1");
  page.click("flow2"); // released: Tab goes on
  page.tab();
  assert.equal(page.active, "over1");
  page.click("flow1");
  page.click("late1");
  assert.equal(page.runtime.trapped(), "@late");
  page.click("over1");
  page.click("late1"); // a newer one in the flow does not take the overlay's
  assert.equal(page.runtime.trapped(), "@over");
  page.focus("@over2");
  page.tab();
  assert.equal(page.active, "over1");
  page.tab(true);
  assert.equal(page.active, "over2");
});

test("an operation on a node that is not rendered does nothing and is reported; a trap there confines nothing", () => {
  const page = new Page().show((s: Scope) => s.el("div", {}, button(s, "go", () => {
    const n = s.ref("absent");
    s.rt.dom.focus(n);
    s.rt.dom.blur(n);
    s.rt.dom.restoreFocus(n);
    s.rt.dom.focusItem(n, "First");
    const t = s.rt.dom.trapFocus(n);
    assert.equal(s.rt.trapped(), null);
    s.rt.dom.releaseFocus(t);
  })), {});
  page.click("go");
  assert.deepEqual(page.events("aura.missing_node").map((r) => r.fields[2]?.[1]),
    ["focus", "blur", "restoreFocus", "focusItem", "trapFocus"]);
  assert.equal(page.active, "go");
});

test("the focus of an event reaches only the node, and moving it across a render tells no event", () => {
  const seen: string[] = [];
  const page = new Page().show((s: Scope) => {
    const n = s.signal("n", () => 0);
    const on = { onFocus: () => void seen.push("focus"), onBlur: () => void seen.push("blur"), onClick: () => s.rt.write(n, 1) };
    const outer = { onFocus: () => void seen.push("outer") };
    // Another element with the same label.
    return s.rt.read(n) ? s.el("section", { on: outer }, s.el("p", {}, s.el("button", { n: "x", on }))) : s.el("div", { on: outer }, s.el("button", { n: "x", on }));
  }, {});
  page.click("x");
  assert.equal(page.active, "x");
  assert.deepEqual(seen, ["focus"]);
});

test("a relation to a node that is not rendered is left out", () => {
  const page = new Page().show((s: Scope) => {
    const on = s.signal("on", () => false);
    return s.el("div", {}, s.el("div", { n: "f", a: { role: "group", "aria-describedby": s.ref("help"), "aria-label": "x" } }),
      button(s, "more", () => s.rt.write(on, true)), ...(s.rt.read(on) ? [s.el("p", { n: "help" }, s.text("help"))] : []));
  }, {});
  assert.equal(page.attr("f", "aria-describedby"), undefined);
  page.click("more");
  assert.equal(page.attr("f", "aria-describedby"), "@help");
});

test("the arrows are prevented on a native item of a composite, and only there", () => {
  const page = new Page().show((s: Scope) => s.el("div", {},
    s.el("div", { n: "bar", a: { role: "menu", "aria-label": "m" }, on: { onKeyDown: () => {} } },
      s.el("button", { n: "item", a: { role: "menuitem", tabindex: "0" } })),
    s.el("button", { n: "alone" })), {});
  const prevented = (id: string, key: string): boolean => page.runtime.event(id, "onKeyDown", key).prevented;
  assert.deepEqual([prevented("@item", "ArrowDown"), prevented("@item", " "), prevented("@item", "PageUp"), prevented("@alone", "ArrowDown"),
    prevented("@bar", "PageUp"), prevented("@bar", "Tab"), prevented("@bar", "Escape")], [true, false, false, false, true, false, false]);
});

// ---- The rest

test("a failed guard is reported when it begins, and not again while it lasts", () => {
  const page = new Page().show((s: Scope) => {
    const n = s.signal("n", () => 0);
    if (s.rt.read(n) !== 2) s.degraded("Board", "seats", "fail_closed");
    return button(s, "next", () => s.rt.write(n, s.rt.read(n) + 1));
  }, {});
  page.click("next");
  assert.equal(page.events("aura.degradation").length, 1);
  assert.deepEqual(page.telemetry[0]?.fields, [["component", "Board"], ["prop", "seats"], ["policy", "fail_closed"], ["severity", "blocked"]]);
  page.click("next");
  page.click("next");
  assert.equal(page.events("aura.degradation").length, 2);
});

test("a test may begin in any state, without entering it", () => {
  const seen: string[] = [];
  const page = new Page({ preset: (m) => (m === "Resource" ? { state: "Failed", ctx: { body: "", error: "E9" } } : null) });
  page.show((s: Scope) => {
    const m = s.machine(Resource);
    s.onEnter(m, () => true, () => void seen.push("entered"));
    return s.text(`${String(s.rt.state(m))} ${s.rt.ctx(m).error}`);
  }, {});
  assert.equal(page.text(), "Failed E9");
  assert.deepEqual(seen, []);
});

test("the trace has a tree per tick, in the normal form of 2.7", () => {
  const trace: Normal[] = [];
  function Part(s: Scope): VNode {
    return s.el("p", { n: "p", a: { "aria-describedby": s.ref("p") }, c: "aura-Part-p" }, s.text("x"));
  }
  const page = new Page({ trace: (t) => trace.push(t) }).show((s: Scope) => {
    const n = s.signal("n", () => 0);
    return s.el("button", { n: "go", on: { onClick: () => s.rt.write(n, 1) } }, s.text(String(s.rt.read(n))),
      s.keyed(0, ["k"], (x) => x, () => [s.component(0, Part, {})]));
  }, {});
  page.click("go");
  assert.equal(trace.length, 2);
  assert.deepEqual(trace[1], { site: 0, keys: [], tree: { tag: "button", attrs: {}, on: ["onClick"], class: "", children: ["1", {
    keyed: [["k", [{ site: 0, keys: ["k"], tree: { tag: "p", attrs: { "aria-describedby": "@/0(k)@p" }, on: [], class: "aura-Part-p", children: ["x"] } }]]],
  }] } });
});

test("stop unmounts everything and nothing stays behind", () => {
  const page = new Page().show(DetailsDialog, { wait: true });
  page.click("open");
  page.runtime.stop();
  assert.deepEqual(page.runtime.sizes(), { instances: 0, slots: 0, waiting: 0, tokens: 0, readers: 0, machines: 0, traps: 0, queue: 0 });
});

test("the package has no dependency, and its sources import only one another", () => {
  const root = new URL("../../", import.meta.url);
  const pkg = JSON.parse(readFileSync(new URL("package.json", root), "utf8")) as Record<string, unknown>;
  assert.equal(pkg["dependencies"], undefined);
  assert.equal(pkg["peerDependencies"], undefined);
  for (const f of readdirSync(new URL("src/", root))) {
    const text = readFileSync(new URL(`src/${f}`, root), "utf8");
    for (const [, from] of text.matchAll(/from "([^"]+)"/gu)) assert.match(from ?? "", /^\.\//u, f);
  }
});
