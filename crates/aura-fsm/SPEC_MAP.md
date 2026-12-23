# SPEC_MAP -- aura-fsm

Each public item and the part of AURA 3.3 it implements (H.9).

| Item | Implements |
|---|---|
| `analyse`, `Analysed` | H.2: every machine, then every machine as its component uses it |
| `BUDGET` | 4.3: the composite state budget. It is a parameter of `analyse` until `aura.json` is read |
| `model::explore`, `Model`, `State`, `Tree` | 4.1, 4.3: the control graph and the reachable states |
| `model::Model::moves`, `Move` | 4.1, 4.3: the transitions of a state, those of a composite included |
| `model::Model::answer`, `Answer` | 4.1: whether a state takes an event, may drop it, or drops it (UI-616) |
| `model::Model::matches`, `knows` | 4.2, 4.3: patterns of states and of pairs |
| `model::Model::dead`, `show` | 4.3: dead pairs (UI-601, UI-610) |
| `model::Model::alike` | 4.2: states that look the same (UI-615) |
| `model::size` | 4.3: the size of a product, before any exploration (UI-607) |
| `declared::check` | 4.1, 4.3, 4.4: UI-601 to UI-614 on a declaration |
| `declared::pure` | 4.1: guards and actions are pure and total (UI-604) |
| `bound::check` | 4.2, Theorem 4.2: UI-601, UI-602, UI-615, UI-616, UI-617 |
