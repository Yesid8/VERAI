> AURA 3.2 specification --- file 4 of 10. Index, reading order and cross-reference key: [README.md](README.md).

# PART V: ACCESSIBILITY, BY EVALUATION AND SHAPE ANALYSIS

## 5.1 Assumption set (stated first, on purpose)

- **A-1.** Design tokens are compile-time literals. Themes form a fixed, declared set; every theme defines the same token names with the same kinds (UI-720); each theme is checked independently; switching theme at runtime changes one attribute on the AURA root and nothing else.
- **A-2.** Colours are opaque sRGB literals. A literal with an alpha channel is rejected (UI-701).
- **A-3.** No unknown backdrop under text. The closed style model (5.2) has no background images, opacity, transforms or free positioning, so a node's text is painted on its effective surface. The one construct that leaves normal flow, `layer: overlay`, must declare its own surface (UI-702).
- **A-4.** User-agent forced-colours and high-contrast modes override rendering and are outside the static claim.
- **A-5.** The claim covers every alternative of every component shape and every composition of AURA components through their signatures. Runtime data chooses among alternatives and fixes repetition counts; it cannot produce a structure outside the shape, because VNodes are not first-class (2.2).
- **A-6.** Host non-interference. Host stylesheets do not target AURA-generated classes or elements, and ancestors of the AURA root apply no opacity, filter or blend mode. A top-level component either declares a surface at its root or has its surface requirement honoured by the host; the requirement is printed in the report.
- **A-7.** Extern components behave as their declared a11y signature says, and extern-styled subtrees are outside rules R1, R2, R3 and R12.
- **A-8.** Host callers of exported components type-check against the generated declaration files.

U2 is true modulo A-1..A-8. The compiler prints this list in every compliance report, because an unstated assumption in a compliance artefact is a liability, not a simplification.

## 5.2 The style model

**Tokens.** A theme declares named tokens of three kinds: colours (`#rrggbb`), lengths (`24px`) and text styles (`text(16px, regular)`, `text(14px, bold)`). A text style is **large** if its size is at least 24px, or at least 18.66px and bold (the CSS-pixel equivalents of the 18 point and 14 point bold of SC 1.4.3); otherwise normal.

**Labels and rules.** A node is labelled in render syntax with `@name`; a style rule `@name { ... }` in the same component binds properties to it. Rules are local to the component: there are no selectors, no cascade between rules, and no rule can affect a node of another component. The property set is closed:

| Property | Value | Meaning | Emitted CSS |
|---|---|---|---|
| surface | colour token | background of the node | background-color |
| ink | colour token | text colour | color |
| text | text token | size class of text | font-size, font-weight |
| border | colour token | visible boundary of the node | border: 1px solid |
| focus | colour token | focus indicator colour | outline: 2px solid, outline-offset: 2px, on :focus-visible |
| size | two length tokens | minimum width and height | min-width, min-height, flex-shrink: 0 |
| pad, gap | length token | inner spacing, spacing between children | padding, gap |
| layout | row or column | direction of children | display: flex, flex-direction |
| layer | flow or overlay | overlay leaves normal flow, above the page | position: fixed, z-index from a fixed scale |

**State variants.** `on hover { ... }`, `on focus { ... }`, `on active { ... }`, `on disabled { ... }` inside a rule override colour properties (surface, ink, border, focus) in that state. Geometry cannot vary by state, so sizes are static. The style of a node in state q is its base rule overridden by the q variant.

**Breakpoint variants (D29).** A program may contain one declaration `breakpoints { n1: b1 ... nk: bk }` with strictly increasing lengths (UI-726). It divides viewport widths into k + 1 regimes: n1 below b1, n2 from b1 up to b2, and so on, with an unnamed default regime from bk upwards. Inside a rule, `on n { ... }` overrides `layout`, `pad` and `gap` in regime n; any other property there, or an undeclared name, is UI-725. Geometry is the only thing that varies with the viewport: colours, text styles, sizes and layers do not. Since no rule of 5.5 reads `layout`, `pad` or `gap`, the analysis runs once and its verdicts hold in every regime. Regression R-18 checks that statement on the corpus, by evaluating the rules per regime and comparing.

**Resolution.** For a node n of component C, in a given theme and state:

- the **effective surface** of n is the surface of the nearest ancestor-or-self of n inside C that declares one; if there is none, it is the context surface supplied by the caller (5.4);
- the **effective ink** and **effective text style** of n are those of the nearest ancestor-or-self inside C that declares them; they are resolved lexically, never across a component boundary, and every node with a text child must resolve both (UI-708). Children written at a call site are styled by the caller's rules, wherever the callee's slot places them;
- the **adjacent surface** of n, used for boundaries and focus indicators, is the effective surface of n's parent position (the context surface if n is a root-level node).

Because there is no raw CSS, no class attribute and no style attribute (UI-721), and the emitted CSS sets minima and never fixed extents, the resolved values are the painted values under A-4 and A-6. `extern style` is the stated exception (2.5).

