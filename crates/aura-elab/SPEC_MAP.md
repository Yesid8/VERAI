# SPEC_MAP -- aura-elab

Each public item and the part of AURA 3.3 it implements (H.9). At Stage S this crate has the surface analyses only; the
elaboration of B.3 is Stage E (E-M0).

| Item | Implements |
|---|---|
| `analyse`, `Analysed` | H.2: the surface analyses, after aura-precheck |
| `uses` | 3.1, 3.2, 4.2: where a signal or a machine may be named; UI-404, UI-406, UI-408 |
| `rows` | 3.2, B.3: the rows of derived signals and of render positions; UI-403, UI-405 |
| `graph::graphs`, `Graph`, `Node` | 3.3: reads(d), the graph of the module and of each component |
| `graph::Graph::order` | 2.7, step 4; B.3: a topological order of the derived signals |
| `graph::Graph::cycles` | 3.3, Theorem 3.3: UI-402 |
| `graph::functions` | 3.1: no function with effects reaches a derived signal; UI-407 |
| `constructs::check` | 2.6: controlled inputs, event attributes and slots; UI-103, UI-105, UI-724 |

PT-A3 (Lemma 3.2) is `tests/pt_a3.rs`; what it runs is `runtime/aura-runtime/test/pta3.ts`.
