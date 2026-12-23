> AURA 3.3 specification --- file 6 of 10. Index, reading order and cross-reference key: [README.md](README.md).

# APPENDIX A: SURFACE GRAMMAR (ASCII, COMPLETE)

AURA 3.3 surface syntax extends the VERAI 5.1 surface grammar (its Appendix A): every production there is inherited, and the productions below are added. In particular AURA inherits, and no longer defines, records, pairs, the unit value, sequencing `e1 ; e2`, constructor application `C(e, ...)`, `do L.op e`, function values and all of VERAI's types. Notation: `X*` zero or more, `X+` one or more, `X?` optional, `X,*` and `X,+` comma-separated lists, with an optional trailing comma. Comments are `--` to end of line.

This grammar is the source of truth; aura-syntax mirrors it by extending verai-syntax through its extension points (VERAI 5.1 H.3). Every program of Appendix E was parsed by a recogniser written from this appendix (`tools/grammar_check.py`), and regression R-05 keeps it so.

**Inherited syntax a writer needs at once.** A reminder, not a definition: the grammar is VERAI 5.1's Appendix A, and `List` is declared in its prelude (P.1).

| To write | Syntax |
|---|---|
| the two truth values | `true`, `false` |
| not; not equal | `!e`; `a != b` |
| and; or | `a && b`; `a \|\| b` |
| join two strings | `s ++ t` |
| an empty list; a list with a first element | `Nil`; `Cons(x, rest)`, as an expression and as a pattern: `Cons(1, Cons(2, Nil))` |
| do one thing, then another | `e1; e2`, whose value is that of `e2` |

## A.1 Lexical additions

```
attrName ::= name ('-' name)*                   -- aria-label, aria-valuenow; tag context only
name     ::= ident | keyword                    -- in attribute, style-property, a11y-field and effect-label position a keyword is a plain name
colorLit ::= '#' hexdigit hexdigit hexdigit hexdigit hexdigit hexdigit     -- opaque sRGB; 8 digits is UI-701
lenLit   ::= digit+ 'px'
durLit   ::= digit+ 'ms'
tag      ::= ident          -- lower case: an HTML element of the set C.4
           | tyid           -- upper case: a component
label    ::= tyid | name ('.' name)?            -- effect labels in rows: sig.read, sig.write, fsm.read, fsm.send, dom, ...
```

Reserved words added to those of VERAI 5.1: component, props, signal, derive, machine, mount, unmount, a11y, requires, provides, slot, style, extern, degradation, fallback, render, when, for, key, fsm, states, events, context, clock, transitions, invariants, after, reset, sync, telemetry, event, pii, theme, breakpoints, read, send, emit, is, it, tagged, export. Property names inside style and a11y blocks (surface, ink, text, fill, tabstop, ...), the state names of a style variant (hover, focus, active, selected, disabled) and `set`, `on`, `enter`, `from`, `value`, `write`, `fail_open`, `fail_closed`, `refinement_failure` are contextual keywords.

A node label, a prop, a signal, a machine and a field are identifiers and so cannot be keywords of either language: `total`, `row`, `type`, `w` and `key` are not available as names. HTML attribute names (`type="email"`, `for={@n}`) and effect labels (`<fsm.send>`, `<clock>`) are exempt, because they are read as `name`.

## A.2 Declarations

```
decl ::= ...                                                   -- VERAI 5.1
       | themeDecl | breakpointsDecl | componentDecl | externDecl | fsmDecl | telemetryDecl
       | 'signal' ident ':' ty '=' expr                        -- module-scope signal
       | 'derive' ident ':' ty '=' expr                        -- module-scope derived signal

themeDecl ::= 'theme' tyid '{' tokenDef* '}'
tokenDef  ::= ident ':' tokenLit
tokenLit  ::= colorLit | lenLit | 'text' '(' lenLit ',' ('regular' | 'bold') ')'

breakpointsDecl ::= 'breakpoints' '{' (ident ':' lenLit)+ '}'  -- at most one per program (5.2)

componentDecl ::= 'export'? 'component' tyid '{'
                    propsBlock stateDecl* lifecycle? a11yBlock? styleBlock? degradation? renderClause+
                  '}'

propsBlock ::= 'props' '{' propDecl,* '}'
propDecl   ::= ident '?'? ':' ty ('tagged' ('security' | 'a11y'))?
             | 'signal' ident ':' ('read' | 'write') ty

stateDecl  ::= 'signal' ident ':' ty '=' expr
             | 'derive' ident ':' ty '=' expr
             | 'machine' ident ':' tyid
             | 'on' ident 'enter' spat '=>' expr

lifecycle  ::= 'mount' '=>' expr 'unmount' '(' ident ')' '=>' expr

externDecl ::= 'extern' 'component' tyid 'from' strLit '{' propsBlock a11yBlock '}'
```

