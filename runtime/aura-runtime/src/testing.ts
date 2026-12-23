// The test interface: a page in memory, on a virtual clock. It does what a browser does with a click, a key and Tab, as
// far as the runtime decides about it; it is not a browser, and the generated Playwright suites run in a real one.

import { VirtualClock } from "./clock.js";
import { type Host, type Options, type Politeness, Runtime, type TelemetryRecord } from "./runtime.js";
import {
  type Component, type Element, type Node, type Request, type Response, type Tree, Ref, focusable, role, tabStop,
} from "./vnode.js";

/** A request that the program made, and how to answer it. */
export interface Asked {
  readonly request: Request;
  readonly answer: (status: number, body: string) => void;
}

export interface Subscribed {
  readonly url: string;
  readonly send: (text: string) => void;
  closed: boolean;
}

export interface Navigation {
  readonly url: string;
  end: "open" | "committed" | "cancelled";
}

const TEXTS = new Set(["textbox", "searchbox", "spinbutton"]);

export class Page implements Host {
  readonly clock = new VirtualClock();
  readonly runtime: Runtime;
  readonly announced: [Politeness, string][] = [];
  readonly telemetry: TelemetryRecord[] = [];
  readonly asked: Asked[] = [];
  readonly subscriptions: Subscribed[] = [];
  readonly navigations: Navigation[] = [];
  readonly store = new Map<string, string>();
  /** How many times a form was sent by the browser, and a key scrolled the page. */
  submitted = 0;
  scrolled = 0;
  private tree: Tree | null = null;
  private focus_: string | null = null;
  private readonly values = new Map<string, string>();

  constructor(options: Omit<Options, "host" | "clock"> = {}) {
    this.runtime = new Runtime({ ...options, host: this, clock: this.clock });
  }

  // ---- What a test does

  show<P>(component: Component<P>, props: P): this {
    this.runtime.start(component, props);
    return this;
  }

  /** The element with a label, in the instance with a path if one is given (`/0(a)@name`). Throws if there is none. */
  node(label: string): Element {
    const e = this.maybe(label);
    if (!e) throw new Error(`no node ${label} in the page`);
    return e;
  }

  maybe(label: string): Element | null {
    const all = [...(this.tree?.elements.values() ?? [])];
    return all.find((e) => (label.includes("@") ? e.id === label : e.spec.n === label)) ?? null;
  }

  all(label: string): Element[] {
    return [...(this.tree?.elements.values() ?? [])].filter((e) => e.spec.n === label);
  }

  click(at: string | Element): void {
    const e = this.find(at);
    if (e.attrs["disabled"] === true) return;
    let f: Element | null = e;
    while (f && !focusable(f)) f = f.parent;
    if (f) this.focus(f.id);
    else if (this.focus_ !== null) this.blur();
    this.activate(e.id);
  }

  /** Presses a key where the focus is. */
  press(key: string): void {
    const e = this.focus_ === null ? undefined : this.tree?.elements.get(this.focus_);
    if (!e) {
      if (key === "Tab") this.tab();
      return;
    }
    if (this.runtime.event(e.id, "onKeyDown", key).prevented) return;
    const now = this.focus_ === null ? undefined : this.tree?.elements.get(this.focus_);
    if (!now) return;
    const text = TEXTS.has(role(now)) || now.attrs["type"] === "password";
    if (key === "Tab") this.tab();
    else if (text && key.length === 1) this.input(now, this.value(now) + key);
    else if (text && key === "Enter" && now.tag === "input") this.submit(now);
    else if (text) return;
    else if (key === "Enter" && (now.tag === "button" || now.tag === "a")) this.activate(now.id);
    else if (key === " " && (now.tag === "button" || now.tag === "input")) this.activate(now.id);
    else if (/^( |Arrow.*|Home|End|Page.*)$/u.test(key)) this.scrolled++;
  }

  type(text: string): void {
    for (const c of text) this.press(c);
  }

  /** What a text field shows. */
  value(at: string | Element): string {
    const e = this.find(at);
    return this.values.get(e.id) ?? String(e.attrs["value"] ?? "");
  }

  /** Moves the focus to the next tab stop, inside the active trap if there is one. */
  tab(back = false): void {
    const trap = this.runtime.trapped();
    const inside = (e: Element | null): boolean => trap === null || (e !== null && (e.id === trap || inside(e.parent)));
    const stops = [...(this.tree?.elements.values() ?? [])].filter((e) => tabStop(e) && inside(e));
    const all = [...(this.tree?.elements.keys() ?? [])];
    const from = this.focus_ === null ? (back ? all.length : -1) : all.indexOf(this.focus_);
    const after = stops.filter((e) => (back ? all.indexOf(e.id) < from : all.indexOf(e.id) > from));
    const next = back ? after.at(-1) : after[0];
    if (next) this.focus(next.id);
    else if (trap !== null && stops.length) this.focus(((back ? stops.at(-1) : stops[0]) as Element).id);
    else if (this.focus_ !== null) this.blur();
  }

