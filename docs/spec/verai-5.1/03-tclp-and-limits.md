> VERAI 5.1 specification --- file 4 of 11. Index, reading order and cross-reference key: [README.md](README.md).

# PART V: TCLP v2 --- TYPED HOLES AND THE COMPILER-LLM PROTOCOL

## 5.1 The hole calculus

The core is extended with holes: `e ::= ... | ?h`. A **hole context** Delta assigns to each hole a goal `(Gamma_h, t_h, eps_h)`: the variables it may use, the type it must have and the row it may perform. The judgement `Delta; Gamma | Sigma |- e <= t ! eps` types partial programs; it has every rule of Appendix C plus rule (Hole) (C.7).

**Definition 5.1 (partial program, order of holes).** A session state is a pair (prog, Delta) where prog is a program whose definitions may contain holes and every definition checks against its signature under Delta. Holes are ordered by their position in the program text; because the core is in A-normal form this is also the order in which their fillings would be evaluated within a definition.

**Definition 5.2 (focus, offered variables).** The **focus** is the first unfilled hole. The goal context of a hole lists every variable in scope at the hole. A variable of multiplicity w or 0 is listed as it is. A variable `x:1 t` is listed at multiplicity 1 --- it is **offered** --- only if both hold:

1. the hole is the focus; and
2. the enclosing definition still respects the declaration of x when the focus hole is counted as one use of x and every other hole as no use.

Otherwise it is listed at multiplicity 0: visible to predicates, unusable at runtime. (That is a listing and not a binder, so `m fits t` of 2.2 is not asked of it.) Rule (Hole) charges a hole one use of every variable offered to it.

Three consequences follow from rules that already exist. A hole in a branch may be offered a variable that the other branch uses, because usage over alternative paths is a maximum. A hole inside a function or handler body is offered no once-only variable from outside, because closures capture only unrestricted variables (E-307). And a hole standing in the bound position of a `let` is treated by the multishot gate as performing its whole goal row.

This is the repair of RV-13. In 5.0 two sibling holes could both be given the same once-only variable, and filling both produced a double use.

**Definition 5.3 (admissible filling).** Filling the focus hole h with a partial term d, which may contain fresh holes, is admissible iff d checks against the goal of h: `Delta'; Gamma_h | . |- d <= t_h ! eps_h`, where Delta' gives the goals of the fresh holes computed by Definition 5.2 inside d.

**Lemma 5.3 (filling preserves typing).** If (prog, Delta) is a session state and d is an admissible filling of its focus, then (prog[d/?h], Delta'') is a session state, where Delta'' removes h, adds the fresh holes, and recomputes the goal contexts of the remaining holes by Definition 5.2 with the new focus. Status and argument in D.5.

A hole of goal type `{v: t | phi}` is assumed to meet it. Obligations in the surrounding program that depend on the hole's value therefore use phi as a hypothesis and are checked immediately; the filling is checked against phi when it arrives. No obligation is deferred, and the 5.0 notion of commit-boundary deferral is not needed.

## 5.2 Protocol

A session starts from a program text containing at least one hole, typically a definition whose signature and contract are given and whose body is a hole. Seven message kinds; JSON schemas in F.1; the state machine in F.2 is the single source from which the server's interpreter and the rendered documentation are both generated.

| Message | Direction | Meaning |
|---|---|---|
| GenerationRequest | client to server | A program with holes, and options (cost budget; whether alternatives are wanted). |
| ContextReply | server to client | The focus hole: its expected type and row, the variables in scope with type, multiplicity and whether offered, the hypotheses in force rendered as predicates, the signatures of the definitions it may call, the remaining cost budget. |
| Candidate | client to server | A proposed filling of the focus hole, as surface text; it may contain fresh holes written `?name`. |
| CheckReply | server to client | `WellTyped`, or `IllTyped` with diagnostics: code, span within the candidate, the rule that failed, expected and actual types, and a counter-model when an obligation was refuted. Optionally, alternatives (5.3). |
| Commit | client to server | Accept the checked candidate, or one of the returned alternatives by index. |
| Done | server to client | No hole remains and the whole program has been re-checked from scratch. |
| Error | either | Protocol violation or abort; ends the session. |

Invariants, machine-checked in the server: **I-1** a Commit is accepted only in the state reached by a `WellTyped` CheckReply, for that hole and that candidate; **I-2** Done is sent only after the whole-program re-check succeeds; **I-3** a Candidate is accepted only for the focus hole. The final re-check is defence in depth against implementation bugs and is not part of the soundness argument.

**Theorem 5.4 (session soundness).** Every reachable session state is a session state in the sense of Definition 5.1, and a session that reaches Done has an empty hole context and a program accepted by the checker. Argument: induction on protocol steps, using Lemma 5.3 at each Commit. D.5.

**Theorem 5.5 (contract preservation).** In a session that reaches Done, the final program has the declarations of the program in the GenerationRequest, in the same order, each with the same signature, contract and `decreases` measure. Only the bodies of its definitions can differ, and only where the request had a hole. Argument: a hole is an expression, and the grammar admits expressions only in the body of a `def` (A.2, A.4), so a Commit replaces part of a body and nothing else; induction on protocol steps. D.5.

