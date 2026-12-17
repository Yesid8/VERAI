Programs written to exercise the grammar of VERAI 5.1 Appendix A, each a different part of it
(declarations, types, expressions, patterns, predicates, comments in every position). With
testsuite/examples/ (Appendix E, unedited) and prelude/prelude.verai they form the corpus of stage 0
(Annex I.2): at least 100 programs, on which parse, print, parse is a fixpoint and verai-syntax
agrees with docs/spec/verai-5.1/tools/grammar_check.py (crates/verai-syntax/tests/printer.rs and
oracle_agreement.rs). No two have the same tokens once names and literals are erased.

They parse; they are not claimed to type-check or run. Some use names that no declaration
introduces, and the file of holes is E-106 outside a TCLP session. A later stage that checks them
moves each into testsuite/golden/ with its verdict, or fixes it there.

Never remove a file to silence a disagreement between the parser and the recogniser: a
disagreement is a bug in one of them or a defect of the specification.
