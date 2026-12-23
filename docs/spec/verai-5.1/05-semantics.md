> VERAI 5.1 specification --- file 6 of 11. Index, reading order and cross-reference key: [README.md](README.md).

# APPENDIX B: OPERATIONAL SEMANTICS (NORMATIVE, COMPLETE)

The semantics is a small-step machine over core terms. Every rule is on this page; crate verai-eval implements exactly these and `veraic doc-check` compares the rule names (D23). There is one evaluator. 5.0 placed the congruence rules "in code"; in A-normal form there are only two, and they are (let-push) and (handle-push) below.

## B.1 Configurations, values, frames

A **configuration** is `<e, K, sigma, tau>`: a closed core expression, a frame stack, a store mapping locations to values, and a tag table mapping tags to `live` or `consumed` (B.4). The table of top-level definitions is fixed for the run and left implicit.

```
v ::= lit                                        literal, including the unit value
    | fn(x1:m1 t1, ..., xn:mn tn) => e           function value
    | g                                          name of a top-level definition
    | C(v, ..., v) | (v, v)                      data
    | C(v, ..., v)@n                             value of an affine datatype, with its tag
    | handler E { ... }                          handler value
    | loc                                        store location
    | cap(p)                                     capability token for permission p
    | tok(n)                                     resource token of an abstract affine type
    | host(n)                                    value of an abstract type that is not affine, given by a host
    | cont(K)                                    continuation of a multishot effect
    | cont(K)@n                                  continuation of a one-shot effect, with its tag

F ::= LetBody(x, e)                              waiting for the bound computation of a let
    | HandleFrame(v)                             v a handler value

K ::= [] | F :: K                                innermost frame first
```

Locations, capability tokens, resource tokens, values of a host, tagged values and continuations cannot be written in source programs. An untagged constructor application is a value only for a datatype that is not affine; for an affine datatype it becomes one by rule (con-affine) of B.4. Evaluation is by substitution: `e[v/x]`. Because the core is in A-normal form and programs are closed, every atom in an operand position is a value when its rule fires.

## B.2 Evaluation contexts

```
E_ctx ::= [] | let x:m = E_ctx in e | handle E_ctx with v
```

A frame stack is an evaluation context written inside out. These are the only two places where evaluation descends into a subterm, which is the fact the multishot gate relies on (2.4).

## B.3 Reduction rules

The initial configuration of a program is `<main(cap(p1), ..., cap(pn)), [], {}, {}>`, or `<main(()), [], {}, {}>` when `main` takes no capability. A configuration `<v, [], sigma, tau>` is final. Store and tag table are omitted from rules that do not touch them.

```
(let-push)     <let x:m = e1 in e2, K>      ->  <e1, LetBody(x, e2) :: K>             e1 not a value
(let-val)      <let x:m = v in e2, K>       ->  <e2[v/x], K>
(let-pop)      <v, LetBody(x, e2) :: K>     ->  <e2[v/x], K>

(app)          <(fn(x1.., xn..) => e)(v1, ..., vn), K>  ->  <e[v1/x1, ..., vn/xn], K>
(app-def)      <g(v1, ..., vn), K>          ->  <e_g[v1/x1, ..., vn/xn], K>           def g(x1, ..., xn) = e_g
(inst)         <g[t.. ; eps..], K>          ->  <g, K>                                types and rows are erased

(prim)         <p(v1, ..., vn), K, sigma, tau>  ->  <v, K, sigma, tau'>               by the delta rule of p (Appendix P, B.4)
(prim-trap)    <p(v1, ..., vn), K, sigma, tau>  ->  trap(code)                        when the delta rule of p traps (B.6)

(if-true)      <if true then e1 else e2, K>   ->  <e1, K>
(if-false)     <if false then e1 else e2, K>  ->  <e2, K>
(match)        <match v with { ... ; pat_i => e_i ; ... }, K>  ->  <e_i theta, K>     pat_i the first pattern matching v, theta the match

(handle-push)  <handle e with v_h, K>       ->  <e, HandleFrame(v_h) :: K>
(return)       <v, HandleFrame(h) :: K>     ->  <e_r[v/x], K>                         return(x) => e_r the return clause of h
(op)           <do E.op v, K1 ++ [HandleFrame(h)] ++ K2>  ->  <e_op[v/x, c/k], K2>
                   where h handles E; no handler in K1 handles E;
                   op(x, k) => e_op is the clause of h; c = cont(K1 ++ [HandleFrame(h)])
(resume)       <resume cont(K') v, K>       ->  <v, K' ++ K>

(new)          <new v, K, sigma>            ->  <loc, K, sigma[loc := v]>             loc fresh
(get)          <get loc, K, sigma>          ->  <sigma(loc), K, sigma>
(put)          <put loc v, K, sigma>        ->  <(), K, sigma[loc := v]>

(unfold)       <unfold g(q1, ..., qn), K>   ->  <(), K>
```

Notes.

