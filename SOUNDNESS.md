# SOUNDNESS.md -- every soundness defect found in VERAI

A soundness defect is a program that the rules, or the tools that implement them, accept and that breaks a
claim of VERAI 5.1, section 1.3, or a theorem that a claim rests on. This file lists all of them, those of
earlier versions included, so that a reader can judge what an "accepted" verdict is worth (section 1.7).

- **Append-only.** An entry is never deleted. Only its state and its regressions change.
- **Every defect has a regression:** a test that fails if the defect comes back. It is a row of H.8, or
  `path::name` for a test function of this repository. `veraic doc-check` checks that it exists; whether
  it is already green is in STATUS.md.
- **State** is `open`, or `fixed` with the decision that fixed it.
- An open defect is repaired before any feature work continues (I.4).

The list starts with the review of VERAI 5.0 (docs/reviews/Revision_VERAI_5_0.md). S-01 to S-07 were found
by reading, before any checker existed. What the audit of VERAI 4.1 found is described only by its
regressions, F-01 to F-10 of H.8.

## S-01 (2026-11-24) — A continuation resumed twice copies a resource opened inside the handled code
- Claim: V5
- Defect: 5.0 looked only at the free variables of the handled expression, but a multishot continuation
  also holds what was bound inside it. Example E.4 was accepted and closed its file twice. The audit of
  VERAI 4.1 had already found the problem, and the repair made in 5.0 did not close it.
- State: fixed in the specification (D14)
- Regression: F-01, RV-01

## S-02 (2026-11-24) — The clause of a handler uses a captured resource once per operation
- Claim: V5
- Defect: a clause was typed once and runs once for each operation performed, so a handler of `tick` that
  closed a file from outside closed it at every `tick`. A resource could also escape in a closure or a
  continuation that a clause returned.
- State: fixed in the specification (D15)
- Regression: RV-02

## S-03 (2026-11-24) — A resource could be bound as an ordinary value
- Claim: V5
- Defect: using a value once was a property that the programmer wrote on a variable, not one of its type.
  Without an annotation, two uses of a file handle were inferred as "used many times" and accepted.
- State: fixed in the specification (D13)
- Regression: RV-03

## S-04 (2026-11-24) — A handler passed through a variable lost its effects
- Claim: V2
- Defect: the type of a handler did not record the effects of its clauses, so a function could perform
  effects that its row did not list.
- State: fixed in the specification (D15)
- Regression: RV-12

## S-05 (2026-11-24) — Two holes could use the same resource
- Claim: V4
- Defect: two sibling holes were both offered the same once-only variable. Each filling checked, and the
  program that resulted used the variable twice.
- State: fixed in the specification (D21)
- Regression: RV-13

## S-06 (2026-11-24) — References could be read as covariant
- Claim: V1
- Defect: the subtyping rule for `Ref` was ambiguous. Read as covariant, it let a program write through a
  reference a value that breaks the refinement its other users rely on.
- State: fixed in the specification (Appendix C.6)
- Regression: RV-17

## S-07 (2026-11-24) — Erasing a binding could change whether a program ends
- Claim: Theorem 3.5
- Defect: a binding of multiplicity 0 had to be pure but not total, so the erased program could end where
  the original one did not.
- State: fixed in the specification (D13)
- Regression: RV-19

## S-08 (2026-12-21) — A compiled `match` handed over a value it had already consumed
- Claim: V1
- Defect: in a `match` on an affine datatype, comparing with an earlier arm consumed the value that the
  variable of a later arm stood for. A correct program stopped with E-902. Found while building the
  machine of stage 1; it was in the elaborator from #44 to #45.
- State: fixed in the specification and in the code (D-018, point 9; A.7, step 5)
- Regression: crates/verai-eval/tests/patterns.rs::compiled_patterns_choose_the_arm_and_the_parts_that_the_source_says

## S-09 (2026-12-22) — A binding of multiplicity 0 spent a resource that nobody counted
- Claim: V5, Theorem 3.5
- Defect: rule (Let) counts as zero what the bound computation of a `let` of multiplicity 0 uses, and the
  machine evaluates it. With `eat`, a total function that matches on its once-only argument,
  `let _:0 = eat(t) in eat(t)` used `t` once by the rule, and consumed it twice: E-902. The erased program
  did not trap, so erasure changed the behaviour. Found by the owner while rule (Let) was reviewed for
  issue #54, before the count of uses was written.
- State: fixed in the specification by D-023 and in the code by D-024, which brings the count of uses
- Regression: crates/verai-eval/tests/soundness.rs::s09_an_erased_let_spends_no_resource

## S-10 (2026-12-22) — A parameter of a definition could be declared above the ceiling of its type
- Claim: V5
- Defect: section 2.2 says that no binder has a multiplicity above the ceiling of its type, but Appendix C,
  which prevails, asked for it in (Let) and (Abs), and neither in (Def) nor for primitives. By its letter,
  `def f(h:w FileH) : Unit ! <IO> = closeFile(h); closeFile(h)` was accepted and closed the file twice. Found
  while the count of uses was compared with the rules, for issue #54. No checker accepted it.
- State: fixed in the specification (C.1) and in the code by D-024, point 5
- Regression: crates/verai-types/tests/checker.rs::s10_a_parameter_has_at_most_the_ceiling_of_its_type

## S-11 (2026-12-22) — A name bound again was taken for a total definition
- Claim: Theorem 3.5
- Defect: the checker remembers which variables a `let` binds to an instance of a total definition, and did not
  forget them at the end of their scope. In a core program with another variable of the same name, bound to a
  definition that is not total, a call of it could be bound at multiplicity 0, without E-309. An erased program
  could then end where the original does not. The elaborator gives each variable a name of its own, so no
  program in the surface language was concerned, and E-902 could not follow. Found by the audit AT-1, round 1.
- State: fixed in the code by D-025. The rule was right
- Regression: crates/verai-types/tests/checker.rs::s11_a_name_bound_again_is_not_total
