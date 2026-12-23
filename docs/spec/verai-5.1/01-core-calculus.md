> VERAI 5.1 specification --- file 2 of 11. Index, reading order and cross-reference key: [README.md](README.md).

# PART II: THE CORE CALCULUS lambda-QER5

This part explains the calculus and the reasons for its rules. The rules themselves are in Appendix C, which is normative and complete; the machine is in Appendix B. Where this prose and an appendix disagree, the appendix wins (H.0).

## 2.1 Core syntax

The core is in A-normal form: every argument, scrutinee and operand is an atom. The surface language of Appendix A elaborates into it (A.7).

```
m     ::= 0 | 1 | w                                   multiplicities
kappa ::= 1 | w                                       continuation discipline
eps   ::= <> | <L | eps> | r                          effect rows (L a label, r a row variable)
B     ::= Int | Bool | Str | Unit                     base types

t     ::= B | a                                       base type, type variable
        | (x1:m1 t1, ..., xn:mn tn) -> t ! eps        function type, n >= 1, dependent
        | (t, t)                                      pair
        | D t1 ... tk                                 datatype applied to k >= 0 types
        | {x: t | phi}                                refinement of a refinable type (4.1)
        | Ref t | Cap[p]                              reference, capability
        | Hnd(E, t, t, eps)                           handler for effect E
        | Cont[kappa](t, t, eps)                      continuation

sigma ::= forall a1..aj, r1..rk. t                    type scheme (top-level definitions only)

at    ::= x | lit | g                                 atoms: variable, literal, top-level name

e     ::= at
        | fn(x1:m1 t1, ..., xn:mn tn) => e            function value
        | C(at, ..., at) | (at, at)                   constructor application, pair
        | handler E { return(x) => e ; op1(x, k) => e ; ... }
        | at(at, ..., at)                             application
        | g[t1..tj ; eps1..epsk]                      instantiation of a polymorphic definition
        | p(at, ..., at)                              primitive application (Appendix P)
        | let x:m = e in e
        | if at then e else e
        | match at with { pat => e ; ... }
        | do E.op at | handle e with at | resume at at
        | new at | get at | put at at
        | unfold g(q, ..., q)                         q a predicate term (4.1)
        | ?h                                          hole (Part V only)

pat   ::= C(x1, ..., xn) | (x, y) | lit | _
```

Conventions. `0Gamma` is Gamma with every multiplicity replaced by 0. `Gamma1 + Gamma2` and `m * Gamma` are the pointwise semiring operations of 2.2. In a function type the names x1..xn scope over the later parameter types, the result type and nothing else; when no later type mentions a name it may be omitted, and `t1 -m-> t2 ! eps` abbreviates `(_:m t1) -> t2 ! eps`. A function type whose row is omitted has row `<>`.

Values are literals, function values, constructor applications and pairs of values, handler values, and four kinds of runtime-only value that no source program can write: store locations, capability tokens, continuations and resource tokens (B.1).

## 2.2 Multiplicities and usage ceilings

The semiring on M = {0, 1, w} is as in 5.0:

```
+ :  0+m = m     1+1 = w     w+m = w        (commutative)
* :  0*m = 0     1*m = m     w*w = w
usage order (total):  0 <= 1 <= w
```

**Definition 2.1 (meaning of a multiplicity).** A binder `x:m t` promises that x is used at most m times at runtime: m = 0 forbids runtime use (x may still occur in types and predicates); m = 1 permits at most one use; m = w is unrestricted. On alternative control paths (the branches of `if` and the arms of `match`) usage is the maximum over the paths, not the sum.

**Definition 2.2 (usage ceiling).** Every type t has a ceiling `ceil(t)` in {1, w}:

```
ceil(B) = ceil(a) = w                         base types, type variables
ceil((...) -> t ! eps) = w                    function types
ceil(Ref t) = ceil(Cap[p]) = w
ceil(Hnd(E, t, t', eps)) = w
ceil({x: t | phi}) = w                        refinable types are never affine (4.1)
ceil(Cont[kappa](...)) = kappa
ceil((t1, t2)) = min(ceil(t1), ceil(t2))
ceil(D t1..tk) = 1 if D is declared affine, else w
```

A value whose type has ceiling 1 is called **once-only**. The ceiling is what D13 adds to 5.0, and three rules use it:

1. **Binders.** In every binder `x:m t` --- let, parameter, pattern variable, clause parameter --- the multiplicity fits the type, written `m fits t`: m <= ceil(t), and if m = 0 then ceil(t) = w. So every multiplicity fits a type of ceiling w, and only 1 fits a once-only type. A written multiplicity that does not fit is E-306. Multiplicity 0 is refused at a once-only type because the machine evaluates erased positions like any other (B.3), while the count of uses does not see them: with `def ghost(x:0 Token)`, the function value `fn(u: Unit) => ghost(t)` would hold a resource under a type of ceiling w, against Theorem 3.6. A binder written without a multiplicity gets `ceil(t)`. Multiplicity 0 is never inferred.
2. **Declarations.** A datatype with a constructor field of ceiling 1 must be declared `affine` (E-308). Prelude types whose values stand for external resources are declared affine and abstract.
3. **Containers of copies.** A type argument must have ceiling w, and so must the content type of a `Ref` (E-308). A list of file handles is therefore not expressible in 5.1; lifting this needs kinds for type variables and is open problem OP-6.

With these rules the two programs of findings RV-03 need no annotation to be rejected: `let h = openFile("a.txt", cap) in closeFile(h); closeFile(h)` binds h at the ceiling of `FileH`, which is 1, and the second use is E-301.

An explicit `:1` on a binder of an ordinary type remains legal. It is checked by usage counting within the binder's scope and is a discipline the programmer imposes on their own code. Claim V5 is about once-only *types*; pattern matching hands out ordinary components at w whatever the annotation on the container (2.5).

## 2.3 Judgements

`Gamma | Sigma |- e => t ! eps` synthesises a type and a row; `Gamma | Sigma |- e <= t ! eps` checks against them. Gamma maps variables to a multiplicity and a type and also carries hypotheses (4.2). Sigma is a store typing, empty for source programs. Subtyping `Gamma |- t1 <: t2` and row subsumption `eps1 <= eps2` are auxiliary (C.6, B.5).

The rules are declarative: a context in a conclusion is the sum of the contexts of the premises, scaled where a premise is used at a multiplicity. The checker implements them by usage counting: it computes for each variable the usage of the term, valued in M, and compares it with the declaration. Differential test DT-2 holds the checker to the rules (H.8).

## 2.4 Functions, application, let

**Functions are n-ary and dependent.** A function value lists its parameters with their multiplicities and types. In an application `f(a1, ..., an)` the i-th argument is checked against the i-th parameter type with the earlier arguments substituted for the earlier parameter names, and the result type likewise (rule (App)). Because arguments are atoms, the substitution puts only variables and literals into predicates. A parameter name may occur in a later type only if its own type is refinable; occurrences in types cost no usage.

A parameter of multiplicity 0 is erased: its argument is not needed at runtime, and the argument's context is scaled by 0. Its type has ceiling w (2.2), so the argument holds no resource.

**Closures capture only unrestricted variables** (D15). In rule (Abs) the context of a function value contains no binder of multiplicity 1 with non-zero usage; a violation is E-307. The same holds for handler values. The reason is that a function value can leave the scope in which it was built --- returned from a function, it arrives at a binder whose multiplicity is decided by the ceiling of a function type, which is w --- and every use of it would then re-use what it captured. The consequence a programmer sees: a once-only value is passed as an argument, never closed over. A callback that needs a file takes the file as a parameter.

**Let.** Rule (Let) types the bound computation in Gamma1 and the body in Gamma2 extended with the binder, and concludes `Gamma1 + Gamma2`, or `0 * Gamma1 + Gamma2` if m = 0. The bound computation is evaluated once, so what it uses is used once, however often the body uses its result. The result can be used many times only if its type has ceiling w, and a value of such a type holds no resource (3.1): copying it copies nothing that may be used only once. So `let _ = closeFile(h) in e` uses h once, although the result, of type Unit, is bound at w. The rule has three side conditions:

- `m fits t1` (2.2), the ceiling rule;
- if m = 0, the bound computation is erasable (E-309): it is a value, a pure primitive, an `unfold`, a call to a total function with row `<>`, or an `if`, a `match` or a `let` made of these. The machine evaluates it like any other bound computation, and an implementation may leave it out (Theorem 3.5). Nobody can tell the difference if its evaluation ends and has no effect, and that is so for each of these (RV-19). C.3 has the definition. For the same reason no free variable of it has a type of ceiling 1, whatever the multiplicity of that variable (E-309): evaluating `eat(t)` consumes t, which can be observed if the body uses t again, and the count of uses would not see it (SOUNDNESS.md, S-09). A variable of multiplicity 0 whose type has ceiling w may occur, and lemmas need it;
- **the multishot gate** (D14): if the row of the bound computation is multishot --- it contains a label declared `multishot`, or its tail is a multishot row variable --- then Gamma2 is restricted to multiplicities 0 and w (E-305).

The gate is the repair of RV-01. In A-normal form the only evaluation contexts are let bodies and handler frames (B.2). A continuation captured by an operation of effect E consists of exactly the let bodies and handler frames between the operation and the handler of E, and each of those let bodies belongs to a `let` whose bound computation has E in its row, by effect containment. If E is multishot, the gate has ensured that none of those bodies uses a 1-bound variable. So the continuation holds no once-only value and resuming it twice duplicates nothing.

