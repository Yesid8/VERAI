> VERAI 5.1 specification --- file 7 of 11. Index, reading order and cross-reference key: [README.md](README.md).

# APPENDIX C: TYPING RULES (NORMATIVE, COMPLETE)

Every typing rule of the calculus is in this appendix; Parts II, IV and V explain them and display none. A rule is written with its premises above a line and its conclusion below. `=>` synthesises, `<=` checks. The store typing Sigma is threaded unchanged and shown only where it is read. Diagnostic codes in brackets name the error reported when a premise fails.

## C.1 Contexts and well-formedness

A context Gamma is a finite map from variables to (multiplicity, type), together with a list of hypotheses `[phi]` (4.2). `Gamma1 + Gamma2` adds multiplicities pointwise and requires equal types and the same hypotheses, which the sum has too; `m * Gamma` scales the multiplicities and keeps the hypotheses. `Gamma <= Gamma'` means the same variables, types and hypotheses, with pointwise smaller or equal multiplicities: so (Weaken) neither drops a hypothesis nor adds one. The top-level environment G assigns a scheme to every definition and is available everywhere at multiplicity w.

A type is **well-formed** in Gamma when: every name in it is declared and applied to the right number of arguments [E-202, E-204]; every type argument and the content type of every `Ref` has ceiling w [E-308]; every parameter `x:m t` of a function type has m fits t [E-306]; every refinement `{x: t | phi}` has a refinable t [E-206] and a predicate phi that is well-sorted over x and the variables of Gamma of refinable type [E-501], within phi-0 [E-503]; every row variable is in scope with its kind; no `Hnd(E, ..)` is about a native effect E [E-405]. In an application `D s1..sk`, an argument is also refinable [E-206] if it takes the place of a type parameter that a field of D has in a type that is refined, has in the type of a variable that a predicate mentions, or gives to a datatype application that asks this of it: with `type Box a = Box({y: a | true})`, `Box (Ref Int)` is not well-formed.

A declaration is well-formed when its types are, and: every parameter `x:m t` of a definition or of a primitive has m fits t [E-306]; a datatype with a field of ceiling 1 is declared `affine` [E-308]; the operation types of an effect are closed and monomorphic; the parameters of a datatype or an alias, and the type and row parameters of a definition or a primitive, are distinct [E-203]; no effect, not even one of a host, is named `IO` or `ST`, which are the primitive labels (2.7) [E-203].

A name means one thing. What a term binds has a name that is not in Gamma, and the parameters of one function type, primitive or definition, the variables of one pattern, and the two variables of one clause of a handler have distinct names [E-203]. Otherwise a type that mentions a name could be compared with one that means another variable: with an inner `x` that hides an outer one, the goal `{v: Int | v = x}` would speak of the wrong one. The elaborator gives each binder of a definition a name of its own, so the source may repeat names. This is asked of the program that is checked. In the proofs, terms and types are taken up to a change of the names that they bind, so a step that puts a term under a binder keeps it. A type may bind a name that is in Gamma. Two types that differ only in the names that they bind are the same type, and a substitution renames a binder that would capture a variable of what it puts in. And a name that a rule takes from a type and puts in Gamma, as (S-Fun) does with parameters, is a new one there, so that no hypothesis about another variable is one about it. The same holds of a name that a rule makes for a binder, as (Exact), (Unfold) and (S-Refine) do: it is none of the names that occur in what the rule puts under it, nor one in Gamma. In general, a rule that writes a name which comes neither from the term nor from the context writes a new one. `_` is not a name: it may be bound many times, and nothing refers to it, not even a predicate [E-501]. What is bound as `_`, or without a name, is a variable of its own all the same, in a `let` or a pattern as well as in a function: each one stands for a new name, different from every other, so a hypothesis about one says nothing of the others. A checker makes such names for itself, and it refuses a variable of the program that has one of them [E-203]; no name that can be written in the source is one.

`ceil` is Definition 2.2. `m fits t` means: m <= ceil(t), and if m = 0 then ceil(t) = w (2.2). `ms(eps)` is defined in B.5.

An effect is **native** when its label is written in the row of a primitive of a host: the row of the primitive itself, and not one in the type of a parameter or of the result, which says what a function may perform when something calls it. A primitive performs a native effect by itself, without a `do`, so a handler for it would take the label out of the row and intercept nothing. As (Handler) checks against a type `Hnd(E, ..)`, and that type is not well-formed, no program has a handler for a native effect, and neither the declarations of the host nor those of a program name the type of one. An operation of a native effect can still be performed with `do`, when the host handles that effect (H.5).

