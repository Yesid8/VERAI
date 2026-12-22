Audit regressions F-01..F-10 of VERAI 5.1 H.8; may only be strengthened.

Green today, with their tests in `crates/verai-eval/tests/exit_criteria.rs`:
- F-06, the half about evaluation: `f06-nested-handlers.verai`
- F-09: `f09_a_program_changed_after_it_was_checked_does_not_run`

Green today, with their tests in `crates/verai-types/tests/`:
- F-02, F-03 and F-08: `regressions.rs`, in the tests that begin with the name of each one
- F-06, the half about types: `f06_a_handler_removes_one_of_two_equal_labels` in `regressions.rs` and
  `f06_repeated_labels_count` in `rows.rs`
- F-01: `usage.rs`, in the tests that begin with `f01`

Green today, in `crates/verai-eval/tests/soundness.rs`: F-04, `f04-*.verai`, with the verdict of the checker and
what the machine does when the program runs all the same.

The rest are not written yet. Annex I.2 says which stage each one belongs to, and they may be written
before the code they test.