Declarations of typed fields are separated by commas: props, machine context fields and telemetry fields. 3.1 wrote them without separators, which is ambiguous with type application by juxtaposition (`p : Percentage q : Int` reads `Percentage q` as a type applied to an argument); the mechanical check of the examples found it (finding R-24). Theme tokens and style properties need no separator, because their values are single names or literals.

## A.3 Signature, style and degradation blocks

```
a11yBlock ::= 'a11y' '{' a11yItem* '}'
a11yItem  ::= 'requires' 'surface' 'in' '{' ident,+ '}'
            | 'requires' 'context' 'in' '{' ctxRole,+ '}'
            | 'requires' 'heading' '>=' intLit
            | 'provides' 'roots' '{' role,* '}'
            | 'provides' 'headings' '{' intLit,* '}' 'passthrough'?
            | 'provides' 'interactive'
            | 'provides' 'tabstop'
            | 'slot' '{' slotField* '}'
slotField ::= 'surface' ':' ('{' ident,+ '}' | 'inherit')     -- a set: the surface around the slot may change with a state
            | 'context' ':' (ctxRole | 'inherit')
            | 'within' ':' ('presentational' | 'inherit')
            | 'hidden'                                         -- the slot is at or under a node with aria-hidden
            | 'root'                                           -- the slot can stand at root level (5.4)
            | 'needs' ':' ('item' | 'tabstop')                 -- what the caller must put there (R6, R11)
role      ::= name
ctxRole   ::= role ('in' role)?                                -- `group in listbox`: a group whose own role parent is a listbox (5.4)

styleBlock   ::= 'style' '{' styleRule* '}'
styleRule    ::= '@' ident '{' styleProp* variant* '}'
               | 'extern' 'style' '@' ident strLit
styleProp    ::= 'surface' ':' ident | 'ink' ':' ident | 'border' ':' ident | 'focus' ':' ident
               | 'text' ':' ident
               | 'fill' ':' ident                               -- progressbar only: the colour of the filled part (5.2)
               | 'size' ':' ident ident
               | 'pad' ':' ident | 'gap' ':' ident
               | 'layout' ':' ('row' | 'column')
               | 'layer' ':' ('flow' | 'overlay')
variant      ::= 'on' ('hover' | 'focus' | 'active' | 'selected' | 'disabled') '{' styleProp* '}'
                 -- state variant: only surface, ink, border, focus may occur (UI-725 otherwise)
               | 'on' ident '{' styleProp* '}'
                 -- breakpoint variant: ident is a declared breakpoint; only layout, pad, gap may occur (UI-725 otherwise)

degradation ::= 'degradation' '{' degClause* '}'
degClause   ::= 'on' 'refinement_failure' '(' ident ')' '=>' fallback policy
fallback    ::= 'fallback' 'value' expr
              | 'fallback' 'render' vnode
policy      ::= 'fail_open' | 'fail_closed'                    -- mandatory
```

**What is not written.** In a declared a11y block, an item that is absent means: every surface, every context, heading level 0 or more; no roots, no headings and the entry level passes through, not interactive, no tab stop; and for the slot, every field `inherit`, not hidden, not at root level, needs nothing. For a component of AURA that is checked against the body (UI-715). For an extern component nothing checks it, so an absent item is a statement that somebody makes (A-7).

## A.4 Render syntax

```
renderClause ::= 'render' ('when' ident 'in' spat)? '=>' vnode
spat         ::= tyid | '_' | '(' spat ',' spat ')'

vnode   ::= '<' tag nodeLabel? attr* '>' child* '</' tag '>'
          | '<' tag nodeLabel? attr* '/>'
          | '<' 'slot' '/>'                                    -- where the caller's children go
nodeLabel ::= '@' ident
attr    ::= attrName '=' (strLit | '{' expr '}')
          | 'signal' ident '=' ident                           -- bind a child's signal prop
child   ::= vnode
          | strLit                                             -- text
          | '{' expr '}'                                       -- text interpolation
          | 'if' expr '{' child* '}' ('else' '{' child* '}')?
          | 'match' expr '{' ('|' pat '=>' '{' child* '}')+ '}'
          | 'for' ident 'in' expr 'key' expr '{' child* '}'
```

In child position `{` always opens an interpolation; a record literal cannot be a child.

A closing tag that does not repeat the name of its opening tag is E-104. The nesting limit of VERAI's A.6 (1024 levels, E-107) counts here too: a node inside a node, a pair inside a state pattern, and a child inside an `if`, a `match` or a `for`, is one level deeper, and an expression inside a node starts at the first level.