## 5.3 Shapes

The accessibility analysis does not walk a concrete tree. It runs on the **shape** of each component: a finite term obtained from the render syntax by a purely syntactic translation (C.3):

```
s ::= El(tag, role, attrs, style, s...)     -- element with its resolved role, static attribute facts, style rule
    | Text(k)                                -- k = nonempty | maybe-empty
    | Alt(s1, ..., sn)                       -- if / match / render clauses / fallback render
    | Rep(s)                                 -- keyed list: zero or more copies
    | Call(C, facts, s)                      -- child component with its slot content (Empty if none)
    | Slot                                   -- where the caller's children go
    | Seq(s1, ..., sn) | Empty
```

Tags, the role attribute and the presence of event handlers are static; a role given by an expression is UI-718. Attribute values may be dynamic, and the analysis keeps only the facts it needs: whether an accessible-name source is present and provably non-empty (a non-empty literal, or an expression of type NonEmptyStr), which NodeRef a relation attribute points to, the literal value of tabindex. A concrete VNode tree **concretises** a shape by choosing one alternative at every Alt and a count at every Rep; by A-5 every tree the program can render concretises the shape of its root component with calls expanded.

## 5.4 Contexts and a11y signatures

Rules are evaluated on a shape under an **a11y context** with four independent fields:

| Field | Domain | Used by |
|---|---|---|
| surface | the colour tokens of the theme set | R1, R2, R3 |
| role parent | the role set of C.4, or none | R5 |
| within presentational | Bool: inside an ancestor whose role makes its children presentational, or inside a link | R9 |
| heading level | 0..6: level of the last heading in document order, 0 if none | R4 |

Inside one component the context is propagated syntactically: an element that declares a surface changes the surface for its descendants; an element with a non-generic role becomes the role parent of its descendants; and so on (C.3). At a component boundary the context is not visible, which was finding R-02. It is made visible by the **a11y signature** of the component:

- **requires surface**: the set of context surfaces under which every surface-dependent rule in the body passes, in every theme and state, including the requirements of child calls made at context-surface positions;
- **requires context**: the set of role parents under which rule R5 passes for the component's root-level nodes and root-level child calls;
- **requires heading**: the least entry level lo such that R4 passes for every entry level >= lo;
- **provides roots**: the roles of the root-level role-bearing nodes, over all alternatives;
- **provides headings**: the set of possible last-heading levels on exit, and whether the entry level can pass through unchanged;
- **provides interactive**: whether some alternative contains a focusable node;
- **slot**: for a component with a slot, the context at the slot position, each field either a constant or "inherit", and the heading summary split into the parts before and after the slot.

The signature is **inferred** for every AURA component. The provided parts and slot summaries are least fixpoints (start empty, add until stable); the required parts are greatest fixpoints (start from the full domain, remove until stable); recursion among components is handled by the same iteration. All domains are finite and all transfer functions monotone, so inference terminates. An optional `a11y { ... }` block **declares** a signature; the compiler checks that the declaration is at least as strict as the inferred one in what it requires and at least as generous in what it provides (UI-715), and call sites are then checked against the declaration, which gives a component a stable accessibility interface across edits of its body. For extern components the block is mandatory and trusted (2.5).

**Call-site checks.** At `Call(C, facts, s)` under context k: the surface of k must be in C's required surfaces (UI-711, with the failing pair and computed ratio); the role parent of k must be in C's required contexts (UI-712); if k is within a presentational ancestor, C must not provide interactive (UI-713); the heading level of k must be at least C's lo (UI-714). The slot content s is analysed, in the caller, under the context obtained from C's slot summary applied to k.

**Lemma 5.2 (signature exactness).** For a component C without extern parts, the analysis of C's shape with calls expanded succeeds under context k iff k satisfies C's inferred signature field by field. Status: [SKETCH]. Argument: every rule consults exactly one context field (table above), so the set of admissible contexts is a product of per-field sets; the per-field sets are what the fixpoints compute. Executable form: DT-A4 compares, on the golden corpus and on fuzzed component graphs, the modular verdict (signatures) with the verdict of whole-program expansion up to a bounded depth.

## 5.5 The rule set AURA-A11Y

Twelve rules; definitions, algorithms and mappings are in Appendix C (table C.9). In one line each:

