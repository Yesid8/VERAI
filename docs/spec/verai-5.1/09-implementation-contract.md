> VERAI 5.1 specification --- file 10 of 11. Index, reading order and cross-reference key: [README.md](README.md).

# ANNEX H: IMPLEMENTATION CONTRACT (NORMATIVE)

This annex is written to be executed by contributors working in small pieces, human or AI coding agent. It fixes the kickoff protocol, the workspace, the responsibility and public interface of each crate, the core data structures, and the acceptance tests. Where a contributor has discretion the text says so; everything else is normative.

## H.0 Kickoff protocol

- **Read order.** The README of this directory; this annex; Appendix A; Appendix C; Appendix B; Appendix P; then Parts II-V for the reasons behind the rules. Appendix E is last in reading and first in testing.
- **Normativity when texts conflict.** Appendix C > Appendix B > Appendix A and Appendix P > Appendix F > the prose of Parts II-V > Appendix E. The examples are acceptance tests: an example whose stated verdict disagrees with a higher-ranked text is a specification defect. Record it in DECISIONS.md, flag it in STATUS.md, and never resolve it by editing the example until it passes.
- **Ambiguity protocol.** If a needed detail is unspecified, choose the simplest implementation consistent with the rules, record it in DECISIONS.md (date, one paragraph, alternatives considered) and continue. A choice that affects typing, reduction or a verdict is a mandatory entry and should become a specification change (I.4).
- **Test integrity.** Never weaken, delete or special-case a failing test to make CI pass. The audit regressions F-01..F-10 and the review regressions RV-01..RV-22 (H.8) may be modified only to strengthen them; a failure there stops the line. So does a counterexample found by PT-4.
- **The document is the source.** A table of this specification is never completed in code. If the implementation needs a row the document lacks, the row is added to the document first, and `veraic doc-check` must pass (D23).
- **CLAUDE.md.** The repository carries the agent contract of H.10.

## H.1 Workspace layout (Rust, cargo workspace)

```
verai/
  CLAUDE.md  CONTRIBUTING.md  DECISIONS.md  SOUNDNESS.md  STATUS.md  verai.lock
  crates/verai-syntax     lexer, recursive-descent parser, surface AST with spans, pretty-printer,
                          extension points (H.3). No semantic knowledge.
  crates/verai-core       core AST of 2.1 (A-normal form, holes), substitution, named printing.
  crates/verai-elab       surface to core: resolution, desugaring, type-directed elaboration, A-normalisation,
                          pattern compilation, instantiation inference (A.7).
  crates/verai-types      the core checker: rules of Appendix C by usage counting; row unifier (B.5); ceilings;
                          subtyping; hole contexts; totality check (4.4). Pure: no I/O; the solver is an argument.
  crates/verai-smt        obligation encoding (4.7), SMT-LIB emission, cvc5 driver, counter-model and
                          unsat-core mapping, certificate storage.
  crates/verai-eval       the machine of Appendix B with the instrumented semantics; primitives of Appendix P;
                          host interface (H.5).
  crates/verai-tclp       JSON-RPC server; sessions; the transition table of F.2 as a constant.
  crates/veraic           CLI: parse | fmt | check | run | vc | tclp-serve | doc-check.
  prelude/prelude.verai   the declarations of P.1 as source text
  testsuite/
    golden/               one directory per diagnostic code; accepted programs with expected output
    examples/             E.1..E.10 extracted from Appendix E, with their REJECTED variants
    audit/                F-01..F-10
    review/               RV-01..RV-22
  experiments/c1/         PROTOCOL.md, tasks, hidden tests, harness (I.6)
  docs/spec/verai-5.1/    this specification; the source that `veraic doc-check` extracts from
```

Source files use the extension `.verai`. A program is the prelude followed by the files given on the command line, in one namespace.

## H.2 Core data structures (normative shapes)

Field names and derives are at the contributor's discretion. The shapes, and the law tests on them, are not.

