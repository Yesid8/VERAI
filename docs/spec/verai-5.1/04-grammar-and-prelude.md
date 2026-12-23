> VERAI 5.1 specification --- file 5 of 11. Index, reading order and cross-reference key: [README.md](README.md).

# APPENDIX A: SURFACE GRAMMAR AND ELABORATION (NORMATIVE, COMPLETE)

The surface syntax is ASCII. Notation: `X*` zero or more, `X+` one or more, `X?` optional; terminals in quotes. This grammar is the source of truth; crate verai-syntax mirrors it, and regression RV-06 checks that every program of Appendix E parses with it and that parse, print, parse is a fixpoint.

## A.1 Lexical structure

```
whitespace   spaces, tabs, newlines; insignificant except as separators
comment      '--' to end of line
ident        (lower | '_') (letter | digit | '_' | '\'')*        but not a keyword; '_' alone is the wildcard
tyid         upper (letter | digit | '_')*                       but not a reserved type name
intlit       digit+                                              decimal, arbitrary precision; no sign
strlit       '"' (char | '\"' | '\\' | '\n' | '\t' | '\u{' hex+ '}')* '"'
char         any character except '"', '\' and a line break
hole         '?' ident                                           TCLP sessions only (Part V)
mult         '0' | '1' | 'w'
```

Keywords: `affine alias decreases def do effect else end false fn forall get handle handler if in let match multishot new permission primitive put resume return row then total true type unfold w with`.

Reserved type names: `Int Bool Str Unit Ref Cap Hnd Cont`.

`0` and `1` are multiplicities only directly after the `:` of a binder; everywhere else they are integer literals. `w` is a keyword so that it can never be read as a type variable.

The punctuation and operator tokens are the quoted terminals of A.2 to A.6 that contain neither a letter nor `_`; where one is a prefix of another, the longest match is taken, and `--` always starts a comment.

Lexical details. Characters outside ASCII may appear only in comments and in string literals; anywhere else they are unexpected characters (E-101). A carriage return is whitespace. A string literal does not span lines: a line break or the end of input before its closing quote is E-102, as is any escape not listed above. The digits of `\u{...}` must name a Unicode scalar value (E-102 otherwise). A `?` that no `ident` follows is an unexpected character (E-101); a hole named by a keyword is E-105.

## A.2 Declarations

```
program    ::= decl*
decl       ::= typedecl | aliasdecl | effectdecl | permdecl | primdecl | defdecl

typedecl   ::= 'affine'? 'type' tyid ident* ('=' ctor ('|' ctor)*)?
ctor       ::= tyid ('(' ty (',' ty)* ')')?
aliasdecl  ::= 'alias' tyid ident* '=' ty
effectdecl ::= 'multishot'? 'effect' tyid '{' opsig (';' opsig)* '}'
opsig      ::= ident ':' tyapp '->' ty
permdecl   ::= 'permission' tyid
primdecl   ::= 'primitive' ident tparams? '(' params? ')' ':' ty ('!' row)?

defdecl    ::= 'total'? 'def' ident tparams? '(' params? ')' ':' ty ('!' row)?
               ('decreases' pterm)? '=' expr
tparams    ::= '[' tparam (',' tparam)* ']'
tparam     ::= ident | 'row' ident | 'multishot' 'row' ident
params     ::= param (',' param)*
param      ::= ident ':' mult? ty
```

- A `type` declaration introduces a datatype. The identifiers after the name are its type parameters. Without a constructor list the type is abstract; abstract types can be declared only in the prelude (Appendix P). A type with a field of ceiling 1 must be `affine` (E-308).
- A `primitive` declaration gives the type of an operation implemented by the interpreter or by a host (H.5). It has a signature and no body. Like abstract types, primitives can be declared only in the prelude and in a host's prelude extension; elsewhere the declaration is rejected (E-103).
- An `alias` is a transparent abbreviation, expanded before checking. Its arguments keep their meaning: when what the alias stands for binds a name that an argument mentions, the binder is renamed. Record types are written through aliases or inline.
- A `def` carries its full signature. The result type is mandatory; an omitted row is `<>`. An empty parameter list stands for a single parameter `_: Unit`, and a call with an empty argument list passes the unit value.
- Declarations may appear in any order and are mutually visible. Names are unique per kind (E-203): definitions and primitives are one kind, since a call does not say which of them it names; types, constructors, effects, the operations of one effect, and permissions are one kind each.

