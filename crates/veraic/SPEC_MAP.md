# SPEC_MAP -- veraic

Each command and the part of VERAI 5.1 it implements (H.9).

| Item | Implements |
|---|---|
| `veraic parse FILE` | H.1: lexes and parses a program (A.1 to A.6); diagnostics as `FILE:LINE:COLUMN: error E-xxx: message` |
| `veraic fmt FILE` | H.1: the program formatted on standard output, every comment kept (H.3, D-010) |
| `veraic check FILE...` | H.1, H.4: the verdict of the elaborator and of the core checker, in mode NoRefinements |
| `veraic run --unchecked FILE...` | H.1, P.5: checks the program and runs `main`; a stuck run says where and why (B.6) |
| exit status 0 / 1 / 2 | success / the program has an error, traps or gets stuck / wrong usage or something of a later stage, as the grammar recognisers (#16) |
| `veraic doc-check [SPEC_DIR]` | D23, RV-16: the mirrors of Appendices A, B and P and of F.5 equal the document, every reference in it resolves, every relative link names a file, and every entry of `SOUNDNESS.md` names a regression that exists (I.4); D-012, D-018, D-021 |
