# SPEC_MAP -- aura-runtime

Each part of the package and the part of AURA 3.3 it implements (H.9). It has no dependency at run time and does not use
React. What binds it to a page in a browser is generated code, which is S-M3.

| Item | Implements |
|---|---|
| `Runtime` | 2.7: the queue of stimuli and the steps of a tick; the operations of B.1 |
| `Runtime.write` | 3.4: UI-501, a trap in development, `aura.double_write` in production |
| `Runtime.event` | 2.7, "DOM events": the handlers of a node and of its ancestors, and what is prevented |
| `Runtime.trapped` | 2.7, "Focus traps" |
| `Runtime.sizes` | H.3, the soak: what the runtime keeps |
| `AuraTrap` | 3.4, 2.7: UI-501, UI-503; and UI-402, which Theorem 3.3 excludes |
| `Scope` | 2.7, "Instances": the slots; `signal` is `sigNew`, `derive` is `sigDerive`, `machine` is `fsmNew`, `onEnter`, `lifecycle` is `compLifecycle`, `component` is `compInstance`, `keyed`, `ref` is `nodeRef`, `degraded` (B.2, B.3) |
| `Token` | 2.3: SubToken, TrapToken, NavToken |
| `fsm`, `FsmDef`, `Transition` | 4.1, 4.4; `FsmDef` of B.2, with the timers and the bounds as functions of the state |
| `compose` | 4.3 |
| `matches` | 4.2, 4.3: patterns of states |
| `Clock`, `hostClock`, `VirtualClock` | 2.7, "Time" |
| `VNode`, `Element`, `Tree`, `Ref` | `VNode` of B.2, and the tree of a render |
| `settle` (internal) | 2.7: references to nodes that are not rendered; a composite is always reachable |
| `role`, `composite`, `focusable`, `tabStop` | C.4, C.5: only what the runtime decides with |
| `prevents` (internal) | 2.7, "DOM events": default actions |
| `normal`, `Normal` | 2.7, "Trace normal form" |
| `Host` | B.1: what the page and the application give |
| `testing`: `Page` | the test interface (Part VIII): a page in memory on the virtual clock, and `preset`, to begin in any state |
| `soak/` | H.3: the soak harness; H.7: the size |

Not here yet: `decode` and `encode` (S-M3), the guards of exported components and `degradation` (E-M1).