  advance(ms: number): void {
    this.clock.advance(ms);
  }

  /** The text of the page, or of a node. */
  text(at?: string | Element): string {
    const of = (n: Node): string => {
      if (n.t === "text") return n.text;
      if (n.t === "instance") return of(n.tree);
      return (n.t === "keyed" ? n.items.flatMap(([, xs]) => xs) : n.children).map(of).filter(Boolean).join(" ");
    };
    if (at !== undefined) return of(this.find(at));
    return this.tree ? of(this.tree.root) : "";
  }

  /** The value of an attribute as the page has it; a reference gives the id. */
  attr(at: string | Element, name: string): string | number | boolean | undefined {
    const v = this.find(at).attrs[name];
    return v instanceof Ref ? v.id : v;
  }

  events(name: string): TelemetryRecord[] {
    return this.telemetry.filter((r) => r.name === name);
  }

  private find(at: string | Element): Element {
    return typeof at === "string" ? this.node(at) : at;
  }

  private activate(id: string): void {
    const e = this.tree?.elements.get(id);
    if (!e) return;
    const form = this.formOf(e);
    this.runtime.event(id, "onClick");
    const type = e.attrs["type"];
    if (e.tag === "button" && type === "submit" && form) this.send(form);
    if (e.tag === "input" && (type === "checkbox" || type === "radio")) {
      this.runtime.event(id, "onToggle", type === "radio" || e.attrs["checked"] !== true);
    }
    const target = e.attrs["for"];
    if (target instanceof Ref) this.click(target.id);
  }

  private input(e: Element, text: string): void {
    this.values.set(e.id, text);
    this.runtime.event(e.id, "onInput", text);
    // The end of the event: a controlled field shows what the last render says.
    this.values.delete(e.id);
  }

  private submit(from: Element): void {
    const form = this.formOf(from);
    if (form) this.send(form);
  }

  private send(form: Element): void {
    if (!this.runtime.event(form.id, "onSubmit").prevented) this.submitted++;
  }

  private formOf(e: Element): Element | null {
    let p: Element | null = e;
    while (p && p.tag !== "form") p = p.parent;
    return p;
  }

  // ---- What the runtime asks (Host)

  commit(tree: Tree): void {
    this.tree = tree;
    const e = this.focus_ === null ? undefined : tree.elements.get(this.focus_);
    if (!e || !focusable(e)) this.focus_ = null;
  }

  focused(): string | null {
    return this.focus_;
  }

  /** The label of the node with the focus. */
  get active(): string | null {
    return (this.focus_ !== null && this.tree?.elements.get(this.focus_)?.spec.n) || this.focus_;
  }

  focus(id: string): void {
    const e = this.tree?.elements.get(id);
    if (id === this.focus_ || !e || !focusable(e)) return;
    const from = this.focus_;
    this.focus_ = id;
    this.runtime.focusMoved();
    if (from !== null) this.runtime.event(from, "onBlur");
    this.runtime.event(id, "onFocus");
  }

  blur(): void {
    const from = this.focus_;
    if (from === null) return;
    this.focus_ = null;
    this.runtime.focusMoved();
    this.runtime.event(from, "onBlur");
  }

  announce(politeness: Politeness, text: string): void {
    this.announced.push([politeness, text]);
  }

  log(record: TelemetryRecord): void {
    this.telemetry.push(record);
  }

  request(request: Request, answer: (r: Response) => void): void {
    this.asked.push({ request, answer: (status, body) => answer({ status, body }) });
  }

  subscribe(url: string, message: (text: string) => void): () => void {
    const s: Subscribed = { url, send: message, closed: false };
    this.subscriptions.push(s);
    return () => {
      s.closed = true;
    };
  }

  getItem(key: string): string | null {
    return this.store.get(key) ?? null;
  }

  setItem(key: string, value: string): void {
    this.store.set(key, value);
  }

  removeItem(key: string): void {
    this.store.delete(key);
  }

  current(): string {
    return this.navigations.filter((n) => n.end === "committed").at(-1)?.url ?? "https://example.com/";
  }

  begin(url: string): (commit: boolean) => void {
    const n: Navigation = { url, end: "open" };
    this.navigations.push(n);
    return (commit) => {
      n.end = commit ? "committed" : "cancelled";
    };
  }
}

export { VirtualClock } from "./clock.js";
