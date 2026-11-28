> AURA 3.1 specification --- file 6 of 10. Index, reading order and cross-reference key: [README.md](README.md).

# APPENDIX A: SURFACE GRAMMAR (ASCII, COMPLETE)

AURA 3.1 surface syntax extends the VERAI 5.0 surface grammar (its Appendix A): every production there is inherited, and the productions below are added. Notation: `X*` zero or more, `X+` one or more, `X?` optional, `X,*` and `X,+` comma-separated lists. Comments are `--` to end of line. This grammar is the source of truth; aura-syntax mirrors it, and regression R-05 checks that every example of Appendix E parses with it.

## A.1 Lexical additions

```
attrName ::= ident ('-' ident)*                 -- aria-label, aria-valuenow (tag context only)
colorLit ::= '#' hexdigit hexdigit hexdigit hexdigit hexdigit hexdigit     -- opaque sRGB; 8 digits is UI-701
lenLit   ::= digit+ 'px'
durLit   ::= digit+ 'ms'
tag      ::= ident          -- lower case: an HTML element of the set C.4
           | tyid           -- upper case: a component
label    ::= tyid | ident ('.' ident)?          -- effect labels in rows: sig.read, sig.write, fsm.read, fsm.send, dom, ...
```

Reserved words added: component, props, signal, derive, machine, mount, unmount, a11y, requires, provides, slot, style, extern, degradation, fallback, render, when, for, key, fsm, states, events, context, clock, transitions, invariants, after, reset, sync, telemetry, event, pii, theme, read, send, emit, is, it, tagged. Property names inside style and a11y blocks (surface, ink, text, ...) and `set`, `on`, `enter`, `from`, `value` are contextual keywords.

## A.2 Declarations

```
decl ::= ...                                                   -- VERAI 5.0
       | themeDecl | componentDecl | externDecl | fsmDecl | telemetryDecl
       | 'signal' ident ':' ty '=' expr                        -- module-scope signal
       | 'derive' ident ':' ty '=' expr                        -- module-scope derived signal

themeDecl ::= 'theme' tyid '{' tokenDef* '}'
tokenDef  ::= ident ':' tokenLit
tokenLit  ::= colorLit | lenLit | 'text' '(' lenLit ',' ('regular' | 'bold') ')'

componentDecl ::= 'export'? 'component' tyid '{'
                    propsBlock stateDecl* lifecycle? a11yBlock? styleBlock? degradation? renderClause+
                  '}'

propsBlock ::= 'props' '{' propDecl* '}'
propDecl   ::= ident '?'? ':' ty ('tagged' ('security' | 'a11y'))?
             | 'signal' ident ':' ('read' | 'write') ty

stateDecl  ::= 'signal' ident ':' ty '=' expr
             | 'derive' ident ':' ty '=' expr
             | 'machine' ident ':' tyid
             | 'on' ident 'enter' spat '=>' expr

lifecycle  ::= 'mount' '=>' expr 'unmount' '(' ident ')' '=>' expr

externDecl ::= 'extern' 'component' tyid 'from' strLit '{' propsBlock a11yBlock '}'
```

## A.3 Signature, style and degradation blocks

```
a11yBlock ::= 'a11y' '{' a11yItem* '}'
a11yItem  ::= 'requires' 'surface' 'in' '{' ident,+ '}'
            | 'requires' 'context' 'in' '{' role,+ '}'
            | 'requires' 'heading' '>=' intLit
            | 'provides' 'roots' '{' role,* '}'
            | 'provides' 'headings' '{' intLit,* '}' 'passthrough'?
            | 'provides' 'interactive'
            | 'slot' '{' slotField* '}'
slotField ::= 'surface' ':' (ident | 'inherit')
            | 'context' ':' (role | 'inherit')
            | 'within' ':' ('presentational' | 'inherit')
role      ::= ident | 'none'

styleBlock   ::= 'style' '{' styleRule* '}'
styleRule    ::= '@' ident '{' styleProp* stateVariant* '}'
               | 'extern' 'style' '@' ident strLit
styleProp    ::= 'surface' ':' ident | 'ink' ':' ident | 'border' ':' ident | 'focus' ':' ident
               | 'text' ':' ident
               | 'size' ':' ident ident
               | 'pad' ':' ident | 'gap' ':' ident
               | 'layout' ':' ('row' | 'column')
               | 'layer' ':' ('flow' | 'overlay')
stateVariant ::= 'on' ('hover' | 'focus' | 'active' | 'disabled') '{' styleProp* '}'
                 -- only surface, ink, border, focus may occur in a variant

degradation ::= 'degradation' '{' degClause* '}'
degClause   ::= 'on' 'refinement_failure' '(' ident ')' '=>' fallback policy
fallback    ::= 'fallback' 'value' expr
              | 'fallback' 'render' vnode
policy      ::= 'fail_open' | 'fail_closed'                    -- mandatory
```