- **R1 text contrast.** Every text node: effective ink against effective surface, at 4.5 for normal and 3.0 for large text, in every theme and state.
- **R2 non-text contrast.** Every standalone control (button, text field, checkbox, radio, switch, combobox, slider, spinbutton) has a boundary (border, or own surface) at 3.0 against its adjacent surface; a progressbar's fill is at 3.0 against its track. Items managed by a composite (option, tab, menu items, tree items) and links are exempt.
- **R3 focus indicator.** Every focusable node resolves a focus colour at 3.0 against its adjacent surface.
- **R4 heading order (best practice).** In document order a heading may be at most one level deeper than the previous heading.
- **R5 required context.** A node whose role requires a context role has such a role parent.
- **R6 required owned elements.** A node whose role requires owned elements can only contain allowed ones in role-child position, and some alternative provides one.
- **R7 accessible name.** Every node whose role requires a name has a provably non-empty name source on every alternative.
- **R8 form labelling.** Every form control is labelled by a label element, a wrapping label, aria-labelledby or aria-label.
- **R9 nested interactive.** No focusable node inside a node whose role makes children presentational, or inside a link.
- **R10 role validity.** Elements, roles and ARIA attributes come from the enumerated sets of C.4, with allowed values and required attributes present.
- **R11 keyboard structure.** A non-native interactive node has tabindex and a key handler; a click handler sits only on an interactive node.
- **R12 target size.** Every interactive node resolves a size of at least 24 by 24 CSS pixels, except inline links.

Several rules are deliberately stricter than the success criterion they support (R2 requires a boundary the criterion does not always demand; R3 adds a contrast threshold; R12 implements one of the five exceptions). Stricter is allowed; "satisfied" is not claimed.

## 5.6 The theorem

**Theorem 5.3 (Static rule conformance).** Let P be an accepted program without extern parts. For every declared theme, every interaction state, every breakpoint regime, and every concrete VNode tree that concretises the shape of a top-level component of P under a context satisfying its signature, rules R1..R12 hold of the tree, under A-1..A-6, where R10 reads the attributes of each node as they are written in the source: a relation attribute that the runtime omits from a tree because its node is not rendered (2.7) counts as present. With extern parts the statement holds outside extern-styled subtrees and relative to the declared signatures of extern components (A-7). Status: [SKETCH] for the argument --- induction on concretisation, each rule being a predicate on (node, context) pairs that the analysis evaluates on every alternative, with Lemma 5.2 at calls --- and [TESTED] for the transcriptions of the contrast formula and the role tables. Executable forms: the axe differential (H.3), the mutation corpus (5.8), the golden contrast set (C.1), DT-A4.

What the theorem is about is rules, not criteria. The 3.0 statement "satisfies the listed WCAG 2.2 AA criteria" is retracted (D19): heading order is not a failure condition of SC 1.3.1, SC 2.4.6 concerns whether headings and labels are descriptive and no static rule decides that, and a finite set of checks cannot establish that a success criterion is met.

## 5.7 The compliance report

`aurac report` emits, as Markdown and as JSON, for a build: (1) the sentence "This report states conformance to the AURA-A11Y rule set. It does not state that any WCAG success criterion is satisfied."; (2) assumptions A-1..A-8 in full; (3) the trusted computing base of 1.3 with versions and hashes, and the declared breakpoints; (4) per rule: its definition, the success criteria it supports, the corresponding axe rules, the number of (node, theme, state) checks performed, and for R4 the label "best practice"; (5) every extern component and extern-styled subtree, by name and location; (6) every exported component with its surface requirement and capability props; (7) the exceptions applied (inline links under R12; disabled variants reported and not enforced under R1); (8) the mutation kill table (5.8); (9) the criteria and concerns not checked, flagged for human audit: content quality of names and headings, reading order beyond document order, motion, captions, cognitive accessibility, the naming of tables, and landmark nesting across component boundaries; (10) for every table of Appendix C, what it was checked against (H.6). The words "satisfies", "meets" and "conforms to WCAG" do not occur in generated reports; regression R-07 greps for them.

## 5.8 The mutation corpus (false negatives)

The axe differential catches what the checker misses only where axe happens to look. To measure the checker's own false negatives, each rule has seeded-defect operators that are applied to every applicable site of every accepted program in the golden corpus:

| Rule | Mutation operators |
|---|---|
| R1 | replace ink by the surface token; replace ink by the theme's nearest token that fails the threshold |
| R2 | replace border by the adjacent surface token; replace a progressbar fill by its track token |
| R3 | delete the focus property; replace focus by the adjacent surface token |
| R4 | deepen a heading by two levels |
| R5 | replace the required role parent by a generic element |
| R6 | replace an owned child's role by generic |
| R7 | delete aria-label; replace a text name by the empty string; delete alt |
| R8 | delete the label element; delete its for reference |
| R9 | wrap a focusable node in a button |
| R10 | misspell a role; add an attribute outside the role's allowed set; give an enumerated attribute an invalid value |
| R11 | delete tabindex; delete the key handler of a non-native interactive node |
| R12 | replace a size token by a length below 24px |

A mutant is **killed** if the checker rejects it with the diagnostic code of the mutated rule. The requirement is absolute: every rule kills every one of its mutants, and a surviving mutant is a stop-the-line defect of the checker or of the operator. Kill counts per rule are printed in the compliance report. Where an axe rule corresponds, the rendered mutant is also scanned and agreement is recorded as information, not as a requirement.
