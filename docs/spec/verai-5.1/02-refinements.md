> VERAI 5.1 specification --- file 3 of 11. Index, reading order and cross-reference key: [README.md](README.md).

# PART IV: REFINEMENTS, LEMMAS AND SMT DISCHARGE

## 4.1 The fragment phi-0

**Definition 4.1 (refinable types).** A type is refinable if it is Int, Bool, Str or Unit; a type variable; a pair of refinable types; a datatype that is not affine and has constructors, applied to refinable arguments, all of whose constructor fields are then refinable; or a refinement of a refinable type. Function types, references, capabilities, handlers, continuations, affine types and abstract types are not refinable, nor is a type that contains one of them in this sense. A refinement type `{x: t | phi}` is well-formed only if t is refinable (E-206). `Nat` abbreviates `{n: Int | n >= 0}` (D20).

**Repeated names.** The variable that a refinement or a `forall` binds hides, inside its predicate, a variable of the same name, and the predicate then says something else than it seems to: in `def f(x: Int) : {x: Int | x > 0}` the contract does not mention the parameter. So such a binder may not have the name of a variable in scope (E-210). There is one exception: the refinement that is the whole type of a parameter or of a `let` may bind the name of the variable that it refines, as `d: {d: Int | d != 0}` does, because both names stand for the same value. The rule is about names as they are written. A name that comes from expanding an alias does not count, and neither do the names of definitions, primitives and total functions: only variables do. A variable is not in scope in its own type.

5.0 restricted subjects to base types while its own examples refined lists (RV-09). First-order datatypes are admitted because the solver's logic already contains them.

**Definition 4.2 (predicate terms and predicates).**

```
q   ::= x | lit                                   variable of refinable type; literal
      | q + q | q - q | - q
      | n * q | q * n | q / n | q % n             n an integer literal; non-zero for / and %
      | C(q, ..., q) | (q, q)                     constructor of a refinable datatype; pair
      | g(q, ..., q)                              total function with refinable signature (4.4)
      | p(q, ..., q)                              reflected primitive (Appendix P)
      | if phi then q else q

phi ::= q cmp q                                   cmp: = != on any refinable sort; < <= > >= on Int
      | q                                         a Bool-sorted term
      | true | false | phi && phi | phi || phi | ! phi | phi ==> phi
```

There are no quantifiers. Arithmetic is linear: a product of two non-literal terms is not a predicate term (E-503). Every variable of a predicate must be in scope with a refinable type; it may have any multiplicity, including 0, because occurrences in predicates are not runtime uses.

Two further term formers, the constructor tester `is_C(q)` and the field selector `sel_C_i(q)`, are internal: they appear in the equations produced by `unfold` (4.4) and in the encoding, and cannot be written in source: a definition may be called `is_Nil`, and it is another function (4.7).

## 4.2 Hypotheses

Checking happens under the hypotheses that the context provides. `Hyp(Gamma)` is the conjunction of the following, all of which are ground formulas over the variables in scope.

- **H1, declared refinements.** For every variable `x : {v: t | phi}` in Gamma: `phi[x/v]`, and recursively for the refinement of t if t is itself a refinement.
- **H2, exact results.** When a variable is bound by `let x = e` and e is one of the forms below with a refinable result type, the equation is a hypothesis for the body:

  | Bound expression | Hypothesis |
  |---|---|
  | an atom `at` | `x = at` |
  | `C(at, ..., at)` or `(at, at)` | `x = C(at, ..., at)`, `x = (at, at)` |
  | `p(at, ..., at)`, p a primitive with an exact reflection (Appendix P) | `x = p(at, ..., at)` as given in the table |
  | `g(at, ..., at)`, g total with refinable signature | `x = g(at, ..., at)` |

  In rule form this is exact synthesis: the expression synthesises `{v: t | v = q}`, with v new (rule (Exact)), and H1 does the rest.
- **H3, path conditions.** In the branches of `if at then e1 else e2`: `at = true` and `at = false`. In an arm `C(x1..xn) => e` of a match on a scrutinee of refinable type: `at = C(x1, ..., xn)`; in an arm `(x, y) => e`: `at = (x, y)`; in an arm for a literal: `at = lit`; in a wildcard arm that follows literal arms: `at != lit` for each of them. A wildcard arm after constructor arms adds nothing, which is sound and incomplete.
- **H4, lemma conclusions.** A binding `let x:m = e in ...` whose bound expression has type `{u: Unit | phi}` contributes phi, by H1, whatever the binder's name and multiplicity. This is how lemmas are used (4.5).