Some attributes take a literal and not an expression, because a rule needs their value: `role`, `type`, `tabindex`, `aria-level`, `aria-hidden` (C.4, UI-718). `tabindex` has one more form, `tabindex={if e then "0" else "-1"}`, in either order: it is how the item of a composite says that it is the one that Tab reaches (R11).

A render clause without `when` covers every state that the clauses before it leave uncovered. So a component with a machine may have a single clause `render => ...`, which covers every state of the machine, and may test the state inside it with `is`.

## A.5 Machines and telemetry

```
fsmDecl ::= 'fsm' tyid '{'
              'states' '{' tyid,+ '}'                          -- the first state is initial
              'events' '{' eventDef,+ '}'
              ('context' '{' ctxField,* '}')?
              ('clock' ident)?
              'transitions' '{' transition* '}'
              ('invariants' '{' invariant (';' invariant)* '}')?
            '}'
          | 'fsm' tyid '=' tyid '||' tyid 'sync' '{' tyid,* '}'
eventDef   ::= tyid ('(' ty ')')?
ctxField   ::= ident ':' ty '=' expr
transition ::= tyid '-' trigger '->' tyid ('when' expr)? ('{' action (';' action)* '}')?
trigger    ::= tyid ('(' ident ')')? | 'after' '(' durLit ')'
action     ::= 'reset' ident | 'set' ident '=' rhs               -- rhs: A.6; it ends at a ';'
invariant  ::= tyid ':' ident '<=' durLit

telemetryDecl ::= 'telemetry' tyid '{' ('event' strLit '{' fieldDecl,* '}')* '}'
fieldDecl     ::= ident '?'? ':' 'pii'? ty
```

The value of a `set` is read like the right-hand side of a signal write (`rhs`, A.6), so it ends at a `;`: `{ set x = 1; set y = 2 }` and `{ set x = 1; reset c }` are two actions each. A value that is a `let`, an `if`, an `fn` or a `handle` extends to the right and takes the `;` with it; what follows is then read as part of the value, and an action is not an expression, so the program does not parse. Parentheses end the value: `{ set x = (if b then 1 else 2); set y = 3 }`. When another action follows such a value without parentheses, the diagnostic (E-103) says so and suggests them.

## A.6 Expressions and rows

```
expr ::= ...                                                   -- VERAI 5.1
       | write (';' expr)?                                     -- a write, then the rest: e1 ; e2 as in VERAI
       | ident 'is' spat                                       -- machine state test : Bool (at comparison level)

write ::= ident ':=' rhs                                       -- signal write
rhs  ::= or                                                    -- VERAI 5.1: every operator, and no ';'
       | 'match' expr 'with' ('|' pat '=>' expr)+ 'end'
       | write
       | 'let' letlhs '=' expr 'in' expr                       -- these four extend as far to the right
       | 'if' expr 'then' expr 'else' expr                     -- as possible, as in VERAI 5.1, and so
       | 'fn' '(' params ')' (':' ty ('!' row)?)? '=>' expr    -- take any ';' that follows
       | 'handle' expr 'with' expr

primary ::= ...                                                -- VERAI 5.1
       | 'read' ident                                          -- signal read
       | 'send' ident '.' tyid ('(' expr ')')?                 -- enqueue a machine event
       | 'emit' tyid '.' strLit '{' (ident '=' expr),* '}'     -- telemetry
       | '@' ident                                             -- node reference : NodeRef
       | 'it'                                                  -- the offending value, inside 'fallback value' only

row  ::= ...                                                   -- VERAI 5.1, with label in place of tyid
```

The right-hand side of a write ends at a `;`: `a := 1; b := 2` is two writes, and so is `a := match x with | 0 => 1 | _ => 2 end; b := 2`, because `end` closes the `match`. A right-hand side that is a `let`, an `if`, an `fn` or a `handle` extends as far to the right as possible, as everywhere in VERAI, and takes the `;` with it: `a := if c then 1 else 2; b := 3` is one write, whose else branch is `2; b := 3` (a type error when `a` holds an Int: E.4). Parentheses end it sooner: `a := (if c then 1 else 2); b := 3` is two writes.

A machine context field is read with ordinary record projection: `m.ctx.f`. Two type-directed forms use VERAI's instantiation syntax: `decode[t](e)` and `encode[t](e)` (B.2). Not every name of B.2 may be written in source: B.2 says which.

# APPENDIX B: EFFECTS, PRELUDE, ELABORATION (NORMATIVE, COMPLETE)

AURA is an embedding of the VERAI 5.1 interpreter in the sense of VERAI 5.1 H.5. This appendix is its **prelude extension**: the declarations the AURA host adds to the VERAI prelude, written in VERAI 5.1 syntax, and the table by which AURA surface syntax becomes VERAI surface syntax.

