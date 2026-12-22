> VERAI 5.1 specification --- file 9 of 11. Index, reading order and cross-reference key: [README.md](README.md).

# APPENDIX F: TCLP SCHEMAS AND DIAGNOSTIC CODES (NORMATIVE, COMPLETE)

## F.1 Envelope and payloads

Messages are JSON objects carried over JSON-RPC (methods in H.7). Types are written in a TypeScript-like notation; `?` marks an optional field.

```
Envelope = { id: string, session: string, kind: Kind, payload: object }
Kind     = "GenerationRequest" | "ContextReply" | "Candidate" | "CheckReply" | "Commit" | "Done" | "Error"

GenerationRequest.payload = {
  program: string,                        -- surface text containing at least one hole  ?name
  options?: {
    alternatives?: boolean,               -- default false
    max_alternatives?: number,            -- default 8
    cost_budget?: number,                 -- total cost allowed for committed fillings; absent = unlimited
    check_refinements?: boolean           -- default true; false = unchecked mode (P.5)
  }
}

ContextReply.payload = {
  focus: {
    hole: string,
    expected_type: string,                -- surface syntax
    effect_row: string,
    context: [ { name: string, type: string, mult: "0" | "1" | "w", offered: boolean } ],
    hypotheses: [ string ],               -- the members of Hyp(Gamma) at the hole, as surface predicates
    callable: [ { name: string, signature: string } ]      -- top-level definitions and primitives in scope
  },
  holes_remaining: number,
  cost_remaining?: number
}

Candidate.payload = { hole: string, text: string }          -- text is a surface expression; may contain fresh holes

CheckReply.payload = {
  hole: string,
  status: "WellTyped" | "IllTyped",
  diagnostics: [ Diagnostic ],            -- empty when WellTyped, except warnings
  new_holes: [ string ],
  cost: number,                           -- F.4
  alternatives?: [ { text: string, new_holes: [ string ], cost: number } ]
}

Diagnostic = {
  code: string,                           -- F.5
  severity: "error" | "warning",
  span: { start: number, end: number },   -- character offsets within the candidate text
  message: string,
  rule?: string,                          -- name of the typing rule whose premise failed (Appendix C)
  expected?: string, actual?: string,
  countermodel?: [ { name: string, value: string } ]        -- for E-505
}

Commit.payload = { hole: string, choice: "candidate" | { alternative: number } }
Done.payload   = { program: string }      -- the hole-free program, pretty-printed
Error.payload  = { code: string, message: string }
```

For a variable in `context`, `offered` is true iff it may be used at runtime by the filling: always for multiplicity w, never for 0, and by Definition 5.2 for 1.

## F.2 State machine (single source of truth)

```
state        message received                          condition                              reply            next state
-----------  ----------------------------------------  -------------------------------------  ---------------  -----------
INIT         GenerationRequest                         program checks and has a hole          ContextReply     AWAIT
INIT         GenerationRequest                         otherwise                              Error E-704      END
AWAIT        Candidate                                 hole is the focus; filling admissible  CheckReply(WellTyped)   CHECKED
AWAIT        Candidate                                 hole is the focus; not admissible      CheckReply(IllTyped)    AWAIT
AWAIT        Candidate                                 hole is not the focus                  Error E-703      AWAIT
AWAIT        Commit { alternative: i }                 last CheckReply listed alternative i   see COMMIT       see COMMIT
CHECKED      Candidate                                 as in AWAIT (replaces the candidate)   as in AWAIT      as in AWAIT
CHECKED      Commit "candidate" or { alternative: i }  valid for the last CheckReply          see COMMIT       see COMMIT
CHECKED      Commit                                    otherwise                              Error E-705      CHECKED
any          Error                                                                                             END
any          a message not listed for the state                                              Error E-702      unchanged

COMMIT:      apply the filling; if the cost budget is exceeded: Error E-706, state unchanged.
             If holes remain: ContextReply for the new focus, next state AWAIT.
             If none remain: re-check the whole program from its text; on success Done, next state END;
             on failure Error E-903, next state END.
```

Invariants (5.2): **I-1** every Commit that is applied was preceded by a CheckReply for the same hole in which the committed text was reported WellTyped or listed as an alternative; **I-2** Done follows a successful whole-program re-check; **I-3** only the focus hole is ever filled. The table above is a constant in crate verai-tclp; the server's interpreter and this rendering are generated from it, and the invariants are asserted at every transition.

## F.3 Example session

The client asks for the body of `max` from E.1. Envelope fields other than `kind` and `payload` are omitted.

```
-> GenerationRequest { program: "def max(x: Int, y: Int) : {r: Int | r >= x && r >= y} = ?body" }

<- ContextReply { focus: { hole: "body",
                           expected_type: "{r: Int | r >= x && r >= y}", effect_row: "<>",
                           context: [ {name: "x", type: "Int", mult: "w", offered: true},
                                      {name: "y", type: "Int", mult: "w", offered: true} ],
                           hypotheses: [], callable: [ ... ] },
                  holes_remaining: 1 }

-> Candidate { hole: "body", text: "x" }

<- CheckReply { hole: "body", status: "IllTyped", new_holes: [], cost: 1,
                diagnostics: [ { code: "E-505", severity: "error", span: {start: 0, end: 1},
                                 rule: "S-Refine", expected: "{r: Int | r >= x && r >= y}", actual: "{v: Int | v = x}",
                                 countermodel: [ {name: "x", value: "0"}, {name: "y", value: "1"} ],
                                 message: "cannot prove r >= y" } ] }

-> Candidate { hole: "body", text: "if x >= y then x else y" }

<- CheckReply { hole: "body", status: "WellTyped", diagnostics: [], new_holes: [], cost: 6 }

-> Commit { hole: "body", choice: "candidate" }

<- Done { program: "def max(x: Int, y: Int) : {r: Int | r >= x && r >= y} =\n  if x >= y then x else y\n" }
```

