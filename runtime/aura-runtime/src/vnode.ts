// The tree that a component returns (VNode of B.2) and the tree of a render, resolved from it: ids are given, references
// to nodes that are not there are left out, and one item of every composite can be reached (2.7).

import type { Scope } from "./runtime.js";

/** A reference `@n`: the id that the node has when it is rendered. */
export class Ref {
  constructor(
    readonly id: string,
    readonly component: string,
    readonly label: string,
  ) {}
}

export interface Request {
  readonly method: string;
  readonly url: string;
  readonly headers: readonly (readonly [string, string])[];
  readonly body: string;
}

export interface Response {
  readonly status: number;
  readonly body: string;
}

/** A computation that may wait: each `yield` is a `Fetch.request`, and gives its response. */
export type Waiting<T> = Generator<Request, T, Response>;

/** What a handler, a mount or a reaction does: at once, or with waits. */
export type Effect<T = void> = T | Waiting<T>;

export type Attr = string | number | boolean | Ref;

// The payload has the type that the event gives it (2.6), which the checker has compared with the handler's.
export type Handler = (payload: any) => Effect<unknown>;

export type Component<P> = (s: Scope, props: P) => VNode;

export interface Spec {
  /** The label `@n`. */
  readonly n?: string;
  readonly a?: Readonly<Record<string, Attr>>;
  readonly on?: Readonly<Record<string, Handler>>;
  readonly c?: string;
  /** Whether the style of the node has `layer: overlay`. */
  readonly overlay?: boolean;
}

export type VNode =
  | { readonly t: "element"; readonly scope: Scope; readonly id: string | null; readonly tag: string; readonly spec: Spec; readonly children: readonly VNode[] }
  | { readonly t: "text"; readonly text: string }
  | { readonly t: "keyed"; readonly items: readonly (readonly [string, readonly VNode[]])[] }
  | { readonly t: "instance"; readonly call: Call };

/** A component call: the caller, the site and the keys give the instance; the component runs when the tree is resolved. */
export interface Call {
  readonly path: string;
  readonly order: readonly number[];
  readonly site: number;
  readonly keys: readonly string[];
  readonly component: Component<never>;
  readonly name: string;
  readonly props: unknown;
}

export interface Element {
  readonly t: "element";
  readonly id: string;
  readonly tag: string;
  readonly scope: Scope;
  readonly spec: Spec;
  readonly attrs: Record<string, Attr>;
  readonly parent: Element | null;
  readonly children: Node[];
}

export type Node =
  | Element
  | { readonly t: "text"; readonly text: string }
  | { readonly t: "keyed"; readonly items: (readonly [string, Node[]])[] }
  | { readonly t: "instance"; readonly path: string; readonly site: number; readonly keys: readonly string[]; readonly tree: Node };

/** One render, resolved: the tree and its elements in document order. */
export interface Tree {
  readonly root: Node;
  readonly elements: ReadonlyMap<string, Element>;
}

/** Text for one part of an id: different texts give different parts, and none has a space. */
export const part = (s: string): string =>
  s.replace(/[^A-Za-z0-9_-]/gu, (c) => `%${(c.codePointAt(0) ?? 0).toString(16)};`);

/** The keys of the enclosing `for`s: two different sequences give two different texts. */
export const keyPath = (keys: readonly string[]): string => (keys.length ? `(${keys.map(part).join(",")})` : "");

const NATIVE = new Set(["button", "input", "textarea", "select"]);

const ROLES: Readonly<Record<string, string>> = {
  button: "button", textarea: "textbox", select: "combobox", ul: "list", ol: "list", li: "listitem", table: "table",
  thead: "rowgroup", tbody: "rowgroup", tr: "row", th: "columnheader", td: "cell", img: "img", form: "form",
  fieldset: "group", nav: "navigation", main: "main", header: "banner", footer: "contentinfo", section: "region",
  h1: "heading", h2: "heading", h3: "heading", h4: "heading", h5: "heading", h6: "heading",
};

const INPUTS: Readonly<Record<string, string>> = {
  search: "searchbox", number: "spinbutton", range: "slider", checkbox: "checkbox", radio: "radio", password: "",
};

const TRANSPARENT = new Set(["", "generic", "none", "presentation"]);