**What was checked by a tool.** VERAI's checker did not exist when the first versions of this appendix were written, and eight of its forms did not type-check (finding R-34): the match of a composite with dead pairs, constructors shared by two machines, the argument of `fsmNew`, the context of a composite, records without fields, generated definitions with upper-case names, telemetry performed during render, and a program without `main`. The prelude below and hand-written elaborations of E.1, E.4, E.6 and E.10 are now programs in `tools/elaboration/`, which `veraic check` accepts; the main forms that were wrong are beside them as programs, and it rejects each with its code. `veraic check` does not prove refinements yet (VERAI stage 3), so nothing here is evidence about those.

## B.1 Effect labels and operations

`H` abbreviates the row of all ten labels; in the prelude text it is written out.

```
effect SigRead   { track : Int -> Unit ; alloc : Unit -> Int }
effect SigWrite  { mark : Int -> Unit }
effect FsmRead   { observe : Int -> Unit ; allocMachine : Unit -> Int }
effect FsmSend   { enqueue : Int -> Unit }
effect Dom       { focus : NodeRef -> Unit ; blur : NodeRef -> Unit ;
                   trapFocus : NodeRef -> TrapToken ; releaseFocus : TrapToken -> Unit ;
                   announce : (Politeness, NonEmptyStr) -> Unit ;
                   focusItem : (NodeRef, Step) -> Unit ; restoreFocus : NodeRef -> Unit }
effect Clock     { now : Unit -> Int }
effect Fetch     { request : Request -> Response ;
                   subscribe : (Url, (Str -w-> Unit ! H)) -> SubToken ;
                   unsubscribe : SubToken -> Unit }
effect Storage   { getItem : Str -> Option Str ; setItem : (Str, Str) -> Unit ; removeItem : Str -> Unit }
effect Navigate  { current : Unit -> Url ; begin : Url -> NavToken ;
                   commit : NavToken -> Unit ; cancel : NavToken -> Unit }
effect Telemetry { log : TelemetryRecord -> Unit }
```

All ten are one-shot effects, and all ten are handled natively: the labels join the primitive row of the AURA embedding, so a component tree may perform them at top level, and an operation that reaches the bottom of the frame stack is passed to the AURA runtime (the four reactive labels, Dom, Clock) or through it to the host application (Fetch, Storage, Navigate, Telemetry). AURA declares no multishot effect; the gate of VERAI 5.1 rule (Let) therefore never fires in AURA code, and once-only values may be held across any operation.

The operations of the four reactive labels are bookkeeping: signal and machine identifiers are integers, and the operations record a read, a scheduled write, an observation, a queued event, or allocate an instance slot. AURA source never performs them directly (UI-408); they enter rows through the primitive signatures of B.2. `Dom.focusItem (@n, step)` moves the focus among the items of the composite `@n`, wherever in the tree their components are, and `Dom.restoreFocus @n` focuses `@n` only if a render removed the node that had the focus (2.7). `Clock.now` returns milliseconds on the runtime clock. `Fetch.request` suspends and is resumed once (2.7).

## B.2 Prelude types and primitives