## A.3 Types and rows

```
ty      ::= '(' fparams ')' '->' ty ('!' row)?            function type
          | tyapp '-' mult '->' ty ('!' row)?             unary sugar:  t -m-> s ! eps  =  (_:m t) -> s ! eps
          | tyapp
fparams ::= fparam (',' fparam)*
fparam  ::= ident ':' mult? ty | ty
tyapp   ::= tyid tyatom* | 'Ref' tyatom | tyatom
tyatom  ::= 'Int' | 'Bool' | 'Str' | 'Unit'
          | tyid                                           datatype or alias with no arguments
          | ident                                          type variable
          | 'Cap' '[' tyid ']'
          | 'Hnd' '(' tyid ',' ty ',' ty ',' row ')'
          | 'Cont' '[' mult ']' '(' ty ',' ty ',' row ')'   mult is 1 or w
          | '(' ty ')'
          | '(' ty ',' ty (',' ty)* ')'                    pair; (a, b, c) = (a, (b, c))
          | '{' ident ':' ty '|' pred '}'                  refinement
          | '{' ident ':' ty (',' ident ':' ty)* '}'       record

row     ::= '<' '>'
          | '<' tyid (',' tyid)* ('|' ident)? '>'
          | ident                                          a row variable alone
```

A parenthesised list followed by `->` is a parameter list; otherwise it is a pair type or a parenthesised type. After the first `ident ':' ty` inside braces, `|` makes a refinement and `,` or `}` makes a record. A record type denotes right-nested pairs of its field types in the written order; two record types with different field names, or with the same fields in different orders, are different types (E-401), although they may denote the same pairs. A record type and the pair type that it denotes are also different types: neither can be used where the other is expected, and a pair expression does not make a record. A pair pattern does take a record apart, field by field in the written order; if it has fewer components than the record has fields, its last one is the record of the fields that remain. The difference exists only in the surface language: in the core all of them are pairs. Function types are right-nested: `(a) -> (b) -> c` is a function returning a function.

## A.4 Expressions

Lowest precedence first. `let`, `if`, `fn`, `match` arms and handler clauses extend as far to the right as possible.

```
expr    ::= 'let' letlhs '=' expr 'in' expr
          | 'if' expr 'then' expr 'else' expr
          | 'match' expr 'with' ('|' pat '=>' expr)+ 'end'
          | 'fn' '(' params ')' (':' ty ('!' row)?)? '=>' expr
          | 'handle' expr 'with' expr
          | seq
letlhs  ::= (ident | '_') (':' mult? ty?)?                 after ':' at least one of mult, ty
          | '(' ident ',' ident ')'
seq     ::= or (';' expr)?                                 e1 ; e2  =  let _ = e1 in e2
or      ::= and ('||' and)*
and     ::= cmp ('&&' cmp)*
cmp     ::= add (('=' | '!=' | '<' | '<=' | '>' | '>=') add)?
add     ::= mul (('+' | '-' | '++') mul)*                  left associative
mul     ::= unary (('*' | '/' | '%') unary)*               left associative
unary   ::= '!' unary | '-' unary | postfix
postfix ::= primary suffix*
suffix  ::= '(' args? ')' | '[' tyargs ']' | '.' ident
args    ::= expr (',' expr)*
tyargs  ::= ty (',' ty)* (';' row (',' row)*)? | ';' row (',' row)*

primary ::= ident | intlit | strlit | 'true' | 'false'
          | tyid ('(' args ')')?                           constructor application
          | '(' ')'                                        unit
          | '(' expr ')'
          | '(' expr ',' expr (',' expr)* ')'              pair; nests to the right
          | '{' ident '=' expr (',' ident '=' expr)* '}'   record
          | 'do' tyid '.' ident doarg
          | 'resume' ident '(' expr ')'
          | 'new' '(' expr ')' | 'get' '(' expr ')' | 'put' '(' expr ',' expr ')'
          | 'unfold' ident '(' pterm (',' pterm)* ')'
          | 'handler' tyid '{' '|' 'return' '(' ident ')' '=>' expr
                               ('|' ident '(' ident ',' ident ')' '=>' expr)* '}'
          | hole
doarg   ::= ident suffix* | primary                      an ident takes every suffix that follows it
```

