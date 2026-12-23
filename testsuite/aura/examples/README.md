The examples E.0 to E.11 of AURA 3.3 Appendix E, and one file for each line of its variants (H.3). They are acceptance
tests: a file is never edited so that it passes.

- `eNN.aura` is the text of the code of E.N, exactly as in
  [07-examples.md](../../../docs/spec/aura-3.3/07-examples.md); `crates/aurac/tests/examples.rs` compares them. `e09.json`
  is the `aura.json` that E.9 needs, and `e09-only-*.json` are the two of its line about UI-191.
- `eNN-rejected-K.aura`, `eNN-accepted-K.aura`, `eNN-warning-K.aura` and `eNN-note-K.aura` implement the K-th line of that
  kind. A line that describes two changes with a code each has two files, `Ka` and `Kb`.

- `h-NN.aura` is the program of the entry H-NN of the register E.12, when it has a file of its own.

A variant begins with a header: the line it implements, then `-- EXPECTED: CODE`, and `-- WITH: e00.aura` when it is checked
together with the theme. What follows is the example with the one change that the line describes.

Some lines are about the example as it is, so they have no file of their own: the notes UI-615 and UI-616 of E.2, the note
UI-616 of E.3, UI-402 of E.7 and UI-906 of E.9. The test of the example asserts them.

A code whose rule is not built yet is in the list `LATER` of `examples.rs`, with its milestone. Until then the test
asserts that nothing else rejects the program. No code is ever added to that list.