```rust
pub enum Mult { Zero, One, Many }                 // semiring and order of 2.2
impl Mult { fn add(self, o: Mult) -> Mult;        // 1+1 = Many; Many absorbs
            fn mul(self, o: Mult) -> Mult;        // Zero absorbs; One is the identity
            fn max(self, o: Mult) -> Mult;        // join over alternative paths
            fn leq(self, o: Mult) -> bool }       // 0 <= 1 <= w

pub enum Kappa { One, Many }
pub enum RowKind { OneShot, MultiShot }
pub struct Row { pub labels: Vec<Label>,          // multiset; duplicates legal, relative order kept
                 pub tail: Option<RowVar> }

pub struct Param { pub name: Option<Var>, pub m: Mult, pub ty: Type }

pub enum Type {
    Base(BaseTy),                                 // Int | Bool | Str | Unit
    Var(TyVar),
    Fun { params: Vec<Param>, ret: Box<Type>, row: Row },
    Pair(Box<Type>, Box<Type>),
    Data(DataId, Vec<Type>),
    Refined { x: Var, base: Box<Type>, pred: Pred },
    RefCell(Box<Type>),
    Cap(Perm),
    Hnd { effect: Label, arg: Box<Type>, ret: Box<Type>, row: Row },
    Cont { kappa: Kappa, arg: Box<Type>, ret: Box<Type>, row: Row },
}
pub struct Scheme { pub ty_params: Vec<TyVar>, pub row_params: Vec<(RowVar, RowKind)>, pub ty: Type }

pub enum Atom { Var(Var), Lit(Lit), Global(DefId) }

pub enum Term {                                   // A-normal form (2.1)
    Atom(Atom),
    Fn { params: Vec<Param>, body: Box<Term> },
    Con { ctor: CtorId, args: Vec<Atom> },
    Pair(Atom, Atom),
    Handler { effect: Label, ret: (Var, Box<Term>), ops: Vec<OpClause> },   // OpClause { op, x, k, body }
    App { f: Atom, args: Vec<Atom> },
    Inst { def: DefId, tys: Vec<Type>, rows: Vec<Row> },
    Prim { op: PrimId, tys: Vec<Type>, rows: Vec<Row>, args: Vec<Atom> },   // tys, rows: as in Inst
    Let { x: Var, m: Mult, ty: Option<Type>, rhs: Box<Term>, body: Box<Term> },
    If { c: Atom, t: Box<Term>, e: Box<Term> },
    Match { scrut: Atom, arms: Vec<Arm> },        // Arm { pat: CorePat, body }
    Do { effect: Label, op: OpName, arg: Atom },
    Handle { body: Box<Term>, handler: Atom },
    Resume { k: Atom, arg: Atom },
    New(Atom), Get(Atom), Put(Atom, Atom),
    Unfold { def: DefId, args: Vec<PTerm> },
    Hole(HoleId),
}

pub struct Usage(BTreeMap<Var, Mult>);            // add, max, scale: C.9
pub struct Ctx { bindings: Vec<(Var, Mult, Type)>, hyps: Vec<Pred> }
pub struct Delta(BTreeMap<HoleId, Goal>);         // Goal = (Ctx, Type, Row)
pub struct Diag { code: Code, severity: Severity, span: Span, msg: String,
                  rule: Option<&'static str>, notes: Vec<Note>, countermodel: Option<Model> }
```

Law tests, mandatory: `Mult` add and mul satisfy the semiring axioms and `max` and `leq` the lattice axioms, by exhaustive enumeration; `Usage` add, max and scale distribute as C.9 uses them; `row_unify` is symmetric on success and agrees with B.5 on a generated corpus, kinds included.

## H.3 verai-syntax: parser contract and extension points

The parser implements Appendix A exactly. The pretty-printer is its inverse up to layout: parsing the printed form of a parsed program gives the same tree (the stage 0 fixpoint).

Other front ends build on this crate without copying the grammar. It exposes:

- the entry points `parse_program`, `parse_decl`, `parse_expr`, `parse_type`, `parse_pattern`, `parse_pred`, each usable on a token stream positioned by the caller;
- a trait `SyntaxExt` through which a client registers extra keywords and three hooks --- for declarations, for primary expressions and for type atoms --- that the parser calls when the next token is one of the client's keywords;
- surface AST types generic in an extension node, so that client constructs can sit inside VERAI expressions until the client elaborates them away, with a matching hook in the pretty-printer.

verai-elab accepts only extension-free trees. A client such as AURA elaborates its own constructs into plain VERAI surface syntax first.

