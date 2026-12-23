Review regressions RV-01..RV-22 of VERAI 5.1 H.8; may only be strengthened.

Green today, with their tests in the crates:
- RV-06: `crates/verai-syntax/tests/appendix_e.rs` and `printer.rs`
- RV-01 to RV-04 and RV-07: `crates/verai-types/tests/usage.rs`
- RV-05 and RV-18: `crates/verai-eval/tests/evidence/`, in the tests that begin with `pt4_rv05` and `dt2`; the
  hand-built term of RV-05 is in `crates/verai-eval/tests/exit_criteria.rs`
- RV-10: `rv10_a_program_that_allocates_and_prints_is_accepted_and_runs` and
  `a_main_that_cannot_be_started_is_e209` in `crates/verai-eval/tests/rules.rs`
- RV-12 and RV-17: `crates/verai-types/tests/regressions.rs`
- RV-16: `crates/veraic/tests/doc_check.rs`, and `veraic doc-check` as a step of CI

RV-20, RV-21 and RV-22 are checks on the repository and the document. The rest are not written yet: Annex
I.2 says which stage each one belongs to.
