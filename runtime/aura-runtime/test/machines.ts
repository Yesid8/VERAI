// Machines of Appendix E, written by hand as the generator will emit them.

import { fsm } from "../src/index.js";

export interface Body {
  readonly body: string;
  readonly error: string;
}

/** Resource (4.5). */
export const Resource = fsm<Body>({
  name: "Resource",
  init: "Idle",
  ctx: { body: "", error: "" },
  transitions: [
    { from: "Idle", on: "Load", to: "Loading" },
    { from: "Loading", on: "Resolve", to: "Ready", set: (c, b: string) => ({ ...c, body: b }) },
    { from: "Loading", on: "Reject", to: "Failed", set: (c, e: string) => ({ ...c, error: e }) },
    { from: "Loading", on: "Close", to: "Idle" },
    { from: "Ready", on: "Load", to: "Loading" },
    { from: "Ready", on: "Close", to: "Idle" },
    { from: "Failed", on: "Load", to: "Loading" },
  ],
});

/** ToastLifecycle (4.4). */
export const Toast = fsm<null>({
  name: "ToastLifecycle",
  init: "Hidden",
  ctx: null,
  transitions: [
    { from: "Hidden", on: "Show", to: "Entering", reset: true },
    { from: "Entering", on: 180, to: "Visible", reset: true },
    { from: "Visible", on: 4000, to: "Leaving", reset: true },
    { from: "Visible", on: "Dismiss", to: "Leaving", reset: true },
    { from: "Leaving", on: 220, to: "Hidden" },
  ],
  bounds: { Entering: 180, Visible: 4000, Leaving: 220 },
});

export const get = (url: string): { method: string; url: string; headers: []; body: string } =>
  ({ method: "GET", url, headers: [], body: "" });