```
permission Consent

type Politeness = Polite | Assertive
type Step       = First | Last | Next | Previous
alias Request   = { method : Str, url : Url, headers : List (Str, Str), body : Str }
alias Response  = { status : Int, body : Str }
type TVal       = TInt(Int) | TStr(Str) | TBool(Bool) | TNone
alias TelemetryRecord = { schema : Str, name : Str, fields : List (Str, TVal) }

type Signal a                          -- abstract; no AURA surface syntax denotes this type
type Machine s e c                     -- abstract: state, event and context types
alias FsmDef s e c = { init : s, ctx0 : c,
                       delta : (s, e, c) -w-> Option (s, c, List Int) ! <>,  -- the clocks to reset, by number
                       timers : List (s, Int, Int, e),                       -- state, clock, literal ms, internal event
                       bounds : List (s, Int, Int) }                         -- state, clock, literal ms
type NodeRef                           -- abstract
type NonEmptyStr                       -- abstract guarded types (B.4)
type Url
type Money

affine type SubToken                   -- abstract, once-only (2.3)
affine type TrapToken
affine type NavToken
affine type Held = HNone | HSub(SubToken) | HTrap(TrapToken) | HNav(NavToken) | HBoth(Held, Held)

type Payload = PUnit | PStr(Str) | PBool(Bool)
type AttrVal = AStr(Str) | AInt(Int) | ABool(Bool) | ARef(NodeRef)
alias Handler = (Str, Payload -w-> Unit ! H)                                 -- event name, closure
type VNode   = Element(Str, List (Str, AttrVal), List Handler, Str, List VNode)   -- tag, attributes, handlers, class, children
             | Text(Str)
             | Keyed(List (Str, List VNode))                                 -- the items of a 'for', by key
             | Instance(Str, Str, VNode)                                     -- component boundary: call-site id, key, subtree
             | Extern(Str, List (Str, AttrVal), List Handler, List VNode)    -- extern component: "module#Name"

primitive sigNew[a](init: a) : Signal a ! <SigRead>                          -- allocate or reuse the next instance slot
primitive sigDerive[a](f: Unit -w-> a ! <SigRead>) : Signal a ! <SigRead>
primitive sigGlobal[a](name: Str, init: a) : Signal a ! <SigRead>            -- module scope, keyed by qualified name
primitive sigGlobalDerive[a](name: Str, f: Unit -w-> a ! <SigRead>) : Signal a ! <SigRead>
primitive sigRead[a](s: Signal a) : a ! <SigRead>
primitive sigWrite[a](s: Signal a, v: a) : Unit ! <SigWrite>

primitive fsmNew[s, e, c](d: FsmDef s e c) : Machine s e c ! <FsmRead>       -- allocate or reuse the next machine slot
primitive fsmState[s, e, c](m: Machine s e c) : s ! <FsmRead>
primitive fsmCtx[s, e, c](m: Machine s e c) : c ! <FsmRead>
primitive fsmSend[s, e, c](m: Machine s e c, ev: e) : Unit ! <FsmSend>
primitive fsmOnEnter[s, e, c](m: Machine s e c, p: s -w-> Bool, r: Unit -w-> Unit ! H) : Unit ! <FsmRead>

primitive compInstance[p](site: Str, k: Str, c: p -w-> VNode ! <SigRead, FsmRead>, arg: p) : VNode ! <SigRead, FsmRead>
primitive compLifecycle(onMount: Unit -w-> Held ! H, onUnmount: Held -1-> Unit ! H) : Unit ! <SigRead>
primitive nodeRef(label: Str, k: Str) : NodeRef ! <SigRead>                  -- k: key path of the enclosing 'for's, "" outside
primitive degraded(component: Str, prop: Str, policy: Str) : Unit ! <SigRead>  -- a guard failed during this render (6.1)

-- the next five are pure and terminate, so a `total def` may call them (VERAI 5.1 section 4.4)
primitive showBool(b: Bool) : Str
primitive showMoney(m: Money) : Str
primitive strContains(s: Str, t: Str) : Bool
primitive nesToStr(s: NonEmptyStr) : Str
primitive urlToStr(u: Url) : Str
```

**What source may name (D39).** The appendix declares two kinds of names, and only the first is for AURA programs.

| Kind | Names |
|---|---|
| source | the types Politeness, Step, Request, Response, NodeRef, NonEmptyStr, Url, Money, SubToken, TrapToken, NavToken and `Cap[Consent]`; the constructors of Politeness and Step; the primitives showBool, showMoney, strContains, nesToStr, urlToStr; `decode` and `encode`; direct `do` on Dom, Clock, Fetch, Storage and Navigate |
| elaborator only | everything else: Signal, Machine, FsmDef, Held, Payload, AttrVal, Handler, VNode, TVal, TelemetryRecord and their constructors; the primitives whose names begin with sig, fsm and comp, and nodeRef and degraded; direct `do` on SigRead, SigWrite, FsmRead, FsmSend and Telemetry, and a handler, or a type `Hnd`, for one of these five |

A name of the second kind in a source program is UI-408, unless the program declares it: the elaborated program carries every name of the second kind with a `$` in it, which this appendix leaves out so that it can be read, so an author's `type Block = Text(Str)` clashes with nothing. A declaration of the author that repeats a name of the first kind, a constructor `Next` for example, is E-203, reported by aura-elab. Without this rule a program could hold a signal as a value, against D15, or write `do Telemetry.log` and send a field declared `pii` with no consent, against 6.2.

Notes on what VERAI 5.1 changes here.

- **Tokens are affine types.** `SubToken`, `TrapToken` and `NavToken` are declared `affine`, so every binder of one has multiplicity 1 by VERAI's ceiling rule, with no rule of AURA's own. 3.1's "affine-only by elaboration" is deleted.
- **Type parameters range over ordinary types.** VERAI 5.1 does not allow a once-only type as a type argument. That is why `compLifecycle` is monomorphic: the value a mount expression returns is wrapped in the affine datatype `Held`, and the unmount expression receives it unwrapped (B.3). It is also why a token cannot be the content of a signal, a field of a machine context or a prop (UI-304).
- **Primitive names are plain identifiers.** 3.1 wrote `Signal.new`, `Fsm.send` and so on; a dot is record projection in VERAI.
- `intToStr` is VERAI's; the 3.1 `showInt` is removed.