- **(op) and (resume) are deep.** The captured continuation includes the handler frame, so resuming reinstalls the handler around the rest of the computation. `K1 ++ [HandleFrame(h)]` is the part of the stack from the operation up to and including the nearest handler for E; K2 is everything outside it.
- **(let-val) and (let-pop)** agree on what a let does; the first avoids pushing a frame for a bound value. A let of multiplicity 0 is evaluated like any other in this semantics. An implementation may instead skip its bound computation and substitute the unit value; Theorem 3.5 says the difference is unobservable.
- **(match)** never fails on a well-typed program, because matches are exhaustive (E-207).
- **Determinism.** At most one rule applies to a configuration.

## B.4 Instrumented semantics

The machine above already carries a tag table. The rules that read and write it are the following refinements of (prim), (match), (op) and (resume), and one additional rule. Together they are what Claim V5 is about.

**Creation of tags.**

```
(prim), result of an abstract affine type:   the delta rule returns tok(n), n fresh, tau' = tau[n := live]
(con-affine)   <C(v1, ..., vn), K, tau>  ->  <C(v1, ..., vn)@n, K, tau[n := live]>      C a constructor of an affine datatype, n fresh
(op), E one-shot:                            c = cont(K1 ++ [HandleFrame(h)])@n, n fresh, tau' = tau[n := live]
(op), E multishot:                           c = cont(K1 ++ [HandleFrame(h)]), no tag
```

**Consumption of tags.**

```
(prim), argument tok(n) at a parameter marked "consumes" in P.4:
                                             requires tau(n) = live; tau' = tau[n := consumed]
(match), scrutinee C(v..)@n:                 requires tau(n) = live; tau' = tau[n := consumed]
(resume), continuation cont(K')@n:           requires tau(n) = live; tau' = tau[n := consumed]
```

When the requirement fails the configuration steps to `trap(E-902)`.

Moving a tagged value --- binding it, passing it, returning it, placing it in a pair --- is not consumption, and dropping it is not an event. A primitive that consumes a handle and returns one (`readFile`, `writeFile`) consumes the old tag and creates a new one.

**Theorem 3.6 restated.** For a program accepted by the checker, `trap(E-902)` is unreachable. The reference interpreter always runs the instrumented semantics, so every test execution is also a probe of the theorem, and property test PT-4 searches for a counterexample (H.8).

## B.5 Rows: unification, subsumption, kinds

Rows are multisets of labels with an optional tail variable. Duplicate labels are permitted and bind innermost: a handler removes the first occurrence. Equivalence permutes distinct labels and keeps the relative order of duplicates.

```
unify(<>, <>)        = ok
unify(r, eps)        = bind r := eps      if r does not occur in the tail of eps and kind permits (below); else fail
unify(eps, r)        = symmetric
unify(<L | eps1>, eps2) =
    rewrite eps2 to the form <L | eps2'>:
      - if L occurs among the explicit labels of eps2, rotate its first occurrence to the front;
      - else if the tail of eps2 is a row variable r, bind r := <L | r'> with r' fresh and of the kind of r
        (kind permitting), giving eps2' with tail r';
      - else fail: the label is absent from a closed row;
    then unify(eps1, eps2').
```

**Kinds.** A row variable is one-shot or multishot (2.6). A label is multishot if its effect is declared so. `ms(eps)` holds iff eps contains a multishot label or its tail is a multishot variable. A binding `r := eps` is permitted iff r is multishot or `ms(eps)` does not hold; a refused binding is E-407. A fresh variable introduced by the algorithm inherits the kind of the variable it splits. If r is one-shot and eps ends in a multishot variable that the algorithm may still bind, that variable is first bound to a fresh one-shot one, so that the result does not depend on the order of the arguments.

**Subsumption.** `eps1 <= eps2` iff the label occurrences of eps1 map injectively into those of eps2, respecting the order of duplicates, and, if eps1 ends in a variable, eps2 ends in the same one. So `<IO> <= <IO | r>`, and `<IO | r> <= <IO>` does not hold. Where a variable may still be bound, the elaborator binds it so that this holds, by the rewriting above. Subsumption only ever adds effects to what a term is said to perform.

Failure of row unification outside a kind violation is E-403 (an effect is not permitted by the expected row) or E-404 (occurs check: r would be bound to a row that ends in r with more labels, which is also the case when two rows with different labels end in the same variable).

## B.6 Traps and stuck configurations

A **trap** is a terminal configuration `trap(code)` with one of these codes:

| Code | Raised by | Reachable when |
|---|---|---|
| E-901 | a primitive of P.4, or what a host adds (H.5), whose external action failed | always possible; the outside world is not typed |
| E-902 | consumption of a consumed tag (B.4) | never, for an accepted program (Theorem 3.6) |
| E-903 | a host that breaks the part of the general rule of H.5 that the interpreter checks | never, with the empty host |
| E-904 | a precondition of a primitive of P.3, or of what a host adds, failing at runtime | only in unchecked mode (P.5) |

A configuration is **stuck** iff it is not final, not a trap, and no rule applies. Theorem 3.1 says that accepted programs do not get stuck. The situations that would be stuck --- applying a non-function, matching with no arm, an operation with no handler, reading a missing location --- are each excluded by a typing rule, and property test PT-2 searches for one (H.8).

A program that was not checked can get stuck (P.5). `veraic run` then says at which expression and why, gives no code of F.5, and exits with status 1. It is not E-903: that code is for a failure of the implementation, and here the fault is in the program.
