# SPEC_MAP -- aura-precheck

Each public item and the part of AURA 3.3 it implements (H.9). Nothing here is normative for typing (H.1.1): at
Stage E the core checker decides, and DT-A5 ties the two together.

| Item | Implements |
|---|---|
| `check`, `Checked` | H.1.1: names, simple types and rows of a program |
| `Region`, `RegionKind`, `Performed` | 3.2 and 3.3: each expression with its row, what it reads and what it calls, for aura-elab |
| `Use`, `UseKind` | 3.2: the uses of signals and machines that UI-402 to UI-408 judge; aura-elab reports them |
| `profile` | H.1.1: the S-profile, UI-190 |
| `env::Env`, `Data`, `Effect`, `Def`, `Signal`, `Mode`, `Machine`, `MachineDecl`, `PropInfo`, `Signature`, `unknown`, `is_row` | B.1 to B.4: what a program may name; E-201 to E-204 |
| `env::PRELUDE` | B.1, B.2, 4.5: `prelude/prelude.aura` (mirror; checked by `aurac doc-check`) |
| `env::LABELS`, `label`, `handler_row`, `REACTIVE` | B.1: effect labels and the row H |
| `env::ELABORATOR_ONLY` | B.2, "What source may name" (UI-408) |
| `expr::Checker`, `Entry` (internal) | VERAI C.2 to C.6 without usage and refinements; A.6; B.3, the rows of the expressions of AURA; UI-104, UI-305, UI-603, UI-723 |
| `literal::non_empty`, `literal::url` | B.4: literals of NonEmptyStr and Url (UI-706, UI-718) |
| `matching::missing`, `unreachable` | VERAI E-207 and W-208 |
| `types::Type`, `Row`, `Store`, `RowGoal`, `Subst` | VERAI B.5 and C.6: unification of types and rows, without kinds |

E-507 is decided here for a `total def` that calls itself on a part of a parameter; the rest is UI-190 (H.1.1).