## A.4 Render syntax

```
renderClause ::= 'render' ('when' ident 'in' spat)? '=>' vnode
spat         ::= tyid | '_' | '(' spat ',' spat ')'

vnode   ::= '<' tag nodeLabel? attr* '>' child* '</' tag '>'
          | '<' tag nodeLabel? attr* '/>'
nodeLabel ::= '@' ident
attr    ::= attrName '=' (strLit | '{' expr '}')
          | 'signal' ident '=' ident                           -- bind a child's signal prop
child   ::= vnode
          | strLit                                             -- text
          | '{' expr '}'                                       -- text interpolation
          | 'if' expr '{' child* '}' ('else' '{' child* '}')?
          | 'match' expr '{' ('|' pat '=>' '{' child* '}')+ '}'
          | 'for' ident 'in' expr 'key' expr '{' child* '}'
          | '<' 'slot' '/>'
```

## A.5 Machines and telemetry

```
fsmDecl ::= 'fsm' tyid '{'
              'states' '{' tyid,+ '}'                          -- the first state is initial
              'events' '{' eventDef,+ '}'
              ('context' '{' ctxField* '}')?
              ('clock' ident)?
              'transitions' '{' transition* '}'
              ('invariants' '{' invariant (';' invariant)* '}')?
            '}'
          | 'fsm' tyid '=' tyid '||' tyid 'sync' '{' tyid,* '}'
eventDef   ::= tyid ('(' ty ')')?
ctxField   ::= ident ':' ty '=' expr
transition ::= tyid '-' trigger '->' tyid ('when' expr)? ('{' action (';' action)* '}')?
trigger    ::= tyid ('(' ident ')')? | 'after' '(' durLit ')'
action     ::= 'reset' ident | 'set' ident '=' expr
invariant  ::= tyid ':' ident '<=' durLit

telemetryDecl ::= 'telemetry' tyid '{' ('event' strLit '{' fieldDecl* '}')* '}'
fieldDecl     ::= ident '?'? ':' 'pii'? ty
```

## A.6 Types and expressions

```
ty   ::= ...                                                   -- VERAI 5.0
       | '{' ident ':' ty (',' ident ':' ty)* '}'              -- record type (a '|' after the first field makes it a refinement)

expr ::= ...                                                   -- VERAI 5.0
       | 'read' ident                                          -- signal read
       | ident ':=' expr                                       -- signal write
       | 'send' ident '.' tyid ('(' expr ')')?                 -- enqueue a machine event
       | ident 'is' spat                                       -- machine state test : Bool
       | ident '.' 'ctx' '.' ident                             -- machine context field
       | 'emit' tyid '.' strLit '{' fieldInit,* '}'            -- telemetry
       | '@' ident                                             -- node reference : NodeRef
       | '{' fieldInit,+ '}'                                   -- record literal
       | expr '.' ident                                        -- record field
       | '(' expr ',' expr ')' | '(' ')'                       -- pair, unit
       | expr ';' expr                                         -- sequencing: let _ = e1 in e2 (lowest precedence)
       | 'it'                                                  -- the offending value, inside 'fallback value' only
fieldInit ::= ident '=' expr
```

# APPENDIX B: EFFECTS, PRELUDE, ELABORATION (NORMATIVE, COMPLETE)

## B.1 Effect labels and operations

Written in VERAI 5.0 effect-declaration syntax. H abbreviates the row of all ten labels.