Three families are generated per type rather than declared once, because they are type-directed: `decode[t]`, a total structural decoder of JSON text into `Option t` for t built from records, lists, options, base types and guarded types (None on any mismatch, including a failed guard); its inverse `encode[t]` into Str; and `guard_T`, from the base type B of a type T into `Either T B` (Left: the value at type T; Right: the offending base value).

`guard_T` exists for every type that **contains** a refinement or a guarded type, not only for one that is itself refined: it goes into records, pairs, lists and options as `decode` does, and fails if any part fails. "Refined or guarded prop" means everywhere in this document a prop of such a type. A prop `parts : List {d: Int | d != 0}` is therefore guarded, and needs a clause, like a prop `d : {d: Int | d != 0}`.

The fields of a telemetry event become values of TVal: Int, Str and Bool directly; NonEmptyStr and Url through their text; Money as the two fields `f.minor` and `f.currency`; an absent optional field as TNone. A field of any other type is UI-803.

 aura-elab resolves the surface forms `decode[t](e)` and `encode[t](e)` to the generated definitions.

All primitives are implemented by the reference runtime (2.7) and by aura-runtime; they are typed by these signatures and have no core definition. The mutable cell of a signal and the record of a machine live inside the runtime.

## B.3 Elaboration table

One entry per production of Appendix A. The target is VERAI 5.1 surface syntax, which verai-elab then elaborates and verai-types checks. `[e]` is the elaboration of e; component C is being elaborated; lists of children are concatenated. Generated names contain `$`, which no source identifier can, so they cannot clash with user names. A generated definition begins with a lower-case letter and a generated type or constructor with an upper-case one, as VERAI requires. Constructors of a machine carry its name, so two machines may have a state or an event of the same name. A record with no fields is `Unit`, and its value `()`.

