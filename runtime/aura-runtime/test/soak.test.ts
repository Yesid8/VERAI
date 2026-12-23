// The soak harness itself: it finds nothing in a short run, and finds what is put there.

import assert from "node:assert/strict";
import { test } from "node:test";
import { type Clock, type Scope, fsm, hostClock } from "../src/index.js";
import { soak } from "../soak/harness.js";

test("a short soak finds nothing", async () => {
  const r = await soak(2, 1, { events: 1500, timers: 60 });
  assert.deepEqual(r.failures, []);
});

const Loop = fsm({ name: "Loop", init: "A", ctx: null, transitions: [{ from: "A", on: "Go", to: "A" }] });

test("the soak finds timers that are late, and timers that are early", async () => {
  const host = hostClock();
  const off = (by: number): Clock => ({ now: () => host.now(), at: (at, wake) => host.at(at + by, wake) });
  assert.match((await soak(3, 2, { clock: off(200) })).failures.join("; "), /ms late, and one of the host/u);
  // A clock that says a time that has not come.
  let ahead = 0;
  const fast: Clock = { now: () => host.now() + ahead, at: (at, wake) => host.at(at - 50, () => ((ahead = 50), wake(), (ahead = 0))) };
  assert.match((await soak(3, 2, { clock: fast })).failures.join("; "), /early/u);
});

test("the soak finds memory that is kept", async () => {
  const kept: number[][] = [];
  const hoard = (s: Scope) => {
    kept.push(new Array<number>(4000).fill(1));
    return s.text("");
  };
  const r = await soak(2, 3, { extra: [hoard], events: 3000 });
  assert.match(r.failures.join("; "), /the heap grew/u);
});

test("the soak finds a double write, a chain, a leak and a stale signal", async () => {
  const twice = (s: Scope) => {
    const n = s.signal("n", () => 0);
    return s.el("button", { n: "add", on: { onClick: () => (s.rt.write(n, 1, "a"), s.rt.write(n, 2, "b")) } });
  };
  const chain = (s: Scope) => {
    const m = s.machine(Loop);
    s.onEnter(m, () => true, () => s.rt.send(m, "Go"));
    return s.el("button", { n: "add", on: { onClick: () => s.rt.send(m, "Go") } });
  };
  // A reader that the runtime does not know of.
  const leak = (s: Scope) => {
    const total = s.rt.global("total", () => 0);
    for (let i = 0; i < 3; i++) total.readers.add({ readers: new Set(), reads: new Set(), body: () => 0, name: "ghost" } as never);
    return s.text("");
  };
  const stale = (s: Scope) => s.el("p", { n: "stale" });
  const found = await Promise.all([twice, chain, leak, stale].map(async (c, i) => (await soak(10, 7 + i, { extra: [c] })).failures.join("; ")));
  assert.match(found[0] ?? "", /UI-501/u);
  assert.match(found[1] ?? "", /UI-503/u);
  assert.match(found[2] ?? "", /still readers/u);
  assert.match(found[3] ?? "", /not fresh/u);
});