Function parameters in `fn` always carry their types. If the row or the result type of an `fn` is not written, it is that of the body. This differs from a `def`, where an omitted row is `<>` (A.2): the row of a `def` is a promise to its callers, and that of an `fn` is compared with what its place expects.

The argument of `do` is a `doarg`. If it begins with an identifier, it includes every call, field and type argument that follows: `do Choice.pick xs` passes `xs`, `do Choice.pick upTo(4)` passes `upTo(4)`, and `do Log.write r.body` passes `r.body`. Any other argument is a primary and ends where the primary ends, so a suffix after it applies to the result of the operation: `do Counter.tick ()` passes `()`, `do Choice.pick Cons(1, Nil)` passes the list, and `do Fetch.request (r).body` is the field `body` of the result, `(do Fetch.request (r)).body`. Parentheses give the other reading in each case: `(do E.op f)(4)`, `do Fetch.request ((r).body)`.

## A.5 Patterns

```
pat ::= ident | '_' | intlit | strlit | 'true' | 'false'
      | tyid ('(' pat (',' pat)* ')')?
      | '(' ')'
      | '(' pat ',' pat (',' pat)* ')'
```

Patterns may nest in the surface language. A variable may occur at most once in a pattern (E-203).

## A.6 Predicates

Used inside refinement braces, after `decreases`, and as the arguments of `unfold`. They are the surface form of Definition 4.2.

```
pred   ::= pimp
pimp   ::= por ('==>' pimp)?                               right associative
por    ::= pand ('||' pand)*
pand   ::= pnot ('&&' pnot)*
pnot   ::= '!' pnot | patom
patom  ::= pterm (('=' | '!=' | '<' | '<=' | '>' | '>=') pterm)?
         | 'forall' ident 'in' '[' intlit ',' intlit ')' '.' pred
         | '(' pred ')'
pterm  ::= pmul (('+' | '-') pmul)*
pmul   ::= punary (('*' | '/' | '%') punary)*
punary ::= '-' punary | pprim
pprim  ::= ident | intlit | strlit | 'true' | 'false' | '(' ')'
         | ident '(' pterm (',' pterm)* ')'                total function or reflected primitive
         | tyid ('(' pterm (',' pterm)* ')')?
         | '(' pterm ')' | '(' pterm ',' pterm ')'
         | 'if' pred 'then' pterm 'else' pterm
```

A parenthesised `patom` is read as a term when it can be and as a parenthesised predicate otherwise. A `patom` that is a single `pterm` must have sort Bool. Linearity (one operand of `*` a literal; the right operand of `/` and `%` a non-zero literal) is checked after parsing (E-503).

Syntax errors. Where no production of A.2 to A.6 can continue, the error is E-104 if the input ends while a `(`, `[` or `{` is open, or if the token is a `)`, `]` or `}` that does not close the innermost one open (the `[` and `)` of a `forall` interval are not brackets for this purpose), and also if the token after the last arm of a `match` is not `end`. It is E-105 if the token is a keyword or a reserved type name where the grammar expects a name: of a declaration, definition, parameter, type parameter, constructor, field, effect, operation, permission, binder or row variable. Otherwise it is E-103, and the message says what was expected. A program with a lexical error (A.1) is not parsed, so only the lexical errors are reported.