## C.2 Structural rules, atoms, values

```
(Weaken)    Gamma |- e => t ! eps        Gamma <= Gamma'
            --------------------------------------------------
            Gamma' |- e => t ! eps                                    likewise for <=

(Var)       m >= 1                                                    [E-302 if m = 0]
            --------------------------------------------------
            0Gamma, x:m t |- x => t ! <>

(Lit)       lit is a literal of base type B
            --------------------------------------------------
            0Gamma |- lit => B ! <>

(Global)    G(g) = t                      (a scheme with no parameters)
            --------------------------------------------------
            0Gamma |- g => t ! <>

(Inst)      G(g) = forall a1..aj, r1..rk. t
            each s_i well-formed with ceil(s_i) = w                   [E-308]
            each eps_i of a kind permitted for r_i                     [E-407]
            t[s/a, eps/r] is well-formed (C.1)                         [E-206, E-501]
            --------------------------------------------------
            0Gamma |- g[s1..sj ; eps1..epsk] => t[s/a, eps/r] ! <>

(Loc)       Sigma(loc) = t
            --------------------------------------------------
            0Gamma | Sigma |- loc => Ref t ! <>

(Abs)       Gamma, x1:m1 t1, ..., xn:mn tn |- e => s ! eps
            each t_i well-formed in Gamma, x1..x(i-1)                  m_i fits t_i       [E-306]
            --------------------------------------------------
            w * Gamma |- fn(x1:m1 t1, ..., xn:mn tn) => e  =>  (x1:m1 t1, ..., xn:mn tn) -> s ! eps  ! <>

            Gamma, x1:m1 t1, ..., xn:mn tn |- e <= s ! eps               where a function type with the result s
            each t_i well-formed, m_i fits t_i, as above                 and the row eps is expected
            --------------------------------------------------
            w * Gamma |- fn(x1:m1 t1, ..., xn:mn tn) => e  <=  (x1:m1 t1, ..., xn:mn tn) -> s ! eps  ! <>

(Con)       C : (t1, ..., tn) -> D a1..ak   declared;   each s_j well-formed, ceil(s_j) = w
            D s1..sk is well-formed (C.1)                                                       [E-206]
            Gamma_i |- at_i <= t_i[s/a] ! <>                           for i = 1..n
            --------------------------------------------------
            Gamma_1 + ... + Gamma_n |- C(at_1, ..., at_n) => D s1..sk ! <>

(Pair)      Gamma1 |- at1 => t1 ! <>        Gamma2 |- at2 => t2 ! <>
            --------------------------------------------------
            Gamma1 + Gamma2 |- (at1, at2) => (t1, t2) ! <>

(Handler)   E is declared with discipline kappa and operations op_j : ta_j -> tb_j,  j = 1..n
            the clauses are exactly one return clause and one clause per operation     [E-405]
            Gamma, x : ceil(t) t |- e_r <= t' ! eps
            Gamma, x_j : ceil(ta_j) ta_j,  k_j : kappa Cont[kappa](tb_j, t', eps) |- e_j <= t' ! eps      for each j
            --------------------------------------------------
            w * Gamma |- handler E { return(x) => e_r ; op_j(x_j, k_j) => e_j ... }  <=  Hnd(E, t, t', eps) ! <>
```

In (Abs) and (Handler) the conclusion context is scaled by w: a variable the body uses must be available without restriction, so a binder of multiplicity 1 cannot be captured. The checker reports this case as E-307 rather than as a plain usage error. (Handler) is a checking rule. The elaborator supplies the expected type: t from the handled expression; t' from the type expected of the `handle` expression or, in synthesis position, from the return clause; and eps as the least row that contains what the clauses perform and what the handled expression performs besides E. A handler value in any other position needs a type annotation [E-205].

No rule synthesises a type for a `let`, an `if`, a `match` or a constructor of a datatype with parameters. So where nothing gives the type, one of them needs an annotation [E-205]: bound by a `let` without a type, or as the body of a function value in synthesis position, the first form of (Abs). The elaborator writes these types (A.7, step 7).

## C.3 Computations