The counterexample of RV-01 is now rejected where the problem is: at `let c = do Choice.pick xs in closeFile(h)`, the bound computation has row `<Choice>`, Choice is multishot, and the body uses `h:1`. The diagnostic E-305 names the operation and the live variable.

## 2.5 Data and patterns

A datatype declaration introduces a type constructor with type parameters and a list of constructors with field types (A.2). Constructor application is a value form when its arguments are values. Datatypes may be recursive.

Rule (Match) requires the arms to be exhaustive and non-overlapping in the sense of A.7 (E-207 for a missing case). A pattern variable is bound at the ceiling of its field type (D16): matching a pair of integers yields two unrestricted integers, and `match p with (x, y) => x + x` is accepted. Matching a value that contains a once-only component uses the scrutinee once and binds that component at 1; since the scrutinee's own type then has ceiling 1, it cannot be matched a second time.

When the scrutinee's type is refinable, each arm is checked under the hypothesis that the scrutinee equals the pattern (4.2).

## 2.6 Effects, handlers, continuations

```
effect Counter { tick : Unit -> Unit ; read : Unit -> Int }
multishot effect Choice { pick : List Int -> Int }
```

An effect declaration introduces a label and its operations; each operation takes one argument and returns one result, and both types are closed and monomorphic. The declaration fixes the continuation discipline kappa of the effect: 1 unless the effect is declared `multishot`.

`do E.op a` has the operation's result type and row `<E>` (rule (Do)).

A handler value handles one effect and has a clause for every operation of that effect, plus a return clause (E-405 otherwise). Its type `Hnd(E, t, t', eps)` says: it handles E in a computation of type t, produces t', and its clauses perform the effects eps. In an operation clause the operation's argument is bound at the ceiling of its type and the continuation k is bound at multiplicity kappa with type `Cont[kappa](tb, t', eps)`, where tb is the operation's result type. Like a function value, a handler value captures only unrestricted variables (rule (Handler), E-307). This is the repair of RV-02: a deep handler is reinstalled around every resumption, so its clauses run once per operation, and whatever they capture must be reusable.

`handle e with h` removes the first occurrence of E from the row of e and adds the handler's eps (rule (Handle)). Handlers are deep: the continuation reinstalls the handler (B.3).

`resume k a` continues a captured computation with the value a (rule (Resume)). For a one-shot effect k has a type of ceiling 1: it can be resumed at most once, dropped, passed along or returned, and it cannot be stored in a reference, placed in a list or closed over. A clause that never resumes behaves like an exception handler; the once-only values held by the dropped continuation are leaked, which affinity permits. For a multishot effect k has ceiling w and may be resumed any number of times, which is sound because of the gate.

**Row variables have kinds** (D14). A row parameter of a definition is declared `row r` or `multishot row r`. A one-shot row variable can be instantiated only with rows that contain no multishot label and no multishot variable (E-407), so code polymorphic in `row r` may hold once-only values across calls to its function arguments. Code polymorphic in `multishot row r` is checked with the gate applied to every computation whose row mentions r.

A known cost: the classic state-passing handler, whose clauses return a function that closes over k, is not typable for a one-shot effect, because a one-shot continuation cannot be captured. State is available through `Ref`, and a handler can keep a reference (example E.2). Parameterised handlers, which would restore the idiom, are open problem OP-7.

## 2.7 References, primitive effects, capabilities, main

`Ref t` is a mutable cell holding a value of type t, which must have ceiling w. `new`, `get` and `put` carry the label `ST`. References are invariant under subtyping (C.6).

`IO` and `ST` are the **primitive labels**. They have no handler: their operations are reduced by the machine (B.3, Appendix P). Every other label is a user effect and must be handled. No effect can be declared with the name of a primitive label (E-203): a handler for it would hide what the machine does. For the same reason, an effect that a primitive of a host performs by itself has no handler either (C.1, H.5).

A capability `Cap[p]` is an unforgeable value for permission p. There is no expression that creates one. Primitives that touch the outside world take a capability parameter (Appendix P).

A program has exactly one definition named `main`, with a signature of the form

```
def main(c1: Cap[p1], ..., cn: Cap[pn]) : Unit ! eps        eps contained in <IO, ST>
```

with n >= 0 and distinct permissions (E-209 otherwise). The runtime creates one capability token per parameter and applies `main` to them. Forge-freeness is then a corollary of type soundness and the absence of introduction forms, as in 5.0.

## 2.8 Polymorphism

Only top-level definitions are polymorphic. A definition lists its type parameters and its row parameters, each row parameter with its kind:

