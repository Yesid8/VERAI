Programs that a soundness defect of [SOUNDNESS.md](../../SOUNDNESS.md) let through, one file for each, named
after its entry. The header has the verdict that the checker must give (`-- EXPECTED:`, the first error), and
what the machine does if the program runs all the same (`-- UNCHECKED:`). `-- STAGE: 3` says that the verdict
needs refinements, which nothing checks before stage 3: until then only the run is tested.
`crates/verai-eval/tests/soundness.rs` runs them.