```
(App)       Gamma0 |- at => (x1:m1 t1, ..., xn:mn tn) -> s ! eps        [E-402]
            Gamma_i |- at_i <= t_i[at_1..at_(i-1) / x_1..x_(i-1)] ! <>   for i = 1..n
            --------------------------------------------------
            Gamma0 + m1 * Gamma_1 + ... + mn * Gamma_n |- at(at_1, ..., at_n) => s[at/x] ! eps

(Prim)      p has the type forall a1..aj, r1..rk. (x1:m1 t1, ..., xn:mn tn) -> s ! eps in Appendix P or in the
            prelude extension of a host (H.5)
            the arguments s1..sj ; eps1..epsk satisfy the premises of (Inst)           [E-308, E-407, E-206, E-501]
            premises and conclusion as (App), with p at the type of (Inst) in place of at

(Let)       Gamma1 |- e1 => t1 ! eps1            eps1 <= eps
            Gamma2, x:m t1 |- e2 <= t2 ! eps
            m fits t1                                                    [E-306]
            m = 0  implies  e1 is erasable, eps1 = <>,
                            and no free variable of e1 has a type of ceiling 1              [E-309]
            m0 = 0 if m = 0, else m0 = 1                                 (e1 is evaluated once)
            c = w if ms(eps1), else c = 1                                (the multishot gate)
            --------------------------------------------------
            m0 * Gamma1 + c * Gamma2 |- let x:m = e1 in e2 <= t2 ! eps

(If)        Gamma1 |- at <= Bool ! <>
            Gamma2, [at = true] |- e1 <= t ! eps        Gamma2, [at = false] |- e2 <= t ! eps
            --------------------------------------------------
            Gamma1 + Gamma2 |- if at then e1 else e2 <= t ! eps

(Match)     Gamma1 |- at => D s1..sk ! <>
            the arms are exhaustive for D                                [E-207]
            for each arm C_i(x_1, ..., x_n) => e_i, with C_i : (u_1, ..., u_n) -> D a1..ak:
                Gamma2, x_1 : ceil(u_1') u_1', ..., x_n : ceil(u_n') u_n', H_i |- e_i <= t ! eps      where u_j' = u_j[s/a]
            --------------------------------------------------
            Gamma1 + Gamma2 |- match at with { C_i(x..) => e_i ... } <= t ! eps

(MatchPair) Gamma1 |- at => (t1, t2) ! <>
            Gamma2, x : ceil(t1) t1, y : ceil(t2) t2, H |- e <= t ! eps
            --------------------------------------------------
            Gamma1 + Gamma2 |- match at with { (x, y) => e } <= t ! eps

(MatchLit)  Gamma1 |- at => B ! <>           the arms are literals of B followed by a wildcard arm     [E-207]
            Gamma2, H_i |- e_i <= t ! eps    for each arm
            --------------------------------------------------
            Gamma1 + Gamma2 |- match at with { lit_i => e_i ... ; _ => e_n } <= t ! eps
```

In (Let) with m = 0, a computation is **erasable** if its evaluation is known to end and to have no effect. That is so for:

- a value, which here means an atom, an instantiation `g[s.. ; eps..]`, a function value, a handler value, a pair, or a constructor application;
- an application of an operator, or of a primitive whose row, after (Inst), is `<>`, and `unfold`;
- a call of a total definition: `g(..)`, or `x(..)` where x is bound by a `let` directly to an instantiation `g[s.. ; eps..]`, with g marked `total`. The second form is what a call of a polymorphic definition is in the core. A call of any other variable is E-309, even if the function that it holds is total;
- an `if`, a `match` or a `let` whose parts are all erasable. What such a `let` binds has the multiplicity that its own type allows.

The row that must be `<>` is that of the whole computation, eps1.

In the match rules H is the path hypothesis of 4.2 (H3): `[at = C_i(x..)]`, `[at = (x, y)]`, `[at = lit_i]`, or the disequalities for a wildcard after literals; it is present only when the scrutinee type is refinable. A wildcard arm in (Match) stands for the constructors not listed and binds nothing. The constructors of an abstract type are not known, so its arms are exhaustive only with a wildcard. All arms are typed in the same Gamma2: usage over alternatives is a maximum, not a sum.

