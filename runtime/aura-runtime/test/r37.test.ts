// R-37 on aura-runtime: one test for each thing that its row in H.3 asks.

import assert from "node:assert/strict";
import { test } from "node:test";
import { type Scope, type Token, type VNode, type Waiting, compose, fsm, matches } from "../src/index.js";
import { Page } from "../src/testing.js";
import { Resource, get } from "./machines.js";

const button = (s: Scope, n: string, onClick: () => void): VNode => s.el("button", { n, on: { onClick } }, s.text(n));

test("R-37: a response after its instance was unmounted changes nothing, and its tokens are released", () => {
  const got: string[] = [];
  function Child(s: Scope, p: { tell: (x: string) => void }): VNode {
    s.lifecycle(function* () {
      const t = s.rt.fetch.subscribe("https://a.example/feed", () => {});
      s.rt.dom.trapFocus(s.ref("box"));
      const r = yield get("https://a.example/");
      p.tell(r.body);
      return t;
    }, (t: Token<"SubToken">) => s.rt.fetch.unsubscribe(t));
    return s.el("div", { n: "box" });
  }
  const page = new Page().show((s: Scope) => {
    const on = s.signal("on", () => true);
    const said = s.signal("said", () => "");
    const tell = (x: string): void => {
      got.push(x);
      s.rt.write(said, x);
    };
    return s.el("div", {}, button(s, "close", () => s.rt.write(on, false)), s.text(s.rt.read(said)),
      ...(s.rt.read(on) ? [s.component(0, Child, { tell })] : []));
  }, {});
  assert.equal(page.runtime.sizes()["traps"], 1);
  assert.equal(page.subscriptions[0]?.closed, false);
  page.click("close");
  assert.equal(page.subscriptions[0]?.closed, true, "the runtime ends the subscription that the mount held");
  assert.equal(page.runtime.sizes()["traps"], 0, "and its trap");
  page.asked[0]?.answer(200, "late");
  assert.deepEqual(got, []);
  assert.equal(page.text(), "close");
});

/** H-06: a dialog that is closed and opened again while a request is pending. */
function Dialog(s: Scope): VNode {
  const m = s.machine(Resource);
  s.onEnter(m, (x) => x === "Loading", function* (): Waiting<void> {
    s.rt.navigate.begin("https://a.example/next");
    const r = yield get("https://a.example/");
    s.rt.send(m, "Resolve", r.body);
  });
  const now = s.rt.state(m);
  return s.el("div", {}, button(s, "open", () => s.rt.send(m, "Load")), button(s, "close", () => s.rt.send(m, "Close")),
    s.el("p", { n: "out" }, s.text(now === "Ready" ? s.rt.ctx(m).body : String(now))));
}

test("R-37: a response after its state was left and entered again changes nothing, and its tokens are released", () => {
  const page = new Page().show(Dialog, {});
  page.click("open");
  page.click("close");
  assert.equal(page.navigations[0]?.end, "cancelled");
  page.asked[0]?.answer(200, "first, and the dialog is closed");
  assert.equal(page.text("out"), "Idle");
  page.click("open");
  page.asked[0]?.answer(200, "first, again");
  assert.equal(page.text("out"), "Loading");
  page.asked[1]?.answer(200, "second");
  assert.equal(page.text("out"), "second");
  page.asked[1]?.answer(200, "second, twice");
  assert.equal(page.text("out"), "second", "a request is answered once");
});

test("R-37: `after` in the initial state fires", () => {
  const Splash = fsm({ name: "Splash", init: "Shown", ctx: null, transitions: [{ from: "Shown", on: 500, to: "Gone" }] });
  const page = new Page().show((s: Scope) => s.text(String(s.rt.state(s.machine(Splash)))), {});
  page.advance(499);
  assert.equal(page.text(), "Shown");
  page.advance(1);
  assert.equal(page.text(), "Gone");
});

const Blink = fsm({
  name: "Blink", init: "Off", ctx: null,
  transitions: [{ from: "Off", on: "Hit", to: "Off", reset: true }, { from: "Off", on: 300, to: "On", reset: true }],
});
const Fade = fsm({ name: "Fade", init: "Dark", ctx: null, transitions: [{ from: "Dark", on: 1000, to: "Light", reset: true }] });

test("R-37: in a composite, a reset in one component does not move the timer of the other", () => {
  const Both = compose("Both", Blink, Fade, []);
  const page = new Page().show((s: Scope) => {
    const m = s.machine(Both);
    return s.el("div", {}, button(s, "hit", () => s.rt.send(m, "Hit")), s.el("p", { n: "at" }, s.text(String(s.rt.state(m)))));
  }, {});
  page.advance(200);
  page.click("hit"); // the clock of Blink is 0 again, that of Fade reads 200
  page.advance(299);
  assert.equal(page.text("at"), "Off,Dark");
  page.advance(1);
  assert.equal(page.text("at"), "On,Dark");
  page.advance(499);
  assert.equal(page.text("at"), "On,Dark");
  page.advance(1);
  assert.equal(page.text("at"), "On,Light");
});