## H.4 verai-elab and verai-types: elaboration and checking

The pipeline of `veraic check` is: parse; elaborate (A.7); check the core program by the rules of Appendix C; check totality; discharge obligations. Elaboration needs types (records, instantiation, default multiplicities) and so contains an inference engine, but it has no authority: **the core checker re-checks everything the elaborator produced**, and a core rejection of a program the elaborator accepted is the internal error E-903. Property test PT-1 exists to make that error rare, and the check is what makes it harmless.

```rust
// crate verai-types
pub enum Mode { Full, NoRefinements }             // NoRefinements: obligations are not generated (P.5)
pub fn check_program(p: &CoreProgram, smt: &mut dyn SmtOracle, mode: Mode) -> Result<Checked, Vec<Diag>>;
pub fn infer(env: &Env, ctx: &Ctx, d: &mut Delta, e: &Term) -> Result<(Type, Row, Usage), Diag>;
pub fn check(env: &Env, ctx: &Ctx, d: &mut Delta, e: &Term, ty: &Type, row: &Row) -> Result<(Row, Usage), Diag>;
pub fn subtype(env: &Env, ctx: &Ctx, smt: &mut dyn SmtOracle, t1: &Type, t2: &Type) -> Result<(), Diag>;
pub fn row_unify(r1: &Row, r2: &Row, s: &mut RowSubst) -> Result<(), Diag>;
pub fn ceil(env: &Env, t: &Type) -> Mult;

pub struct Checked {
    pub schemes: BTreeMap<DefId, Scheme>,         // the signature of every definition
    pub rows: BTreeMap<DefId, Row>,               // the row the body was found to perform, which may be smaller
    pub obligations: Vec<ObligationRecord>,       // what was proved, with its hash and solver verdict
    pub warnings: Vec<Diag>,                      // W-310
}
```

`infer` and `check` count the uses of each variable (C.9); the row that `check` returns is what the term performs, which may be smaller than the one it was checked against. The warnings do not affect the verdict, and an accepted program is returned with them.

`Checked` is the interface other tools consume: a client can ask what a definition performs without re-implementing the checker.

## H.5 verai-eval: interpreter and host interface

The interpreter implements the rules of B.3 and always runs the instrumented semantics of B.4. An environment-based implementation is permitted in place of textual substitution, with a DECISIONS.md entry, provided the golden corpus shows identical observable behaviour. Erasure of multiplicity-0 bindings is an option, off by default, compared by DT-3.

Unchecked mode is P.5. A test-only entry point runs a hand-built core term without checking it; it exists so that the traps E-902 and E-904 have tests, is not reachable from `veraic run`, and an embedding does not call it.

An embedding extends the interpreter through one trait:

```rust
pub trait Host {
    fn prelude_extension(&self) -> &str;                       // extra declarations, parsed with the prelude (P.1)
    fn prim(&mut self, id: PrimId, args: &[Value], st: &mut Store, tags: &mut Tags) -> PrimResult;
    fn handle(&mut self, effect: Label, op: OpName, arg: Value, k: Suspended, tags: &mut Tags) -> HostAction;
}
pub enum PrimResult { Value(Value), Trap(Code) }
pub enum HostAction { Resume(Value), Park(Suspended), Trap(Code) }
```

**The general rule.** The theorems are about a machine whose steps are those of Appendix B, and a host takes steps of its own. So this is asked of it: **after each thing that a host does, the configuration is still well typed (C.10) and still satisfies the invariant of D.6, and what the host did by itself is an effect that the row of the configuration has.** The configuration counts here together with what the host keeps: the values that it received or made and did not give back, and the runs that it parked. In particular:

1. **Types.** Every value that a host gives has the type declared for it, with its refinements, at the instance of the call: the result of a primitive has the type of the result, and the result of an operation has the type that the effect declares.
2. **Tags.** A once-only value is counted by its tags, at any depth: the tag of a constructor or of a continuation, and those of what it holds. Each tag in what a host gives is live, is new or is one that the host received and no longer keeps, and is given once. A box with a new tag around an old ticket gives the ticket again, and so does the box itself when the host consumed the ticket in it. A resource token has a number besides its tag, by which its kind finds the resource: two live tokens of one kind never have the same number, and a token of the prelude (`FileH`) has one that the `World` of this machine gave.
3. **Effects.** By itself, a primitive does only what the labels written in its declared row stand for, and the handler of an effect does only what the label of that effect stands for. If handling `Log` changed a signal, that would be the effect `SigWrite`, and no row would say it. This is about what the host does by itself. While a run is parked, others go on in the same machine, each with its own row, and may change the store: after an operation that the host handles, a program knows of a reference only its type.
4. **Runs.** A run that a host starts begins with an empty stack, in the machine that made the values it is given, and with a closed row that is contained in P. The handlers that were around when the host received a function, a handler or a continuation are not around any more when the host runs it. A run that ended with a trap is over: what the host kept of it does not go on.

These are all the ways in which a host gives something to a program, and the rule holds for each: the result of `prim`; the result in `HostAction::Resume`, and that given to `Machine::resume`; the run in `HostAction::Park`, which is the one that `handle` received; the arguments of `Machine::call`; what a primitive writes in the store, where it allocates and writes but never replaces the store or the table of tags; the trap codes, which are two: E-901 when what fails is outside and the row of the primitive has a label, or in a handler, and E-904 when a refinement of an argument does not hold (E-902 is for the machine to say, when a host consumes a tag that was consumed before); what the `World` of P.4 answers, where two open files never have the same number; and `prelude_extension`, which is always the same text, that with which the program was checked.

What follows from the rule for each kind of extension:

- **Native primitives.** A host may add primitives, with their types declared in its prelude extension. A row variable in the declared row of one permits nothing: it stands for what a function that the primitive receives may perform, and a primitive cannot call a function value that it is given. So a primitive without labels in its declared row ends, does not trap with E-901, and gives the same result for the same arguments, new tags aside, whatever the instance of its row. An effect with its label in the row of a primitive is native, and no program has a handler for it (C.1). For a parameter with a once-only part, the primitive follows the consume-and-reissue discipline of B.4 for every tag in it: it consumes the tag, keeps it, or gives it back. It does not read an argument of multiplicity 0, which an erased run does not have (Theorem 3.5). Without refinement checking (P.5), the host checks the refinements of the parameters of its own primitives and of the arguments of its own operations, and answers `Trap(E-904)` when one does not hold: the interpreter does not evaluate predicates.
- **Native handlers.** A host may declare effects that it handles itself. Their labels are added to the primitive row P of that embedding, so (Main) admits them, and an operation of such an effect that reaches the bottom of the frame stack is passed to `handle` together with the suspended machine state. The host may resume it immediately, or park it and resume it later, at most once and in the machine that suspended it: host-handled effects are one-shot. `handle` receives the table of tags as `prim` does, because an operation can take a once-only value or give one.
- **Functions and continuations that a host keeps.** A host runs one later by giving it to a definition with `Machine::call`. The rule about runs holds for it wherever it is, also inside a record, a list or a datatype. So a primitive or an operation that keeps one declares its type with a closed row contained in P, and not with a row variable: a function of type `Unit -> Unit ! r` could have been given under a handler that is gone when it runs.

**What the interpreter checks.** It checks what costs nothing that grows with the value, and stops with E-903, naming the primitive or the operation, when it does not hold: that a value given by a host has the outermost form of its declared type, components of pairs included, and for a function that it exists and takes as many arguments; that the tags of that form are live and different, in all the arguments of `Machine::call` together; that `Machine::call` names a definition and gives it all its arguments; that a run is resumed in its own machine, and that `Park` returns the run that `handle` received; that the row of a definition given to `Machine::call` is closed, has no label twice and is contained in P; that a run which ended is not resumed (E-902); and that a primitive without labels in its declared row does not answer E-901, and that no host answers a code other than E-901 and E-904; that the effects, operations and primitives of the host have the names of those that the program was checked with; that what a primitive writes in the store is not once-only in its outermost form, components of pairs included, and is written in a location that exists; and that the store and the table of tags are those of the machine, after each primitive and operation and before each run. **The rest is trusted** (1.7): what is deeper in a value and in the store, the refinements, a location of another machine, a location or a tag that the host keeps after giving it, the number of a resource, the types behind a type variable, the row of a function value, and what the host does by itself.

