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

## S-12 (2026-12-22) — An effect could be declared with the name of a primitive label
- Claim: V1, V2
- Defect: Appendix C did not reserve `IO` and `ST`. By its letter, a program could declare `effect IO` and
  handle it. (Handle) takes the label away, so a definition that prints had the row `<>` and could be called
  as a pure one. The checker and the elaborator already refused the name in a program (E-203). Found by the
  audit AT-1, round 1.
- State: fixed in the specification (C.1, 2.7) by D-025
- Regression: crates/verai-types/tests/regressions.rs::s12_a_primitive_label_is_not_the_name_of_an_effect

## S-13 (2026-12-22) — The rules did not say what holds for a polymorphic primitive nor for an abstract type
- Claim: V1, V5
- Defect: (Prim) had no type or row arguments, so nothing asked of those of a polymorphic primitive what
  (Inst) asks: a primitive of a host could take a file at a parameter that it may use many times. And nothing
  said that an abstract type has no `=`, that it is not refined, or that a `match` on it needs a wildcard: by
  the letter, a `match` without arms covered a type that has values, and the run stopped with no rule to
  apply. The code asked for all of it already. Found by the audit AT-1, round 1.
- State: fixed in the specification (C.3, 4.1, P.2, B.1) by D-025
- Regression: crates/verai-types/tests/regressions.rs::s13_an_abstract_type_has_neither_equality_nor_refinements, crates/verai-types/tests/checker.rs::s13_a_match_on_an_abstract_type_needs_a_wildcard

## S-14 (2026-12-22) — An instance could have a type that is not well-formed
- Claim: V3
- Defect: (Inst) checked each argument and not the type that comes out. With `a := (Int) -> Int`,
  `{y: a | true}` refines a function, and `{n: Int | n = length(xs)}` speaks of a list of functions, which the
  solver has no sort for. Theorem 4.2 is about refinable types only. In mode NoRefinements nothing could go
  wrong with it; from stage 3 on, the obligations would have had no meaning. Found by the audit AT-1, round 1,
  and by an external review.
- State: fixed in the specification (C.1, C.3) and in the code by D-025
- Regression: crates/verai-types/tests/regressions.rs::s14_the_type_of_an_instance_is_well_formed

## S-15 (2026-12-22) — What an erased `let` needed was not erased with it
- Claim: Theorem 3.5
- Defect: the elaborator names the operands of the computation that a `let` of multiplicity 0 binds, and put
  their bindings before it with the multiplicity of their type. So `let _:0 = lem((print("x", c); 1)) in e` was
  accepted and printed, and the erasure of the program that the reader sees does not. Found by the audit
  AT-1, round 1, and by an external review.
- State: fixed in the specification (A.7, step 3; C.3) and in the code by D-025
- Regression: crates/verai-types/tests/regressions.rs::s15_an_erased_let_takes_only_what_ends_and_performs_nothing

## S-16 (2026-12-22) — A handler hid what a primitive of a host does
- Claim: V2
- Defect: a primitive that a host declares performs the effects of its row by itself, without a `do`. Nothing
  forbade a handler for one of them, and (Handle) takes the label away: `handle sigWrite(s, 42) with handler
  SigWrite {..}` had the row `<>`, changed the state all the same, and the clause never ran. It is S-12 for the
  other labels, and AURA declares such primitives. `veraic`, whose host is empty, was not concerned. Found by
  the audit AT-1, round 2.
- State: fixed in the specification (C.1, 2.7, H.5) and in the code by D-025, point 27
- Regression: crates/verai-types/tests/regressions.rs::s16_an_effect_that_a_primitive_performs_has_no_handler

## S-17 (2026-12-22) — What proves that a function ends could use its equation
- Claim: V3, Theorem 4.2
- Defect: 4.4 forbade mutual recursion between total functions and did not count `unfold` as a use. So a lemma
  could unfold f, which does not end, take `false` from `f(n) = f(n) + 1`, and be called in the body of f to
  prove that its measure decreases. Every rule accepted it, and with `false` proved every obligation holds,
  so a program with `1 / 0` was accepted. Found by an external review.
- State: open in the specification and in the code: the repair of 4.4 and D.4 is approved, and is the next pull request
  after this entry. The code that checks totality is of stage 3; until then no program is accepted for its
  refinements
- Regression: crates/verai-eval/tests/soundness.rs::s17_what_proves_that_a_function_ends_may_not_unfold_it