```
(Do)        E declares op : ta -> tb                                     [E-202]
            Gamma |- at <= ta ! <>
            --------------------------------------------------
            Gamma |- do E.op at => tb ! <E>

(Handle)    Gamma1 |- e <= t ! <E | eps>
            Gamma2 |- at => Hnd(E, t, t', eps) ! <>                      [E-405]
            --------------------------------------------------
            Gamma1 + Gamma2 |- handle e with at => t' ! eps

(Resume)    Gamma1 |- at1 => Cont[kappa](tb, t', eps) ! <>               [E-409]
            Gamma2 |- at2 <= tb ! <>
            --------------------------------------------------
            Gamma1 + Gamma2 |- resume at1 at2 => t' ! eps

(New)       Gamma |- at => t ! <>          ceil(t) = w                   [E-308]
            --------------------------------------------------
            Gamma |- new at => Ref t ! <ST>                              where t has no refinement around it

            Gamma |- at <= t ! <>          ceil(t) = w                   [E-308]
            --------------------------------------------------
            Gamma |- new at <= Ref t ! <ST>                              where the type Ref t is expected

(Get)       Gamma |- at => Ref t ! <>
            --------------------------------------------------
            Gamma |- get at => t ! <ST>

(Put)       Gamma1 |- at1 => Ref t ! <>          Gamma2 |- at2 <= t ! <>
            --------------------------------------------------
            Gamma1 + Gamma2 |- put at1 at2 => Unit ! <ST>

(Unfold)    g is a reflectable total definition  def g(x1: t1, ..., xn: tn) : s = e_g          [E-504]
            each q_i is a predicate term over the variables of Gamma                             [E-501]
            Gamma_i |- <q_i> <= t_i[q_1/x_1, ..., q_{i-1}/x_{i-1}] ! <>,  for i = 1..n           [E-401, E-505]
            u is new (C.1): it does not occur in q_1..q_n
            --------------------------------------------------
            0Gamma |- unfold g(q_1, ..., q_n) => {u: Unit | g(q_1, ..., q_n) = [[e_g]][q/x]} ! <>
```

In (Unfold), `<q>` is the predicate term q read as an expression and elaborated as one, with its type arguments and in A-normal form (A.7): a comparison and the connectives are those of expressions, and `phi1 ==> phi2` is `! phi1 || phi2`. It is only checked and never evaluated, so what it uses is not counted, and Gamma_i is Gamma with any multiplicities that suffice. So a constructor asks for the types of its fields, a call for those of its parameters, and a variable has the type that it has in Gamma: a variable of type `List Int` is not an argument for a parameter of type `List Nat`, because datatypes are invariant (C.6).

In (Handle) the handled expression is checked against a row in which E is the first label; by B.5 this removes the first occurrence of E from the row of e. The multishot gate has no premise here: it is the factor c in (Let).

## C.4 Changing mode

```
(Sub)       Gamma |- e => t' ! eps'        Gamma |- t' <: t   [E-401]        eps' <= eps   [E-403]
            --------------------------------------------------
            Gamma |- e <= t ! eps

(Exact)     Gamma |- e => t ! eps        t refinable        e has one of the forms of table H2 (4.2), with predicate term q_e
            v is new (C.1): it does not occur in q_e
            --------------------------------------------------
            Gamma |- e => {v: t | v = q_e} ! eps
```

## C.5 Refinements

```
(R-Intro)   Gamma |- at => t' ! <>        Gamma |- t' <: t        Hyp(Gamma) |= phi[at/v]     [E-505, E-502]
            --------------------------------------------------
            Gamma |- at <= {v: t | phi} ! <>

(R-Elim)    Gamma |- e => {v: t | phi} ! eps
            --------------------------------------------------
            Gamma |- e => t ! eps
```

`Hyp(Gamma)` is defined in 4.2. `|=` is decided as in 4.3.

## C.6 Subtyping

```
(S-Refl)    Gamma |- t <: t

(S-Forget)  Gamma |- t <: t'
            --------------------------------------------------
            Gamma |- {v: t | phi} <: t'

(S-Refine)  Gamma |- t <: t'        Hyp(Gamma) && phi1 |= phi2,  v fresh      [E-505, E-502]
            --------------------------------------------------
            Gamma |- {v: t | phi1} <: {v: t' | phi2}                          an unrefined t counts as {v: t | true}

(S-Fun)     x_1..x_n are new for Gamma (C.1)
            for i = 1..n:   Gamma, x_1 : t_1', ..., x_(i-1) : t_(i-1)' |- t_i' <: t_i        m_i <= m_i'
            Gamma, x_1 : t_1', ..., x_n : t_n' |- s <: s'                     eps <= eps'
            --------------------------------------------------
            Gamma |- (x_1:m_1 t_1, ..., x_n:m_n t_n) -> s ! eps  <:  (x_1:m_1' t_1', ..., x_n:m_n' t_n') -> s' ! eps'

(S-Pair)    Gamma |- t1 <: t1'        Gamma |- t2 <: t2'
            --------------------------------------------------
            Gamma |- (t1, t2) <: (t1', t2')
```