The standalone `veraic` binary has the empty host: P is `<IO, ST>` and the primitives are those of Appendix P. Everything a host adds is in its trusted base and must be listed as such by the embedding.

## H.6 verai-smt and the totality check

One obligation is one query: logic and declarations as in 4.7, named assertions, a time limit of 2 seconds and a memory limit by default (both configuration), results cached by obligation hash. The solver process may be kept alive between queries; each query is isolated by push and pop. UNKNOWN, timeout and crash are E-502 and never acceptance; fuzz test FT-2 kills the solver mid-query and asserts E-502. Counter-models are mapped back to source variables for E-505. The solver's version and binary hash are pinned in `verai.lock`, and certificates are stored under `target/vc/` when produced.

The totality check is the algorithm of 4.4: purity and first-order conditions by inspection, callees by lookup, the order by a search for cycles in the graph of what each total body calls, instantiates and unfolds, structural descent by tracking which variables are strict subterms of which parameter, measures by one obligation per recursive call. It is small on purpose. Do not be clever: a wrongly accepted total function is a soundness bug, a wrongly rejected one is an inconvenience.

## H.7 verai-tclp: server

JSON-RPC methods and what they carry:

| Method | Request payload | Response |
|---|---|---|
| `tclp/start` | GenerationRequest | ContextReply or Error |
| `tclp/candidate` | Candidate | CheckReply or Error |
| `tclp/commit` | Commit | ContextReply, Done or Error |
| `tclp/abort` | none | Error (session ended) |

A session is a persistent checker state: the program text, its elaborated core, the hole context and caches. The transition table of F.2 is a constant array; the state-machine interpreter and the rendered documentation derive from it. After every applied Commit the server asserts the session-state judgement of Definition 5.1. The alternatives enumerator is 5.3 and nothing more. A reference client that drives a model through a session is part of stage 4; it is a client, and is not trusted.

## H.8 Testing policy

**Golden corpus.** Every static diagnostic code of F.5 has at least three triggering programs. Every example of Appendix E, and every REJECTED variant listed under it, is a separate test with the stated verdict. The corpus reaches at least 250 programs by the exit of stage 3 (the figure 5.0 set), each annotated with its expected verdict and, when it runs, its expected output.

**Property tests.**

| ID | Statement |
|---|---|
| PT-1 | A surface program the elaborator accepts is accepted by the core checker. |
| PT-2 | Generated accepted programs run for a bounded number of steps without reaching a stuck configuration (a probe of Theorems 3.1-3.3). |
| PT-3 | Usage maps respect the semiring and lattice laws under random context splits. |
| PT-4 | Generated accepted programs that use affine types, one-shot and multishot effects never reach `trap(E-902)`; and each of a fixed set of seeded double-use mutations of an accepted program is rejected (a probe of Theorem 3.6). |
| PT-5 | In a TCLP session driven by random admissible fillings, the session-state judgement holds after every Commit. |
| PT-6 | In every session of PT-5 that reaches Done, the final program has the declarations of the GenerationRequest, in the same order, each with the same signature, contract and `decreases` measure (Theorem 5.5). |

**Differential and fuzz tests.**

| ID | Statement |
|---|---|
| DT-2 | The checker agrees with a slow, direct implementation of the declarative rules of Appendix C: exhaustively on core terms up to a small size fixed in DECISIONS.md, and on random terms up to size 30. (5.0 asked for all terms up to size 30, which is infeasible; RV-18.) |
| DT-3 | The interpreter with and without erasure of multiplicity-0 bindings has the same observable behaviour on the corpus. |
| FT-1 | Accepted programs are run on random inputs with every hypothesis of 4.2 and every discharged obligation asserted at runtime; no assertion fails. |
| FT-2 | The solver killed mid-query yields E-502. |

**A test of the tests.** With any one safety rule of the checker switched off --- a premise on multiplicities, ceilings, capture, the gate, the row of a handler or invariance --- DT-2 or PT-4 fails. The generator reports how many of its programs are accepted and how many use each construct, and fails below a stated minimum. A test that cannot fail is not evidence.

**Adversarial audit.**