The server is trusted and the client is not: a term the client asks to commit is the term the server checked, identified by the server, never by a client-supplied hash.

## 5.3 Alternatives (optional)

When the GenerationRequest asks for them, an `IllTyped` or `WellTyped` CheckReply may carry up to N alternative fillings of the focus hole (N = 8 by default), each already checked by the server. They come from a fixed, depth-one enumerator, in this order:

1. each offered variable and each top-level name whose type is a subtype of the goal type;
2. the unit value for Unit; `true` and `false` for Bool;
3. for a goal of datatype or pair type: each constructor, or the pair former, applied to fresh holes;
4. for a goal of function type: a function value with the goal's parameters and a fresh hole as body;
5. for each offered variable and top-level name of function type whose result type unifies with the goal type: its application to fresh holes;
6. for each offered variable of datatype or pair type not already the scrutinee of an enclosing match: a match on it with a fresh hole in every arm.

Every candidate so produced is type-checked, obligations included; those that fail are discarded; the survivors are returned with their cost (the node count of F.4), in the order above and by increasing cost within a class.

5.0 required alternatives without saying where they come from (RV-14). Two cautions are part of the specification. The enumerator is a convenience, not a synthesiser: it never looks deeper than one node, and the server makes no claim that an alternative is what the task wants. And a small filling that type-checks is not thereby correct, which is why the experiment measures correctness on hidden tests and treats alternatives as a separate arm (I.6).

## 5.4 What TCLP does not do

TCLP guarantees that what is committed is well-typed and meets the contracts written in the types. It guarantees nothing about intent, about complexity, or about properties the contract does not state. The honest one-line description: TCLP turns "the model eventually produces code that compiles" into "every committed increment checks, with typed feedback in between". Whether that is worth having is Conjecture C-1.

Constrained decoding, in which the checker's state masks the model's next token, is not part of 5.1. The 5.0 mask mode was optional, unused by the experiment and specified only as an approximation; it is removed (D24) and remains as open problem OP-5.

# PART VI: LIMITATIONS AND OPEN PROBLEMS

## 6.1 Known costs of the 5.1 decisions

- **Affine, not linear.** No leak freedom. Example E.5 shows the result-token idiom that makes a leak loud, and the checker warns of a once-only value that nothing consumes (W-310). The warning looks at one binder at a time: a value consumed on one path and dropped on another gives none.
- **No once-only values in closures** (D15). A function value cannot own a resource. Resources are passed as arguments.
- **No containers of once-only values** (D13). A type argument must be an ordinary type; there is no list of file handles and no optional token.
- **State-passing handlers are not typable for one-shot effects** (2.6). Use a reference, or declare the effect multishot and accept the gate.
- **The multishot gate is coarse.** Any 1-bound variable used after an operation that may be multishot is rejected, even in programs where no handler in fact resumes twice.
- **Total functions are first-order and not mutually recursive**, and their definitions reach the solver only through explicit `unfold`. Proofs are longer than in systems that unfold automatically.
- **Abstract types have no contracts.** Nothing is known of their values, so they cannot be refined, and neither can a pair, a list or a datatype that contains one (4.1). They have no `=` either (P.2).
- **Arithmetic in contracts is linear.**
- **Polymorphism is prenex and declared.** No higher-rank types, no polymorphic function values, no let-generalisation.
- **Effects are monomorphic and their operations unary.**
- **One namespace, no modules. An interpreter, no compiler. No FFI.** Real workloads are out of reach in this phase.

## 6.2 Open problems carried forward

OP-1: a finer gate, tracking per binding whether a continuation may capture it, in the manner of the qualified-type calculus of the work cited in D14. OP-2: lifetimes and regions sound under captured continuations. OP-3: higher-rank effect polymorphism. OP-4: symbolic-bound quantifiers through the array property fragment with enforced guard syntax. OP-5: constrained decoding from the typing state, with a stated approximation and a bound on its cost. OP-6: kinds for type variables, so that once-only types can be type arguments. OP-7: once-only function values and parameterised handlers, lifting the capture restriction of D15. OP-8: automatic, fuel-bounded unfolding that keeps verdicts predictable. OP-9: a module system. OP-10: mechanised proofs of Theorems 3.1-3.6, of which Theorem 3.6 is the one with no precedent in 5.0. OP-11: linear types, which must be consumed exactly once, so that a leak is an error; dropped continuations and the branches of a match are what makes them hard. Each is research or substantial design; none blocks a stage of Annex I.

## 6.3 Document map

Appendices A-G and P are the formal core: grammar and elaboration (A), operational semantics and row unification (B), typing rules (C), proof obligations (D), example programs (E), protocol schemas and diagnostic codes (F), bibliography (G), prelude and primitives (P). Annex H is the implementation contract and Annex I the staged plan and the experiment. The README of this directory maps section numbers to files.