Gloss on multiplicities in (S-Fun), fixed since 5.0 (audit finding F-03): a function that uses its argument at most m times may be used where a budget of m' >= m uses is offered.

**Invariance.** Datatype arguments, and the components of `Ref`, `Hnd` and `Cont`, are invariant: `D s <: D s'` requires `s <: s'` and `s' <: s`, and likewise for the others. No solver is asked for this: the refinements in an invariant position must be equal once aliases are expanded, except for the name of the bound variable, and `t` is the same as `{v: t | true}`; otherwise the error is E-401. Two predicates that are equivalent and written differently are therefore different there: `Ref {v: Int | v > 0}` is not `Ref {v: Int | v >= 1}`. In particular `Ref` is not covariant; 5.0's "(S-Ref) via (R-Sub)" is withdrawn (RV-17). There is no transitivity rule: the checker is syntax-directed and transitivity is a derived property.

## C.7 Holes

```
(Hole)      Delta(h) = (Gamma_h, t_h, eps_h)        Gamma_h is the context at the hole with multiplicities by Definition 5.2
            --------------------------------------------------
            Delta; Gamma_h |- ?h => t_h ! eps_h
```

The conclusion context is Gamma_h itself: a hole is charged one use of every variable offered to it at multiplicity 1. A hole synthesises its goal; in checking position (Sub) applies as for any other expression.

## C.8 Declarations and programs

```
(Def)       def g[a.. , row r..](x_1:m_1 t_1, ..., x_n:m_n t_n) : s ! eps = e
            the signature is well-formed (C.1)
            a.., r.. ; x_1:m_1 t_1, ..., x_n:m_n t_n |- e <= s ! eps           with G in scope
            if marked total: the conditions of 4.4                              [E-507, E-508]
            --------------------------------------------------
            G(g) = forall a.., r.. . (x_1:m_1 t_1, ..., x_n:m_n t_n) -> s ! eps

(Main)      exactly one definition is named main                                [E-209]
            G(main) = (c_1: Cap[p_1], ..., c_n: Cap[p_n]) -> Unit ! eps   with n >= 1, the p_i distinct and declared, or
            G(main) = (_: Unit) -> Unit ! eps                             which `def main() : Unit ! eps` declares (A.2); a name other than `_` is E-209
            eps <= <IO, ST>, with the labels that the host handles (H.5)
            --------------------------------------------------
            the program is accepted
```

A program is accepted when every declaration is well-formed, every definition satisfies (Def), and (Main) holds.

## C.9 Algorithmic reading

The checker does not guess context splits. For every expression it computes a usage map U from variables to M, bottom-up: U of a variable occurrence is 1 for that variable; contexts joined by `+` in a rule add their maps; arms of `if` and `match` take the pointwise maximum; a factor `m_i *`, `m0 *`, `w *` or `c *` in a rule scales the map of that premise. The condition of (Let) on a binder of multiplicity 0 is about occurrences and not about usage, because the factor 0 hides the usage: a variable of a once-only type may not occur free in the bound computation at all, not even in the body of a function value. The parameters of a function value are not free in it. Occurrences in types and predicates do not count, and a once-only type has none there (4.1). At each binder `x:m t` it checks `m fits t` and `U(x) <= m`. The error is classified by what pushed the usage up:

| Situation | Code |
|---|---|
| a 0-bound variable occurs at runtime | E-302 |
| usage exceeds the declared multiplicity by plain accumulation | E-301 |
| it exceeds it because of the factor c = w in (Let) | E-305, naming the operation and the variable |
| it exceeds it because of the factor w in (Abs) or (Handler) | E-307 |

