# SPEC_MAP -- verai-elab

Each public item and the part of VERAI 5.1 it implements (H.9).

| Item | Implements |
|---|---|
| `PRELUDE` | P.1 |
| `program` | H.1: the prelude, the declarations of a host (H.5) and the files, in one namespace |
| `check`, `Accepted` | H.4: the pipeline of `veraic check` in mode NoRefinements; E-903 |
| `elaborate`, `Elaborated` | A.7, all its steps; the errors of names, types and effects of F.5, E-210 included (4.1); E-306 and E-308 where they are written |
| `STACK_SIZE` | none: that of `verai-types` |
| `Problem` | F.5 codes, and what waits for a later stage (D-017) |

The modules: `types.rs` (steps 1 and 2 on types, E-210), `expr.rs` (steps 1 to 4), `matching.rs` (step 5),
`infer.rs` (steps 4, 6 and 7: unknown types, records), `finish.rs` (what was inferred is written in the core).