```
effect SigRead   { track : Nat -> Unit; slot : Unit -> Nat }
effect SigWrite  { mark : Nat -> Unit }
effect FsmRead   { observe : Nat -> Unit; mslot : Unit -> Nat }
effect FsmSend   { enqueue : Nat -> Unit }
effect Dom       { focus : NodeRef -> Unit; blur : NodeRef -> Unit;
                   trapFocus : NodeRef -> TrapToken; releaseFocus : TrapToken -> Unit;
                   announce : (Politeness, NonEmptyStr) -> Unit }
effect Clock     { now : Unit -> Nat }
effect Fetch     { request : Request -> Response;
                   subscribe : (Url, (Str -w-> Unit ! H)) -> SubToken;
                   unsubscribe : SubToken -> Unit }
effect Storage   { getItem : Str -> Option Str; setItem : (Str, Str) -> Unit; removeItem : Str -> Unit }
effect Navigate  { current : Unit -> Url; begin : Url -> NavToken;
                   commit : NavToken -> Unit; cancel : NavToken -> Unit }
effect Telemetry { emit : TelemetryRecord -> Unit }
```

The operations of the four reactive labels are bookkeeping: signal and machine identifiers are Nat, and the operations record a read, a scheduled write, an observation, a queued event, or allocate an instance slot. AURA source never performs them directly (UI-408); they enter rows through the prelude signatures of B.2. `Clock.now` returns milliseconds on the runtime clock. `Fetch.request` suspends and resumes once (2.7).

## B.2 Prelude types and primitives

```
type Option a   = None | Some a
type Politeness = Polite | Assertive
type Request    = { method : Str, url : Url, headers : List (Str, Str), body : Str }
type Response   = { status : Int, body : Str }
type TVal       = TInt Int | TStr Str | TBool Bool | TNone
type TelemetryRecord = { schema : Str, event : Str, fields : List (Str, TVal) }

type Signal a                        -- abstract; no surface syntax denotes this type (3.1)
type Machine s e c                   -- abstract: state, event and context types
type FsmDef s e c = { init : s, ctx0 : c,
                      delta : (s, e, c) -w-> Option (s, c, Bool) ! <>,      -- Bool: reset the clock
                      timers : List (s, Nat, e),                            -- state, literal ms, internal event
                      invariants : List (s, Nat) }
type NodeRef                         -- abstract
type SubToken   type TrapToken   type NavToken        -- abstract, affine-only (2.3)

type Payload = PUnit | PStr Str | PBool Bool
type AttrVal = AStr Str | AInt Int | ABool Bool | ARef NodeRef
type Handler = (Str, Payload -w-> Unit ! H)                                -- event name, closure
type VNode   = Element Str (List (Str, AttrVal)) (List Handler) Str (List VNode)   -- tag, attributes, handlers, style class, children
             | Text Str
             | Keyed (List (Str, List VNode))                              -- the items of a 'for', by key
             | Instance Str Str VNode                                      -- component boundary: call-site id, key, subtree
             | Extern Str (List (Str, AttrVal)) (List Handler) (List VNode) -- extern component: "module#Name"

Signal.new          [a] : a -w-> Signal a ! <SigRead>                      -- allocate or reuse the next instance slot
Signal.derive       [a] : (Unit -w-> a ! <SigRead>) -w-> Signal a ! <SigRead>
Signal.global       [a] : (Str, a) -w-> Signal a ! <SigRead>               -- module scope, keyed by qualified name
Signal.globalDerive [a] : (Str, (Unit -w-> a ! <SigRead>)) -w-> Signal a ! <SigRead>
Signal.read         [a] : Signal a -w-> a ! <SigRead>
Signal.write        [a] : (Signal a, a) -w-> Unit ! <SigWrite>

Fsm.new     [s, e, c] : FsmDef s e c -w-> Machine s e c ! <FsmRead>        -- allocate or reuse the next machine slot
Fsm.state   [s, e, c] : Machine s e c -w-> s ! <FsmRead>
Fsm.ctx     [s, e, c] : Machine s e c -w-> c ! <FsmRead>
Fsm.send    [s, e, c] : (Machine s e c, e) -w-> Unit ! <FsmSend>
Fsm.onEnter [s, e, c] : (Machine s e c, (s -w-> Bool ! <>), (Unit -w-> Unit ! H)) -w-> Unit ! <FsmRead>

Comp.instance  [p] : (Str, Str, (p -w-> VNode ! <SigRead, FsmRead>), p) -w-> VNode ! <SigRead, FsmRead>
Comp.lifecycle [t] : ((Unit -w-> t ! H), (t -1-> Unit ! H)) -w-> Unit ! <SigRead>
Node.ref           : Str -w-> NodeRef ! <SigRead>                          -- label of a node of the current instance

showInt : Int -w-> Str ! <>      showBool : Bool -w-> Str ! <>      showMoney : Money -w-> Str ! <>
strContains : (Str, Str) -w-> Bool ! <>
```