## S-18 (2026-12-22) — `unfold` took arguments outside the type of the parameter
- Claim: V3, Theorem 4.2
- Defect: (Unfold) asked for an argument of the same sort as the parameter, and for the refinement at the top of
  its type. With `type W = W(Nat)`, `unfold g(W(0 - 1))` had nothing to prove, and nor had a `List Int` for a
  parameter `List Nat`. A function that ends on the values of its parameter type need not end there, and its
  equation can be `x = 1 + x`, which proves `false`. Found by an external review.
- State: open in the specification and in the code, as S-17: the repair of 4.4, C.3 and D.4 is in the same pull request
- Regression: crates/verai-eval/tests/soundness.rs::s18_unfold_takes_only_arguments_of_the_parameter_types

## S-19 (2026-12-22) — A host that did all that was asked of it could break an accepted program
- Claim: V1, V2, V5
- Defect: H.5 had conditions for the primitives of a host, and three gaps. Its handlers were asked only to
  resume at most once: one could answer `()` where the operation gives an `Int`, or give one token twice. The
  discipline of tags was asked for abstract types, and not for what a datatype holds nor for a `Cont[1]`: a
  host could put a new tag on a box and give the ticket inside it again. And nothing said that a function
  that a host keeps runs later without the handlers that were around it. Programs that were accepted got stuck,
  reached E-902, or saw an effect that no row lists. `veraic`, whose host is empty, was not concerned. Found
  by the audit AT-1, round 3.
- State: fixed in the specification (H.5, 1.7, B.6), and in the code for what the interpreter can check at a constant
  cost, by D-025, points 29 to 31
- Regression: crates/verai-eval/tests/host.rs::s19_a_native_handler_follows_the_general_rule, crates/verai-eval/tests/host.rs::s19_each_tag_that_a_host_gives_is_given_once, crates/verai-eval/tests/host.rs::s19_a_run_that_a_host_starts_has_a_row_in_p, crates/verai-eval/tests/host.rs::s19_a_parked_run_goes_on_in_its_own_machine, crates/verai-eval/tests/host.rs::s19_a_pure_primitive_ends_and_the_store_holds_no_ticket

## S-20 (2026-12-22) — Parameters without a name were taken for one another
- Claim: V1, V3
- Defect: where a function value is checked against a function type, the checker puts the names of its parameters
  in the place of those of the type. Two parameters written `_` became one, so `Ref {v: Int | v > y}` and
  `Ref {v: Int | v > z}` were the same type; and the name of the type stayed where a parameter had none, and was
  taken for another variable. A variable of type `{v: Int | v > 100}` held 6. The rule was right, and the
  second checker rejected both. No program in the surface language is concerned: its grammar asks for a name
  for each parameter of a function value. Found by the audit AT-1, round 3.
- State: fixed in the code by D-025, point 32; C.1 now says it too
- Regression: crates/verai-types/tests/checker.rs::s20_parameters_without_a_name_are_not_mixed_up

## S-21 (2026-12-22) — The rules let a binder hide a variable that a type mentions
- Claim: V1, V3
- Defect: no rule said that a binder has a name that is not in scope yet. By the letter,
  `def f(x: Int) : {v: Int | v = x} = let x = x + 1 in x` checks the inner `x` against a goal that means the outer
  one, and `f(1)` gives 2. The elaborator renames, and the checker refused such a core term (E-203). Found by
  the audit AT-1, round 3.
- State: fixed in the specification (C.1, F.5) by D-025, point 33. The code was right, but for a predicate that
  mentions `_`, which is now E-501
- Regression: crates/verai-types/tests/checker.rs::s21_a_binder_does_not_hide_a_variable

## S-22 (2026-12-22) — An alias captured what its arguments mention
- Claim: V1, V3
- Defect: with `alias P a = (n: Int) -> a ! <ST>`, the type `P (Ref {v: Int | v = n})` in the scope of a variable `n` was
  read with the `n` of the alias. So `def pick(n: Int) : P (Ref {v: Int | v = n}) = make`, where `make(z)` gives a
  reference to z, was accepted, and `pick(5)(7)` gave a reference to 7. With another name in the alias it was
  E-401. The checker checked a contract that is not the one written. Found by three of the auditors of AT-1, round 4.
- State: fixed in the code by D-025, point 35; A.3 now says it too
- Regression: crates/verai-types/tests/regressions.rs::s22_an_alias_does_not_capture_what_its_arguments_mention

