# SPEC_MAP -- verai-types

Each public item and the part of VERAI 5.1 it implements (H.9).

| Item | Implements |
|---|---|
| `check_program`, `Checked` | C.1 (declarations), C.8; H.4, in mode NoRefinements |
| `main`, `main_signature` | (Main) of C.8, E-209 |
| `infer`, `check` | C.2 to C.5 and (Hole) of C.7, with the usage of each variable (C.9) |
| `subtype` | C.6, without the obligations of (S-Refine) |
| `widened` | A.7, step 6: the type of an argument without its refinement |
| `Usage` | H.2; C.9: `add`, `max`, `scale` |
| `Checked::warnings` | W-310 (C.9) |
| `Ctx`, `Delta`, `Goal` | H.2 |
| `Env`, `Scheme` | the environment G of C.1; the schemes of (Def) |
| `Env::native`, `no_handler` | C.1: native effects, and the E-405 of a handler for one |
| `Datas`, `Datas::fits`, `ceil`, `is_primitive`, `no_equality` | Definition 2.2; `m fits t` (2.2, C.1); Definition 4.1; the types that have `=` |
| `rows::leq`, `join`, `with`, `without`, `not_permitted` | B.5: subsumption, and what (Handle) removes |
| `rows::RowSubst`, `RowSubst::contain`, `row_unify`, `row_leq` | B.5: unification, kinds, E-403, E-404 and E-407 |
| `STACK_SIZE` | none: the stack that the checker and the elaborator run on |

Not here yet: obligations and 4.4 (stage 3), Definition 5.2 (stage 4).
