// PT-A3 (H.3), the half that runs: programs of crates/aura-elab/tests/pt_a3.rs, one per line of the standard input, are
// executed on this runtime, and every read of every evaluation of a derived signal is compared with reads(d).

import { createInterface } from "node:readline";
import { AuraTrap, type Component, type Scope, type Signal } from "../src/index.js";
import { Page } from "../src/testing.js";

type Expr =
  | ["int", number]
  | ["read" | "var", string]
  | ["add", Expr, Expr]
  | ["if", Expr, Expr, Expr]
  | ["let", string, Expr, Expr]
  | ["lam", string, Expr]
  | ["app", Expr, Expr]
  | ["def", string, Expr]
  | ["rec", Expr, Expr]
  | ["field", Expr, "f" | "n"];

interface Derive {
  readonly name: string;
  readonly body: Expr;
  /** reads(d), from aura-elab. */
  readonly reads: readonly string[];
}

interface Program {
  readonly defs: readonly (readonly [string, string, Expr])[];
  readonly signals: readonly (readonly [string, Expr])[];
  readonly derived: readonly Derive[];
  readonly components: readonly {
    readonly signals: readonly (readonly [string, Expr])[];
    readonly derived: readonly Derive[];
    readonly writes: readonly (readonly [string, Expr])[];
    /** The arguments of its call of the next component: the prop k, and the signal bound to p. */
    readonly call: readonly [Expr, string] | null;
  }[];
  readonly events: readonly (readonly [number, number])[];
}

type Value = number | ((x: Value) => Value) | { readonly f: Value; readonly n: Value };
type Env = (name: string) => Signal<Value>;

function run(p: Program): { evaluations: number; escapes: string[] } {
  const known = new Map<Signal<unknown>, { reads: readonly string[]; env: Env }>();
  const seen: [Signal<unknown>, Signal<unknown>[]][] = [];
  const page = new Page({ evaluated: (d, reads) => seen.push([d, [...reads]]) });
  const rt = page.runtime;

  const value = (e: Expr, env: Env, vars: ReadonlyMap<string, Value>): Value => {
    const go = (e: Expr): Value => value(e, env, vars);
    const num = (e: Expr): number => go(e) as number;
    switch (e[0]) {
      case "int":
        return e[1];
      case "read":
        return rt.read(env(e[1]));
      case "var":
        return vars.get(e[1]) as Value;
      case "add":
        return (num(e[1]) + num(e[2])) | 0;
      case "if":
        return num(e[1]) > 0 ? go(e[2]) : go(e[3]);
      case "let":
        return value(e[3], env, new Map([...vars, [e[1], go(e[2])]]));
      case "lam":
        return (x) => value(e[2], env, new Map([...vars, [e[1], x]]));
      case "app":
        return (go(e[1]) as (x: Value) => Value)(go(e[2]));
      case "def": {
        const [, param, body] = p.defs.find((d) => d[0] === e[1]) as (typeof p.defs)[number];
        return value(body, module, new Map([[param, go(e[2])]]));
      }
      case "rec":
        return { f: go(e[1]), n: go(e[2]) };
      case "field":
        return (go(e[1]) as { f: Value; n: Value })[e[2]];
    }
  };
  const none = new Map<string, Value>();

  const module: Env = (name) => {
    const s = p.signals.find((s) => s[0] === name);
    if (s) return rt.global(name, () => value(s[1], module, none));
    const d = p.derived.find((d) => d.name === name) as Derive;
    const made = rt.globalDerive(name, () => value(d.body, module, none));
    known.set(made, { reads: d.reads, env: module });
    return made;
  };

  const component = (i: number): Component<{ k: Value; p: Signal<Value> | null }> => (s: Scope, props) => {
    const c = p.components[i] as Program["components"][number];
    const own = new Map<string, Signal<Value>>();
    if (props.p) own.set("p", props.p);
    const env: Env = (name) => own.get(name) ?? module(name);
    const vars = new Map([["k", props.k]]);
    for (const [name, init] of c.signals) own.set(name, s.signal(name, () => value(init, env, none)));
    for (const d of c.derived) {
      const made = s.derive(d.name, () => value(d.body, env, vars));
      own.set(d.name, made);
      known.set(made, { reads: d.reads, env });
    }
    for (const d of p.derived) rt.read(module(d.name));
    const call = c.call;
    return s.el("div", {},
      ...c.writes.map(([name, e], j) => s.el("button", { n: `w${i}_${j}`, on: { onClick: () => rt.write(env(name), value(e, env, vars)) } })),
      ...(call ? [s.component(0, component(i + 1), { k: value(call[0], env, vars), p: env(call[1]) })] : []));
  };

  const escapes = new Set<string>();
  const compare = (): void => {
    for (const [d, reads] of seen.splice(0)) {
      const of = known.get(d);
      if (!of) continue;
      evaluations++;
      const allowed = new Set(of.reads.map(of.env));
      for (const r of reads) if (!allowed.has(r as Signal<Value>)) escapes.add(`${d.name} reads ${r.name}`);
    }
  };
  let evaluations = 0;
  try {
    page.show(component(0), { k: 1, p: null });
    compare();
    for (const [i, j] of p.events) {
      page.click(`w${i}_${j}`);
      compare();
    }
  } catch (e) {
    // The cycle that Theorem 3.3 excludes, in a program that was forced past the check.
    if (!(e instanceof AuraTrap && e.code === "UI-402")) throw e;
    compare();
    escapes.add("a cycle");
  }
  return { evaluations, escapes: [...escapes] };
}

for await (const line of createInterface({ input: process.stdin })) {
  if (line) console.log(JSON.stringify(run(JSON.parse(line) as Program)));
}