## S-23 (2026-12-22) — The rules let a parameter of a function type take the place of a variable
- Claim: V3
- Defect: S-21 was repaired for what a term binds, and not for what a rule takes from a type. (S-Fun) puts the
  parameters of the two function types in the context, and nothing said that they are new there. By the letter, with
  `x = 5` known of a variable `x`, a function `(x: Int) -> {v: Int | v = x}` was one that always gives 5, and a program
  that divides by zero had all its obligations proved. The same could be read of two binders `_`. Found by
  three of the auditors of AT-1, round 4.
- State: fixed in the specification (C.1, C.6) by D-025, point 36. The code was right
- Regression: crates/verai-types/tests/regressions.rs::s23_a_parameter_of_a_function_type_is_not_the_variable_of_that_name

## S-24 (2026-12-22) — (Con) could give a type that is not well-formed
- Claim: V3
- Defect: S-14 was repaired for (Inst) and (Prim), and (Con) has the same gap: with `type Box a = Box({y: a | true})`, `Box(r)`
  for a reference r had by the letter the type `Box (Ref Int)`, whose field has a refinement that the solver has no
  sort for. Found by the audit AT-1, round 4.
- State: fixed in the specification (C.3) by D-025, point 37. The code was right
- Regression: crates/verai-types/tests/regressions.rs::s24_a_constructor_does_not_give_a_type_that_is_not_well_formed

## S-25 (2026-12-22) — The general rule for hosts let a consumed tag, and more, go to a program
- Claim: V1, V2, V5
- Defect: D.6 spoke of live tags only, so a host could give back a box after it consumed the ticket inside, and the
  program reached E-902. The interface let a host put the store of another machine in the place of this one,
  which H.5 said it could not. Two file handles could have one number. And a host could answer E-902, or a code that
  is not a trap, for an accepted program. `veraic`, whose host is empty, was not concerned. Found by the audit
  AT-1, round 4, and by an external review.
- State: fixed in the specification (D.6, H.5, B.6), and in the code for what the interpreter can check at a constant
  cost, by D-025, point 38
- Regression: crates/verai-eval/tests/host.rs::s25_a_store_is_that_of_its_machine, crates/verai-eval/tests/host.rs::s25_a_host_gives_calls_traps_and_functions_that_exist

## S-26 (2026-12-22) — A variable of a core program could have a name that the checker makes
- Claim: V1, V3
- Defect: to compare two types, the checker calls their parameters `parameter 1`, `$`, and, since S-20, `_ 1`. It took a
  variable of the program with one of these names for a parameter: a variable of type
  `{v: Int | v > parameter 1}`, which was 100, held 6. No name of the source has a space or is `$`, and the elaborator makes
  none of them, so only a core term built by hand is concerned. Found by an external review, in its audit of the
  core checker, and by the audit AT-1, round 4.
- State: fixed in the code by D-025, point 39; C.1 now says it too
- Regression: crates/verai-types/tests/checker.rs::s26_the_names_that_the_checker_makes_are_its_own

## S-27 (2026-12-22) — Two different programs had the same digest
- Claim: V1 (F-09)
- Defect: the digest that ties the program that runs to the one that was checked was that of the printed form, where a
  variable and a definition of the same name look alike, and so do an abstract type and a datatype without
  constructors. The machine took a program that is rejected for the one that was accepted, and got stuck. `veraic`
  checks and runs one program, so only an embedding that changes it in between is concerned. Found by the
  same review.
- State: fixed in the code by D-025, point 40: the digest is that of the program itself
- Regression: crates/verai-types/tests/checker.rs::s27_a_digest_tells_a_variable_from_a_definition

## S-28 (2026-12-22) — A definition could be a symbol of the logic
- Claim: V3
- Defect: P.3 says that `x * y` is the function `mul` of the solver, and a total definition is the function of its name. So a
  program that defines `total def mul(a: Int, b: Int) : Int = a + b` proved by `unfold` that a product is a sum. The same held of
  `div`, `mod`, `strConcat`, and of the testers and selectors of datatypes: `is_Nil` is a name that a program can write.
  Found by the audit AT-1, round 5, reading the rules.
- State: fixed in the specification (4.7, 4.1, P.3) by D-025, point 42. The code that talks to the solver is of stage 3
- Regression: crates/verai-eval/tests/soundness.rs::s28_a_definition_is_not_a_symbol_of_the_logic

