# DECISIONS.md — append-only decision log (required by spec §H.0)

Format per entry: date, ID, one-paragraph decision, alternatives considered,
spec section affected. Typing/reduction semantics decisions are MANDATORY here.

## D-000 (2026-06-09) — Repo bootstrap
Normative sources: docs/spec/VERAI_5_0_SPEC.md (language + Annex H/I).
AURA_3_0_SPEC.md is the NEXT phase; do not implement until VERAI M2 exit.
The design Decision Register D1-D12 lives in the spec Part 0 and is not
repeated here; this log records IMPLEMENTATION decisions only.

## D-001 (2026-11-23) — AURA 3.1 supersedes AURA 3.0; staged start (amends D-000)
Owner decision: the project is in planning with nothing implemented, so the rule
"do not implement AURA until VERAI M2 exit" is replaced. Normative AURA source is
now docs/spec/aura-3.1/ (start at README.md); docs/spec/AURA_3_0_SPEC.md is kept
for history only. Stage S of AURA 3.1 (syntax, machines, style and accessibility,
runtime, generators; no dependency on verai-types or verai-smt) may start at
VERAI M0 exit. Stage E (elaboration, refinements, tokens, degradation, telemetry,
TCLP-UI, UC-1) starts at the later of VERAI M2 exit and a green S-gate.
Alternatives considered: keep D-000 and run Stage S after M2 (same work, final
gate about 13 weeks later on the two-stream calendar). Spec section affected:
AURA 3.1 Annex I.1, Annex H.0. The VERAI M0 kickoff instruction "do not touch
anything of AURA" is unchanged: Stage S starts after M0.

## D-002 (2026-11-24) — VERAI 5.1 supersedes VERAI 5.0; stages without dates
Owner decision: the project is developed as open source by volunteers, at hobby pace, with a
complete specification as the fixed target. Normative VERAI source is now docs/spec/verai-5.1/
(start at README.md); docs/spec/VERAI_5_0_SPEC.md is kept for history only. The review that
motivated the revision is Revision_VERAI_5_0.md (22 findings, RV-01..RV-22). The 26-week plan of
5.0 Annex I is withdrawn; work proceeds by stages 0-5 of 5.1 Annex I, whose order is normative and
which carry no dates. Alternatives considered: patch 5.0 in place as problems are met during
implementation (rejected: three of the findings are soundness holes in rules that stage 2 would
implement as written). Spec sections affected: all.
Follow-ups not yet done: CLAUDE.md, KICKOFF_PROMPT.md and STATUS.md in this repository still
describe VERAI 5.0 and its week-based milestones (the 5.1 text for CLAUDE.md is in Annex H.10);
AURA 3.1 still elaborates into the 5.0 surface (the changes it needs are listed in VERAI 5.1,
section 0.4, and are to be applied as AURA 3.2).

## D-003 (2026-11-24) — AURA 3.2 supersedes AURA 3.1; repository files moved to 5.1 / 3.2
Normative AURA source is now docs/spec/aura-3.2/ (start at README.md); docs/spec/aura-3.1/ and
docs/spec/AURA_3_0_SPEC.md are kept for history only (now under docs/spec/archive/). AURA 3.2 aligns AURA with VERAI 5.1 (tokens
are affine types of the core), applies the five comments of an external review (dependency on
VERAI reduced to the parser; responsive geometry variants; a syntax pilot before the grammar
freezes; the synchronous-rendering limitation recorded; the accessibility tables verified), and
replaces the plan in weeks by milestones in order, without dates. This supersedes the schedule
part of D-001: AURA Stage S may start when VERAI stage 0 is green, Stage E when VERAI stage 3 and
the S-gate are green.
CLAUDE.md, STATUS.md and KICKOFF_PROMPT.md were rewritten for VERAI 5.1 / AURA 3.2 and stage 0;
CONTRIBUTING.md was added. This closes the follow-ups listed under D-002.
Corrections made to VERAI 5.1 on the same day, before any code: a `primitive` declaration form was
added to its grammar (Appendix A.2), because the prelude and host extensions need to declare the
types of primitives and 5.1 as first written had no syntax for it.
Alternatives considered: keep AURA 3.1 and patch it during implementation (rejected: its Appendix B
was written in VERAI 5.0 syntax and its lifecycle primitive is ill-typed under 5.1).
Still open, for the owners: licence; who may merge to docs/spec; experiment baselines and models.