Nesting limit. A phrase is a part of a program derived from `expr`, `ty`, `pat`, `pred` or `pterm`, or from a nonterminal through which they derive their alternatives (`seq` to `primary` and `doarg`, `tyapp` and `tyatom`, `pimp` to `patom`, `pmul` to `pprim`). Each application of a binary operator, read with the associativity given above, and each `suffix` of a `postfix` or a `doarg` is a phrase of its own; phrases that span the same tokens are one phrase. The nesting depth of a program is the largest number of its phrases that can be listed so that each lies strictly inside the one before; `((x))` has depth 3, and so does `let a = 1 in let b = 2 in x`. A program whose nesting depth exceeds 1024 is rejected with E-107, once for each declaration that nests that deep. Reading a declaration from left to right, its depth exceeds the limit at the first token after which every declaration that begins with the tokens read so far nests more than 1024 deep: 1024 times `(` can still become a declaration of depth 1024, since the innermost pair can be the phrase `()`, and a 1025th `(` exceeds the limit. The first fault of a declaration is the one reported: E-107 at that token if it comes before the token at which no production can continue, and the syntax error otherwise. Lists are not nesting: a call may have any number of arguments, a `match` any number of arms, a program any number of declarations.

## A.7 Elaboration to the core

Elaboration is type-directed: it runs together with bidirectional type inference over the surface program and produces core terms, which the core checker then checks independently (H.4). Its steps:

1. **Resolution.** Variables, top-level names, constructors, effects and operations, types, permissions; aliases are expanded. Unbound names are E-201 and E-202.
2. **Desugaring.**

   | Surface | Core |
   |---|---|
   | `e1 ; e2` | `let _ = e1 in e2` |
   | `e1 && e2`, `e1 \|\| e2` | `if e1 then e2 else false`, `if e1 then true else e2` |
   | `! e`, `- e`, binary operators | applications of the primitives of Appendix P |
   | `let (x, y) = e1 in e2` | `match e1 with (x, y) => e2` |
   | `(e1, e2, e3)` | `(e1, (e2, e3))` |
   | record literal, checked against or synthesising a record type | right-nested pairs in the order of that type's fields; a missing, extra or duplicated field is E-204 |
   | `e.f` | the projection of field f from the record type of e, as nested pair matches |
   | `f()`, empty parameter list | `f(())`, one parameter `_: Unit` |
   | `forall i in [n1, n2). phi` | the conjunction of the instances (4.6); E-506 |
   | `t -m-> s ! eps` | `(_:m t) -> s ! eps` |

3. **A-normalisation.** Every operand that is not an atom is bound by a fresh `let`, in left-to-right order of the source. Operands are: arguments of applications, constructors, pairs, primitives, `do`, `resume`, `new`, `get`, `put`; the handler in `handle`; the scrutinee of `match`; the condition of `if`. The bindings that the bound expression of a `let` needs come before that `let`, in the same order, so that what the program knows of them is still known in its body. If the `let` has multiplicity 0, so have they, whatever multiplicity is written inside: what an erased binding needs is erased with it. So `let _:0 = lemma(n - 1) in e` binds `n - 1` at 0, and `let x:0 = (print(s, c); 5) in e` is E-309.
4. **Multiplicities.** A binder without a written multiplicity gets the ceiling of its type (Definition 2.2). This applies to source binders and to the fresh binders of step 3.
5. **Patterns.** Nested patterns are compiled to nested core matches, one constructor level at a time, left to right. A match is rejected if some value of the scrutinee type matches no arm (E-207); an arm that no value can reach is the warning W-208. Literal patterns on Int and Str need a wildcard or variable arm to be exhaustive. When the variable of an arm stands for a once-only value that the comparison with earlier arms has already used, the elaborator builds that value again from its parts, and binds the variable to the result. That is so for a value of an affine datatype, which a match consumes (B.4), and for a pair or a record with a once-only component, which has no tag but which (MatchPair) uses, wherever they are inside the scrutinee.
6. **Instantiation.** A use of a polymorphic name without explicit arguments is given them by unification against the expected type and its argument types, in that order; if they are not determined the program is rejected: E-406 for a definition or a primitive, E-205 for a constructor. An argument inferred from the expected type is that type, refinement included. One inferred from an argument is the base type, without its refinement, except inside an invariant position (C.6), where the type must be equal. The content type of `new` is inferred in the same way. So `let xs = Cons(n, Nil) in ...` with `n: Nat` gives `xs: List Int`, and `List Nat` needs an annotation. A row argument is the least row that contains what the arguments require.
7. **Types that the core needs.** The core has no rule that synthesises a type for `let`, `if`, `match`, a handler or a constructor of a datatype with parameters. Where one of them is bound by a `let`, the elaborator writes the type that it inferred at the binder.

