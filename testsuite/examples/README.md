Examples E.1..E.10 of VERAI 5.1 Appendix E, and their REJECTED variants (H.8). Never edited to pass.

- `eNN.verai` is the text of the blocks of section E.N, joined by a blank line, exactly as in
  docs/spec/verai-5.1/07-examples.md (`crates/verai-syntax/tests/examples.rs` compares them).
- `eNN-rejected-K.verai` is the K-th `-- REJECTED:` line of E.N, a separate test. Its header quotes
  that line and gives the expected code (`-- EXPECTED: E-xxx`); then comes the code of E.N with the
  one change the line describes. A variant that adds a definition (`def bad ...`, `def leak ...`)
  adds it after the example; one that describes a change ("max with body `x`", "a handler without
  the `read` clause") makes it in place; the two variants of E.5 written in comments are written as
  definitions, the second wrapped in a `def bad(cap: Cap[FS])` that has `cap` in scope; the variant
  `leaky` of E.4 is the effect declaration and `leaky` alone.

All examples share one namespace (Appendix E): a file may use names that another declares. At
stage 0 every file must parse; the codes are checked from the stage named in each example's heading.