Three families are generated per type rather than written once, because they are type-directed: `decode[t] : Str -w-> Option t ! <>`, a total structural decoder of JSON text for t built from records, lists, options, base types and guarded types (None on any mismatch, including a failed guard); its inverse `encode[t] : t -w-> Str ! <>`; and `guard_T : B -w-> T + B ! <>` for each refined or guarded type T over base B (left: the refined value; right: the offending value). The surface `show` in text interpolation resolves to showInt, showBool or the identity by the type of its argument.

All primitives above are implemented by the reference runtime (2.7) and by aura-runtime; they are typed by these signatures and have no core definition. The mutable cell of a signal and the record of a machine live inside the runtime.

## B.3 Elaboration table

One entry per production of Appendix A. `[e]` is the elaboration of e; component C is being elaborated; lists of children are concatenated.

| Surface construct | Elaborates to |
|---|---|
| theme T { ... } | No core term. A compile-time token table per theme, consumed by aura-a11y and the CSS emitter. |
| module-scope signal x : t = e | def x$sig() : Signal t ! <SigRead> = Signal.global("module.x", [e]) |
| module-scope derive d : t = e | def d$sig() : Signal t ! <SigRead> = Signal.globalDerive("module.d", fn(u: Unit) => [e]) |
| component C { props P ... } | def C$core(p : Record(P)) : VNode ! <SigRead, FsmRead> = nested lets for the signals in source order, then the derived signals in a topological order of the template graph (ties by source order; all signal names of a component are in scope throughout it, and signal initialisers are checked at the empty row), then the machines, reactions and lifecycle, then the render expression. If some prop is refined or guarded, also def C(q : Record(P_base)) : VNode ! <SigRead, FsmRead>, which guards those props and calls C$core or the fallback (row "guard insertion"). |
| export component C | As above; additionally the generator emits the host wrapper and declaration file (Part VIII). No further core term. |
| prop x : t, x? : t, tagged | Field x of Record(P) of type t (Option t when optional). A tag only adds an entry to the tag table. |
| signal prop p : read t / write t | Field p of type Signal t. The mode is a surface property checked by aura-elab (UI-406). |
| signal x : t = e (component) | let x:w = Signal.new[t]([e]) in ... |
| derive d : t = e (component) | let d:w = Signal.derive[t](fn(u: Unit) => [e]) in ... ; the thunk is checked at the closed row <SigRead>. |
| machine m : F | let m:w = Fsm.new(F$def) in ... |
| on m enter P => e | let _ = Fsm.onEnter(m, fn(s) => [s matches P], fn(u: Unit) => [e]) in ... |
| mount => e1 unmount (x) => e2 | let _ = Comp.lifecycle(fn(u: Unit) => [e1], fn(x:1 t) => [e2]) in ... ; t is the type of e1. |
| a11y { ... } | No core term. An entry in the signature table (5.4). |
| style { @n { ... } } | No core term. The class string "aura-C-n" on the Element of node n; the rule goes to the style table. |
| extern style @n "cls" | The class string of node n is "cls". |
| degradation { ... } | No core term of its own; consumed by guard insertion. |
| render clauses | With `when`: match Fsm.state(m) with the clause patterns in order, a clause without `when` as wildcard. A single clause without `when`: its vnode. |
| <t @n a1 .. ak> c1 .. cj </t>, t an element | [ Element "t" [attributes] [handlers] "aura-C-n" ([c1] ++ ... ++ [cj]) ]; the class is "" without a label. |
| attribute name="lit" | ("name", AStr "lit") |
| attribute name={e} | ("name", AStr / AInt / ABool / ARef [e]) by the type of e. |
| event attribute onX={e} | ("onX", fn(p: Payload) => match p with the constructor of the event's payload type: apply [e] to the payload; other constructors: unit). A Unit-typed e for a Unit-payload event is used as the body. |
| "lit" in child position | [ Text "lit" ] |
| {e} in child position | [ Text (show [e]) ] |
| if e { cs } else { ds } | if [e] then [cs] else [ds] ; without else, the empty list. |
| match e { p1 => { cs1 } ... } | match [e] with p1 => [cs1] ... end |
| for x in e key k { cs } | [ Keyed (map (fn(x) => (show [k], [cs])) [e]) ] |
| <slot/> | The field children : List VNode that a component with a slot has in Record(P). |
| <D a1 .. ak signal q = x> cs </D>, D an AURA component | [ Comp.instance("site", key, D or D$core, { a1 = [e1], ..., q = x, children = [cs] }) ]; site is the call-site index within C; key is "" outside a `for`. D$core is called when every refined argument is statically refined, D otherwise. |
| <D ...> cs </D>, D an extern component | [ Extern "module#D" [attributes] [handlers] [cs] ] |
| extern component D from "m" { ... } | No core term. Prop types for checking call sites; a trusted entry in the signature table. |
| fsm F { ... } | Datatype F$State (one constructor per state); datatype F$Event (one constructor per declared event, with its payload, plus one internal constructor per `after` transition); record type F$Ctx; def F$def : FsmDef F$State F$Event F$Ctx with init the first state, ctx0 the field initialisers, delta a total match on (state, event) whose arms try the transitions of that pair in declaration order --- `if [guard] then Some (target, [actions applied to c], reset?) else` the next, ending in None --- timers from the `after` transitions, invariants from the invariants block. |
| event E(t); trigger E(x); when g; set f = e; reset c; invariant | Parts of F$def as described: constructor payload; binder in the arm; guard condition; record update of c; the Bool of the result; an entry of invariants. |
| fsm C = A \|\| B sync { ... } | C$State = (A$State, B$State); C$Event with one constructor per event name of the union; C$Ctx = (A$Ctx, B$Ctx); C$def whose delta implements 4.3: a synchronised event applies both deltas and yields Some only if both do; any other event applies the delta of its owner. |
| telemetry T { event "e" { fs } } | Record type T$e; def emit$T$e(r : T$e) : Unit ! <Telemetry>, or emit$T$e(cap : Cap[Consent], r : T$e) when some field is pii; the body builds the TelemetryRecord and performs Telemetry.emit. |
| guard insertion for prop x : T of C | In def C: match guard_T(q.x) with: left v => continue with x = v; right raw => let _ = emit aura.degradation in --- for `fallback value e`: continue with x = [e] with `it` bound to raw; for `fallback render V`: return [V]. The match is exhaustive, which is Theorem 6.1. |
| read x | Signal.read(x); for a module-scope signal Signal.read(x$sig()). |
| x := e | Signal.write(x, [e]) |
| send m.E, send m.E(e) | Fsm.send(m, E) ; Fsm.send(m, E [e]) |
| m is P | match Fsm.state(m) with P => true, _ => false end |
| m.ctx.f | Field f of Fsm.ctx(m) |
| emit T."e" { f1 = e1, ... } | emit$T$e({ f1 = [e1], ... }), with the unique in-scope Cap[Consent] as first argument when the event has pii fields. |
| @n | Node.ref("n") |
| { f1 = e1, ... } ; e.f ; record type | Right-nested pairs in field-declaration order; the corresponding projection; the corresponding pair type. |
| e1 ; e2 | let _ = [e1] in [e2] |
| it | The variable bound to the offending value by guard insertion. |
| binders of token types | Elaborated at multiplicity 1 regardless of usage (2.3). |

## B.4 Guarded types and the tag table

| Type | Base | Condition | Decided by | Tag |
|---|---|---|---|---|
| Percentage | Int | 0 <= x and x <= 100 | phi-0 statically; guard_T at boundaries | cosmetic |
| any refinement {x: B \| p} written by the user | B | p, in phi-0 | phi-0 statically; guard_T at boundaries | cosmetic unless the prop is `tagged` |
| NonEmptyStr | Str | length at least 1 | evaluation for literals; guard at boundaries; never a solver | a11y |
| Url | Str | absolute URL whose scheme is https, http, mailto or tel | evaluation for literals; guard at boundaries | security |
| Money | { minor : Int, currency : Str } | minor >= 0; currency is three upper-case letters | guard at boundaries | security |

Attribute typing: `href` and `src` take Url; `value` takes Str and `checked` takes Bool; an attribute counts as an accessible-name source only if its value is a non-empty literal or has type NonEmptyStr. Translation and Length remain ordinary library types (D11). A refinement tagged security or a11y must be fail_closed (UI-902).