The elaborator is total and, when it does not report an error, its output is accepted by the core checker; property test PT-1 holds it to that.

# APPENDIX P: PRELUDE AND PRIMITIVES (NORMATIVE, COMPLETE)

## P.1 Prelude declarations

```
type Option a = None | Some(a)
type List a   = Nil | Cons(a, List a)
type Either a b = Left(a) | Right(b)
alias Nat = {n: Int | n >= 0}

affine type FileH                      -- abstract: an open file

permission Console
permission FS
permission Clock

primitive strLen(s: Str) : Nat
primitive intToStr(n: Int) : Str
primitive absurd[a](u: {u: Unit | false}) : a

primitive print(s: Str, c: Cap[Console]) : Unit ! <IO>
primitive readLine(c: Cap[Console]) : Str ! <IO>
primitive now(c: Cap[Clock]) : Int ! <IO>
primitive openFile(path: Str, c: Cap[FS]) : FileH ! <IO>
primitive createFile(path: Str, c: Cap[FS]) : FileH ! <IO>
primitive readFile(h: FileH) : (Str, FileH) ! <IO>
primitive writeFile(h: FileH, s: Str) : FileH ! <IO>
primitive closeFile(h: FileH) : Unit ! <IO>
```

There is one `primitive` declaration for each primitive of P.3 and P.4 that has a name. The operators of A.4 are part of the language and have no declaration: the elaborator binds them to the rows of P.3.

A host that embeds the interpreter may add declarations to the prelude: abstract types, affine or not, permissions, and primitives with their types (H.5). The AURA runtime does so for its tokens. Added primitives are in the trusted base.

## P.2 Equality types

`=` and `!=` are defined on **equality types**: Int, Bool, Str, Unit, pairs of equality types, and non-affine datatypes with constructors, whose fields are equality types when applied to equality types. An abstract type is not one: nobody but the host can compare its values. A type variable is not an equality type; polymorphic code that needs equality takes a comparison function. Using `=` at any other type is E-408.

## P.3 Pure primitives

All have row `<>` and are callable from total functions. Their parameters have the ceiling of their types, which is w (A.7, step 4), as those of any other primitive. The operands of an operator are the exception: an operator uses each of them once, so its parameters have multiplicity 1, and with `x:1 Int`, `x + 1` is accepted and `x + x` is E-301. "Reflection" is the predicate term used for H2 (4.2); UF means an uninterpreted function symbol. Those of the operators, `mul`, `div`, `mod` and `strConcat`, are written here with a name for the reader only: no definition of a program is the same symbol, even if it has that name (4.7).