A hypothesis about a variable bound to the result of a computation that may diverge is sound in the sense of partial correctness: the body runs only if the computation returned, and by Preservation what it returned has its type.

## 4.3 Obligations and their discharge

Two rules generate obligations (C.5, C.6).

- **(R-Intro).** Checking an atom against `{v: t | phi}` requires `Hyp(Gamma) |= phi[at/v]`. This arises at arguments, at the right-hand side of an annotated let, at `put`, at constructor fields with refined types, and at the arguments of `unfold`.
- **(S-Refine).** `{v: t | phi1} <: {v: t | phi2}` requires `Hyp(Gamma) && phi1 |= phi2` with v fresh. This arises wherever a synthesised type meets an expected one: at the end of a function body, at the join of branches, in function subtyping.

`Hyp |= phi` is decided by asserting the hypotheses and the negation of phi and calling the solver: UNSAT discharges the obligation; SAT is E-505, with the counter-model rendered in terms of source variables; UNKNOWN, timeout and solver crash are E-502 and never acceptance.

**Theorem 4.2 (decidability; relative soundness).** Every obligation generated by the rules is a quantifier-free formula of QF_UFDTLIA, extended with uninterpreted sorts for Str and for type variables; validity in that logic is decidable; and an obligation the checker accepts is valid, assuming the pinned solver is sound on the logic. Status and argument in D.4.

## 4.4 Total functions, reflection, unfold

A definition marked `total` is checked for termination, and only total functions can appear in predicates. The conditions (E-507 when one fails):

1. **Purity.** Its row is `<>`, and its body contains no `do`, `handle`, `resume`, `new`, `get` or `put`.
2. **First order.** No parameter has a function, handler or continuation type. A function parameter could be instantiated with a pure function that diverges.
3. **Callees.** It calls only total definitions and primitives marked pure in Appendix P.
4. **Order.** A total definition *depends on* each definition that its body calls, instantiates or unfolds: `unfold g(..)` counts as much as a call of g. The dependencies between total definitions have no cycle, except that a definition may call itself (condition 5). So mutual recursion is rejected in 5.1, and so is `unfold g(..)` in the body of g.
5. **Recursion.** If it calls itself, either
   - *structural descent:* there is a parameter position i such that every recursive call passes, at position i, a variable bound by a pattern in a match on parameter i or on a variable so bound (a strict subterm); or
   - *a measure:* the definition carries `decreases q`, with q an Int-sorted predicate term over the parameters, and at every recursive call the obligation `0 <= q[args] && q[args] < q[params]` holds under the hypotheses at the call (E-508 when it is refuted).

A total function terminates on every argument tuple that satisfies its parameter types.

The order is what keeps the argument from being circular. The equation that `unfold g(..)` gives is true because g ends, so what proves that g ends may not use it. Without condition 4, a lemma could unfold a function f that never ends, take `false` from `f(n) = f(n) + 1`, and be called in the body of f to prove that its measure decreases. Only the body counts: a predicate that mentions g says nothing of its equation, because g is an uninterpreted symbol there.

**Reflection.** A total function whose parameter and result types are refinable may be applied in predicates. To the solver it is an *uninterpreted* function symbol: nothing about its body is assumed. Its declared result refinement is available at each call by H1, and the call itself is named by H2.

**Unfold.** The body of a total function reaches the solver one instance at a time. The body's translation `[[e]]` into a predicate term is defined for the total fragment:

```
[[at]]                              = at
[[let x = e1 in e2]]                = [[e2]] [ [[e1]] / x ]
[[if at then e1 else e2]]           = if at then [[e1]] else [[e2]]
[[C(at..)]], [[(at, at)]]           = C(at..), (at, at)
[[p(at..)]], [[g(at..)]]            = p(at..), g(at..)
[[match at with { C1(x..) => e1 ; ... ; Cn(x..) => en }]]
     = if is_C1(at) then [[e1]][sel_C1_j(at) / x_j] else ... else [[en]][sel_Cn_j(at) / x_j]
[[match at with { (x, y) => e }]]   = [[e]][sel_Pair_1(at) / x, sel_Pair_2(at) / y]
[[match at with { lit1 => e1 ; ... ; _ => en }]]
     = if at = lit1 then [[e1]] else ... else [[en]]
```