| Surface construct | Elaborates to |
|---|---|
| theme T { ... } ; breakpoints { ... } | No core term. Compile-time tables, consumed by aura-a11y and the CSS emitter. |
| module-scope signal x : t = e | `def sig$x() : Signal t ! <SigRead> = sigGlobal("module.x", [e])` |
| module-scope derive d : t = e | `def sig$d() : Signal t ! <SigRead> = sigGlobalDerive("module.d", fn(u: Unit) : t ! <SigRead> => [e])` |
| component C { props P ... } | `def core$C(p : Record(P)) : VNode ! <SigRead, FsmRead>` whose body is nested lets for the signals in source order, then the derived signals in a topological order of the template graph (ties by source order; all signal names of a component are in scope throughout it, and signal initialisers are checked at the empty row), then the machines, reactions and lifecycle, then the render expression. For each degradation clause also one closed definition, row "degradation". |
| export component C | As above; and `def host$C(q : Record(P_base)) : VNode ! <SigRead, FsmRead>`, which guards every refined or guarded prop (row "guards") and calls core$C. The generator emits the host wrapper and the declaration file (Part VIII). |
| prop x : t, x? : t, tagged | Field x of the record type Record(P), of type t (`Option t` when optional: a call gives it a value of that type, such as `Some(e)`, and a call that omits it gives `None`). A tag only adds an entry to the tag table. |
| signal prop p : read t / write t | Field p of type `Signal t`. The mode is a surface property checked by aura-elab (UI-406), and so is the type: the signal bound at a call has the type t itself (VERAI C.6), not a subtype of it, because it may be written (E-401). |
| signal x : t = e (component) | `let x = sigNew[t]([e]) in ...` |
| derive d : t = e (component) | `let d = sigDerive[t](fn(u: Unit) : t ! <SigRead> => [e]) in ...` ; the annotation closes the row at `<SigRead>`. |
| machine m : F | `let m = fsmNew(def$F()) in ...` |
| on m enter P => e | `fsmOnEnter(m, fn(s: F$State) : Bool => match s with \| [P] => true \| _ => false end, fn(u: Unit) : Unit ! H => [e]); ...` |
| mount => e1 unmount (x) => e2 | `compLifecycle(fn(u: Unit) : Held ! H => inj([e1]), fn(h: Held) : Unit ! H => match h with \| pat(x) => [e2] \| _ => () end); ...` where the type t of e1 must be Unit, a token type, or a pair of such (UI-305), `inj` wraps a value of type t (`HNone` for Unit, `HSub(v)`, `HTrap(v)`, `HNav(v)`, `HBoth(inj a, inj b)` for a pair) and `pat(x)` is the corresponding pattern binding x. For a pair the pattern binds the parts and the pair is rebuilt: `HBoth(HSub(x1), HTrap(x2)) => let x = (x1, x2) in [e2]`. |
| a11y { ... } | No core term. An entry in the signature table (5.4). |
| style { @n { ... } } | No core term. The class string "aura-C-n" on the Element of node n; the rule, with its state and breakpoint variants, goes to the style table. |
| extern style @n "cls" | The class string of node n is "cls". |
| degradation { ... } | For the clause of prop x : T with `fallback value e`, `def value$C$x(it : B) : T = [e]`; with `fallback render V`, `def fallback$C$x(u : Unit) : VNode ! <SigRead> = [V]`. Both are closed: e mentions no name of the component but `it`, and V none at all (UI-903). |
| render clauses | With `when`: `match fsmState(m) with` the clause patterns in order, a clause without `when` as wildcard. If the patterns do not cover every value of the state type, a last arm `\| _ => Text("")` follows: only dead pairs of a composite reach it (UI-602), so no execution does (Theorem 4.2), and without it the core rejects the match (E-207). A single clause without `when`: its vnode. |
| a vnode at the root of a render clause or of a fallback | The element of the list that its row gives, without the list: `core$C` and `fallback$C$x` return one VNode. A slot at the root gives its children: one of them as it is, any other number under `Keyed`, each with its position as key. |
| `<t @n a1 .. ak> c1 .. cj </t>`, t an element | A list with one element: `Element("t", [attributes], [handlers], "aura-C-n", [c1] ++ ... ++ [cj])`; the class is "" without a label. |
| attribute name="lit" | `("name", AStr("lit"))` |
| attribute name={e} | `("name", AStr([e]))`, `AInt`, `ABool` or `ARef` by the type of e; a NonEmptyStr or Url goes through `nesToStr` or `urlToStr`. |
| event attribute onX={e} | `("onX", fn(p: Payload) : Unit ! H => match p with` the constructor of the event's payload type `=>` apply [e] to the payload `\| _ => () end)`. A Unit-typed e for a Unit-payload event is used as the body. |
| "lit" in child position | A list with one element: `Text("lit")` |
| {e} in child position | A list with one element: `Text(s)`, s being [e] converted by `intToStr`, `showBool`, `nesToStr` or the identity, by its type. |
| if e { cs } else { ds } | `if [e] then [cs] else [ds]` ; without else, `Nil`. |
| match e { \| p1 => { cs1 } ... } | `match [e] with \| p1 => [cs1] ... end` |
| for x in e key k { cs } | A list with one element: `Keyed(xs)`, xs being the list of pairs (key text of [k], [cs]) for x in [e], built by a generated recursive definition. |
| `<slot/>` | The field `children : List VNode` that a component with a slot has in Record(P). |
| `<D a1 .. ak signal q = x> cs </D>`, D an AURA component | A list with one element: `compInstance("site", key, core$D, { a1 = [e1], ..., q = x, children = [cs] })`; site is the call-site index within C; key is the key path, the texts of the keys of all the enclosing `for`s of C, joined so that two different sequences give two different texts (each key is escaped: with a plain separator, the keys "a", "b/c" and "a/b", "c" would be one instance), and "" outside a `for`. If some argument has only the base type of its prop, row "guards" is applied around the call, to those arguments and no others. |
| `<D ...> cs </D>`, D an extern component | A list with one element: `Extern("module#D", [attributes], [handlers], [cs])`. The props of an extern component have the types that AttrVal and Payload can carry: Int, Str, Bool, NonEmptyStr, Url, an option of one of these, and functions from Unit, Str or Bool to Unit (UI-905). |
| extern component D from "m" { ... } | No core term. Prop types for checking call sites; a trusted entry in the signature table. |
| fsm F { ... } | `type F$State` with one constructor `F$State$S` per state; `type F$Event` with one constructor `F$Event$E` per declared event, with its payload, plus one internal constructor per `after` transition; `alias F$Ctx` for the context record; `def def$F() : FsmDef F$State F$Event F$Ctx` with init the first state, ctx0 the field initialisers, delta a function whose body is a match on the state and event that tries the transitions of that pair in declaration order --- `if [guard] then Some((target, [c updated by the actions], [the clocks reset])) else` the next, ending in `None` --- timers from the `after` transitions, bounds from the invariants block. The clock of a base machine has the number 0, so its list of clocks reset is `Nil` or `Cons(0, Nil)`. In this table `[P]`, for a state pattern P, is P with each state name replaced by its constructor. |
| event E(t); trigger E(x); when g; set f = e; reset c; invariant | Parts of def$F as described: constructor payload; binder in the arm; guard condition; a record with field f replaced; an entry of the list of clocks reset; an entry of bounds. |
| fsm C = A \|\| B sync { ... } | `alias C$State = (A$State, B$State)`; `type C$Event` with one constructor per event name of the union and one per internal event of A and of B; `alias C$Ctx = (A$Ctx, B$Ctx)`; def$C whose delta implements 4.3: a synchronised event applies both deltas and yields Some only if both do; any other event, the internal ones included, applies the delta of its owner. The clocks of A keep their numbers and those of B follow them, in the list of clocks reset, in the timers and in the bounds; an entry of A's timers for state a becomes one entry for each pair (a, b), and B's likewise. |
| telemetry T { event "e" { fs } } | `alias T$e` for the record of fields; `def emit$T$e(r : T$e) : Unit ! <Telemetry>`, or `emit$T$e(cap : Cap[Consent], r : T$e)` when some field is pii; the body builds the TelemetryRecord and performs `do Telemetry.log`. |
| guards: argument e of prop x : T of D, where e has only the base type B | Around the call: `match guard_T([e]) with \| Left(v) =>` the call, with v for the argument, `\| Right(raw) => degraded("D", "x", "policy");` followed, for `fallback value`, by the call with `value$D$x(raw)` for the argument, and for `fallback render`, by `fallback$D$x(())` in place of the call. `end`. Several guarded arguments nest in the order of the props, so the first that fails with a render form decides. The match is exhaustive, which is Theorem 6.1. A guard performs no telemetry: it runs in render position, whose row has none, and `degraded` leaves the event to the runtime (2.7). |
| read x | `sigRead(x)`; for a module-scope signal `sigRead(sig$x())`. |
| x := e | `sigWrite(x, [e])` ; a `;` after it is VERAI's sequencing. |
| send m.E, send m.E(e) | `fsmSend(m, F$Event$E)` ; `fsmSend(m, F$Event$E([e]))`, F being the machine of m |
| m is P | `match fsmState(m) with \| [P] => true \| _ => false end` |
| m.ctx.f | `fsmCtx(m).f`; for a composite, the elaborator first reaches through the pair the component that declares f, `match fsmCtx(m) with \| (a, b) => a.f end`, because a pair is not a record in VERAI. |
| emit T."e" { f1 = e1, ... } | `emit$T$e({ f1 = [e1], ... })`, with the unique in-scope `Cap[Consent]` as first argument when the event has pii fields. |
| @n | `nodeRef("n", key)`, with key the key path as in a component call: inside a `for`, `@n` is the node of the same item. |
| decode[t](e), encode[t](e) | Calls of the generated definitions for t (B.2). |
| a string literal where NonEmptyStr or Url is expected | The literal is checked by evaluation at compile time (non-empty in the sense of B.4; a well-formed absolute URL with an allowed scheme) and becomes a constant of the abstract type. A literal that fails is UI-706 for an accessible name and UI-718 for an attribute value. |
| it | The parameter of value$C$x. |
| the program | `def main() : Unit = ()`. AURA programs are entered through the host, not through `main`, but the core checker asks a whole program for one (E-209). |

