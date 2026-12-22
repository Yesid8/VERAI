One directory per diagnostic code of F.5, plus accepted programs with expected output (VERAI 5.1 H.8).
Today:
- E-101 to E-107, E-201 to E-207, E-209, E-210, E-301 to E-309 (E-303 and E-304 are not used), E-401 to E-409, and
  the warnings W-208 and W-310;
- `core/`, the printed core of the prelude and of every example of Appendix E
  (`crates/verai-elab/tests/core.rs`);
- `run/`, programs with what `veraic run --unchecked` writes and its exit status, in NAME.out
  (`crates/veraic/tests/run.rs`).

Each program of a directory `E-xxx/` triggers that code and starts with a header:

    -- Golden test of E-103 (Unexpected token, F.5): what it exercises.
    -- EXPECTED: E-103
    -- AT: LINE:COLUMN

`crates/veraic/tests/golden.rs` runs them. For a lexical or syntactic code, `veraic parse` must exit
with 1, report only that code, and report the first diagnostic at LINE:COLUMN. Every code of that
group except E-106 has at least three programs, each in a different situation (Annex I.2, stage 0).
E-106 is raised by the checker (D-011). Its programs, and those of the codes on names, usage, types and effects,
are run by `crates/verai-types/tests/golden.rs`: the elaborator and the core checker report only that
code, the first time at LINE:COLUMN. Each of those codes has at least three programs (Annex I.2, stage 2).

The golden tests of E-107 follow the rule of A.6: the first fault, read from left to right, at the
token after which every completion is deeper than 1024 levels (D-009).
