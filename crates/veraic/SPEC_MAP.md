# SPEC_MAP -- veraic

Each command and the part of VERAI 5.1 it implements (H.9).

| Item | Implements |
|---|---|
| `veraic parse FILE` | H.1: lexes and parses a program (A.1 to A.6); diagnostics as `FILE:LINE:COLUMN: error E-xxx: message` |
| `veraic fmt FILE` | H.1: the program formatted on standard output, every comment kept (H.3, D-010) |
| exit status 0 / 1 / 2 | success / the program has an error / wrong usage, as the grammar recognisers (#16) |
| `veraic doc-check [SPEC_DIR]` | D23, RV-16: the mirrors of Appendix A and F.5 equal the document, every reference in it resolves, every relative link names a file (stage 0); D-012 |
