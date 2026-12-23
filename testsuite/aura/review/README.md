The review regressions R-01 to R-42 of AURA 3.3 H.3. They may only be strengthened.

| Regression | Where it is | State |
|---|---|---|
| R-03, R-06 | `crates/aurac/tests/regressions.rs` | green |
| R-05 | `crates/aurac/tests/regressions.rs`, `examples.rs` and `doc_check.rs` | the part about the grammar is green |
| R-11 | `runtime/aura-runtime/test/r11.test.ts` | green |
| R-12 | `r-12.aura`; `crates/aurac/tests/regressions.rs` | the part about the grammar is green; the rest is Stage E |
| R-16 | `r-16-*.aura`; `crates/aurac/tests/regressions.rs` | green |
| R-17 | `crates/aurac/tests/regressions.rs` | green |
| R-19, R-23 | `crates/aurac/tests/doc_check.rs` | green |
| R-24 | `r-24-*.aura`; `crates/aurac/tests/regressions.rs`, and `crates/aura-syntax/tests/oracle_agreement.rs` | green |
| R-32 | `r-32-*.aura`; `crates/aurac/tests/regressions.rs`, and PT-A3, `crates/aura-elab/tests/pt_a3.rs` | green |
| R-33 | `r-33-*.aura`; `crates/aurac/tests/regressions.rs` | green |
| R-34 | `crates/aurac/tests/regressions.rs`, and the step of CI that runs `tools/elaboration/check.sh` | green; its second sentence is Stage E |
| R-37 | `runtime/aura-runtime/test/r37.test.ts` | green on aura-runtime; aura-ref is Stage E |

The others belong to later milestones (I.2).