| ID | Statement |
|---|---|
| AT-1 | Auditors who did not write the checker try to make it accept a program that reaches `trap(E-902)`, gets stuck, performs an effect that its row does not list or, from stage 3 on, breaks its contract. A stage that has this audit among its exit criteria closes only after a round, made by auditors who took part in no earlier one, that finds nothing of this. From stage 2, round 4, on, a finding that needs a host which adds something (H.5) is repaired like any other, but does not keep a VERAI stage open: `veraic` has the empty host. It counts for the stage that brings such a host, AURA's elaborated stage (I.2). What else a round finds, as a correct program that is rejected, becomes an issue and asks for no other round. Every finding is an entry of `SOUNDNESS.md` with its regression (I.4), and the report is in DECISIONS.md. |

DT-1 of 5.0 compared two evaluators and is retired with the big-step evaluator (D24).

**Audit regressions** (findings of the June 2026 audit of VERAI 4.1). 5.0 named ten and described three; all ten are defined here.

| ID | Asserts |
|---|---|
| F-01 | Multi-shot continuations cannot duplicate a once-only value: `leaky` of E.4 is E-305 and `bad` of E.5 is E-307. |
| F-02 | Quantification has rules: the polymorphic definitions of E.8 are accepted; an instantiation with the wrong number of arguments is E-204 and an undetermined one is E-406. |
| F-03 | Function subtyping is covariant in the usage order: a function whose parameter has multiplicity 1 is accepted where multiplicity w is expected, and the converse is E-401. |
| F-04 | Variable and let discipline: a multiplicity-0 variable at runtime is E-302; over-use is E-301; a once-only variable spent in the bound computation of a let and again in its body is E-301, whatever the multiplicity of the let. |
| F-05 | A bounded quantifier with non-literal bounds is E-506. |
| F-06 | One row semantics: with two nested handlers for the same effect the inner one handles the operation; the unifier agrees with B.5 on duplicated labels. |
| F-07 | Logical positions are pure: an effectful condition or argument is let-bound by elaboration; a predicate that applies a non-total function is E-503. |
| F-08 | No expression creates a capability: every attempt is an unbound-name error, and a primitive that needs one cannot be called without it. |
| F-09 | There is no optimisation pass: the core term evaluated is the core term checked, asserted by hash. |
| F-10 | TCLP operates on typed holes: a candidate for a hole that is not the focus is E-703, a Commit without a WellTyped check is E-705, and the session of F.3 reproduces. |

**Review regressions** (findings of the November 2026 review of VERAI 5.0).

| ID | Asserts |
|---|---|
| RV-01 | `leaky` of E.4 is E-305 and names `h`; `fine` is accepted; `allSums` evaluates to the stated list. |
| RV-02 | `bad` of E.5 is E-307; the closure variant is E-307; `runCounter` of E.2, whose handler captures a reference, is accepted. |
| RV-03 | The E.3 variants give E-301, E-306, E-308, with no multiplicity written in the accepted programs. |
| RV-04 | `match p with \| (x, y) => x + x end` on a pair of integers is accepted; `copyFile` of E.3 binds its string at w and its handle at 1. |
| RV-05 | PT-4 is green; a hand-built core term that closes a handle twice traps with E-902. |
| RV-06 | Every program of Appendix E parses with verai-syntax, and parse, print, parse is a fixpoint on the corpus. |
| RV-07 | `let _ = do Counter.tick () in e` is accepted; a multiplicity is never inferred as 0. |
| RV-08 | E.6 is accepted with the stated variants rejected; the crates contain no Proof type and no `by` form. |
| RV-09 | A refinement of a list type is accepted; a refinement of a function type is E-206. |
| RV-10 | A program that allocates and prints is accepted by (Main) and PT-2 covers it; `main` with a user effect in its row is E-209. |
| RV-11 | Division by a variable not known to be non-zero is E-505 in checked mode and traps with E-904 in unchecked mode when the divisor is zero; `a - b` on naturals is not accepted as a Nat without `a >= b`. |
| RV-12 | A handler passed through a variable keeps its row: handling with it in a context that does not permit its clauses' effects is E-403. |
| RV-13 | In `(?a, ?b)` with a once-only variable in scope, only the focus is offered it; a filling of the second hole that uses it after the first consumed it is rejected. |
| RV-14 | With alternatives off, no CheckReply carries any; with them on, every alternative returned passes the checker, and none is deeper than one node. |
| RV-15 | The C-1 harness refuses to run unless all five arms are configured, hidden tests are present, and the protocol hash matches the pinned value. |
| RV-16 | `veraic doc-check` is green: every mirrored table equals the document, and every reference in the specification to a section, rule, theorem, test, regression or diagnostic code resolves to a definition in it; and every entry of `SOUNDNESS.md` has a state and names a regression that exists: a row of H.8 or a test function of the repository. |
| RV-17 | `Ref {v: Int \| v > 0}` is not a subtype of `Ref {v: Int \| v >= 0}`: E-401. |
| RV-18 | DT-2 is green in the form stated above. |
| RV-19 | `let x:0 = e in ...` with e a call to a non-total function is E-309. |
| RV-20 | The workspace contains no simplifier crate, one evaluator, and no mask-mode code path. |
| RV-21 | The specification does not use "5.1" for a post-measurement cycle. |
| RV-22 | No Definition of Done in Annex H or Annex I contains a performance threshold. |

