# SPEC_MAP -- verai-elab

Each public item and the part of VERAI 5.1 it implements (H.9).

| Item | Implements |
|---|---|
| `PRELUDE` | P.1 |
| `program` | H.1: the prelude, the declarations of a host (H.5) and the files, in one namespace |
| `elaborate`, `Elaborated` | A.7: resolution, desugaring, A-normalisation, patterns (steps 1 to 3 and 5); step 4 where the type is written |
| `Problem` | F.5 codes, and what waits for a later stage (D-017) |

For stage 2: records, instantiation (step 6) and the multiplicities that need an inferred type (step 4).