## S-29 (2026-12-22) — (Exact) could bind a variable of its own equation
- Claim: V3
- Defect: (Exact) gives `e` the type `{v: t | v = q}`, and nothing said that v does not occur in q. With a variable `v` in scope,
  `v + 1` had by the letter the type `{v: Int | v = v + 1}`, which is false, so it proved everything. S-21 and S-23 were
  repaired for the names that a term binds and for those that a rule takes from a type, and not for those that a
  rule makes. (Unfold) had the same gap, which could only reject a correct program. Found by the audit AT-1, round 5,
  reading the rules.
- State: fixed in the specification (C.1, C.3, C.4) by D-025, point 43, for every rule. The code of (Exact) is of stage 3
- Regression: crates/verai-eval/tests/soundness.rs::s29_the_name_in_an_exact_result_is_new

## S-30 (2026-12-22) — (Weaken) could drop a hypothesis
- Claim: V3
- Defect: C.1 compared two contexts by their variables, types and multiplicities, and did not mention the hypotheses. By the
  letter a program checked under the hypothesis `false` was accepted without it. The sum of two contexts had the
  same silence. Found by the audit AT-1, round 5, reading the rules.
- State: fixed in the specification (C.1) by D-025, point 44. The code of hypotheses is of stage 3
- Regression: crates/verai-eval/tests/soundness.rs::s30_a_context_keeps_its_hypotheses

## S-31 (2026-12-22) — An accepted program, or a correct host, could make the interpreter crash
- Claim: V1
- Defect: the digest of S-27 walked through a chain of `let`s by recursion, so a program of 600,000 of them, a few
  megabytes of source, was accepted and overflowed the stack before its first step. The two others need a host: the check of what a host writes in the store walked through the pairs of the value, which a program makes as deep as
  it likes and which share their parts, so it did not end, or overflowed the stack. And a value that a host kept in a
  variable of its thread was let go after the queue that frees values was gone, and the process stopped. Found by the audit AT-1, round 5.
- State: fixed in the code by D-025, point 45
- Regression: crates/verai-core/src/term.rs::a_very_deep_term_has_a_digest, crates/verai-eval/tests/host.rs::s31_a_host_writes_pairs_of_any_size, crates/verai-eval/tests/host.rs::s31_a_host_keeps_a_value_to_the_end_of_its_thread

## S-32 (2026-12-22) — An alias still captured what its arguments mention
- Claim: V1, V3
- Defect: the repair of S-22 gave the binder of an alias a new name, and the names that types bind were not counted
  when it was made. So `(n: Int) -> P (Ref {v: Int | v = n})`, with the alias of S-22, was read as before, and `give()(5)(7)`
  was a reference to 7 with the type of one to 5. A.3 was right. Found by the audit AT-1, round 5.
- State: fixed in the code by D-025, point 46
- Regression: crates/verai-types/tests/regressions.rs::s32_the_verdict_does_not_depend_on_the_names_inside_an_alias

## S-33 (2026-12-22) — A parameter called `$` was taken for one without a name
- Claim: V1, V3
- Defect: S-26 was repaired for the variables of a program, and not for the names that a type binds, which are never in
  the context. Where two types were compared, a parameter without a name was called `$`, so in a core term built by hand
  one with that name was confused with it: a variable of type `{v: Int | v > 100}` held 6. No name of the source
  is `$`. Found by the audit AT-1, round 5.
- State: fixed in the code by D-025, point 47: such a parameter has no name there either
- Regression: crates/verai-types/tests/checker.rs::s33_a_parameter_without_a_name_is_no_name_at_all, crates/verai-core/src/subst.rs::types_are_the_same_when_their_names_mean_the_same

## S-34 (2026-12-23) — A long tuple from a host could make the interpreter crash
- Claim: V1
- Defect: the check of a value that a host gives called itself once for each part of a tuple, on the stack of the
  thread of the host. With a type of 14,000 parts, which the checker accepts, a correct answer overflowed it. S-31 was
  repaired for what a host writes in the store, and not for what it gives. `veraic`, whose host is empty, was not
  concerned. Found by the audit AT-1, round 6.
  The repair of S-31 also left a way to put a once-only value in the store: a host could change a component of a pair after it was made.
- State: fixed in the code by D-025, point 49
- Regression: crates/verai-eval/tests/host.rs::s34_a_host_gives_a_tuple_of_any_length