## F.4 Cost

The cost of a filling is the number of nodes of its surface syntax tree, counting one for each identifier, literal, hole, operator application, call, constructor application, and each `let`, `if`, `match`, match arm, `fn`, `handle`, handler clause, `do`, `resume`, `new`, `get`, `put` and `unfold`. It is used to order alternatives (5.3) and to enforce an optional budget. It replaces the TACM subsystem of 4.1 and carries no claim about quality.

## F.5 Diagnostic codes

This is the complete table. 5.0 gave its table as a delta against a superseded document (RV-16). Severity is error unless stated. The policy inherited from 5.0 holds: every static code has at least three triggering programs in the golden corpus (H.8).

**Lexical and syntactic.**

| Code | Meaning |
|---|---|
| E-101 | Unexpected character |
| E-102 | Unterminated string literal or invalid escape |
| E-103 | Unexpected token; the message lists what was expected |
| E-104 | Unbalanced delimiter, or `match` without `end` |
| E-105 | Keyword or reserved type name used as an identifier |
| E-106 | Hole in a program checked outside a TCLP session |
| E-107 | Nesting depth exceeds the limit |

**Names and declarations.**

| Code | Meaning |
|---|---|
| E-201 | Unbound variable |
| E-202 | Unbound type, constructor, effect, operation or permission |
| E-203 | Duplicate declaration; a variable bound twice in one pattern, or, in the core, while it is in scope |
| E-204 | Wrong number of arguments to a type or constructor; record field missing, extra or duplicated |
| E-205 | Type annotation required here |
| E-206 | Refinement of a type that is not refinable |
| E-207 | Non-exhaustive match; the message gives a missing case |
| W-208 | Warning: unreachable match arm |
| E-209 | Invalid `main`: missing, wrong parameter or result type, undeclared or repeated permission, or a row not contained in `<IO, ST>` |
| E-210 | The binder of a refinement or of a `forall` repeats the name of a variable in scope |

**Usage.** E-303 and E-304 are not used (E-304 was retired by 5.0).

| Code | Meaning |
|---|---|
| E-301 | Variable used more often than its multiplicity allows |
| E-302 | Multiplicity-0 variable used at runtime |
| E-305 | A binder of multiplicity 1 is used after an operation that may be multishot (the gate of rule (Let)); the message names the operation or call and the variable |
| E-306 | Multiplicity of a binder that does not fit its type: above the ceiling of the type, or 0 at a once-only type |
| E-307 | A function value or handler captures a binder of multiplicity 1 |
| E-308 | Once-only type where an unrestricted type is required: type argument, content of `Ref`, or field of a datatype not declared `affine` |
| E-309 | Multiplicity-0 `let` whose bound computation is not erasable, that is, may have an effect or may not end (C.3), or has a free variable of a once-only type |
| W-310 | Warning: a value of a once-only type, other than a continuation, is never consumed: its binder has no use, or it is the result of `e1` in `e1; e2` |

**Types and effects.**

| Code | Meaning |
|---|---|
| E-401 | Type mismatch: the synthesised type is not a subtype of the expected type |
| E-402 | Application of something that is not a function, or with the wrong number of arguments |
| E-403 | Effect not permitted: the row of the expression is not contained in the expected row |
| E-404 | Row unification failed the occurs check |
| E-405 | Ill-formed handler: missing, duplicated or unknown clause, a handler for a different effect than the one required, or a handler for a native effect (C.1) |
| E-406 | Type or row arguments of a polymorphic name cannot be inferred; write them explicitly |
| E-407 | Row kind violation: a one-shot row variable instantiated with a row that contains a multishot label or variable |
| E-408 | `=` or `!=` at a type that is not an equality type (P.2) |
| E-409 | `resume` applied to something that is not a continuation |

**Refinements and totality.**

| Code | Meaning |
|---|---|
| E-501 | Ill-sorted predicate or predicate term; variable of a predicate not in scope or not of refinable type |
| E-502 | Solver returned unknown, timed out or crashed. Never treated as acceptance |
| E-503 | Predicate outside phi-0: non-linear arithmetic, division by a non-literal, application of a function that is not total |
| E-504 | `unfold` of a definition that is not total or not reflectable |
| E-505 | Obligation refuted; a counter-model is attached |
| E-506 | Bounded quantifier whose bounds are not integer literals or exceed the expansion limit |
| E-507 | Totality check failed: effectful, higher-order, calls a non-total definition, a cycle of calls and `unfold`s (4.4), or no structural descent and no `decreases` |
| E-508 | `decreases` measure not proved to decrease and stay non-negative at a recursive call |

**Protocol.**

| Code | Meaning |
|---|---|
| E-701 | Unknown or ended session |
| E-702 | Message not allowed in the current state |
| E-703 | Candidate for a hole that is not the focus |
| E-704 | Initial program is ill-typed or contains no hole |
| E-705 | Commit refused: nothing checked for this hole, or alternative index out of range |
| E-706 | Cost budget exceeded |

**Runtime.** These are trap codes (B.6), not checker diagnostics.

| Code | Meaning |
|---|---|
| E-901 | A primitive's external action failed |
| E-902 | A consumed once-only value was consumed again. Unreachable for accepted programs (Theorem 3.6); tested by running hand-built core terms that bypass the checker |
| E-903 | Internal error: an invariant of the implementation failed. Always a bug |
| E-904 | A primitive's precondition failed at runtime, in unchecked mode |