A program is not rejected for using a variable less than it may. A binder of multiplicity 1 whose usage is 0 gives the warning W-310 if its type has ceiling 1 and is not a `Cont`, unless the program wrote it as `_`. The variable that stands for the result of `e1` in `e1; e2` was not written by the program, and gives it too. Dropping a continuation is how a handler ends a computation (2.6), so it gives none.

Types in synthesis position come from annotations: definitions carry full signatures, function values annotate their parameters, and a `let` may annotate its binder. Differential test DT-2 compares the checker with a direct, slow implementation of the declarative rules (H.8).

## C.10 Typing of runtime values

For Preservation the rules are extended to the values of B.1 that source programs cannot contain: `cap(p)` has type `Cap[p]`; `tok(n)` has the abstract affine type recorded for tag n; `C(v..)@n` has the type of `C(v..)`; a continuation `cont(K)` or `cont(K)@n` has type `Cont[kappa](tb, t', eps)` when the frame stack K, plugged with a value of type tb, is a computation of type t' and row eps under the frame typing of D.2. A value of an abstract type that is not affine, which only a host can give (H.5), has that type.

One more rule is needed for the proofs, because (Abs) synthesises the least row and `Ref` is invariant, so that a value put in the place of a variable may synthesise another type than the variable had:

```
(Value)     0Gamma | Sigma |- v <= t ! <>          v a closed value
            --------------------------------------------------
            0Gamma | Sigma |- v => t ! <>
```

All of this is for the proofs only. The checker implements none of it: it never sees a value in the place of a variable.

# APPENDIX D: PROOF OBLIGATIONS

Status labels: **[SKETCH]** argued on paper here; **[TESTED]** held by a named executable check; **[M]** on the mechanisation track (I.5). Nothing in this appendix is mechanised, and nothing is called proved. Each obligation names what would detect its failure.

One caution applies to the whole appendix and is stated once. Rules (Let), (Abs), (Handler) and the ceiling discipline are new in 5.1. They follow a published design (D14) and standard practice (D13, D15), but their combination in this calculus has not been checked by anyone but the authors of this document. D.6 is the obligation most likely to hide an error, and its property test PT-4 is correspondingly the most valuable test in the suite.