test("R-37: items with equal keys in two inner lists keep separate signals", () => {
  function Counter(s: Scope): VNode {
    const n = s.signal("n", () => 0);
    return s.el("button", { n: "add", on: { onClick: () => s.rt.write(n, s.rt.read(n) + 1) } }, s.text(String(s.rt.read(n))));
  }
  const page = new Page().show((s: Scope) => s.el("div", {},
    s.keyed(0, ["a", "b"], (x) => x, () => [s.keyed(1, [1, 2], (x) => x, () => [s.component(0, Counter, {})])])), {});
  page.click("/0(b,1)@add");
  page.click("/0(b,1)@add");
  page.click("/0(a,2)@add");
  assert.equal(page.text(), "0 1 2 0");
});

test("R-37: a derived signal that reads a prop follows it", () => {
  function Double(s: Scope, p: { n: number }): VNode {
    const d = s.derive("d", () => p.n * 2);
    return s.el("p", { n: "out" }, s.text(String(s.rt.read(d))));
  }
  const page = new Page().show((s: Scope) => {
    const n = s.signal("n", () => 1);
    return s.el("div", {}, button(s, "add", () => s.rt.write(n, s.rt.read(n) + 1)), s.component(0, Double, { n: s.rt.read(n) }));
  }, {});
  assert.equal(page.text("out"), "2");
  page.click("add");
  assert.equal(page.text("out"), "4");
});

test("R-37: a component in two render clauses is two instances", () => {
  const Two = fsm({ name: "Two", init: "A", ctx: null, transitions: [{ from: "A", on: "Go", to: "B" }, { from: "B", on: "Go", to: "A" }] });
  const life: string[] = [];
  function Note(s: Scope): VNode {
    const n = s.signal("n", () => 0);
    s.lifecycle(() => void life.push("mount"), () => void life.push("unmount"));
    return button(s, `n${s.rt.read(n)}`, () => s.rt.write(n, s.rt.read(n) + 1));
  }
  const page = new Page().show((s: Scope) => {
    const m = s.machine(Two);
    const go = button(s, "go", () => s.rt.send(m, "Go"));
    return s.rt.state(m) === "A" ? s.el("div", {}, go, s.component(0, Note, {})) : s.el("div", {}, go, s.component(1, Note, {}));
  }, {});
  page.click("n0");
  assert.ok(page.node("n1"));
  page.click("go");
  assert.ok(page.node("n0"), "the instance of the second clause has its own signal");
  page.click("go");
  assert.ok(page.node("n0"), "and that of the first one was discarded");
  assert.deepEqual(life, ["mount", "unmount", "mount", "unmount", "mount"]);
});

test("R-37: a key pressed on an item reaches the handlers of the item and of the composite, in two ticks", () => {
  const seen: string[] = [];
  const page = new Page().show((s: Scope) => {
    const n = s.signal("n", () => 0);
    const key = (who: string) => (k: string) => {
      seen.push(`${who} ${k} ${s.rt.read(n)}`);
      s.rt.write(n, s.rt.read(n) + 1); // twice in one tick would be UI-501
    };
    return s.el("div", { n: "list", a: { role: "listbox" }, on: { onKeyDown: key("list") } },
      s.el("div", { n: "one", a: { role: "option", tabindex: "0" }, on: { onKeyDown: key("item") } }, s.text(String(s.rt.read(n)))));
  }, {});
  page.tab();
  page.press("ArrowDown");
  assert.deepEqual(seen, ["item ArrowDown 0", "list ArrowDown 1"]);
  assert.equal(page.text(), "2");
  assert.equal(page.scrolled, 0, "the arrow on the item itself does not scroll");
});

test("R-37: a space typed in a field inside a dialog that listens to keys is typed", () => {
  const page = new Page().show((s: Scope) => {
    const name = s.signal("name", () => "");
    return s.el("div", { n: "sheet", a: { role: "dialog", tabindex: "-1" }, on: { onKeyDown: () => {} } },
      s.el("input", { n: "name", a: { value: s.rt.read(name) }, on: { onInput: (x: string) => s.rt.write(name, x) } }));
  }, {});
  page.click("name");
  page.type("Ana Ruiz");
  assert.equal(page.value("name"), "Ana Ruiz");
  page.focus("@sheet");
  page.press(" ");
  assert.equal(page.scrolled, 0, "on the dialog itself, a space does not scroll");
});