| Surface | Type | Reflection | Runtime precondition |
|---|---|---|---|
| `x + y` | `(Int, Int) -> Int` | `x + y` | |
| `x - y` | `(Int, Int) -> Int` | `x - y` | |
| `- x` | `(Int) -> Int` | `- x` | |
| `x * y` | `(Int, Int) -> Int` | `x * y` if an operand is a literal, else UF `mul(x, y)` | |
| `x / y` | `(x: Int, y: {d: Int \| d != 0}) -> Int` | `x / y` if y is a literal, else UF `div(x, y)` | y != 0 |
| `x % y` | `(x: Int, y: {d: Int \| d != 0}) -> Int` | `x % y` if y is a literal, else UF `mod(x, y)` | y != 0 |
| `x < y`, `<=`, `>`, `>=` | `(Int, Int) -> Bool` | the comparison | |
| `x = y`, `x != y` | `(t, t) -> Bool`, t an equality type | the (dis)equality | |
| `! b` | `(Bool) -> Bool` | `! b` | |
| `s ++ t` | `(Str, Str) -> Str` | UF `strConcat(s, t)` | |
| `strLen(s)` | `(Str) -> Nat` | UF `strLen(s)` | |
| `intToStr(n)` | `(Int) -> Str` | UF `intToStr(n)` | |
| `absurd[a](u)` | `(u: {u: Unit \| false}) -> a` | none | never satisfied |

Integer division and modulus are those of SMT-LIB: for y != 0, `x = y * (x / y) + (x % y)` and `0 <= x % y < |y|`. Integers are arbitrary precision; there is no overflow. A natural number is an integer with a proof obligation, so `a - b` on naturals is an Int, and using it as a Nat requires `a >= b` to be provable.

`absurd` marks code the contract makes unreachable: calling it requires proving `false` from the hypotheses, which succeeds exactly when the path is dead.

## P.4 Primitives with effects

| Name | Type | Consumes | Fails with |
|---|---|---|---|
| `print` | `(s: Str, c: Cap[Console]) -> Unit ! <IO>` | | |
| `readLine` | `(c: Cap[Console]) -> Str ! <IO>` | | E-901 at end of input |
| `now` | `(c: Cap[Clock]) -> Int ! <IO>` | | |
| `openFile` | `(path: Str, c: Cap[FS]) -> FileH ! <IO>` | | E-901 if the file does not exist or cannot be opened |
| `createFile` | `(path: Str, c: Cap[FS]) -> FileH ! <IO>` | | E-901 if the file cannot be written |
| `readFile` | `(h: FileH) -> (Str, FileH) ! <IO>` | h; returns a fresh handle | E-901 |
| `writeFile` | `(h: FileH, s: Str) -> FileH ! <IO>` | h; returns a fresh handle | E-901 |
| `closeFile` | `(h: FileH) -> Unit ! <IO>` | h | |

What each one does outside the program:

- `print` writes `s` and a line break. `readLine` returns the next line without its line break.
- `now` returns the milliseconds since the start of 1970 (UTC).
- `openFile` opens a file that exists for reading and writing; if the file cannot be written, it is opened for reading only. `createFile` creates a file, or empties it if it exists, and opens it for reading and writing.
- `readFile` returns the whole content, which must be UTF-8 text. `writeFile` replaces the whole content by `s`.

`new`, `get` and `put` are syntax, typed by rules (New), (Get), (Put), with row `<ST>`.

An I/O failure is a trap (E-901), not a value: an optional file handle would be a once-only type argument, which D13 excludes. This is a stated limitation of the phase, not a design position.

## P.5 Unchecked mode

`veraic run --unchecked` runs a program without refinement obligations. At stage 1 of Annex I there is no checker, and it runs every program that passes elaboration (A.7); from stage 2 on, the program must also have passed the checker in mode NoRefinements. In this mode a primitive whose parameter type is refined checks that refinement at runtime and traps with E-904 when it fails: division and modulus by zero, and any call of `absurd`. For a primitive of a host, the host makes that check (H.5). Refinements on user-defined functions are not checked at runtime. With refinement checking on, E-904 is unreachable (Claim V1).