## D-004 (2026-11-28) — Repository layout at first commit
The repository is github.com/Yesid8/VERAI, one repository for both VERAI and AURA (AURA's crates
live in the same cargo workspace and use VERAI's by path). Superseded specifications
(VERAI_5_0_SPEC.md, AURA_3_0_SPEC.md, aura-3.1/) were moved to docs/spec/archive/ so that neither
people nor agents read them as normative; earlier entries of this log that name them at
docs/spec/ refer to those files. The review of VERAI 5.0 is at docs/reviews/. A root README.md and
a .gitignore were added. The licence is still an open owner decision: the repository is public and
its README says that no rights are granted until a licence file is added.

## D-005 (2026-11-28) — Diagnostic types live in verai-syntax; spans are byte offsets with a file id
Task S0-01 (#1). `Span`, `Code` and `Diag` (H.2) are defined in verai-syntax and re-exported from its
root. It is the crate every other VERAI crate depends on, and the only VERAI crate AURA's Stage S may
depend on, so AURA's front end gets the same `Diag` without a further dependency. A `Span` is a
half-open range of byte offsets into one source file, named by a `FileId`, because a program is the
prelude followed by the files given on the command line (H.1); TCLP reports character offsets within
the candidate text (F.1) and converts at its boundary. A diagnostic's severity is fixed by its code
(only W-208 is a warning, F.5), so `Diag` has no way to set it separately. `Code` mirrors F.5 row by
row, including each row's meaning verbatim, and a test compares it with the document until
`veraic doc-check` (S0-10) covers the table.
Alternatives considered: a ninth crate `verai-diag` (rejected: H.1 fixes the eight crates of the
workspace); defining the types in verai-core (rejected: verai-syntax must not depend on it, and AURA
Stage S may not); character offsets in spans (rejected: the lexer works on bytes, and converting is
cheap where TCLP needs it); a span without a file (rejected: diagnostics in the prelude and in
multi-file programs would be ambiguous). Spec sections affected: none (H.2 leaves field names and
derives to the contributor, and no section names the crate that owns them).

## D-006 (2026-11-29) — Lexical details that A.1 left open
Task S0-02 (#2). Writing the lexer needed five answers that A.1 did not give. They are now stated
in A.1, in the same change:
1. `char`, used by `strlit`, was undefined. It is any character except `"`, `\` and a line break,
   so a string literal does not span lines; a line break or the end of input before the closing
   quote is E-102.
2. "The surface syntax is ASCII" is read as: tokens are ASCII, and characters outside ASCII may
   appear in comments and string literals only (E-101 elsewhere). Requiring `\u{...}` for every
   accented letter of a user-facing string would make AURA's text content unreadable.
3. A carriage return is whitespace, so files with Windows line endings lex the same.
4. The digits of `\u{...}` must name a Unicode scalar value: surrogates and values above 10FFFF
   are E-102, because a `Str` value could not hold them.
5. A `?` that no `ident` follows is E-101. A hole named by a keyword (`?let`) is E-105, raised by
   the lexer because the hole is a single token; `?_` is not a hole, since `_` alone is the wildcard.
A.1 also now says where the punctuation tokens come from (the quoted terminals of A.2 to A.6,
longest match, `--` always a comment), which the lexer and `tools/grammar_check.py` already did.
The lexer reports every lexical error and goes on, and still produces a token for a malformed
string or hole, so that one run reports all errors and the parser can continue; this is an
implementation choice, not a rule of the language. `Lexed` keeps the spans of comments, which are
not tokens, for `veraic fmt` (S0-06). `lex_with_keywords` is the lexer's share of H.3 (a client
registers extra keywords); the `SyntaxExt` trait itself belongs to S0-03..S0-05.
Agreement with the recogniser: on the 20 blocks of Appendix E, the prelude P.1 and the 22 variants
of `tools/grammar_check.py`, the two lexers give the same 2,027 tokens (checked once with a throwaway script, not a
test yet: S0-08). On malformed input the recogniser is more permissive: it accepts an apostrophe in
a `tyid`, letters outside ASCII in names, strings that span lines and `?_`. That is a matter for #16
and S0-08, which compare the two on well-formed programs.
Alternatives considered: strings that span lines (rejected: an unclosed quote would swallow the
rest of the file and give one useless error); ASCII-only strings (rejected, point 2); E-101 for
`?let` (rejected: E-105 names the actual mistake); stopping at the first error (rejected: H.9 asks
for diagnostics, and a parser built on this needs the rest of the tokens).
Spec sections affected: A.1 (one line added to the lexical grammar, two paragraphs after it).

## D-007 (2026-12-04) — A nesting limit of 256, measured on the syntax tree, with its own code E-107
Task S0-A (#3). Appendix A said nothing about how deeply a program may nest, and a recursive-descent
parser, like every later pass that walks the tree (the drop of the tree included), exhausts its
stack on deep enough input, which is a crash rather than a diagnostic (H.9). A.6 now defines the
nesting depth of a program as the height of its tree of phrases (expressions, types, patterns,
predicates and terms; each operator application and each postfix suffix is a phrase; phrases with
the same tokens are one) and rejects a depth above 256 with E-107, a code added to the syntax group
of F.5 ("Nesting depth exceeds the limit"), once for each declaration that nests that deep. Chains
count: `let a = 1 in ...` and `a + b + ...` deepen the tree as nested parentheses do, because the
tree that later passes walk is as deep; lists (arguments, components, arms, declarations) do not.
The rule is exact, so the verdict does not depend on the implementation: verai-syntax measures each
finished declaration without recursion and rejects exactly the declarations deeper than 256. While
parsing, two caps keep the parser's stack bounded, each firing only when the depth already exceeds
the limit (a single chain longer than 256 links; a recursion deeper than 2 x 256 + 16 levels, since
a predicate and the term it consists of can take two levels for one phrase). A cap ends the
declaration, so a declaration that is too deep and also has a syntax error further on can get E-107
instead of the syntax error's code; A.6 allows either, and the golden tests of both codes use
declarations with one fault. The functions that parse text run on a thread with a 64 MiB stack
(reserved, committed only as used), on which a too-deep declaration is also dropped; an accepted
tree is at most 256 deep and safe on any thread. The value 256 follows common practice for parsers
(serde_json uses 128) and leaves room for long function bodies: a body of more than 255 `let`s or
`;`-statements in one chain is rejected and must be split.
Measured (2026-12-04, Windows x86-64, without optimisation unless stated; the smallest thread stack
on which the worst input runs, over the 27 kinds of nesting of tests/nesting.rs):
- at the limit 256: parsing an accepted program 6.5 MiB; parsing input of any depth, stopped
  by the caps, 14 MiB; dropping the deepest tree the caps let finish (a chain of 256 links at each
  of 526 levels of parentheses, rejected afterwards) 27 MiB; dropping an accepted tree on the
  caller's thread 131 KiB.
- the drop of that deepest tree grows with the square of the limit (about 2 x N x N levels of about
  200 bytes): 60 MiB at 384, 106 MiB at 512, 408 MiB at 1024 (316 MiB with optimisation). 256 is
  the largest round value that fits in the 64 MiB stack with a margin of two.
- at 1024 the rest would fit: parsing an accepted program 27 MiB, parsing stopped by the caps
  54 MiB (10 MiB to spare), dropping an accepted tree on the caller's thread 455 KiB.
Alternatives considered: no limit (rejected: a crash on hostile or generated input, and every later
pass inherits the problem); growing the stack on demand with a crate such as stacker (rejected: a
dependency with platform code, and later passes would need it too); limiting bracket nesting only,
with chains parsed by iteration (rejected: a 10,000-`let` chain parsed, then the caller's drop of
the tree overflowed; tried and measured); a C-style minimum ("an implementation accepts at least
256 levels") (rejected: the verdict would depend on the implementation); E-103 for this error (the
first version of this entry; the owners chose a code of its own on review); 1024 levels (asked for
by the owners on review, because lists written with `Cons` and sequential code count as nesting;
not adopted, because with this parser it does not fit in the stack, see the measurements; it
would need the parser to stop a chain inside deep brackets as soon as the depth already read
exceeds the limit, so that no tree much deeper than the limit is ever finished, and the decision is
the owners').
Known difference: tools/grammar_check.py does not apply the limit yet. Measured: it stops with a
RecursionError at 110 nested parentheses and at about 980 chained `let`s, and it accepts an operator
chain of any length (it reads one with a loop), so a sum of 300 terms is accepted by the recogniser
and rejected by the parser. This is resolved in S0-B (#6), whose comparison must either keep its
corpus within depth 100 or teach the recogniser the limit.
Spec sections affected: A.6 (new paragraph "Nesting limit"); F.5 (new row E-107).
Follow-up: #23 enforces the limit while parsing, so that the stack grows linearly, replaces
"either code" with the first fault from left to right, raises the limit to 1024 if half of the
stack stays free (otherwise to the largest value that leaves it free), and makes the recogniser
apply it. It must be resolved before the E-107 golden tests of S0-C (#9) are written.
Resolved by D-009 (2026-12-16), which replaces the limit of 256, the caps and "either code".

## D-008 (2026-12-04) — Which syntax error is E-103, E-104 or E-105
Task S0-A (#3). F.5 names the three codes but does not say which one a given error gets, and the
code is part of the verdict that the golden tests of S0-C (#9) check. A.6 now says: E-104 when the
input ends inside an open `(`, `[` or `{`, when a closer does not close the innermost open bracket
(the interval `[a, b)` of a `forall` is not a pair of brackets), and when the token after the last
arm of a `match` is not `end`; E-105 when a keyword or reserved type name stands where the grammar
expects a name (of a declaration, parameter, constructor, field, binder and so on); E-103 otherwise.
A program with a lexical error is not parsed, so only its lexical errors are reported. In
`(1 + )` the brackets balance and the error is E-103; in `g(1` the input ends inside `(` and it is
E-104. A keyword where an expression is expected (`if c then else 2`) is E-103, not E-105: a name
is one possibility there among many, and "keyword used as an identifier" would mislead.
Alternatives considered: checking the brackets of the whole token stream before parsing (rejected:
the interval `[0, 3)` of a `forall` is not balanced, and a separate pass gives worse messages);
E-105 for any keyword where an identifier could appear (rejected, above); reporting the parser's
errors after lexical ones (rejected: they would mostly repeat them).
Also in this task, not a decision: tools/grammar_check.py (and its copy aura-3.2/tools/verai_parse.py)
accepted three things A.1 to A.3 reject: `_` as an identifier, `multishot r` without `row` in a type
parameter, and `Cont[0]`. The comparison of the parser and the recogniser found the second; the
recogniser now follows the grammar in all three, and the comparison checks each.
Spec sections affected: A.6 (new paragraph "Syntax errors").

## D-009 (2026-12-16) — The nesting limit is enforced while reading, the first fault wins, 1024 levels
Task #23, the follow-up of D-007, whose points the owners approved in advance: the rule of the
first fault, the token at which the depth is exceeded, and the limit set by measurement.
The rule (A.6). Reading a declaration from left to right, its depth exceeds the limit at the first
token after which every declaration that begins with the tokens read so far nests more than the
limit. The first fault is the one reported: E-107 at that token if it comes before the token at
which no production can continue, the syntax error otherwise. This replaces D-007's "either code",
so a declaration has one verdict, which the golden tests of E-107 (S0-C, #9) can check. For
example, 1024 times `(` can still become a declaration of depth 1024 (the innermost pair can be the
phrase `()`), and a 1025th `(` exceeds the limit.
How verai-syntax computes it. The parser counts the phrases open around the current position, and
right after each token that makes a phrase certain it checks that phrase's depth: a token that opens
a phrase puts it one level below the open phrases, and one more level when every completion of the
phrase holds another (after `let`, `if`, `!`, `{`, but not after the `(` of `()`); an operator or a
postfix suffix encloses the phrase just read, which moves one level down, so the deepest level of
each finished phrase is kept; a token after which a phrase must follow (the `(` of `C(...)`) puts
that phrase one level down. So the parser stops at the token where the depth is exceeded, never
builds a tree deeper than the limit, and needs stack in proportion to the limit. The check of each
finished declaration and the two caps of D-007 are gone; a guard on the recursion of the `parse_*`
entry points remains (2 x limit + 64 entries), which the depth check makes unreachable.
Two consequences, which follow from A.6 ("the token at which no production can continue") and are
not choices: a `-` after a type commits to the unary arrow (no other production lets `-` follow a
type) and a `.` after an expression commits to a field, so a syntax error after them is found at the
next token. Before, the parser looked three tokens ahead at `-`, and the recogniser two at `.`, and
reported the error at the `-` or the `.`, after which the grammar can still continue.
The limit. Measured as in D-007 (2026-12-16, Windows x86-64; the smallest thread stack on which the
worst input of the 27 kinds of tests/nesting.rs runs), with the limit at 1024: without optimisation,
parsing an accepted program at the limit 27 MiB (a chain of `handler`s), input of any depth 27 MiB,
chains inside brackets 20 MiB, dropping an accepted tree on the caller's thread 455 KiB; with
optimisation about 5 MiB in every case. The cost is linear: 6.5 MiB without optimisation at 256.
27 MiB of the 64 MiB stack leaves 58 % free, more than half, so the limit is 1024.
The recogniser. tools/grammar_check.py, and its copy aura-3.2/tools/verai_parse.py, apply the same
limit and the same rule (a DepthError, E-107 at a token index). They keep the depth in the instance,
not in arguments, so that AURA's checker, which subclasses the recogniser and overrides some of its
methods, works unchanged; AURA's own constructs are not counted as phrases, which this task does not
settle. The recogniser's reading of a type that starts with `(` backtracked and took time
exponential in the depth (255 nested parentheses did not finish); it now reads the list as fparams
and decides at `->`, as the parser does, which accepts the same language. Its recursion limit is
raised for the deepest inputs (about ten frames per level).
Checked by: tests/nesting.rs (the check made while reading agrees with the depth of the finished
tree, measured by `Nesting`, on every text of the specification and every deletion of one token from
it, at every limit up to its depth; positions computed by hand from the rule) and
tests/oracle_agreement.rs (every such text and targeted texts at the limits 1024, 1, 2, 3, 4 and 6:
the parser and the recogniser give the same verdict, and the same token for each E-107).
Alternatives considered: rejecting after the tree is built (D-007: the stack grows with the square of
the limit); E-107 at the first token of the deepest phrase (cannot be known reading left to right: in
`a + b + c` that is `a`); a limit above 1024 (not asked for).
Spec sections affected: A.6 (paragraph "Nesting limit").

## D-010 (2026-12-16) — `veraic fmt` keeps every comment, and where it puts it
Task S0-B (#6), approved in advance by the owners: comments in `fmt` and where they go.
H.3 makes the pretty-printer the inverse of the parser up to layout. Comments are not tokens (A.1),
so the tree does not hold them, and the specification says nothing about them. `veraic fmt` (the
function `format_source` of verai-syntax) keeps them all:
- Text and order. Each comment is written with its text unchanged, from `--` to the end of its
  line, between the same two tokens as in the source. "The same two tokens" is well defined
  because the printer writes exactly the tokens of the tree in the order of the source (a test
  checks it on the whole corpus).
- Where on the line. A comment that follows a token on the same line stays at the end of that
  token's line. Any other comment goes on a line of its own, indented like the code that follows,
  and keeps an empty line before or after it when the source had one. A line that a comment ends
  in the middle of a phrase is continued one step further in.
- Stability. Formatting the result again gives the same text, because each rule depends only on
  what formatting keeps: the tokens, the place of each comment among them, whether it followed a
  token on its line, and the empty lines around a comment on its own line.
The rest of the layout, stated for the reader: a blank line between declarations; the body of a
definition, the arms of a `match`, the clauses of a handler, chains of `let` and `;`, and the
branches of an `if` that holds one of these, on lines of their own, two spaces per step; everything
else on one line, with no line width. A string literal is written with the escapes it needs (`\"`,
`\\`, `\n`, `\t`, and `\u{...}` for other control characters), which may differ from those of the
source but denote the same value.
Alternatives considered: dropping comments (a formatter that loses them cannot be run on real
files); attaching comments to nodes of the tree (every client of H.3 would see the tree change
shape, and a reader sees a comment's place among tokens, not nodes); keeping the source's line
breaks (the output would depend on the input's layout, which a formatter exists to remove).
Checked by: crates/verai-syntax/tests/printer.rs, on every file of the corpus.

## D-011 (2026-12-17) — The golden tests of E-106 move from stage 0 to stage 2
Task S0-C (#9), resolving #15, with the resolution the owners approved in advance.
The exit of stage 0 asked for three golden tests for each lexical and syntactic code of F.5, and
E-106 is in that group: "Hole in a program checked outside a TCLP session". A hole `?name` is valid
syntax (A.1): the parser must accept it, because a TCLP session sends programs with holes. The
error is about a program being checked, so the checker raises it, and the checker comes with
stage 2. No component of stage 0 can raise E-106, so the criterion could not be met as written.
Annex I.2 now asks at stage 0 for three golden tests of each lexical and syntactic code except
E-106 (E-101 to E-105 and E-107), and at stage 2 for three golden tests of E-106 together with the
codes of the name, usage and type groups. E-106 stays in the lexical and syntactic group of F.5:
the table is unchanged.
Alternatives considered: moving E-106 to another group of F.5 (it is still a property of the text
of a program, and the group decides nothing else); having `veraic parse` raise it (parsing a
program with holes is legitimate, and only a check outside a session is an error).
Spec sections affected: I.2 (exit of stages 0 and 2).

## D-012 (2026-12-17) — What `veraic doc-check` takes as a reference, and what as its definition
Task S0-C (#9). RV-16 asks that every reference in the specification to a section, rule, theorem,
test, regression or diagnostic code resolve to a definition in it. The README ("How to read
cross-references") gives the forms and where each kind is defined. `doc-check` reads them like this:
- Sections: `X.n` resolves to a heading `## X.n` or `### X.n`, or to an item `- **D.n` of
  Appendix D. `Appendix X`, `Annex X` and `Part N` resolve to a top-level heading. A number after
  `VERAI` or `AURA`, or one ending in `.0` (`5.0`), names a version, not a section.
- Statements: `Theorem n.m`, `Definition n.m`, `Lemma X.n.m`, and the numbers listed after them
  (`Theorems 3.4, 3.5`, `Theorems 3.1-3.6`), resolve to a statement in bold.
- Codes resolve to a row of F.5. Tests and regressions (`PT`, `DT`, `FT`, `F-nn`, `RV-nn`) resolve
  to a row of a table. Decisions `Dn` and conjectures `C-n` resolve to their bold entries, and open
  problems `OP-n` to `OP-n:` in 6.2.
- Rules are defined by a line of a code block that starts with `(Name)` (Appendices B and C).
  Parentheses also hold ordinary words ("(optional)", "(Progress)"), so a parenthesised name counts
  as a reference to a rule in three cases only: when it is a defined rule; when it has a shape that
  ordinary words do not have (`S-Ref`, `let-push`); or when `rule` or `rules` comes right before it.
  A misspelt single-word rule elsewhere, `(Lett)`, is therefore not caught; catching it would mean
  treating every parenthesised capitalised word as a rule reference.
- A sentence that says identifiers are retired, withdrawn or not used defines them. The
  specification names four such identifiers in their home sections, and they resolve:
  - `E-303` and `E-304` are "not used" (F.5);
  - `DT-1` "is retired" (H.8);
  - the 5.0 rules "(S-Ref) via (R-Sub)" are "withdrawn" (C.6).
- Every relative Markdown link names a file that exists. Text between backquotes is code and holds
  no link.
Found on the specification: one reference that does not resolve. In 6.2, OP-10 read "Theorems
3.1-3.6, of which 3.6 is the one with no precedent", where `3.6` reads as a section that does not
exist. It now reads "of which Theorem 3.6", an editorial fix.
Checked by: crates/veraic/tests/doc_check.rs, which plants one fault of each kind in a copy of the
specification and requires `doc-check` to report it.
Alternatives considered:
- Taking an identifier as defined wherever its home section mentions it. This is simpler, but a
  misspelt reference inside the home section would then define itself.
- An exception list in the code for the retired identifiers. That would be a table completed in
  code, which D23 forbids.
- Changing the specification to mark retired identifiers. That is a larger edit, for what one
  sentence already says.
Spec sections affected: 6.2 (editorial: OP-10).

## D-013 (2026-12-21) — `leaky` is a REJECTED variant of E.4, not part of the example
Issue #28, approved in advance by the owners. The code block of E.4 held `leaky`, which the comments
below it reject with E-305, next to `fine` and `allSums`, which they accept. H.8 makes each example
one test with its stated verdict and each REJECTED variant another, so E.4 as a program had no
verdict: checked from stage 2, the unedited example would be rejected.
`leaky` now stands in the comments as a `-- REJECTED:` variant written out in full, as the variants
of E.5 are, with the same code (E-305 at `do Choice.pick`) and the same explanation. Nothing else in
E.4 changes, and no verdict changes. The block of E.4 is now an accepted program, and all of
Appendix E can still be concatenated into one.
What cites it stays true: F-01, RV-01 and CLAUDE.md say that `leaky` of E.4 is E-305, and E.4 still
defines `leaky` and says so.
What follows: testsuite/examples/e04.verai is the new text of E.4; e04-rejected-1.verai is E.4 with
`leaky` added after it, as for every variant that adds a definition; the recogniser
(tools/grammar_check.py and its copy in aura-3.2) parses `leaky` from its list of variants, since it
no longer finds it in the block.
Alternatives considered: leaving the example as it was, with a rule in H.8 for examples that mix
verdicts (an exception for one example, which every later harness would have to know); dropping
`leaky` (it is the program of RV-01, and F-01 needs it).
Spec sections affected: E.4.

## D-014 (2026-12-21) — Report of the AURA syntax pilot (Stage P, regression R-19)
Issue #17. Ten components were written in AURA by a model that had only the reference text, and each
first attempt went through the recogniser unchanged. The descriptions, the prompt and the ten files are
in pilot/. This entry reports and proposes; **nothing in docs/spec/aura-3.2/ has changed**, and the
proposals wait for the owners. The pilot is not a measurement and proves nothing about yield.

**Procedure.** One new agent per description (model claude-opus-5-6), told to read the README,
Appendix A and Appendix E and nothing else, and to write its file once without checking it. Their logs
confirm it: each read those three files and wrote one file, identical to the one in pilot/. The
descriptions were committed before any agent ran.

**Result: 9 of 10 parse; 1 fails.** The nine were also read with a stricter version of the recogniser,
which holds style properties, their values and their variants exactly to A.3, and they pass that too.

| Construct | Files that fail | Cause |
|---|---|---|
| Effect label in a row (`label`, A.1) | 01: `Unit -w-> Unit ! <fsm.send>` | A defect of the grammar, not of the model |

With that label read as a label, the rest of 01 parses. No class of failure recurs.

**The defect.** A.1 says `label ::= tyid | ident ('.' ident)?` and gives `sig.read`, `fsm.read` and
`fsm.send` among its examples, but `fsm`, `read` and `send` are reserved words of the same section, and
a reserved word is not an `ident`. Of the ten labels of 2.1, the production cannot generate five:
`sig.read`, `fsm.read`, `fsm.send`, `clock` and `telemetry`. The recogniser lets the first one through
and rejects the other four. Appendix E writes only `<sig.write>`, so no example met it. Any component
with a callback that sends an event to its parent's machine will.

**Doubts that recur.** Each agent listed where it was unsure. These recur without breaking the parse, so
the recogniser alone would not have shown them:

| Doubt | Files | What they did |
|---|---|---|
| No operator seen for "not" or "not equal" | 02 03 05 07 10 | `if x then false else true`, or `if x { } else { ... }` |
| How far `:=` reaches before a `;` | 03 05 07 | Parentheses around every write |
| Colours or marks that depend on a state such as "selected" | 03 07 08 09 | Two copies of a node or of a component |
| How to build a non-empty list | 02 07 08 | Guessed `Cons`, correctly |
| How to join strings | 04 07 08 | Avoided it |
| How to move the focus | 02 04 06 09 | 09 guessed `do Dom.focus (@n)`, correctly; the others left it out |
| Whether a node reference may point to a node that is not rendered | 01 05 09 | Kept the node always present |
| `render =>` without `when` in a component with a machine | 01 09 10 | Two wrote `when m in _`, one wrote `render =>` |
| The change event of a checkbox | 05 07 | Both wrote `onChange`; 2.6 says `onToggle`, so both would be UI-103 |

The second is a real trap. `:=` takes a whole `expr`, and `;` is part of `expr`, so `a := 1; b := 2`
writes to `a` the value of `1; b := 2`. Those three files avoided it by caution. E.7 does not: its
variant `(base := 2; 0)` reads as a write of `2; 0` to `base`, not as a write followed by 0. Its verdict,
UI-403, holds either way.

**Proposals, for the owners to decide.**
1. *Change the grammar:* `label ::= tyid | name ('.' name)?` in A.1. `name` already means "ident or
   keyword". The recogniser follows, and an example or variant of Appendix E uses `<fsm.send>`.
2. *Change the grammar:* the right-hand side of `:=` ends at a `;`, so that `a := 1; b := 2` is two
   writes. A right-hand side that is a `let`, `if`, `match`, `fn` or `handle` still extends to the right
   as in VERAI. No example changes its text, and E.7 comes to mean what it says.
3. *Change the reference text:* a short table at the start of Appendix A with what AURA inherits and a
   writer needs at once: `true`, `false`, `!`, `!=`, `||`, `++`, `Nil` and `Cons`, and `e1; e2`. It
   answers the doubts about negation, lists and strings, which come from inherited syntax that
   Appendix A mentions but does not show.
4. *Change an example:* E.10 moves the focus into its dialog and back, and E.3 or a new example has a
   checkbox with `checked` and `onToggle`. No example of Appendix E performs a `Dom` operation today,
   although one shows a dialog.
5. *Change the reference text, one sentence each:* A.4 says that `render =>` without `when` covers every
   state of a machine (B.3 already does); 2.6 says what a reference to a node that is not rendered means.
6. *Leave it, with the reason:* style variants for "selected", "checked" or "pressed". It is not a
   syntax problem: D13 closed the set of state variants on purpose, and widening it changes the pairs
   that the contrast rules enumerate (C.2). Four of ten components worked around it, so it deserves an
   issue of its own for a later revision.

**Limits.**
- Parsing is not acceptance: no checker exists, so nothing here says that a component is valid. Read
  against the specification, at least 05 and 07 (`onChange`), 07 (`aria-pressed`, and a `Str` used as a
  `NonEmptyStr`) and 09 (`hidden`) would be rejected later.
- Appendix B, VERAI's grammar and the tables of Appendix C were withheld, as the procedure of I.2 asks.
  Some doubts come from that and not from the syntax.
- One model, one attempt per component, ten components. Another model may stumble elsewhere.
- Claude Code also loaded this repository's CLAUDE.md into each agent's context. It shows no AURA syntax.
- The UC-1 suite is not in the repository, so that no description repeats one of its prompts could not
  be checked.

Spec sections affected: none yet. Proposals 1 to 5 would change A.1, A.4, A.6, 2.6 and Appendix E.
Answered by D-015 (2026-12-21): the owners approved proposals 1 to 5, and 6 stays as it is.

## D-015 (2026-12-21) — AURA: what the syntax pilot changed in the specification
Issue #34: proposals 1 to 5 of D-014, approved by the owners with the precisions below.
1. **Effect labels** (A.1). `label ::= tyid | name ('.' name)?`. The production generates the ten labels
   of 2.1; before, five were made of reserved words that it could not generate. E.4 has a variant with
   `<fsm.send>`.
2. **Writes** (A.6). The right-hand side of `:=` ends at a `;`. `a := 1; b := 2` is two writes, and so is
   `a := match ... end; b := 2`, which did not parse before. A right-hand side that is a `let`, `if`,
   `fn` or `handle` extends to the right as in VERAI, and takes the `;` with it. E.4 has a REJECTED
   variant with `a := if c then 1 else 2; b := 3`: E-401, because the else branch becomes `2; b := 3`.
   The text of E.7 does not change, and `(base := 2; 0)` now is what its comment says, a write and then 0.
3. **Inherited syntax** (Appendix A, before A.1). A table with the inherited forms that the pilot's
   writers looked for: truth values, negation, `!=`, `&&` and `||`, `++`, lists and `;`.
4. **Examples.** E.10 moves the focus to `@close` on entering (Opened, Busy) and to `@open` on entering
   (Closed, _). E.3 has a checkbox with `checked` and `onToggle`, "This is a gift", kept in the machine
   and sent with the order. E.3 was chosen over a new example, which would change the list of examples
   that the S-gate and E-M1 require.
5. **Render clauses and references.** A.4 says that `render =>` without `when` covers every state left
   uncovered. For a reference to a node that is not rendered:
   - `aria-labelledby` and `for` count for R7 and R8 only when the node referred to is rendered in every
     alternative in which the referring node is (C.6), with a REJECTED variant in E.4 (UI-706) and one
     in E.3 (UI-719);
   - `aria-controls` and `aria-describedby` are omitted in that render (2.7);
   - `Dom.focus` and `Dom.blur` do nothing and are reported; `Dom.trapFocus` returns the token of a trap
     without effect (2.7). The telemetry event is new and is called `aura.missing_node` (6.2).

**One clarification of R8 beyond the precision given.** With `for`, the referring node is the label and
the node referred to is the control. The approved condition alone (the control is rendered wherever the
label is) would accept a control rendered in two alternatives with its label in only one of them. R8
therefore also asks for the converse, the label wherever the control is. It is not a new rule: Theorem
5.3 already says that R8 holds of every tree that a program can render, and R-02 that rules are
evaluated on every alternative.

(Corrected by D-016: only the converse remains.)

**The recogniser** (tools/grammar_check.py) follows 1 and 2, and checks two lists of its own: the ten
labels, and eight expressions with the writes that each must be read as. It accepts Appendix E and the
ten components of pilot/, unedited, including 01, which failed before. CI now runs it on them.

**Appendix C and H.6.** No row of a table changes. The algorithms of R7 and R8 become stricter by a
condition of AURA's own, labelled [AURA rule], so there is no source to check it against.

**Left open,** in #35: `set` in a machine's actions has the defect that `:=` had; and three details of
references to nodes that are not rendered. Proposal 6 of D-014 (style variants for selected or checked
nodes) stays as it is, in #33.

Alternatives considered: leaving `:=` as it was and asking for parentheses in the reference text (three
of ten writers used them, but E.7 shows that the authors of the specification did not); ending every
right-hand side at a `;`, `if` included (`x := if c then a else b; y` would then read differently from
`if c then a else b; y`, which VERAI fixes).
Spec sections affected (AURA 3.2): Appendix A (introduction, A.1, A.4, A.6), B.3, 2.6, 2.7, 6.2, C.6,
E.3, E.4, E.10.

## D-016 (2026-12-21) — AURA: `set` actions, references to nodes that are not rendered, and R8 corrected
Issue #35, whose four points the owners approved, and a correction of D-015.
1. **`set`** (A.5). `action ::= 'reset' ident | 'set' ident '=' rhs`: the value ends at a `;`, by the rule
   of `:=` (A.6), so `{ set x = 1; set y = 2 }` and `{ set x = 1; reset c }` are two actions; neither
   parsed before. A `let`, `if`, `fn` or `handle` without parentheses still takes the `;`, and if another
   action follows, the program does not parse; the diagnostic (E-103) suggests the parentheses.
2. **References** (2.7). `aria-labelledby` and `for` are omitted from a render without their node, as
   `aria-controls` and `aria-describedby` were.
3. **R10 and `aria-controls` on a combobox.** R10 reads the attributes as they are written in the source,
   so an omitted attribute is not a missing one, and Theorem 5.3 now says the same of the trees it speaks
   of. H.6 records what the sources say today: WAI-ARIA 1.2, the current Recommendation, requires
   aria-controls on a combobox; the working draft of WAI-ARIA 1.3 of 4 June 2026 does not. AURA keeps the
   requirement as a rule of its own.
4. **`Dom.trapFocus`** on a node that is not rendered also emits `aura.missing_node`.

**R8 corrected.** D-015 asked for both directions between a control and its `<label>`. The first, the
control rendered wherever the label is, was the wrong way round and is removed: a label without its
control harms no one. R8 keeps the one that matters: the label is rendered wherever the control is. E.3
has an accepted variant with the checkbox inside an `if` and its label outside. R7 does not change.

**The recogniser** checks ten lists of actions, four of which must be answered with the advice, and
still accepts Appendix E and the ten components of pilot/, unedited.
**Left open:** an expanded combobox whose list is not rendered passes R10 and fails axe (#38).
Alternatives considered: recording in H.6 that ARIA no longer requires aria-controls (true of the 1.3
draft only, and H.6 is a record of what was read); making `if` as the value of a `set` end at the `;`
(it would read differently from the same `if` after `:=`).
Spec sections affected (AURA 3.2): A.5, 2.7, C.4, C.6 (R8, R10), Theorem 5.3, H.6, E.3.

## D-017 (2026-12-21) — The prelude's primitives, and what elaboration does before there are types
Issue #41 (S1-A). The first point was approved in advance by the owners.
1. **P.1.** The operators of A.4 are part of the language and have no `primitive` declaration. The
   prelude declares only the primitives with a name: `strLen`, `intToStr`, `absurd` and the seven of
   P.4. P.1 asked for one declaration for each row of P.3, but an operator is not an identifier, so A.2
   has no way to write one. The block of P.1 now lists the ten, and prelude/prelude.verai is still that
   block.

The rest are choices of implementation. None changes the language.
2. **Two additions to the shapes of H.2.** A core term carries the span of its source, because a run
   that gets stuck has to say where. And the multiplicity of a `let` is optional: when the source writes
   none it is the ceiling of a type (A.7, step 4), which stage 2 computes, and until then it is absent
   rather than guessed. Parameters have theirs, since their types are written.
3. **Names in the core.** Every binder of a definition has a name of its own, different from the
   top-level names, so nothing is shadowed: `x`, then `x$2`, `x$3`. The binders that A-normalisation
   adds are `$1`, `$2`, .... No source identifier contains `$`.
4. **Errors that need no types are found now:** E-103 (a primitive or an abstract type outside the
   prelude), E-201 to E-204, E-207, E-405 (the clauses of a handler), E-501 (a variable of a predicate
   that is not in scope), E-506, E-401 when one match mixes patterns of different types, and the warning
   W-208. A duplicate parameter is E-203, and an alias that stands for itself is E-202: F.5 has no code
   of their own for them.
5. **What cannot be elaborated yet** is reported without a code of F.5, because it is not an error of
   the program: records, which need types (I.2), and programs whose types or matches are too large once
   expanded. Aliases can double a type at each step, and splitting can multiply the arms of a match, so
   a short program could otherwise stand for a term of any size.
6. **Matches** (A.7, step 5). The leftmost part that the first arm asks about is split first. A match on
   Bool becomes an `if` and `()` asks for nothing, because rule (MatchLit) wants a wildcard after the
   literals. An arm may be the body of several arms of the core; it is shared, not copied.
7. **A primitive used as a value** stands for the function that calls it, because an atom of the core is
   a variable, a literal or a definition (2.1).
8. **Bounded quantifiers.** 4.6 limits each to 256 instances. Nested ones are limited to 65,536
   together, for the reason of point 5.
9. **num-bigint** is the first dependency of the workspace. Integers have arbitrary precision (A.1,
   P.3).
Checked by: crates/verai-elab/tests/core.rs, which compares the printed core of the prelude and of every
example of Appendix E with testsuite/golden/core/; crates/verai-elab/tests/names.rs.
Alternatives considered: giving a `let` without a multiplicity `w` until stage 2 (the core would then say
that a file handle may be used many times); renaming binders only when they clash (the machine and the
checker would both need capture-avoiding substitution); letting two arms share their body through a
local function (it could not capture a once-only value, E-307).
Spec sections affected: P.1.

## D-018 (2026-12-21) — The machine, what `veraic run --unchecked` runs, and what the primitives do outside
Issue #42 (S1-B). The first two points were approved in advance by the owners. The third fills a gap of
the specification that a program can see, and the owners approved it, with point 9, in the review of #45.
1. **P.5.** `veraic run --unchecked` asked for a program that has passed the checker, and at stage 1 there
   is none. At stage 1 it runs every program that passes elaboration; from stage 2 on, the program must
   also have passed the checker without refinement obligations.
2. **B.6.** A program that was not checked can get stuck. `veraic run` says at which expression and why,
   gives no code of F.5 and exits with 1. It is not E-903, which is for failures of the implementation.
3. **P.4** gave the types of its primitives and not what they do. It now says it: `print` adds a line
   break and `readLine` removes it; `now` is in milliseconds since 1970; `openFile` creates a missing file
   and falls back to reading only; `readFile` and `writeFile` take the whole content, as UTF-8.

The rest are choices of implementation. None changes the language; A.7, step 5, now states point 9.
4. **Environments** in place of substitution, which H.5 permits with an entry here. Every binder of a
   definition has a name of its own (D-017), so an environment and a substitution find the same value.
   (let-val) is extended to a bound computation that gives a value in one step, which saves a frame.
5. **Tags** hold their own state; there is no table from numbers to `live` or `consumed`. What can be
   observed is the same, and the table would grow with each operation of a program.
6. **Limits.** A run may keep about 1 GB. One that needs more, by a recursion that does not end or is too
   deep, is stopped with a message, no code of F.5 and exit status 1, as in point 2. A string may have
   1 GB and an integer 16 MB. No function of the interpreter calls itself on the terms, values or frames
   of a run, so depth never exhausts its stack.
7. **The host** (H.5). The effects that a host handles are those that its prelude extension declares, so
   the trait needs nothing else. A `Suspended` that is resumed twice is E-902. Its methods take names by
   reference.
8. **E-209** is reported by the machine, for the part of rule (Main) that it needs to start a program: one
   `main`, with distinct capabilities, result `Unit` and a row within `<IO, ST>` and the effects of the
   host. Stage 2 moves it to the checker.
9. **Matches on affine datatypes.** A match consumes its scrutinee (B.4), so in `| A(1) => ... | x => f(x)`
   the second arm would receive a consumed value, and a correct program would trap with E-902. The
   elaborator now builds the value again for `x`, from the constructor and the fields already found.
10. **F-09.** The machine receives the digest of the program that was checked and refuses, with E-903, a
   program with another one. Until stage 2 the digest is that of the elaborated program.
11. **`doc-check`** (D23) also compares the names of the rules of B.3 and B.4 and the primitives of P.1.
Checked by: crates/verai-eval/tests/ (exit_criteria.rs has one test for each exit criterion of stage 1;
patterns.rs compares compiled matches with a matcher written apart) and crates/veraic/tests/run.rs, with
the programs of testsuite/golden/run/.
Alternatives considered: for point 3, `print` without a line break (E.10 "prints its line"), and E-901 for
a missing file (no program could then create one); for point 6, a limit on the depth of calls (it would
reject deep recursions that fit in memory); for point 9, a match that does not consume when an arm is `_`
(it changes B.4).
Spec sections affected: A.7 (step 5), P.4, P.5, B.6, the introduction of Appendix E, README of the
specification.

## D-019 (2026-12-21) — `openFile` needs a file that exists; `createFile` makes one
Issue #46. Approved in advance by the owners.
Since D-018, `openFile` created a missing file, so a misspelt path was an empty file and not an error:
with a wrong source, `copyFile` of E.3 wrote an empty string over its destination. Now:
1. `openFile` traps with E-901 if the file does not exist. A file that cannot be written is still opened
   for reading only.
2. A new primitive, `createFile`, with the same type, creates the file, or opens it empty if it exists,
   and traps with E-901 if it cannot be written.
3. `copyFile` of E.3 uses it for `out.txt`, and `logged` of E.8 for `log.txt`. The other uses of
   `openFile` do not change, and neither does any verdict of Appendix E: the two primitives have the same
   type. This replaces what point 3 of D-018 says of `openFile`.
Checked by: crates/verai-eval/tests/exit_criteria.rs (E.3 and E.8, with and without their files) and
primitives.rs (in memory and on the files of the computer).
Alternatives considered: `createFile` failing on a file that exists (`copyFile` could then run only
once); keeping the content of a file that exists (a file that is created and never written would then
hold what an earlier run left in it).
Spec sections affected: P.1, P.4, E.3, E.8.

## D-020 (2026-12-21) — The argument of `do` takes the suffixes after an identifier
Issue #47. Approved in advance by the owners.
The argument of `do` was a `primary`, so `do E.op f(4)` passed the function `f` and applied the result to
4, while `do E.op Some(4)` passed `Some(4)`. Now an argument that begins with an identifier includes the
calls, fields and type arguments after it: `do E.op f(4)` passes `f(4)` and `do E.op x.a` passes `x.a`.
Any other argument ends where it did, so `do E.op (r).body` is still the field of the result. The other
reading is written with parentheses: `(do E.op f)(4)`.
No program of the repository changes its meaning: a text can only do so if an identifier that is the
argument of a `do` is followed by `(`, `[` or `.`, and a search of the examples, the corpus, the golden
programs, the pilot of AURA and the code of both specifications found none. AURA inherits the rule; its
own primaries (`@n`, `read s`, `it`) begin with a keyword or a symbol and end where they did.
The parser and both copies of the recogniser change. The code of the printer does not: it writes the
tokens of the tree in order, which is right for the new trees; tests now hold it to that.
Checked by: `the_argument_of_do` in crates/verai-syntax/tests/parser.rs,
`the_argument_of_do_prints_as_it_was_read` in printer.rs, the texts added to oracle_agreement.rs and
nesting.rs, testsuite/corpus/101-do-suffixes.verai and testsuite/golden/run/argument.verai.
Alternatives considered: keeping the grammar and suggesting parentheses in a diagnostic (the text would
still not mean what it looks like); suffixes after every argument (`do E.op ().body` and `do E.op (r).body`
would change, and AURA programs put the argument in parentheses to end it there).
Spec sections affected: A.4, A.6 (nesting limit).

## D-021 (2026-12-21) — Threat model, record of soundness defects, and contract preservation
Issue #43: proposals P1 and P2 of docs/reviews/Revision_Rattle_y_VERAI_5_1.md. Approved in advance by the
owners.
1. **Section 1.7** says what an accepted verdict guarantees, what is trusted, who the adversary is and what
   is not claimed. It gathers what 1.3, 1.5, 4.7, H.5 and H.6 said apart.
2. **`SOUNDNESS.md`** is an append-only list of the soundness defects found, each with its state and its
   regression (I.4). It starts with the seven that the review of 5.0 found and the one of D-018, point 9.
   The report of the audit of 4.1 is not in this repository, so its findings are not described there.
   `veraic doc-check` checks that each entry has a state and names a regression that exists: a row of H.8 or
   a test function (RV-16). That a regression exists does not mean that it is green: STATUS.md says that.
3. **Claim V6 and Theorem 5.5.** In a session that reaches Done, every declaration keeps the signature, the
   contract and the `decreases` measure of the GenerationRequest. It follows from the grammar, because a
   hole is an expression and only the body of a `def` holds expressions. PT-6 will check it at stage 4, on
   the sessions of PT-5.
Two limits that the proposals did not state are written in 1.7, because the claims would otherwise say more
than they do:
- The elaborator is outside the trusted base because the core checker checks what it produces. That check
  does not see a contract that the elaborator read wrongly; tests do.
- V6 is about the text of a contract. If the contract names a total function whose body has a hole, the
  model writes part of what the contract means.
Checked by: crates/veraic/tests/doc_check.rs, which plants faults in a copy of SOUNDNESS.md and of the test
it names.
Alternatives considered: a new regression RV-23 in place of PT-6 (the RV regressions are the findings of the
review of 5.0, and this is a property of random sessions, as PT-5); requiring that the regression of a
`fixed` entry be green (seven of the eight need the checker, which does not exist yet).
Spec sections affected: 1.1, 1.3, 1.7 (new), 5.2, D.5, H.1, H.8 (PT-6, RV-16), H.10, I.2 (stage 4), I.4.

## D-022 (2026-12-22) — Types and effects: inferred types, invariant positions, repeated names
Issue #53 (S2-A) and proposal P4 of #49.

Approved in advance by the owner:
1. **Invariant positions** (C.6). The refinements in the content of a `Ref`, the components of `Hnd` and
   `Cont` and the arguments of a datatype must be equal once aliases are expanded, except for the name of
   the bound variable, and `t` is `{v: t | true}`. Otherwise E-401. No solver is asked. This is RV-17.
2. **Inferred instantiations** (A.7, step 6). They do not take the refinement of the argument that they are
   found from: they use its base type, unless the expected type says otherwise.
3. **E-210, repeated names** (4.1). The binder of a refinement or of a `forall` may not have the name of a
   variable in scope. The refinement that is the whole type of a parameter or of a `let` may repeat the
   name of that variable. Names that come from an alias, and those of definitions, do not count.

Clarifications of the specification that the implementation needed, approved by the owner, who changed
point 8:
4. **The row of a handler** (C.2) is the least one that contains what its clauses perform and what the
   handled expression performs besides the effect. The text took it from the expected row or from the
   return clause; the first gives a handler more effects than it has, and the second can miss some.
5. **Subsumption of rows** (B.5). "The tails unify" made `<IO> <= <IO | r>` false, which the use of `log`
   in `logged` of E.8 needs. Now: if the first row ends in a variable, the second ends in the same one.
6. **Unification of rows** (B.5, H.2). A one-shot variable against a row that ends in a multishot unknown
   failed in one order of the arguments and not in the other. The unknown is narrowed to a one-shot one.
   E-404 is also the error for two rows with different labels that end in the same variable.
7. **An `fn` without a written row or result type** gets those of its body (A.4).
8. **Records** (A.3). Two record types with different field names are different types, as those with
   another order of the fields already were. A record type and the pair type that it denotes are different
   types too, in the surface language; a pair pattern takes a record apart, and in the core all are pairs.
   In the first version of this change they were the same type. Equality was then not transitive: with
   `q: (Int, Int)`, the list `[q, {x, y}, {a, b}]` was rejected and `[{a, b}, {x, y}, q]` accepted.
9. **What is not determined** (A.7, step 6) is E-406 for a definition or a primitive and E-205 for a
   constructor. A row argument is the least row that contains what the arguments require.

Choices of implementation, which do not change the language:
10. **Who reports.** The elaborator reports the errors of names, types and effects, because it needs types
    and knows the source. The core checker checks everything again and guesses nothing: a form without a
    synthesis rule carries its type at the binder (A.7, step 7). If it rejects what the elaborator accepted
    with a code of those two groups, the diagnostic is E-903. Two codes come only from the core checker:
    E-106, and E-209 when `main` is missing.
11. **Shapes of H.2.** The multiplicity of a `let` is no longer optional (D-017, point 2). The application of
    a primitive has its type and row arguments. An effect that the host handles says so (H.5).
12. **An error is reported once.** An effect that is not permitted is not reported again where it is
    propagated, and what stays undetermined is reported only if the definition has no other error.
13. **Limits.** A tuple or a record has at most 25,000 parts, because its type is as deep as it is long. More
    is reported without a code of F.5, as in D-017, point 5.
Checked by: crates/verai-types/tests/ (golden.rs, examples.rs, regressions.rs, rows.rs, checker.rs, which
gives the checker cores that no elaborator would make, and tricky.rs, where both must agree).
Alternatives considered: for point 1, asking the solver whether two predicates are equivalent (the verdict
on a type would depend on it, also in mode NoRefinements); for point 4, the expected row (a handler with a
name would need another annotation in each place that uses it); for point 7, `<>`, as for a `def` (every
`fn` that performs an effect would need its row written); for point 8, comparing only the pairs (`{x, y}`
would be accepted for `{width, height}`).
**Two variants of Appendix E corrected**, at the owner's request. They had a second error besides the one
that they are about, E-403: the first variant of E.10 lacked the `ST` of `runCounter` in its row, and the
fourth of E.3 lacked the `ST` that `new` performs. Their rows are now `<IO, ST, Counter>` and `<IO, ST>`.
Their stated codes, E-209 and E-308, do not change.
Spec sections affected: 4.1, A.3, A.4, A.7 (steps 6 and 7), B.5, C.2, C.6, E.3 and E.10 (one
rejected variant each), F.5 (E-210), H.2.

## D-023 (2026-12-22) — Rule (Let) counts the bound computation once; erased bindings and resources
Found when issue #54 was started. Rule (Let) of Appendix C was wrong. Approved in advance by the owner.
1. **The factor of (Let)** (C.3, 2.4, C.9). It concluded `m * Gamma1 + c * Gamma2`, so a computation whose
   result is bound at w counted everything it used as used many times. It rejected `copyFile` of E.3, which
   Appendix E accepts: `closeFile(h2); closeFile(out2)` binds a Unit at w. Now `Gamma1` counts once, and zero
   times if m = 0, because the computation is evaluated once. A result can be bound at w only if its type has
   ceiling w, and then it holds no resource. The multishot gate, the factor c, does not change.
   A consequence: with a written `:1` on an ordinary type, `let x:1 = 5 in let y = x in y + y` is accepted,
   because `x` is used once. Claim V5 is about once-only types, and not about that annotation (2.2).
2. **Multiplicity 0** (C.3, 2.4, 3.1, D.6, D.7, E-309). The old rule and the new one had the same hole, S-09 of
   SOUNDNESS.md: `let _:0 = eat(t) in eat(t)` consumed `t` twice. If m = 0, no free variable of the bound
   computation may have a type of ceiling 1, whatever its multiplicity: E-309. A variable of multiplicity 0
   whose type has ceiling w is still allowed, because lemmas need it. Theorem 3.5 was false without this.
3. **F-04** (H.8). Its third part asked for E-301 at a `let` of multiplicity w whose bound computation uses a
   once-only variable. That contradicts E.3. **The owner authorised the change of that part, and only of that
   one**, although the audit regressions may otherwise only be strengthened (CLAUDE.md). It now says: a
   once-only variable spent in the bound computation of a let and again in its body is E-301, whatever the
   multiplicity of the let. With multiplicity 0 the computation spends nothing, and point 2 applies: E-309.
4. **Theorem 3.4** (3.1, D.7) had the old factor. It is now stated for closed values, the only ones that the
   machine substitutes, and says why a value of ceiling w adds no use: it holds no tag.
5. **Test of the tests** (issue #55). Without the condition of point 2, PT-4 or DT-2 must fail. The generator
   therefore makes bindings of multiplicity 0, and total functions that match on affine types.
Checked by: crates/verai-eval/tests/soundness.rs, on the programs of testsuite/soundness/ and of
testsuite/audit/f04-*. Until issue #54 brings the count of uses, it checks what the machine does with them;
the verdicts that they must have are in their headers.
Alternatives considered: for point 1, keeping the factor and binding `_` and the names that the elaborator
adds at 1 (`let n = resume k(()) in n + n` would still be rejected, for nothing); for point 2, a machine that
does not evaluate the bindings of multiplicity 0 (erasure is an option, H.5, and DT-3 compares both), or
counting what they use (an erased lemma would then spend its arguments).
Spec sections affected: 2.4, 3.1 (Theorems 3.4 and 3.5), C.3, C.9, D.6, D.7, F.5 (E-309), H.8 (F-04).

## D-024 (2026-12-22) — Use of resources: who reports, W-310, `veraic check`
Issue #54 (S2-B) and proposal P5 of #49.

Approved in advance by the owner:
1. **W-310** (6.1, 3.2, C.9, F.5). A binder of a once-only type with no use gives a warning. It gives none for a
   continuation, nor for a `_` that the program wrote. It gives one for `e1; e2` when `e1` returns a resource.
   A resource consumed on one path and dropped on another gives none, because the maximum of C.9 hides it.
2. **OP-11**, linear types, is an open problem (6.2).
3. **UI-302 of AURA** is W-310 with a message of its own, and no longer a lint of AURA (2.3 and the table of
   codes of AURA 3.2). Only its specification changes: there is no AURA compiler yet.

Found in this task, and choices of the implementation:
4. **Who counts.** Only the core checker counts uses, so E-301, E-302, E-305, E-307 and E-309 come from it and
   are errors of the program. The elaborator reports E-306 and E-308 at the place where the program wrote the
   multiplicity or the type; the checker verifies both again, for what was inferred. Any other code that the
   checker finds and the elaborator did not is E-903, except E-106 and E-209, which are also the checker's.
5. **E-306 in definitions and in function types** (C.1; S-10 of SOUNDNESS.md). Section 2.2 asks for
   `m <= ceil(t)` in every binder, and Appendix C asked for it only in (Let) and (Abs). By the letter of (Def),
   which wins over 2.2, `def f(h:w FileH) = closeFile(h); closeFile(h)` was accepted. C.1 now has the premise,
   for the parameters of a definition or of a primitive, which a host may declare (H.5), and for those of a
   function type. Approved by the owner on 2026-12-22, with point 6.
6. **E-309 through an instantiation.** In the core a call of a polymorphic definition is a call of the variable
   bound to its instance. That is a call of a total definition if the definition is total. Any other call of a
   variable is E-309, also when the function value that it holds would be total.
7. **All the errors of usage are reported**, not only the first one of each definition: the count goes on after
   an error, because the types are known.
8. **`veraic check FILE...`** (#59 proposes to change what follows) checks the program that the files make together, in mode NoRefinements. A program
   without `main` is E-209, by rule (Main): to check declarations alone, add a `main` that does nothing.
9. **`veraic run --unchecked`** runs only what the checker accepts (P.5), and gives the machine the digest that
   the checker computed (F-09). The trap E-902 is now reached only by the tests that skip the checker.
10. **H.4.** `check` returns the row besides the usage, and `Checked` holds the warnings.
Checked by: crates/verai-types/tests/ (usage.rs, golden.rs, examples.rs, checker.rs), crates/verai-eval/tests/
soundness.rs and crates/veraic/tests/run.rs.
Alternatives considered: for point 4, counting in the elaborator too (two counts that must agree, and one of
them has no authority); for point 6, following function values to see what they are (the totality check of 4.4
looks at definitions only).
Spec sections affected: 3.2, 6.1, 6.2, C.1, C.9, F.5 (W-310), H.4; AURA 2.3 and its table of codes.

## D-025 (2026-12-22) — Evidence for the core checker: what DT-2 found, multiplicity 0, the audit
Issue #55 (S2-C). Points 1 to 4 were decided by the owner, after DT-2 stopped the work.

Changes of the specification:
1. **(New) against an expected type** (C.3). The rule only synthesised `Ref t` from the type of the argument,
   and `Ref` is invariant, so by its letter `let r: Ref Nat = new(5)` was E-401, against A.7, step 6. It has now
   a second form, for an expected `Ref t`: the argument is checked against t. The reference is new, so nobody
   can hold it at another type.
2. **What may be bound at multiplicity 0** (C.3, 2.4). An instantiation counts as a value, and a call through a
   variable that a `let` binds to an instantiation of a total definition counts as a call of it (point 6 of
   D-024, which had not reached C.3). The reason is that the evaluation of such a term ends and has no effect,
   **not** that it does not happen: the machine evaluates erased positions (S-09). Theorem 3.5 and D.7 now say
   it that way, and that the theorem is about mode Full.
3. **E-205** (C.2). A `let`, an `if`, a `match` or a constructor of a datatype with parameters has no
   synthesised type, so as the body of a function value without an expected type it is E-205. (Abs) has now a
   form that synthesises and one that checks. Only core terms made by hand are concerned.
4. **Multiplicity 0 fits only a type of ceiling w** (2.2, C.1, C.2, C.3, E-306). With
   `total def ghost(x:0 Token)`, `fn(u: Unit) => ghost(t)` was a function value, of ceiling w, that held a token:
   the count of uses does not see an erased position. Nothing consumed it there, so no program went wrong, and
   this is not an entry of SOUNDNESS.md; but it made part (a) of the invariant of D.6 false, on which D-023
   relies. The new condition, written `m fits t`, holds for every binder: `let`, function values, definitions,
   primitives and function types. 2.4 and D.6 are then true as they stand. The condition of S-09 stays: it is
   about what the bound computation mentions, and this one about what the binder receives.
   No example and no program of testsuite/ used multiplicity 0 at a once-only type.
   Regressions: testsuite/golden/E-306/erased-*.verai.

Defects of verai-types that DT-2 found, both repaired without a change of the rules, and neither unsound:
5. **The row of `main`** was compared label by label, so `<IO, IO>` passed. Rows are multisets: E-209.
6. **Operators** counted one use of each operand, and P.3 did not say so. By A.7, step 4, their parameters
   were at w, so `x + 1` with `x:1 Int` was E-301. The owner decided the contrary: point 19.

How the evidence is made (crates/verai-eval/tests/evidence/):
7. **The slow checker** (`slow.rs`) was written by a subagent from the specification and the types of verai-core
   only, without reading verai-types, and changed by the same one after points 1 to 4 and
   after points 15 to 20, 22 and 27. It searches for a
   derivation where the rules give a choice.
8. **DT-2.** Every term of a small language up to 4 nodes, whatever its types, and up to 5 nodes when its types
   fit: 48,563 terms. And 400 generated programs with 8 random changes each. The two checkers must give the
   same verdict; when both reject, the codes may differ, because the rules give no order to the errors.
9. **PT-1, PT-2 and PT-4** on 600 generated programs. Each run is bounded by a number of steps
   (`Machine::steps`). The generator counts how many programs are accepted and how many use each construct, and
   the tests fail below a minimum. PT-4 also makes nine kinds of double use, each rejected with its code.
   `VERAI_EVIDENCE=n` makes n times more programs.
10. **The test of the tests** (tools/rules_off.py, and a job of CI). It switches off 21 safety rules, one at a
    time, in a copy of the workspace, and DT-2 or PT-4 fails for each of them.
11. **`on_stack`** (verai-syntax) uses the stack that it is on if it was made by `on_stack` and has room, instead
    of making a new thread each time. The tests above are a hundred times faster with it.

The audit AT-1, round 1 (four new subagents, on 2026-12-22): resources and handlers in the surface language;
the code of the core checker, with core programs made by hand; effects, polymorphism and the elaborator; and the
rules by their letter. No program in the surface language broke soundness. What was found:
12. **S-11**: a name bound again was taken for a total definition. Core made by hand only; repaired.
13. **A verdict that changed from one run to the next.** The elaborator knew some lets by the address of a term,
    and the body of an arm that nothing reaches is dropped, so another term could take its address and its
    multiplicity. Repaired, with a regression that repeats the check.
14. **Defects of the specification**: points 15 to 24, decided by the owner after the round. S-12 to S-15 are
    those that are about soundness.

Changes of the specification after round 1:
15. **`IO` and `ST` are reserved** (C.1, 2.7): no effect has these names, not even in the prelude of a host (E-203).
16. **(Prim) has the premises of (Inst)** for the type and row arguments of a polymorphic primitive (E-308, E-407).
17. **Abstract types that are not affine** have no `=` (E-408), are not refinable (E-206), and a `match` on one needs a
    wildcard (E-207). B.1 has the form of their values. The cost, in 6.1: a type that contains one is not
    refinable either.
18. **(Main)**: a `main` that asks for no capability has the parameter `_: Unit`. `def main() : Unit = ()` in a source
    file declares it (A.2). In the core, an empty list of parameters is E-209.
19. **Operators use each operand once** (P.3), all of them, so `x + 1` with `x:1 Int` is accepted, as F-04 asks, and
    `x + x` is E-301. Primitives with a name keep the multiplicities of their signature.
20. **The type that (Inst) gives is well-formed** (C.1): E-206 if it refines a type that is not refinable, and E-501 if a
    predicate mentions a variable of such a type. For this to hold inside a datatype too, C.1 also asks for a
    refinable argument where the fields of a datatype refine their parameter: `Box (Ref Int)`, with
    `type Box a = Box({y: a | true})`, is E-206.
21. **A.7, step 5**: a pair or a record with a once-only part that an earlier arm took apart is built again, wherever it is
    in the scrutinee. Before, a correct program was E-301.
22. **Erased `let`s** (C.3, A.7, step 3). What the elaborator takes out of one has multiplicity 0 too. And more may be
    bound at 0, or `let _:0 = lem(n - 1)` would be E-309: values, operators and pure primitives, total calls,
    `unfold`, and an `if`, `match` or `let` made only of these.
23. **Refined parameters of the primitives of a host** (H.5, P.5): in unchecked mode the host checks them, and answers E-904.
24. **C.10** has a rule by which a closed value synthesises any type that it checks against, for the proofs only, and
    D.1 to D.3 are stated with `<=`. The typing of frames in D.2 keeps the row of the bound computation and the
    condition of the gate. No checker implements this rule.

And one limit of the tools, not of the language:
25. **The size of a type.** The limit on what an alias expands to (300,000 nodes) holds for inferred types too: `id(id)(id)...`
    doubles its type at each step, and 163 bytes used 6 GB. It is reported as not supported, not as an error.
26. **When a round of the audit is clean**: when it finds nothing that AT-1 names. Other findings become issues, and do not
    ask for another round.

The audit AT-1, round 2 (four other new subagents, on 2026-12-22), with the same four subjects. Three of them found no
accepted program that goes wrong: between them, more than 580,000 accepted core programs were run, and more than
15,000 in the surface language were compared with interpreters that the auditors wrote. The fourth found S-16. The
owner decided:
27. **A native effect has no handler** (C.1, E-405): one with its label in the row of a primitive of a host. No type
    `Hnd(E, ..)` of it is well-formed either, not even in what the host declares. Only the row of the primitive
    itself counts: AURA's `compLifecycle` mentions Fetch and Dom in the types of its parameters, and both keep their
    handlers. *Rejected:* primitives that may carry only labels without operations, because AURA's
    Appendix B would have to change.
28. **What a primitive is trusted for** (H.5) is said of its declared row: by itself it does only what the labels
    written there say, and a row variable permits nothing. Without labels it ends and does not trap with E-901, whatever
    the instance. Before, a primitive with the row `r` could be bound at multiplicity 0 for `r := <>`, and nothing
    promised that it ends.

Repaired in the code after the same round, without a change of the rules: two faults of the elaborator that rejected
correct programs (E-903 for a handler literal whose clause gives `k` to a function, and E-403 or E-903 for a
handler inside a clause), and a stack that overflowed on a chain of 2,000 aliases. The minor findings are in
issues #64 and #65.

The audit AT-1, round 3 (five other new subagents, on 2026-12-22): hosts; resources and continuations; the code of
the core checker; the elaborator and effects; the rules by their letter. The auditors of resources and of the
elaborator found nothing that AT-1 names, in more than 500,000 generated programs. The other three found S-19,
S-20 and S-21, and the one who read the rules also found again a defect of the rules for stage 3 (`unfold` in what
proves that a function ends), which has its own pull request. From here on the owner left the repairs to the implementer, with
the rule to reject too much rather than too little and to take the smallest repair.
29. **The general rule for hosts** (H.5): after each thing that a host does, the configuration is well typed (C.10) and
    satisfies the invariant of D.6, together with what the host keeps, and the host did only what the row
    says. The rest of H.5 follows from it, for each way in which a host gives something. Once-only values are counted by
    their tags, at any depth. What a host keeps and runs later runs with an empty stack, in the same machine, with a
    closed row contained in P. *Rejected:* a list of conditions only, which is what had the gaps.
30. **`handle` receives the table of tags**, as `prim` does. *Rejected:* an operation that cannot take or give a once-only
    value, because AURA's tokens go through native handlers.
31. **What the interpreter checks of a host** is what costs nothing that grows with the value, and it is E-903. The rest
    is trust, and 1.7 lists it. *Rejected:* to walk through every value at each call, which makes a loop over a
    list quadratic; and to say nothing, because a wrong host then fails far from its fault. A definition that
    `Machine::call` starts must have a closed row in P, so a polymorphic one is not started from outside.
32. **Unnamed parameters** (S-20): each `_` or missing name stands for a new name, unique in the whole check of a
    definition and unlike those of the comparison of types, and a message shows it as `_`. *Rejected:* names by
    position, which are the same in two nested functions; and to refuse such core terms, because the elaborator
    writes `_` in definitions. DT-2 has a new test that changes only names, and it finds S-20 without
    the repair.
33. **A name means one thing** (C.1, S-21): a binder with a name in scope is E-203, and a predicate about `_` is E-501.
    *Rejected:* rules that rename, which every checker would have to follow. This settles points 4 and 12 of #65.
34. **Findings that need a host** (H.8, I.2), decided by the owner: from round 4 on they are repaired, and do not keep
    a stage of VERAI open, because `veraic` has the empty host. AURA's elaborated stage, the first with
    a host that adds something, does not close without a round of AT-1 on it that finds nothing.

Repaired in the code after round 3, without a change of the rules: two more causes of E-903 in the elaborator, for a function
value in a clause that resumes its continuation, and for an expression that resumes those of two clauses. What a
function value in a clause performs now counts for the handler of the clause, also when it is called under a
handler that takes the effect away. So a few correct programs that were accepted are now E-403 (4 of 27,000
random ones, where 150 others are now accepted); to write the type of the function avoids it. The minor findings
are in issues #61, #64 and #65, and #66 is for AURA.

The audit AT-1, round 4 (five other new subagents, on 2026-12-22): hosts; the code changed since round 2; the rules by
their letter; the core checker; the elaborator and the surface language. An external review sent its own audit of
the core checker on the same day, and it counts as part of this round. The auditor of the surface language found
nothing that AT-1 names, in 54,000 changed programs. The others found S-22 to S-27.
35. **An alias keeps the meaning of its arguments** (A.3, S-22): when what it stands for binds a name that is in scope
    where the alias is used, the binder is renamed. *Rejected:* an error in that case, because the author of the
    program does not see the names inside an alias.
36. **A name that a rule takes from a type is new in Gamma** (C.1, (S-Fun), S-23), types that differ only in what they
    bind are one type, and each `_` is a variable of its own. *Rejected:* E-203 for a function type that binds
    a name in scope, because it is common and harmless in the source.
37. **(Con) asks that its result is well-formed** (S-24), as (Inst) and (Prim) do. And in (New), when nothing is expected, the
    content has no refinement around it: the rule had two results and the two checkers took different ones. *Rejected:*
    to keep the refinements, because `Ref` is invariant and a `Ref Nat` would not be a `Ref Int`.
38. **Hosts** (D.6, H.5, S-25). No consumed tag occurs in a configuration; two live tokens of a kind have different numbers;
    a host fails only with E-901 or E-904, and E-902 is said by the machine, when a host consumes a tag twice; a run that
    trapped is over; `prelude_extension` is always one text. The interpreter now also checks that the
    store is its own, that `Machine::call` names a definition and gives all its arguments, that no two of them
    share a tag, that a function given exists and takes as many arguments, that nothing once-only goes to the
    store inside pairs, that the effects of the host are those of the check, and the codes of its traps.
    *Rejected:* to give `Store` by value or behind a handle, which changes the interface for one check of a pointer.
39. **The names that the checker makes are its own** (C.1, S-26): a variable that has one is E-203. *Rejected:* to look for a
    name that is not in use at each comparison, which costs more and has to be right in more places.
40. **The digest is that of the program and not of its printed form** (F-09, S-27). *Rejected:* a mark on definitions in the
    printed form, which would leave the next two things that print alike.
41. **DT-2 has a test about names in types**, from the program that came with the review: types with binders from a small pool
    of names, which repeat, hide and capture. Each program is also compared with itself after every binder got a
    name of its own, so a fault that both checkers share shows. The generator now covers datatypes whose fields
    bind names, and multiplicities; four of five programs are accepted, where one of five was. Five rules about names are
    in `tools/rules_off.py`, which has 27.

Repaired in the code after round 4, without a change of the rules: a `match` on the field of a record with one field was
E-401 or E-903. The minor findings are in issue #64.

The audit AT-1, round 5 (five other new subagents, on 2026-12-22): the same areas as round 4. The one who read the rules
found three gaps in the text for stage 3 (S-28 to S-30), and none in the checker. The one of hosts found two ways to make the
interpreter crash, which need a host, and two others found one that does not (S-31). And two repairs of round 4 were
incomplete: that of S-22 (S-32) and that of S-26 (S-33).
42. **Each thing that the solver knows has a symbol of its own** (4.7, S-28), whatever the names in the program are. *Rejected:* to
    forbid definitions with those names, because the list grows with each datatype and `mul` is a good name.
43. **Every name that a rule makes is new** (C.1, S-29), said once for all the rules, and written in (Exact) and (Unfold). The
    rules were read again one by one for this: those that make a name are (Exact), (Unfold), (S-Refine) and (S-Fun). The
    variables of a pattern and those of a clause are also distinct (E-203), and so are the parameters of a datatype, an alias and a
    primitive; both checkers did it. *Rejected:* a condition in the one rule that failed, which is how S-21 left S-23
    and S-29.
44. **The hypotheses are part of the order and of the sum of contexts** (C.1, S-30): both ask for the same ones. *Rejected:* an order
    where the larger context may have more hypotheses, which is sound and which no rule needs.
45. **What the interpreter does with the values of a host** (S-31): a pair knows from its making whether it holds a
    once-only value, so only `Value::pair` makes one, and `Value::data` the others; and the queue that frees values lives as long
    as the thread. The machine now also compares the names of the operations and primitives of the host, refuses a row with a label twice in
    `Machine::call`, and does not resume a run that ended with a trap. *Rejected:* to look only at the outermost pair, which
    lets a ticket into the store.
46. **The binder of an alias is renamed until its name is free** (S-32) in every scope around the place that uses the alias. The regression
    compares each program with the one where the alias is written out by hand, for seven aliases, ten places and seven
    names. *Rejected:* to rename every binder of every alias, which makes the messages harder to read.
47. **A parameter without a name has none in a comparison** (S-33), in place of a name that nothing else should have. A test
    compares every pair of 576 small types with what their names mean, and DT-2 now puts names of the checker inside types.
    *Rejected:* to refuse such names inside types too, which adds a rule to C.1 for no program.
48. **The digest walks the chain of `let`s by a loop** (S-31), as the checker and the machine do.

Repaired in the code after round 5, without a change of the rules: a `match` on the field of a one-field record, when the
field is itself a record. The minor findings are in issues #64 and #65.

The audit AT-1, round 6 (five other new subagents, on 2026-12-23): **clean**. The areas were the machine and hosts; the code changed since
round 5; the rules by their letter; the core checker; the elaborator and the surface language. Nobody found a program that
`veraic` accepts and that does what AT-1 names. Among other things they ran 105,000 core programs of a new generator, which finds
the faults when a rule is off, and compared 20,792 definitions with aliases with their expansions. The auditors of hosts and of the changed
code each found a defect that needs a host (S-34), which by point 34 is repaired and does not keep the stage open.
49. **What a host gives is checked by a loop** (S-34), and the components of a pair are private, so nothing changes one after
    it is made. The table of tags is tied to its machine, as the store is, and a pair with a once-only value inside is refused where the type is a
    variable. *Rejected:* to run the check on a larger stack, which starts a thread for each value.

What the round noted beside that, a caller of the library that changes the prelude's declarations inside a core program, is point 7 of
issue #65. The other minor findings are in issues #64 and #65.

## D-026 (2026-12-22) — Total functions and `unfold`: two ways to prove `false`

An external review of the specification found them (findings C1 and C2). Both programs were run without checking:
they compute 1 / 0 after a lemma that promises `false`. By the rules, the checker of stage 3 would have accepted
them. The repair is of the specification only; the code belongs to stage 3.

1. **The order of total definitions** (4.4, condition 4). A total definition depends on what its body calls,
   instantiates **or unfolds**, and these dependencies have no cycle, apart from a definition that calls itself.
   `unfold g(..)` in the body of g is E-507 too. *Rejected:* forbidding `unfold` in total definitions, because lemmas
   are total and `unfold` is all they do; and forbidding it only when the measure needs a solver, because the rule
   would then depend on how the obligation is proved. *Cost:* a function cannot use a lemma about itself in its own
   body, even when it would be sound. Such a proof goes in a lemma that is stated after the function.
2. **The arguments of `unfold`** (rule (Unfold)). Each one must have the type of the parameter, by the ordinary rules
   and at any depth, as if it were the argument of a call. Its uses are not counted, because nothing evaluates it.
   `W(0 - 1)` is E-505 at the field, and a `List Int` for a `List Nat` is E-401. *Rejected:* asking for the refinements
   inside the type with a new relation, because the typing rules already say what a value of a type is. *Cost:* a
   list that holds only naturals, and whose type is `List Int`, cannot be unfolded with.
3. The examples E.6, E.7 and E.9 keep their verdicts: their lemmas unfold other functions, and their arguments have
   the type of the parameter, down to the parts.

## D-027 (2026-12-22) — AURA 3.3 supersedes AURA 3.2
Normative AURA source is now docs/spec/aura-3.3/ (start at README.md); docs/spec/aura-3.2/ moved to
docs/spec/archive/. The owner asked for the review and for the new version; two reviewers worked on it apart
from each other, one attacking the claims and one comparing with Rattle. Their findings and what each changed
are in section 0.5 of the new version (R-25 to R-42, D34 to D47), and the review, in Spanish, is
docs/reviews/Revision_AURA_3_2.md.

What the owner should know was wrong in 3.2: contrast was checked for one interaction state at a time;
browsers painted colours other than those the analysis had resolved; controls without a name were accepted;
claim U3 (no cycles among derived signals) was false; source could call the primitives of the elaborator and
so skip the consent gate; and eight forms of table B.3 did not type-check in VERAI 5.1.

What was run: the recogniser, on Appendix E and pilot/; `veraic check`, on Appendix B and on elaborations
written by hand (docs/spec/aura-3.3/tools/elaboration/, now in CI); and pages written by hand from Part VIII,
in Chrome 153 with axe-core 4.14.1. There is still no AURA compiler, and no verdict of Appendix E comes from
a tool.

The first text of 3.3 was attacked in turn: 22 more defects, 3 of them critical, all repaired. That last repair
has not been attacked; the attack rounds of I.2 are where it will be.

Added after the review, with the owner's approval: a handler, or a type `Hnd`, for one of the four reactive
labels or for Telemetry is UI-408 as well (3.2, B.2, Appendix D). VERAI has no handler for an effect that a
primitive performs (D-025, S-16), so one written in source would have ended as ICE-A1, which blames the
elaborator for a mistake of the author.

It closes #33 (the variant `on selected`) and #38 (a combobox whose list is not rendered has
`aria-expanded="false"`; 2.7).
Alternatives considered: patches to 3.2 in place (rejected: verdicts and tables change, and 3.2's own rule
asks for a new number); 4.0 (rejected: the foundation is the same); waiting for Stage S to find these
(rejected: aura-a11y and aura-elab would have been written against rules that cannot work).
The number 3.3, which 3.2 had reserved for the cycle after UC-1, is taken by this revision; that cycle has no
number now.
Spec sections affected (AURA): all ten files. VERAI 5.1: none.

## D-028 (2026-12-23) — What the first AURA front end found in its specification (S-M0)

The parser, the tables of themes and the pre-checker of AURA 3.3 exist (issue #69). Writing them showed where the specification,
or a tool that comes with it, said less than the code needs. No verdict of Appendix E changes, and every component of
`pilot/` parses as before.

**Changes to docs/spec/aura-3.3**

1. **The recogniser was looser than the grammar** (`tools/grammar_check.py`). It accepted a colour of seven digits, any word after
   `text(16px,`, `provides`, `tagged`, `on m` and the like, and `_` as a name; and it rejected `?` when a space was before it.
   It is now as strict as Appendix A, and the parser and it agree on the examples, on `pilot/`, on every AURA program of the test
   suite, and on every text made from an example or a component by deleting one token. A timed bound with an operator after it,
   `after(100ms + 1ms)`, is UI-606, not a syntax error (A-08).
2. **A.4 says what a tag that does not close is** (E-104), and that nodes and blocks count for the limit of 1024 levels (E-107).
   *Rejected:* a limit of AURA's own, because one stack holds both trees.
3. **H.1.1 lists all that Stage S cannot check.** The table left out what VERAI's grammar brings: `affine type`, written multiplicities 0
   and 1, `Nat`, `tagged` props, a divisor that may be 0, `decreases`, `unfold`, `FileH`, declarations of effects, primitives
   and permissions, and handlers. Each needs the core checker, the solver or the capabilities, so the sentence before the table
   already made it UI-190; now the table says so. A `total def` may call itself on a part of a parameter, which needs no solver.
   *Rejected:* accepting them unchecked, because DT-A5 asks that what Stage S accepts passes Stage E.
4. **B.3 says what a call gives an optional prop:** a value of type `Option t`, so `Some(e)`; omitted, it is `None`.
   *Rejected:* wrapping a plain value silently, because `Option (Option t)` would then have two readings.
5. **The prelude of the elaborations lacked two primitives of B.2,** `sigGlobal` and `sigGlobalDerive`. R-34 asks for all the names, and
   now a test compares each name and signature.

**Choices of the implementation**

6. A style that names a token, a state or a breakpoint which does not exist is E-201, and one that names a token of another kind is
   E-401: Appendix D has no code of its own for them.
7. The recorded text of a variant in Appendix E is a line, and a file needs a whole program. The variants of E.4 about
   `a := if .. then 1 else 2; b := 3` have their handler on `onFocus` of the list box: E.4's `onPick` has the row `<sig.write>`, in
   which a `read` is E-403, whatever the variant is about. The lines are unchanged, and so are their codes.
8. A code of Appendix E whose rule belongs to a later milestone is on a list in the test of the examples. Until then the test asserts that
   nothing else rejects the program; each milestone takes its codes from the list, and none is added.
9. `aurac check` says what it has not checked, on standard output, each time it accepts a program. `--profile e` ends with status 2:
   Stage E does not exist, and to check less in silence would be a false answer.
10. The milestones of I.2 in a form that a program can read (A-10, R-23) are a table in `aurac`, compared with the text by
    `aurac doc-check`.
11. `aurac fmt` drops comments, and says so (issue #71).

*Not an error of the specification:* of the ten components of the pilot, five have no diagnostic, four need Stage E (UI-190), and one
is rejected for its types (E-401 and E-403). D-014 had foreseen that: the pilot tested the syntax only.

Spec sections affected (AURA): A.4, B.3, H.1.1, and the two tools. VERAI 5.1: none.

## D-029 (2026-12-23) — What the runtime and the machines found in AURA's specification (S-M1)

aura-elab, aura-fsm and aura-runtime exist (issue #70). As in D-028, writing them showed where the text said less than the code needs,
and in two places something that could not stay. No verdict of Appendix E changes.

**Changes to docs/spec/aura-3.3**

1. **UI-503 counted what does not cause one another** (2.7, Appendix D). "Consecutive reaction ticks" made a chain of a list of 101 rows that
   each load when they are mounted: a trap in development, and in production rows that never load. And it missed loops that go through a
   mount, an unmount, the focus or `after(0ms)`, which would never end. Now each stimulus has a length, one more than that of the one that
   caused it. *Rejected:* a bigger budget, because it moves the first case and does nothing for the others.
2. **The key path was "joined"** (B.3). With a plain separator, the keys "a", "b/c" and "a/b", "c" of two nested lists give one instance, against
   2.7. Different sequences must give different texts.
3. **Orders that two runtimes must share** (2.7), because DT-A2 will compare them: instance-path order takes the positions of the items and not the
   texts of their keys; unmounts come before mounts; the reactions of one machine follow the order in which it entered the states; only an
   instance with a `mount` has a mount and an unmount stimulus.
4. **What ends a computation** (2.7). A reaction whose machine moved on before its turn is cut at its first wait, like one that sends the event itself.
   An unmount expression that waits is cut. The runtime releases the tokens that the program dropped when the instance ends.
5. **The focus across a render** (2.7). Moving it to the node with the same label is not an event: otherwise a program could observe whether a node was
   replaced, and 2.7 says that none can. A node that is no longer focusable has lost the focus.
6. **UI-601 and UI-602** (4.2, Appendix D). `when` clauses that test two machines are UI-602, because no clause covers the states of the other. An
   entry reaction on a state that is never entered is UI-601.
7. **UI-617** (4.2) says what counts as the same node when there is no label, and what a condition that is not a state test counts as.
8. **The register gets H-28:** in a composite, a step of one half starts again the reaction of the other half, so a payment can be requested twice.
   Issue #73 has the alternatives; it is not decided here.

**Choices of the implementation**

9. The tolerance of timers, which 4.4 leaves to the project, is 100 ms over the worse of two timers that the host sets, for the same moment and for 5 ms
   later. The soak harness fails beyond it, and always when a timer is early.
10. The signal and machine core is 7.8 kB compressed, without comments and not minified, with the focus, tokens and requests that share its file. The target of
    H.7 is 6 kB. It is above the target, and that asks for this entry and not for another design. `npm run size` prints it, and CI runs it.
11. A test drives a page in memory (`Page`) that does what a browser does with a click, a key and Tab, as far as the runtime decides about it. It is
    not a browser: that is PT-A2, in S-M3.
12. A computation that waits is a generator, and each `yield` a request. To cancel it is to forget it. *Rejected:* promises, which resume outside a tick
    and cannot be dropped.
13. The composite state budget is a parameter of `aura_fsm::analyse` until `aura.json` is read. UI-616 is one note per control and event, with its states.
14. A golden program may name in `-- ALSO:` the codes that the same mistake brings.
15. UI-732 stays in S-M2 (R-29) and UI-733 in S-M3 (R-38), where I.2 has them.

**What is not done.** H.3 asks for 48 hours of soak before each milestone exit. The harness takes `--hours 48`; nobody has run it for so long, and a job of
GitHub Actions ends after six hours. S-M1 stays open until it is run.

*Seen in the pilot, not an error of the specification:* components 05 and 07 have `onChange` on a check box (UI-105, and UI-103 because `onToggle` is
missing). D-014 had foreseen it. No component that was accepted is rejected now.

Spec sections affected (AURA): 2.6, 2.7, 4.2, B.3, Appendix D, E.12. VERAI 5.1: none.