test("R-37: the subscription of an unmounted component is ended", () => {
  function Price(s: Scope): VNode {
    const p = s.signal("p", () => "?");
    s.lifecycle(() => s.rt.fetch.subscribe("https://a.example/price", (m) => s.rt.write(p, m)), (t) => s.rt.fetch.unsubscribe(t));
    return s.el("p", { n: "price" }, s.text(s.rt.read(p)));
  }
  const page = new Page().show((s: Scope) => {
    const on = s.signal("on", () => true);
    return s.el("div", {}, button(s, "hide", () => s.rt.write(on, false)), ...(s.rt.read(on) ? [s.component(0, Price, {})] : []));
  }, {});
  page.subscriptions[0]?.send("12");
  assert.equal(page.text("price"), "12");
  page.click("hide");
  assert.equal(page.subscriptions[0]?.closed, true);
  page.subscriptions[0]?.send("13");
  assert.equal(page.maybe("price"), null);
});

test("R-37: a tablist in which no tab is selected can be reached with Tab", () => {
  const page = new Page().show((s: Scope) => {
    const now = s.signal("now", () => 0);
    const tab = (i: number): VNode => {
      const on = s.rt.read(now) === i;
      return s.el("div", { n: `t${i}`, a: { role: "tab", "aria-selected": on, tabindex: on ? "0" : "-1" },
        on: { onClick: () => s.rt.write(now, i), onKeyDown: () => {} } }, s.text(`t${i}`));
    };
    return s.el("div", { a: { role: "tablist", "aria-label": "Views" } }, tab(1), tab(2));
  }, {});
  assert.equal(page.attr("t1", "tabindex"), "0");
  assert.equal(page.attr("t2", "tabindex"), "-1");
  page.tab();
  assert.equal(page.active, "t1");
  page.click("t2");
  assert.equal(page.attr("t1", "tabindex"), "-1", "with a selected tab, the attributes are those of the source");
  assert.equal(page.attr("t2", "tabindex"), "0");
});

test("R-37: a controlled input keeps what was typed", () => {
  const page = new Page().show((s: Scope) => {
    const code = s.signal("code", () => "");
    const fixed = s.signal("fixed", () => "x");
    return s.el("div", {},
      s.el("input", { n: "code", a: { value: s.rt.read(code) }, on: { onInput: (x: string) => s.rt.write(code, x.toUpperCase()) } }),
      s.el("input", { n: "fixed", a: { value: s.rt.read(fixed) }, on: { onInput: () => {} } }));
  }, {});
  page.click("code");
  page.type("ab1");
  assert.equal(page.value("code"), "AB1");
  page.click("fixed");
  page.type("y");
  assert.equal(page.value("fixed"), "x", "a handler that writes nothing keeps the value of the render");
});

test("R-37: a form does not submit", () => {
  let sent = 0;
  const page = new Page().show((s: Scope) => s.el("form", { a: { "aria-label": "Search" }, on: { onSubmit: () => void sent++ } },
    s.el("input", { n: "q", a: { value: "" }, on: { onInput: () => {} } }),
    s.el("button", { n: "plain" }, s.text("Clear")),
    s.el("button", { n: "go", a: { type: "submit" } }, s.text("Search"))), {});
  page.click("q");
  page.press("Enter");
  page.click("plain");
  page.click("go");
  assert.equal(sent, 2, "Enter and the submit button; a button without a type is an ordinary one");
  assert.equal(page.submitted, 0);
  const silent = new Page().show((s: Scope) => s.el("form", { a: { "aria-label": "Search" } },
    s.el("button", { n: "go", a: { type: "submit" } }, s.text("Search"))), {});
  silent.click("go");
  assert.equal(silent.submitted, 0, "also without a handler");
});

test('R-37: a combobox whose list is not rendered has aria-expanded="false"', () => {
  const page = new Page().show((s: Scope) => {
    const show = s.signal("show", () => false);
    return s.el("div", {},
      s.el("input", { n: "box", a: { role: "combobox", "aria-expanded": true, "aria-controls": s.ref("list"), value: "" } }),
      button(s, "more", () => s.rt.write(show, true)),
      ...(s.rt.read(show) ? [s.el("ul", { n: "list", a: { role: "listbox" } })] : []));
  }, {});
  assert.equal(page.attr("box", "aria-expanded"), false);
  assert.equal(page.attr("box", "aria-controls"), undefined);
  page.click("more");
  assert.equal(page.attr("box", "aria-expanded"), true);
  assert.equal(page.attr("box", "aria-controls"), page.node("list").id);
});

test("the pattern of a pair", () => {
  assert.ok(matches(["Opened", "Busy"], ["Opened", "_"]));
  assert.ok(!matches(["Opened", "Busy"], ["_", "Idle"]));
});
