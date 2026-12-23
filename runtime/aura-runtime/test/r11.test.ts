// R-11: the double write (3.4).

import assert from "node:assert/strict";
import { test } from "node:test";
import { AuraTrap, type Scope, type VNode } from "../src/index.js";
import { Page } from "../src/testing.js";

function Twice(s: Scope): VNode {
  const n = s.signal("n", () => 0);
  return s.el("button", {
    n: "go",
    on: {
      onClick: () => {
        s.rt.write(n, 1, "twice.aura:4:20");
        s.rt.write(n, 2, "twice.aura:4:28");
      },
    },
  }, s.text(String(s.rt.read(n))));
}

test("R-11: the development build traps, and names both writes", () => {
  const page = new Page().show(Twice, {});
  assert.throws(() => page.click("go"), (e) =>
    e instanceof AuraTrap && e.code === "UI-501" && e.message.includes("twice.aura:4:20") && e.message.includes("twice.aura:4:28"));
});

test("R-11: the production build keeps the later write, reports it and does not throw", () => {
  const page = new Page({ production: true }).show(Twice, {});
  page.click("go");
  assert.equal(page.text("go"), "2");
  assert.deepEqual(page.events("aura.double_write").map((r) => r.fields), [[
    ["component", "Twice"], ["signal", "n"], ["first", "twice.aura:4:20"], ["second", "twice.aura:4:28"],
  ]]);
});

test("R-11: one write in each of two ticks is not a double write", () => {
  const page = new Page().show((s: Scope) => {
    const n = s.signal("n", () => 0);
    const add = (): void => s.rt.write(n, s.rt.read(n) + 1);
    return s.el("div", { on: { onClick: add } }, s.el("button", { n: "go", on: { onClick: add } }, s.text(String(s.rt.read(n)))));
  }, {});
  page.click("go");
  assert.equal(page.text("go"), "2");
});