- **D.1 Progress (Theorem 3.1) [SKETCH, M].** Induction on the typing of the expression of a well-typed configuration, which is typed with the rules of C.10. Each non-value form has a rule: applications by canonical forms for function types and (Global); `match` by exhaustiveness; primitives by the totality of their delta rules on arguments of their types, with a trap for external failure and, in unchecked mode, for a failed precondition; `do E.op v` for a user effect E finds a handler frame because the row of the whole program is contained in P and Theorem 3.3 applies; `resume` by canonical forms for `Cont`. Executable form: PT-2.
- **D.2 Preservation (Theorem 3.2) [SKETCH, M].** Induction on the step, using Substitution (Theorem 3.4) and store extension for (new). The substituted value has the type of the variable by (Value) of C.10. **Frame typing:** a stack K is typed as a function from an input type and row to an output type and row; LetBody(x, e2) maps (t1, eps1) to (t2, eps) when `x:m t1 |- e2 <= t2 ! eps` and eps1 <= eps, and, if ms(eps1), when e2 holds no tag; the row eps1 of the bound computation is part of the frame, because the gate of (Let) depends on it and (a) of D.6 needs what the gate gave; HandleFrame(h) maps (t, <E | eps>) to (t', eps) when h has type Hnd(E, t, t', eps). **Lemma D.2.1 (continuation typing):** in rule (op), the captured `cont(K1 ++ [HandleFrame(h)])` has type `Cont[kappa](tb, t', eps)`. For (resume) the stack K' is reinstalled above K, and the composite is typed by composing the frame typings. Executable form: PT-2; DT-2.
- **D.3 Effect containment (Theorem 3.3) [SKETCH, M].** By induction on reduction, the invariant: every user-effect operation occurrence not under a handler frame for its label is accounted for in the row of the configuration's expression after composing with the frame typing. Only (op), (return), (handle-push) and (resume) change the relation, and each preserves it. A primitive of a host performs by itself only the labels written in its row (H.5). Those are native effects (C.1), for which there is no handler frame, so nothing takes them out of the row of the configuration. Executable form: PT-2 (an unhandled operation is a stuck configuration).
- **D.4 Refinement soundness and decidability (Theorem 4.2) [SKETCH].** Decidability: every hypothesis of 4.2 and every obligation of C.5 and C.6 is quantifier-free by inspection of the grammar of Definition 4.2 and of the translation in 4.4; the encoding of 4.7 lands in QF_UFDTLIA with uninterpreted sorts. Soundness, relative to the solver: each hypothesis is true of the runtime values of its variables --- H1 by Preservation, H2 by the delta rules of the reflected primitives and by the definition of constructor values, for which each symbol of the solver must have one meaning (4.7), H3 by the rule that selected the branch, the equations of `unfold` because the unfolded function is total on arguments of its parameter types, which (Unfold) checks at any depth. That it is total is not proved with the equation itself: the total definitions are taken in the order of their dependencies (4.4, condition 4), and when g is reached every definition that its body calls or unfolds is known to be total, except g, whose calls to itself are the induction. Executable form: FT-1 (random evaluation of accepted programs with runtime assertion of every hypothesis and obligation); FT-2 (solver killed mid-query yields E-502).
- **D.5 TCLP (Lemma 5.3, Theorems 5.4 and 5.5) [SKETCH].** Lemma 5.3: by induction on the derivation for the session state, replacing the (Hole) leaf for h by the derivation of the filling; the context required by the filling is at most Gamma_h, which is what (Hole) charged, so usage elsewhere is unchanged; goals of other holes are recomputed and can only gain offered variables that the filling left unused. Theorem 5.4: induction on protocol steps with invariant I-1. Theorem 5.5: by inspection of the grammar, a hole derives only from `primary`, and `primary` is reached only from the `expr` after the `=` of a `def`: types, predicates and measures contain no expression. A filling is parsed as an `expr` and replaces the hole, so every token outside the bodies is that of the request; induction on protocol steps. Executable form: the server asserts the session-state judgement after every Commit; PT-5; PT-6.
- **D.6 Usage soundness (Theorem 3.6) [SKETCH, M].** Invariant on configurations: (a) *tag-freedom of unrestricted values:* every value of a type of ceiling w contains no tag; (b) *single occurrence:* each live tag has at most one occurrence in the expression and frame stack that lies on any single execution path, counting the arms of `if` and `match` as separate paths; (c) *no consumed tag:* a tag that was consumed has no occurrence there, at any depth. (a) is preserved because function and handler values are built in w-scaled contexts, so a variable that they use is w-bound and has a type of ceiling w by the ceiling rule, and a variable that they only mention in a position of multiplicity 0 has a type of ceiling w: as an argument because the multiplicity 0 fits no other, and in the bound computation of a `let` because (Let) asks for it (E-309); ordinary datatypes have no once-only fields; references hold ceiling-w values; multishot continuations are built from frames whose bodies were typed in a w-scaled context by the gate, and from handler values. (b) is preserved because a tagged value has a type of ceiling 1, is therefore substituted only for a binder of multiplicity 1, and the usage of such a binder is at most 1 on every path; the bound computation of a `let` of multiplicity 0, whose usage is not counted although the machine evaluates it, has no free variable of a once-only type; (resume) of a one-shot continuation moves its frames, with the tags they hold, into the stack exactly once because the continuation's own tag is consumed. (c) is preserved because what consumes a tag takes its only occurrence out of the expression: (match) and (resume) leave what the value held and not the value, and a primitive leaves its result, whose tags are new. So no step consumes a tag that is already consumed. Executable form: PT-4; the interpreter runs the instrumented semantics in every test.
- **D.7 Substitution and Erasure (Theorems 3.4, 3.5) [SKETCH, M].** Substitution: induction on the typing of e. The value is closed, so at each occurrence of x its typing uses `0Gamma`, and no scaled premise ((App), (Let), (Abs), (Handler)) adds a use; that its copies share no tag is invariant (a) of D.6, for m = w, and the count of uses, for m = 1. Erasure: a variable of multiplicity 0 occurs only as an argument of multiplicity 0 or in the bound computation of a let of multiplicity 0, which are replaced as well, so replacing what is bound to it changes no other step. The machine does evaluate the bound computation of such a let. It is erasable (C.3), so its evaluation ends, and leaving it out removes finitely many steps and no effect. It has no free variable of a once-only type, so its evaluation leaves every tag of the rest of the program as it was. What is replaced holds no tag, because its type has ceiling w. Executable form: DT-3 (the interpreter with and without erasure produces the same observable behaviour on the corpus).