A component function takes its props as one record, so it is an ordinary unary VERAI function, and a component call is an ordinary application through `compInstance`.

## B.4 Guarded types and the tag table

| Type | Base | Condition | Core representation | Decided by | Tag |
|---|---|---|---|---|---|
| Percentage | Int | 0 <= x and x <= 100 | `alias Percentage = {x: Int \| 0 <= x && x <= 100}` | phi-0 statically; guard_T at boundaries | cosmetic |
| any refinement {x: B \| p} written by the user | B | p, in phi-0 | a VERAI refinement type | phi-0 statically; guard_T at boundaries | cosmetic unless the prop is `tagged` |
| NonEmptyStr | Str | contains a character that is not white space | abstract prelude type; `nesToStr` forgets | evaluation for literals; guard at boundaries; never a solver | a11y |
| Url | Str | absolute URL whose scheme is https, http, mailto or tel | abstract prelude type; `urlToStr` forgets | evaluation for literals; guard at boundaries | security |
| Money | { minor : Int, currency : Str } | minor >= 0; currency is three upper-case letters | abstract prelude type | guard at boundaries | security |

Integer refinements are real VERAI refinements and go to the solver. The three string-like guarded types are abstract on purpose: VERAI's logic treats strings as an uninterpreted sort (VERAI 5.1 section 4.7), and AURA's design decision D3 keeps strings away from the solver entirely.

Attribute typing: `href` and `src` take Url; `value` takes Str and `checked` takes Bool; an attribute counts as an accessible-name source only if its value is a non-empty literal or has type NonEmptyStr. **Non-empty** has one meaning in this document: it contains at least one character that is not white space. (3.2 asked that of child text and only a length of 1 of everything else, so `aria-label=" "` was a name for the rules and no name for a browser.) Translation and Length remain ordinary library types (D11). A refinement tagged security or a11y must be fail_closed (UI-902). The tag of the table is a minimum: a refinement tagged cosmetic becomes accessibility-bearing when its prop is used in an ARIA attribute or a name (6.1).
