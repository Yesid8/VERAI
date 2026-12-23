# SPEC_MAP -- verai-eval

Each public item and the part of VERAI 5.1 it implements (H.9).

| Item | Implements |
|---|---|
| `Machine`, `Outcome` | B.1 to B.4 and B.6: the machine, its instrumented semantics, traps and stuck runs |
| `Machine::new` | F-09: refuses a program that is not the one checked |
| `Machine::main` | B.3, initial configuration; (Main) of C.8, by `verai_types::main` (E-209) |
| `Machine::run_term_for_tests` | H.5: the test-only entry point; `veraic run` does not reach it |
| `Machine::limit`, `DEFAULT_LIMIT` | the memory of a run (D-018) |
| `Machine::steps` | H.8: the bounded number of steps of PT-2 (D-025) |
| `RULES` | the names of the rules of B.3 and B.4, compared by `veraic doc-check` |
| `PRIMITIVES` | the names of P.1, compared by `veraic doc-check` |
| `Value`, `Closure`, `HandlerValue`, `DataValue`, `PairValue`, `Token`, `ContValue`, `Text` | B.1: values |
| `Int` | P.3: integers of any size, with the division of SMT-LIB |
| `Tag`, `Tags` | B.4: tags |
| `Store` | B.1: the store |
| `Host`, `PrimResult`, `HostAction`, `Suspended`, `Machine::resume` | H.5: the host interface |
| `NoHost` | H.5: the empty host of `veraic` |
| `World`, `Computer`, `Rehearsal` | P.4: what the primitives do outside; `Rehearsal` keeps it in memory, for tests |

Unchecked mode (P.5) is the only one: the checks of its refined primitives (E-904) are always on.
