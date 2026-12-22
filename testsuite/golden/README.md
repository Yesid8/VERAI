One directory per diagnostic code of F.5, plus accepted programs with expected output (VERAI 5.1 H.8).
Today:
- E-101 to E-105, E-107, E-201 and E-202;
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
E-106 is raised by the checker, and its golden tests come with stage 2 (D-011). The codes of the
other groups are checked from stage 2, when `veraic check` exists; those of E-201 and E-202, which need no
types, are already run by `crates/verai-elab/tests/names.rs`.

The golden tests of E-107 follow the rule of A.6: the first fault, read from left to right, at the
token after which every completion is deeper than 1024 levels (D-009).
