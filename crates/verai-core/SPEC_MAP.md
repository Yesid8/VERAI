# SPEC_MAP -- verai-core

Each public item and the part of VERAI 5.1 it implements (H.9).

| Item | Implements |
|---|---|
| `Mult`, `add`, `mul`, `max`, `leq`; `Kappa`, `RowKind` | 2.2, H.2; the law tests of H.2 |
| `Type`, `Row`, `Param` | 2.1, H.2 |
| `Pred`, `PTerm`, `Pred::instance` | 4.1; the instances of 4.6 |
| `Term`, `TermKind`, `Atom`, `Lit`, `PrimOp`, `Arm`, `CorePat`, `OpClause` | 2.1 in A-normal form, H.2; spans and the optional multiplicity of a `let`, D-017 |
| `Program`, `DataDecl`, `CtorDecl`, `EffectDecl`, `OpDecl`, `PrimDecl`, `Def` | the declarations of A.2 in the core; C.8 |
| `print` | the notation of 2.1 ("named printing", H.1) |
| `Program::digest` | F-09 |
| `Subst` | H.1: substitution of variables, type variables and row variables, without capture |
| `Type::same`, `Row::same`, `Pred::is_true`, `Type::unrefined`, `Type::free_vars` | C.6: equality in invariant positions; B.5: equal rows |