/** The items that R5 places in each composite (C.5). */
const MENU = ["menuitem", "menuitemcheckbox", "menuitemradio"];
const ITEMS: Readonly<Record<string, readonly string[]>> = {
  listbox: ["option"], tablist: ["tab"], menu: MENU, menubar: MENU, radiogroup: ["radio"], tree: ["treeitem"], grid: ["gridcell"],
};
const BETWEEN = new Set(["group", "row", "rowgroup"]);

/** The role of a node: the one it is given, or that of its element (C.4). */
export function role(e: Element): string {
  const given = e.attrs["role"];
  if (typeof given === "string") return given;
  if (e.tag === "a") return "href" in e.attrs ? "link" : "";
  if (e.tag === "input") return INPUTS[String(e.attrs["type"] ?? "text")] ?? "textbox";
  return ROLES[e.tag] ?? "";
}

/** The composite whose item this node is, if it is one. */
export function composite(e: Element): Element | null {
  const own = role(e);
  for (let p = e.parent; p; p = p.parent) {
    const r = role(p);
    if (ITEMS[r]) return ITEMS[r].includes(own) ? p : null;
    if (!TRANSPARENT.has(r) && !BETWEEN.has(r)) return null;
  }
  return null;
}

/** A node that is focusable natively (C.4); a disabled control is not. */
export const native = (e: Element): boolean =>
  e.tag === "a" ? "href" in e.attrs : NATIVE.has(e.tag) && e.attrs["disabled"] !== true;

export const focusable = (e: Element): boolean => native(e) || ("tabindex" in e.attrs && e.attrs["disabled"] !== true);

export const tabStop = (e: Element): boolean => focusable(e) && String(e.attrs["tabindex"]) !== "-1";

const MOVES = new Set(["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Home", "End"]);
const SCROLLS = new Set([...MOVES, " ", "PageUp", "PageDown"]);

/** Whether the default action of an event is prevented, when it happened on `e` itself (2.7, "DOM events"). */
export function prevents(e: Element, event: string, payload: unknown): boolean {
  if (event === "onSubmit") return true;
  if (event !== "onKeyDown") return false;
  if (!native(e)) return !!e.spec.on?.["onKeyDown"] && SCROLLS.has(String(payload));
  return MOVES.has(String(payload)) && composite(e) !== null;
}

/** Leaves out the references to nodes that are not in the tree, and makes an item of every composite a tab stop. */
export function settle(elements: ReadonlyMap<string, Element>): void {
  const items = new Map<Element, Element[]>();
  for (const e of elements.values()) {
    for (const [name, value] of Object.entries(e.attrs)) {
      if (!(value instanceof Ref) || elements.has(value.id)) continue;
      delete e.attrs[name];
      if (name === "aria-controls" && role(e) === "combobox") e.attrs["aria-expanded"] = false;
    }
    const of = composite(e);
    if (!of) continue;
    const list = items.get(of);
    if (list) list.push(e);
    else items.set(of, [e]);
  }
  for (const [of, list] of items) {
    const first = list[0];
    if (first && !tabStop(of) && list.every((e) => e.attrs["tabindex"] === "-1")) first.attrs["tabindex"] = "0";
  }
}

/** The items of a composite, in document order. */
export const itemsOf = (tree: Tree, of: Element): Element[] =>
  [...tree.elements.values()].filter((e) => composite(e) === of);

/** The trace normal form of 2.7: handlers by their event, styles by their class, ids by the path of their label. */
export type Normal =
  | string
  | { tag: string; attrs: Record<string, string | number | boolean>; on: string[]; class: string; children: Normal[] }
  | { keyed: [string, Normal[]][] }
  | { site: number; keys: readonly string[]; tree: Normal };

export function normal(n: Node): Normal {
  switch (n.t) {
    case "text":
      return n.text;
    case "keyed":
      return { keyed: n.items.map(([k, xs]) => [k, xs.map(normal)]) };
    case "instance":
      return { site: n.site, keys: n.keys, tree: normal(n.tree) };
    case "element":
      return {
        tag: n.tag,
        attrs: Object.fromEntries(
          Object.entries(n.attrs).map(([k, v]) => [k, v instanceof Ref ? `@${v.id}` : v]),
        ),
        on: Object.keys(n.spec.on ?? {}),
        class: n.spec.c ?? "",
        children: n.children.map(normal),
      };
  }
}