## H.9 Definition of Done and conventions

A crate is done for a stage when: its public items are documented; clippy is clean at the workspace baseline; the tests H.8 assigns to it for that stage are green; property and fuzz tests run in CI at reduced iterations; and a `SPEC_MAP.md` in the crate maps each public function to the rule or section it implements. All diagnostics are values of the single `Diag` type with a code of F.5. Library crates do not panic. `unsafe` is forbidden everywhere except, with a DECISIONS.md entry, in verai-eval.

Performance is tracked, not gated: obligation latency, checker time on the corpus and interpreter steps per second are recorded as benchmarks in STATUS.md. No stage exit depends on a number (RV-22).

## H.10 Reference CLAUDE.md

```
# CLAUDE.md -- VERAI 5.1 reference implementation

You are implementing VERAI 5.1 per docs/spec/verai-5.1/ (start with README.md, then
09-implementation-contract.md). The current stage and its exit criteria are in STATUS.md.

## What this project is
A small verified core language: affine usage with type-driven ceilings, Koka-style effect rows with
one-shot and multishot effects, quantifier-free SMT refinements with lemma functions, and TCLP v2,
a typed-holes JSON-RPC protocol between the checker and a code-generating model. Rust workspace.

## Normativity when texts conflict
Appendix C > Appendix B > Appendices A and P > Appendix F > prose of Parts II-V > Appendix E.
Appendix E examples are acceptance tests: never edit an example to make it pass.
A conflict is a deliverable: DECISIONS.md entry, flag in STATUS.md.

## Hard rules
- Never weaken, delete or special-case a failing test.
- A soundness defect gets an entry in SOUNDNESS.md, with a regression, in the pull request that repairs it.
- testsuite/audit/F-01..F-10 and testsuite/review/RV-01..RV-22 may only be strengthened.
- A PT-4 counterexample (trap E-902 on an accepted program) is stop-the-line: it is a hole in the type system.
- Never complete a spec table in code. Change the spec first; `veraic doc-check` must pass.
- The core checker re-checks elaborator output; a core rejection there is E-903, fix the elaborator.
- Solver UNKNOWN / timeout / crash is E-502, never acceptance. Solver hash pinned in verai.lock.
- No panics in library crates; all errors are Diag with a code from Appendix F.5.
- Do not start work of a later stage before the current stage's exit criteria are green.

## Commands
cargo build --workspace
cargo test --workspace
cargo run -p veraic -- parse FILE | fmt FILE | check FILE | run FILE | vc FILE
cargo run -p veraic -- run --unchecked FILE
cargo run -p veraic -- tclp-serve
cargo run -p veraic -- doc-check

## Crate map
verai-syntax (A)  verai-core (2.1)  verai-elab (A.7)  verai-types (C, B.5, 4.4)
verai-smt (4.7)   verai-eval (B, P, H.5)  verai-tclp (Part V, F)  veraic (CLI)

## First things to test when something is weird
- Mult laws (exhaustive) and Usage add / max / scale.
- The gate: E.4 `leaky` must be E-305.
- Capture: E.5 `bad` must be E-307.
- Ceilings: E.3 double close must be E-301 with no annotation in the source.
- A-normal form: every operand, scrutinee and condition is an atom after elaboration.
```