```
def twice[a, row r](f: (u: Unit) -> a ! r) : (a, a) ! r = ...
```

Its scheme quantifies over them at multiplicity 0; they are erased. A use of a polymorphic name is an instantiation `g[t.. ; eps..]`, which the elaborator inserts by unification when the surface program omits it (A.7; E-406 when the arguments cannot be determined). Type arguments must have ceiling w (E-308) and row arguments must respect kinds (E-407). There is no let-generalisation and there are no polymorphic function values, so no value restriction is needed. Higher-rank polymorphism stays outside the grammar (OP-3).

Top-level definitions are mutually recursive and carry full signatures. Function values are not recursive.

# PART III: METATHEORY

The statements below are proof obligations. Appendix D gives the argument for each, its status and its executable form. Nothing is called proved until the mechanisation track reports it.

## 3.1 Statements

In what follows P is the primitive row `<IO, ST>`, sigma is a store, `sigma : Sigma` means the store is well-typed, and a configuration is a triple of an expression, a frame stack and a store (B.1). The expressions of a run are typed with the rules for runtime values of C.10 too.

- **Theorem 3.1 (Progress).** If `0Gamma | Sigma |- e <= t ! eps` with eps contained in P, the configuration (e, K, sigma) is well-typed and sigma : Sigma, then e is a value and K is empty, or the configuration takes a step, or it is a trap configuration (B.6). It is never stuck.
- **Theorem 3.2 (Preservation).** If a well-typed configuration with store typing Sigma steps to another, there is Sigma' extending Sigma under which the new configuration is well-typed at the same type and row.
- **Theorem 3.3 (Effect containment).** If `Gamma | Sigma |- e <= t ! eps` and evaluation reaches `do E.op v` under a frame stack with no handler frame for E, where E is a user effect, then E occurs in eps.
- **Theorem 3.4 (Substitution).** If `Gamma, x:m t1 | Sigma |- e <= t2 ! eps` and `0Gamma | Sigma |- v <= t1 ! <>` for a closed value v, then `Gamma | Sigma |- e[v/x] <= t2[v/x] ! eps`. The machine substitutes only closed values, and a closed value uses no variable, so it adds nothing to Gamma. What it can hold is tags, which Gamma does not count. If m = w, then t1 has ceiling w by the ceiling rule, and a value of such a type holds no tag (Theorem 3.6), so its copies share no resource. If m = 1, v takes the place of at most one use on each path. If m = 0, it takes the place of none.
- **Theorem 3.5 (Erasure).** Let e0 be e with every argument at a multiplicity-0 parameter and every right-hand side of a multiplicity-0 let replaced by the unit value. If (e, K, sigma) steps, then (e0, K0, sigma0) takes the corresponding step or is unchanged. Because erased right-hand sides are erasable (rule (Let)), their evaluation ends and has no effects, so the converse holds up to finitely many steps: the erased program does not terminate where the original diverges. No binder of multiplicity 0 has a once-only type (2.2), so what is replaced holds no tag. And because no free variable of them has a once-only type, evaluating them consumes no tag that the rest of the program holds: the original program does not trap where the erased one goes on. Without that condition the theorem is false: S-09 of SOUNDNESS.md is the counterexample. The theorem is about mode Full: in mode NoRefinements nothing checks that a definition marked total ends, nor the preconditions of what it calls (P.5), so an erased call may run forever or trap with E-904.
- **Theorem 3.6 (Usage soundness).** In the instrumented semantics of B.4, a well-typed closed program never consumes a tag that is already consumed. Equivalently, the trap E-902 is unreachable.

Theorem 3.6 is new, and is the theorem 5.0 lacked (RV-05). Its invariant, stated informally: in every reachable configuration, each unconsumed tag has at most one live occurrence on any execution path, and no consumed tag occurs. Three facts maintain it. A value of a type of ceiling w contains no tag: function and handler values capture only unrestricted variables, and an erased position, which the count of uses does not see, has no once-only type (2.2); ordinary datatypes have no once-only fields, references hold only ceiling-w values. A value of a type of ceiling 1 is substituted only for a binder of multiplicity 1, whose usage is at most one per path. And a continuation that may be resumed more than once contains no tag, by the gate.

## 3.2 Non-theorems

As in 5.0, restated to keep the honesty: no completeness of refinement checking; no decidability of inference; no termination of programs not marked total; no compiled-code correctness. **No leak freedom:** a once-only value may be dropped, including by dropping a continuation that holds it. Programs that need must-use discipline encode it with a result token (example E.5). A binder of a once-only type that nothing uses is the warning W-310, which claims nothing about the rest. And no claim about the interpreter's native primitives beyond their stated types: they are in the trusted base (H.5).