A total function is **reflectable** if its parameter and result types are refinable and the translation of its body is a predicate term; a non-linear product in the body, for instance, prevents this.

`unfold g(q1, ..., qn)` is an expression of type

```
{u: Unit | g(q1, ..., qn) = [[body of g]] [q1..qn / x1..xn]}
```

with row `<>`; it evaluates to the unit value. It requires g to be reflectable (E-504), and each of q1..qn to have the parameter type of g, by the same rules as an argument of a call (rule (Unfold)). The second requirement is not a formality: termination of g was established only for arguments that satisfy its parameter types, and an instance of the defining equation outside that domain can be inconsistent. And the refinement that matters may be inside the type: `W(0 - 1)` has the sort of `type W = W(Nat)` and is not a value of it, and neither is a `List Int` one of `List Nat`.

Because every equation enters as a ground instance requested by the program, obligations stay quantifier-free. The price is that the programmer, or the model, writes the unfolds. This is the deliberate trade of D5 and D19: predictable, decidable checking instead of solver heuristics for recursive definitions.

## 4.5 Lemmas

A **lemma** is a total function whose result type is `{u: Unit | phi}`. Its body proves phi the way any body meets its result type: the final unit value is checked against the refinement under the hypotheses accumulated on the way.

- **Case analysis** is `match` and `if`; each branch gets its path condition (H3).
- **Induction** is a recursive call of the lemma on a structurally smaller argument, or one with a smaller measure. The call's conclusion becomes a hypothesis (H4). The termination check of 4.4 is what makes the induction well-founded.
- **Definitions** enter through `unfold`.
- **Other lemmas** are called like any function.

A lemma is used by calling it: `lemma(a, b); e` or, to say that only its conclusion matters, `let _:0 = lemma(a, b) in e`. A lemma call is a call to a total function with row `<>`, so it may be bound at multiplicity 0 (rule (Let)) and an implementation may then leave it out. Example E.6 proves that the length of an append is the sum of the lengths; example E.7 uses unfolding to establish sortedness of a two-element list.

This replaces the Curry-Howard kernel that 5.0 named and never specified (RV-08). There is no Proof type, no proof-term syntax and no separate checker: a lemma is checked by the rules that check every other function.

## 4.6 Bounded quantifiers

`forall i in [n1, n2). phi` is surface sugar admitted only when n1 and n2 are integer literals. The elaborator expands it to the conjunction of the instances, and rejects bounds that are not literals, or that span more than the configured limit (256 instances by default), with E-506 and a fix-it suggesting a total recursive predicate and a lemma.

## 4.7 Encoding, solver discipline, trust

The encoder emits SMT-LIB 2.6 with logic QF_UFDTLIA, one `check-sat` per obligation.

| Source | Encoding |
|---|---|
| Int, Bool | Int, Bool |
| Unit | a datatype with one nullary constructor |
| Str | an uninterpreted sort; each string literal occurring in the obligation is a constant, and the constants are asserted pairwise distinct |
| a type variable | an uninterpreted sort, one per variable |
| pair, refinable datatype | `declare-datatypes`, one monomorphic instance per type occurring in the obligation |
| variable in scope | a constant of its sort |
| total function, reflected primitive without exact arithmetic meaning | an uninterpreted function |
| `+ - *` by a literal, `/` and `%` by a non-zero literal | `+ - * div mod` (SMT-LIB integer division and modulus) |
| `is_C`, `sel_C_i` | the datatype's tester and selector |

Each thing in the table that has a symbol has one of its own. A variable, a constructor, a definition, a primitive, the function that stands for an operator (P.3) and a tester or selector never share a symbol, even when the program gives two of them the same name: a program may define `mul`, `strConcat` or `is_Nil`, and what it says of them says nothing of `*`, of `++` or of the tester of `Nil`. Two instances of a polymorphic definition are two functions.

Assertions are named (`vc_<file>_<line>_<n>`) so that an unsat core maps back to source spans. The solver is cvc5; its version and binary hash are pinned in `verai.lock`, so a reproducible build reproduces verification verdicts. Each obligation has a time limit and a memory limit (configuration; defaults in H.6) and results are cached by obligation hash. Proof certificates are requested and stored under `target/vc/` when the solver produces them. Checking them with an independent checker is a task of the mechanisation track; until that exists the solver is in the trusted computing base, and the documentation says so in those words.
