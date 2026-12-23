> AURA 3.3 specification --- file 7 of 10. Index, reading order and cross-reference key: [README.md](README.md).

# APPENDIX C: ACCESSIBILITY ALGORITHMS AND TABLES

Every transcribed item says what it was checked against. **[verified]**: checked in November or December 2026 against a public source named here or in H.6 (WCAG 2.2, MDN, the web-platform-tests for ARIA contextual roles, the axe-core rule documentation). **[checked: aria-query 5.3.2]**: compared mechanically with the role data of that package, which transcribes WAI-ARIA 1.2 and the HTML element mappings; the comparison is repeatable and becomes a doc-test (regression R-21). **[measured: Chrome 153]**: a page with the CSS of Part VIII was opened in that browser and its computed styles, boxes and accessible names were read. **[AURA rule]**: a deliberate choice of this specification, stricter than the sources require. Annex H.6 records the corrections the comparison produced. No item is left unverified without saying so.

## C.1 Contrast

Relative luminance of an opaque sRGB colour with 8-bit channels R, G, B: divide each by 255 to get c; linearise c as c/12.92 if c <= 0.04045, else ((c + 0.055)/1.055)^2.4; then L = 0.2126 R' + 0.7152 G' + 0.0722 B'. Contrast ratio of two colours: (L1 + 0.05)/(L2 + 0.05) with L1 the larger. Thresholds: 4.5 for normal text; 3.0 for large text (5.2) and for non-text boundaries and focus indicators. **[verified]**: the thresholds, the definition of large text, and the linearisation constant 0.04045, which is the value in the current WCAG 2.2 definition (it printed 0.03928 before May 2021; no 8-bit channel value lies between the two, so no verdict on 8-bit colours depends on it).

Arithmetic: f64, comparison `ratio >= threshold - 1e-9`, with a DECISIONS.md entry; ratios are reported to two decimals, rounded down, so a reported 4.49 never passes. **Golden contrast set** (replaces the "W3C sample table" that 3.0 cited and that could not be traced): black on white is exactly 21; a colour against itself is exactly 1; the ratio is symmetric; at least 200 pairs whose ratios are computed by an independent second implementation in the test suite and whose pass/fail verdicts agree with axe-core's color-contrast rule on rendered fixtures. The example token set of Appendix E is part of the golden set with the ratios printed there.

## C.2 Pair enumeration

The style of a node varies with a set of states (5.2). For every component and theme, a pair (a, b) of colours is **painted** if a is the value of one property and b that of another in some combination of states:

- if both come from the same node, the combinations are all the sets Q of { hover, focus, active, selected }, and a and b are taken in the same Q;
- if a comes from node m and b from an ancestor n of m, each has its own set, and every combination counts, with one exception: the pointer over a node is over its ancestors too, so a pair with `hover` in the set of m and not in that of n is left out, unless m is an `input`, `textarea` or `select`, which is also under `hover` when the pointer is on its label, somewhere else. There is no such exception for `active`: a button on which Space is held down is active and its ancestors are not **[measured: Chrome 153]**;
- if b comes from the context, it is any token of the context's set.

The state disabled is computed and reported but not enforced, following SC 1.4.3, which sets no contrast requirement for text that is part of an inactive user interface component **[verified]**. With style resolution as in 5.2:

- R1 pairs: for every node that shows text, (effective ink, effective surface, size class of the effective text style);
- R2 pairs: for every node whose role is button, textbox, searchbox, checkbox, radio, switch, combobox, slider or spinbutton, in each set of states, (border, adjacent surface) if the rule gives a border in that set, else (own surface, adjacent surface) if it gives a surface different from the adjacent one, else failure UI-709; for every native checkbox, radio and range, additionally (effective ink, effective surface), its mark; for every node with role progressbar, additionally (fill, own surface), and a progressbar without `fill` or without `surface` is UI-709;
- R3 pairs: for every focusable node, (focus colour with focus in the set, adjacent surface); a focusable node with no resolvable focus colour is UI-707.

Why sets: `@b { surface: panel  ink: fg  border: edge  on hover { surface: panelHover }  on focus { ink: edge } }` passes in the light theme of E.0 at rest (15.79), under the pointer (14.03) and with the focus (4.51). With the focus and under the pointer it is 4.01, and a browser paints exactly that **[measured: Chrome 153]**.

A pair whose surface component is the context surface is evaluated symbolically: it contributes, to the component's required surfaces, the set of colour tokens against which it passes in every theme (C.7).

## C.3 Shape translation and context propagation

Translation of render syntax to shapes (5.3): an element becomes El with its resolved role (explicit role attribute if present, else the implicit role of C.4); a string literal becomes Text(nonempty) if it contains a non-space character, else Text(maybe-empty); `{e}` becomes Text(nonempty) if e has type NonEmptyStr, Int or Bool, else Text(maybe-empty); `if` and `match` become Alt over their branches (a missing else is Empty); `for` becomes Rep of its body; a component call becomes Call with the translation of its children, and for a rule that looks for text inside it, R7 or R8, it counts, like `<slot/>`, as Text(maybe-empty); `<slot/>` becomes Slot; the render clauses of a component, together with every `fallback render` subtree, become one Alt at the root.

Context propagation through El(tag, role, attrs, style, children), given context (surface, role parent, within presentational, hidden, heading level):

- surface for the children: the set of values of the element's declared surface over the sets of states, if it declares one, else unchanged;
- role parent for the children: the element's role unless it is generic, none or presentation, in which case unchanged; for a group, `group in r` when the group's own role parent r is listbox, menu, menubar or tree, else plain `group`;
- within presentational for the children: true if the element's role is in the presentational-children set of C.5 or is link, else unchanged;
- hidden for the children: true if the element has `aria-hidden`, else unchanged;
- heading level: children are analysed left to right, threading the level; a heading element of level n requires n <= level + 1 (rule R4) and sets the level to n. Alt yields the union of its branches' exit levels; Rep(s) yields the least fixpoint of s's transfer function including the entry level; Call applies the callee's heading summary, with the slot content threaded between its two parts.

## C.4 The enumerated sets

Anything outside these sets is UI-718. The sets are deliberately small; extending them is a specification change.

**Elements** and implicit roles **[checked: aria-query 5.3.2]**, with the deviations stated under the table:

| Element | Implicit role | Focusable natively |
|---|---|---|
| div, span | generic | no |
| p | paragraph (treated as generic by the rules) | no |
| h1 .. h6 | heading, level 1 .. 6 | no |
| button | button | yes |
| a with href | link | yes |
| input type text, email | textbox | yes |
| input type password | no role; a form control for R8 | yes |
| input type search | searchbox | yes |
| input type number | spinbutton | yes |
| input type range | slider | yes |
| input type checkbox | checkbox | yes |
| input type radio | radio | yes |
| textarea | textbox | yes |
| select | combobox | yes |
| option | option | no |
| label, legend | none of the role set (labelling elements) | no |
| ul, ol | list | no |
| li | listitem | no |
| table | table | no |
| thead, tbody | rowgroup | no |
| tr | row | no |
| th | columnheader | no |
| td | cell | no |
| img | img | no |
| form | form | no |
| fieldset | group | no |
| nav, main, header, footer, section | navigation, main, banner, contentinfo, region | no |

Deviations from the HTML mapping, each made safe by a rule. (1) `form` and `section` have the roles form and region only when they have an accessible name; AURA requires that name (R7), so in an accepted program the mapping is exact. (2) `header` and `footer` have the roles banner and contentinfo only when they are not inside main, nav or section; AURA rejects them there within one component (UI-718), and the compliance report says that nesting across component boundaries is not checked. (3) `th` is a columnheader; AURA has no `scope` attribute, so a row header is written with an explicit role. (4) `select` is a combobox because AURA has neither `multiple` nor `size`. (5) `li` is a listitem only as a direct child of a list, so the content model below asks for that.

Two elements of 3.2 are gone. `progress` draws its own bar, in the browser's colours, and ignores its children, so nothing the rules said about its fill was about what is painted; a progress bar is a `div` with the role and the property `fill`. `dialog` is not shown without an `open` attribute that AURA did not have; a dialog is a `div` with the role, as in E.10.

**Content model** (UI-718 unless another code is given) **[AURA rule]**, where the HTML standard is looser:

- `input`, `img` and `textarea` have no children, and neither has a node with role progressbar. React refuses to render the first two with children.
- `select` contains `option` elements, through `for`, `if` and `match` too, and at least one on some alternative. An `option` element occurs only there and contains only text. It is native: R5, R11 and R12 do not apply to it.
- `ul` and `ol` contain `li` elements, component calls and the slot, through `for`, `if` and `match` too, and nothing else, not even a `div` (UI-717). An `li` is a direct child of `ul` or `ol`, or the root element of its component, or directly in a slot; and what stands in a list through a call or a slot has only `li` elements as root elements, not merely the role listitem among its roots, because a `div` around an `li` takes the role from it in the page (UI-717).

**Literal attributes.** `role`, `type`, `tabindex`, `aria-level` and `aria-hidden` decide the role, the focus and what is hidden, so they are literals: `tabindex` is "0" or "-1", or `{if e then "0" else "-1"}` in either order; `aria-level` is 1 to 6; `aria-hidden` is `{true}`. `aria-level` is only for the role heading on an element that is not h1 to h6. An element h1 to h6 has the level of its tag.

**Roles that an interactive element may be given** **[checked: axe-core 4.14.1, which transcribes ARIA in HTML]**, restricted to AURA's roles. Browsers ignore none and presentation on an element that can have the focus **[verified]**, so `<button role="none">` is still a button, and without a name; every role that is not in this table is UI-718 on these elements, and those two and generic always are.

| Element | Roles it may be given, besides its own |
|---|---|
| button | checkbox, combobox, link, menuitem, menuitemcheckbox, menuitemradio, option, radio, switch, tab, treeitem |
| a with href | button, checkbox, menuitem, menuitemcheckbox, menuitemradio, option, radio, switch, tab, treeitem |
| input type checkbox | menuitemcheckbox, option, switch |
| input type radio | menuitemradio |
| input type text | combobox, searchbox, spinbutton |
| other input types, textarea, select | none |

**Roles.** Widget roles: button, link, checkbox, radio, switch, textbox, searchbox, combobox, slider, spinbutton, tab, option, menuitem, menuitemcheckbox, menuitemradio, treeitem. Composite roles: listbox, tablist, menu, menubar, radiogroup, tree, grid. Structure roles: heading, list, listitem, table, rowgroup, row, cell, gridcell, columnheader, rowheader, group, img, tabpanel, progressbar, generic, none, presentation. Landmark roles: banner, navigation, main, complementary, contentinfo, region, form, search. Live and window roles: alert, status, dialog, alertdialog.

A node is **interactive** if its role is a widget role or it is natively focusable. A node is **focusable** if it is natively focusable or carries a tabindex. It is a **tab stop** if it is focusable and its `tabindex` is not the literal "-1"; with the conditional form it counts as one. An **item** is a node whose role R5 places in a composite: option, tab, the menu items, treeitem, gridcell, and a radio inside a radiogroup. A node is **non-native interactive** if it has a widget role and is not natively focusable.

**HTML attributes** accepted, besides the event attributes of 2.6: role and tabindex on any element, and the following **[AURA rule]**: `type` on button ("button", "submit") and input; `value` on input, textarea, select and option; `checked` on a checkbox or radio; `href` on a; `src` and `alt` on img; `for` on label; `name`, `disabled` and `required` on button (not `required`), input, textarea and select; `placeholder` on textarea and the text inputs; `rows` on textarea; `min`, `max` and `step` on input of type number or range. A placeholder is never a label.

**ARIA attributes** accepted: aria-label, aria-labelledby, aria-describedby, aria-controls, aria-selected, aria-checked, aria-expanded, aria-disabled, aria-hidden, aria-live, aria-busy, aria-current, aria-required, aria-invalid, aria-orientation, aria-multiselectable, aria-modal, aria-level, aria-valuemin, aria-valuemax, aria-valuenow. Relation attributes (aria-labelledby, aria-describedby, aria-controls) take a NodeRef. Boolean-valued attributes take Bool; aria-live takes "polite" or "assertive"; aria-orientation takes "horizontal" or "vertical"; the three value attributes take Int. Required attributes per role **[checked: aria-query 5.3.2]**, for a role given explicitly on an element that does not have it natively: checkbox, radio, switch, menuitemcheckbox, menuitemradio: aria-checked; option, treeitem: aria-selected; slider: aria-valuenow; heading: aria-level; combobox: aria-expanded and aria-controls. A native checkbox or radio takes its state from `checked`, whatever role it has been given, and `aria-checked` on it is UI-718. The working draft of WAI-ARIA 1.3 no longer has the last requirement; AURA keeps it as a rule of its own **[AURA rule]** (H.6).

**Attributes that a role supports** **[checked: aria-query 5.3.2]**. aria-describedby, aria-controls, aria-hidden, aria-live, aria-busy and aria-current are for every role. The others only where this table has them; elsewhere they are UI-718. An `input` of type password has no role and takes those of textbox.

| Attribute | Roles |
|---|---|
| aria-label, aria-labelledby | every role except generic, none, presentation, and the paragraph of `p` |
| aria-disabled | every widget role; listbox, tablist, menu, menubar, radiogroup, tree, grid; group, row, gridcell, columnheader, rowheader |
| aria-expanded | button, link, checkbox, switch, combobox, tab, menuitem, menuitemcheckbox, menuitemradio, treeitem, listbox, row, gridcell, columnheader, rowheader |
| aria-checked | checkbox, radio, switch, menuitemcheckbox, menuitemradio, option, treeitem |
| aria-selected | tab, option, treeitem, row, gridcell, columnheader, rowheader |
| aria-required | checkbox, switch, menuitemcheckbox, menuitemradio, textbox, searchbox, combobox, spinbutton, listbox, radiogroup, tree, gridcell, columnheader, rowheader |
| aria-invalid | the same, and slider |
| aria-orientation | slider, listbox, tablist, menu, menubar, radiogroup, tree |
| aria-multiselectable | listbox, tablist, tree, grid |
| aria-modal | dialog, alertdialog |
| aria-level | heading (the role data also has listitem, treeitem, tablist and row, where AURA does not accept it) |
| aria-valuenow, aria-valuemin, aria-valuemax | slider, spinbutton, progressbar |

## C.5 Role tables

**Required context roles** (rule R5). **[verified]** against the web-platform-tests for ARIA contextual roles and **[checked: aria-query 5.3.2]**, restricted to AURA's role set (treegrid and directory are outside it). The two sources differ on one row: aria-query lists no required context for option, while the web-platform-tests and the listbox pattern of the ARIA Authoring Practices place an option in a listbox or in a group inside one; AURA keeps the requirement. aria-query also admits rowgroup as a context of rowheader; AURA requires row, which is stricter.

| Role | Role parent must be one of |
|---|---|
| option | listbox, group |
| tab | tablist |
| menuitem, menuitemcheckbox, menuitemradio | menu, menubar, group |
| treeitem | tree, group |
| listitem | list |
| row | table, grid, rowgroup |
| rowgroup | table, grid |
| cell, gridcell, columnheader, rowheader | row |

Where the table says group, the group's own role parent must be the corresponding composite: `group in listbox` for option; `group in menu` or `group in menubar` for the menu items; `group in tree` for treeitem **[AURA rule]**. The role parent of a context records which it is (C.3), so the requirement holds across component boundaries as well: it follows the authoring-practice patterns and is stricter than the role data, which names group without saying where the group must be. Generic, none and presentation nodes are transparent: the role parent is the nearest ancestor with any other role.

**Required owned elements** (rule R6):

| Role | Role-children must be among | Status |
|---|---|---|
| list | listitem | [verified]; [checked: aria-query 5.3.2] |
| listbox | option, group | [verified]; [checked: aria-query 5.3.2] |
| menu | menuitem, menuitemcheckbox, menuitemradio, group | [verified] for the three item roles; [checked: aria-query 5.3.2] for all four |
| menubar | menuitem, menuitemcheckbox, menuitemradio, group | [checked: aria-query 5.3.2] |
| tablist | tab | [checked: aria-query 5.3.2] |
| radiogroup | radio | [checked: aria-query 5.3.2] |
| tree | treeitem, group | [checked: aria-query 5.3.2] |
| table, grid | row, rowgroup | [checked: aria-query 5.3.2] |
| rowgroup | row | [checked: aria-query 5.3.2] |
| row | cell, gridcell, columnheader, rowheader | [checked: aria-query 5.3.2] |

**Presentational-children roles** (rule R9) **[checked: aria-query 5.3.2]**: button, checkbox, img, menuitemcheckbox, menuitemradio, option, progressbar, radio, slider, switch, tab. AURA adds link.

**Roles that require an accessible name** (rule R7). The set is: button, link, menuitem; combobox, listbox, searchbox, slider, spinbutton, textbox; checkbox, radio, switch, menuitemcheckbox, menuitemradio, radiogroup; option, treeitem, tree, grid, tabpanel; img, heading, progressbar; region; dialog, alertdialog --- all of which the role data marks as requiring a name **[checked: aria-query 5.3.2]** --- together with menu, which the corresponding axe rule covers **[verified]**, and tab and form, which are **[AURA rule]**: a tab is named from its content, and an unnamed form is not a landmark. Tree, grid and tabpanel are new in 3.2; the comparison showed 3.1 had omitted them. The role data also marks table, columnheader and rowheader as requiring a name. R7 does not enforce these, and the compliance report lists table naming for human audit.

**Name from content** is accepted for **[checked: aria-query 5.3.2]**: button, link, heading, tab, option, menuitem, menuitemcheckbox, menuitemradio, treeitem, checkbox, radio, switch, cell, gridcell, columnheader, rowheader; never on an `input`, `textarea` or `select`, which have no content.

## C.6 Rule algorithms

- **R1, R2, R3.** Evaluate every pair of C.2 by C.1. Failures: UI-703 (text), UI-709 (non-text), UI-707 (focus), each with node, theme, the sets of states, both tokens, the computed ratio, and the tokens that would pass in every theme; a node that shows text without a resolvable ink or text style, or a mark without an ink, is UI-708.
- **R4.** As in C.3. Failure UI-704, with the path and both levels. No construct resets the level; the 3.0 statement that landmarks reset heading scope is withdrawn as untraceable. The rule is labelled best practice everywhere it is reported.
- **R5.** For every node whose role has a row in the required-context table: its role parent, from the context, must be in the row. Failure UI-705 (inside a component) or UI-712 (at a call site).
- **R6.** Two conditions. (a) A node with a role, whose role parent has a row in the required-owned table, must have a role of that row; when the role parent is `group in r`, a role of the row of r. It is checked from the child, with the role parent of the context, so it reaches the roots of a component (UI-712 at the call) and what a caller puts in a slot (UI-717). A node under `aria-hidden` is exempt. (b) A node whose role has a row must have, on some alternative, a role-child of the row that is not hidden (a child component contributes its provided roots); a group counts only if it has such a child itself. The slot counts as one inside the component that has it, and then the caller must provide it. Failure UI-717. A repetition counts as able to provide a child; that the list is non-empty at runtime is not checked.
- **R7.** For every node whose role requires a name, on every alternative, at least one source must be provably non-empty: aria-labelledby pointing to a label all of whose nodes contain Text(nonempty) on every alternative, one of which is rendered wherever the referring node is; aria-label with a non-empty literal or a NonEmptyStr value; for img, the alt attribute likewise; for `input`, `textarea` and `select`, a label element as in R8; for roles with name from content, a Text(nonempty) descendant on every alternative. Text under `aria-hidden` never counts, also when aria-labelledby points to it **[AURA rule]**. Failure UI-706.
- **R8.** Form controls are: input, textarea, select, and nodes with role textbox, searchbox, combobox, slider, spinbutton, checkbox, radio, switch or listbox. Each must have, on every alternative, a source accepted by R7, or, **only if it is an `input`, `textarea` or `select`**, a label element: one with `for={@n}` naming it, containing Text(nonempty) and rendered wherever the control is; or one that is its ancestor and contains Text(nonempty). HTML labels no other element of AURA's set but `button`, which has its content: `<label for={@s}>` does nothing for `<div @s role="checkbox">` **[verified]**. Failure UI-719.
- **Rendered wherever (R7, R8).** Node n is rendered wherever node m is when every tree that concretises the component's shape (5.3) and contains m also contains n. Each `if` and `match` chooses its alternative on its own, so nodes under two `if`s with the same condition are not rendered wherever each other are; and a list may be empty, so a node inside a `for` is not rendered wherever a node outside it is. Inside one `for`, the question is asked within one item. A name or a label that is not rendered wherever the node it names is does not count, whatever happens at runtime. The converse is not asked: a label may stay when its control is not rendered. **[AURA rule]**: it is stricter than HTML and ARIA, which only look at the page as it stands.
- **R9.** A focusable node under a context that is within presentational is UI-713; a call whose callee provides interactive under such a context is UI-713 at the call site. In the same way, a focusable node at or under a node with `aria-hidden`, and a call whose callee provides interactive under one, is UI-730: a person would reach with Tab a control that a screen reader does not announce.
- **R10.** Element not in the element set, role not in the role set, role given by an expression, role that the element may not be given, ARIA attribute not in the attribute set or not supported by the role, HTML attribute on an element that does not take it, expression where C.4 asks for a literal, value outside the attribute's domain, content outside the content model, a missing required attribute, or a `header` or `footer` inside main, nav or section of the same component: UI-718. The rule reads the attributes as they are written in the source: an attribute that is omitted from a render because its node is not there (2.7) is not missing.
- **R11.** (a) A non-native interactive node must carry a tabindex and an onKeyDown handler. (b) A node with onClick must be interactive. (c) `tabindex` with the value "-1", as a literal or in the conditional form, is for items, native or not, whose focus the composite manages, and for nodes that are not interactive, which may receive the focus from `Dom.focus`; on any other interactive node it is an error, because Tab would never reach it. (d) A composite (listbox, tablist, menu, menubar, radiogroup, tree, grid) must be a tab stop with an onKeyDown handler, or contain a tab stop on every alternative (the conditional form counts, because the runtime sees to it that one item is reachable, 2.7; a child component contributes `provides tabstop`; for the slot, the caller must provide it), or be the target of `aria-controls` of a tab stop in the same component whose onKeyDown performs `Dom.focusItem` or `Dom.focus`: that is how a combobox or a menu button opens its list. Failure UI-716.
- **R12.** Every interactive node must resolve a size whose two length tokens are both at least 24px in every theme. Exempt: a link whose parent node also has a text child and declares no `layout` in any regime (the inline exception; with a layout the link is a box of its own and not part of a sentence). Failure UI-710. The other exceptions of SC 2.5.8 --- spacing, equivalent control, user-agent control, essential --- are not implemented: AURA is stricter than the criterion here. **[verified]**: the 24 by 24 CSS pixel minimum and the list of exceptions.

**Warnings about controls that exist and do nothing (D43).** The rules ask that a name and a handler are there. The following ask, where it is cheap, whether they can be of use. They change no verdict, and no program that this document marks ACCEPTED gives one that its comment does not name.

- **UI-727.** A handler whose body is `()`, or an onKeyDown whose function does not use its argument.
- **UI-728.** Inside a `for`, an interactive node all of whose name sources are constants: twenty buttons called "Delete". A component whose root control has a constant name says so in its inferred signature, so the warning also reaches calls.
- **UI-729.** An `aria-label` literal that does not contain the literal visible text of its node, compared without case and white space. Text under `aria-hidden` is not compared: that is how a sign such as "x" is kept out of the name. Someone who speaks to the computer says what is visible (SC 2.5.3 Label in Name, A).
- **UI-731.** A composite whose items all have `tabindex="-1"` and in which neither its onKeyDown, nor that of an item in the same component, nor that of the control whose `aria-controls` names it performs `Dom.focus` or `Dom.focusItem`: the items cannot be reached with the keyboard. Native radios are exempt, since the browser moves among them.

## C.7 Signature inference

Input: the shapes of all components and the token tables. (1) Compute by least fixpoint, for every component: provided roots, provided headings and passthrough, provided interactive, provided tabstop (a greatest fixpoint, since it says "on every alternative"), and the slot summary. (2) Initialise required surfaces to all colour tokens, required contexts to all values of the field plus none, and lo to 0. (3) Repeat until nothing changes: for each component, remove from its required surfaces every token under which some context-surface pair fails in some theme or set of states, or under which some child call at a context-surface position is not admitted by the callee's current required surfaces; remove from its required contexts every role parent under which R5 or R6(a) fails for a root-level node or a root-level child call is not admitted; raise lo to the least level under which R4 passes given the callees' current lo. (4) Check everything that does not depend on the context (all rules on nodes with a determined context) and every call site. (5) A component whose required surfaces or required contexts are empty is rejected at its declaration with UI-711 or UI-712: no context can host it. Complexity is polynomial in the program size times the number of colour tokens and roles.

## C.8 Axe configuration

The axe-core version is pinned in the lockfile. The AURA configuration enables the default rule set and additionally `target-size`, and `label-content-name-mismatch`, which are disabled by default **[verified]**. Fixtures are rendered inside a harness page that supplies a document title, a language attribute, a main landmark and a level-one heading, so page-level rules do not fire on isolated components. A scan is made at rest and, for each node with a state variant, with the pointer on it and with the focus on it, since axe sees only the state in which it looks. Zero violations are required on the golden corpus in every theme and, when breakpoints are declared, at one viewport width per regime. A violation of an axe rule that corresponds to an AURA rule (C.9) is a checker defect and stops the line. A violation of any other axe rule is a specification gap: it is recorded, and resolved either by a new rule or by an explicit non-claim in the compliance report.

## C.9 The rule table

| Rule | Checks | Supports (WCAG 2.2) | Corresponding axe-core rules | Diagnostics |
|---|---|---|---|---|
| R1 text contrast | C.2, C.6 | SC 1.4.3 Contrast (Minimum), AA | color-contrast | UI-703, UI-708, UI-711 |
| R2 non-text contrast | C.2, C.6 | SC 1.4.11 Non-text Contrast, AA | none; golden set and mutation corpus only | UI-709, UI-711 |
| R3 focus indicator | C.2, C.6 | SC 2.4.7 Focus Visible, AA | none; generated focus scenario | UI-707, UI-711 |
| R4 heading order (best practice) | C.3, C.6 | none as a failure condition; advisory practice related to SC 1.3.1 | heading-order (tagged best-practice) | UI-704, UI-714 |
| R5 required context | C.5, C.6 | SC 1.3.1 Info and Relationships, A | aria-required-parent | UI-705, UI-712 |
| R6 required owned elements | C.4, C.5, C.6 | SC 1.3.1 Info and Relationships, A | aria-required-children, list, listitem | UI-717, UI-712 |
| R7 accessible name | C.5, C.6 | SC 4.1.2 Name, Role, Value, A | button-name, link-name, input-button-name, aria-command-name, aria-input-field-name, aria-toggle-field-name, aria-progressbar-name (tagged for SC 1.1.1), aria-dialog-name (best-practice) | UI-706 |
| R8 form labelling | C.6 | SC 4.1.2 Name, Role, Value, A | label, select-name, aria-toggle-field-name | UI-719 |
| R9 nested interactive | C.5, C.6 | SC 4.1.2 Name, Role, Value, A | nested-interactive, aria-hidden-focus | UI-713, UI-730 |
| R10 role validity | C.4, C.6 | SC 4.1.2 Name, Role, Value, A | aria-roles, aria-valid-attr, aria-valid-attr-value, aria-required-attr, aria-allowed-attr, aria-prohibited-attr, and presentation-role-conflict (best-practice) | UI-718 |
| R11 keyboard structure | C.6 | SC 2.1.1 Keyboard, A | none; generated keyboard scenario | UI-716; warnings UI-727, UI-731 |
| R12 target size | C.6 | SC 2.5.8 Target Size (Minimum), AA | target-size | UI-710 |
| no rule: label in name (warning) | C.6 | SC 2.5.3 Label in Name, A | label-content-name-mismatch | UI-729 |

The success-criterion numbers, names and levels, and the axe rule identifiers with their tags, are **[verified]**. "Supports" means: a violation of the rule is evidence of a failure of the criterion or of an associated practice; conformance to the rule is necessary-looking evidence and never sufficient. SC 2.4.6 Headings and Labels is not in the table: whether a heading or label describes its topic is not statically decidable, and it is listed in the report for human audit.

# APPENDIX D: DIAGNOSTIC CODES (UI RANGE, COMPLETE)

Severity is error unless stated. Core errors (E-xxx) pass through with UI-flavoured framing. Every code has at least three golden tests (inherited policy, VERAI 5.1 H.8).

| Code | Meaning |
|---|---|
| UI-102 | `for` without a key, or key not of type Int or Str, or key not pure in the item |
| UI-103 | Form control not controlled: value/checked without its handler, or the handler without the value |
| UI-104 | Event handler payload type does not match the event attribute |
| UI-105 | Event attribute on an element that does not support it |
| UI-106 | Extern component without a props block or a11y block |
| UI-190 | Construct requires the Stage E toolchain (refined props, tokens, telemetry, degradation, TCLP) in a Stage S build |
| UI-191 | An escape --- extern component, extern style or `fail_open` --- that the project file does not allow (2.5) |
| UI-301 | Resource token consumed twice (framing of core E-301) |
| UI-302 | Warning: resource token dropped without being consumed (framing of core W-310) |
| UI-303 | Not used since 3.3. A trap token carries its layer (2.7), so it cannot be released in another one. The number is not given again |
| UI-304 | Token type in a position where it could be copied: content of a signal, machine context or telemetry field, list or option, reference, or prop (framing of core E-308) |
| UI-305 | Mount expression whose type is not Unit, a token type or a pair of these |
| UI-306 | Token captured by an event handler, an entry reaction or another function value (framing of core E-307) |
| UI-402 | Static dependency cycle among derived signals; cycle path and split hint |
| UI-403 | Derive body performs an effect other than sig.read |
| UI-404 | Signal or machine name used as a value |
| UI-405 | Render expression performs an effect other than sig.read or fsm.read |
| UI-406 | Signal prop mode violation: write through a read-mode prop, or a derived or read-mode signal bound to a write-mode prop |
| UI-407 | In a derive body, or in a def that one reaches: a signal read, or a prop mentioned, whose type contains a function type with a non-empty effect row |
| UI-408 | Raw reference operation (new, get, put), direct `do` on a reactive label or on Telemetry, a handler or a type `Hnd` for one of them, or a name that B.2 marks "elaborator only", in AURA source |
| UI-501 | Runtime: second write to one signal in one tick. Trap in dev and test; last write wins plus telemetry in production |
| UI-502 | Runtime report: invariant bound expired with no exit taken, or a timed transition outside the declared tolerance (tests) |
| UI-503 | Runtime: chain budget exceeded (2.7). Trap in dev and test; chain cut plus telemetry in production |
| UI-601 | Unreachable state: a declared state of a base machine that is not graph-reachable, or a render clause, state test or entry reaction that matches only dead pairs or unreachable states |
| UI-602 | Graph-reachable state without a render clause, or `when` clauses that test two machines |
| UI-603 | Unknown state, event, context field or clock in a transition, pattern, send or reaction |
| UI-604 | Guard or action expression not pure and total, or guard not Bool |
| UI-605 | Timed progress failure: invariant state with no exit satisfiable within the bound |
| UI-606 | Non-literal timed bound |
| UI-607 | Composite state budget exceeded |
| UI-608 | Synchronised event not declared in both machines, or with different payload types |
| UI-609 | Event name declared in both machines of a composition but not listed in sync |
| UI-610 | Note: dead pairs of a composite machine |
| UI-611 | Warning: transition can never be selected (shadowed by an earlier unguarded transition, or `after` beyond the invariant bound) |
| UI-612 | Transition into a timed state does not reset the clock; or timed construct without a declared clock |
| UI-613 | Warning: invariant enforceable only by event exits |
| UI-614 | Context field or clock name declared in both machines of a composition |
| UI-615 | Note: graph-reachable states that no clause pattern and no `is` test tells apart (4.2) |
| UI-616 | Note: a control of a state sends an event that this state may drop (4.1) |
| UI-617 | Warning: a transition removes the focusable nodes of its clause and nothing moves the focus (4.2) |
| UI-701 | Colour literal with an alpha channel |
| UI-702 | Overlay node without its own surface, or focusable or interactive itself |
| UI-703 | Text contrast failure (R1); computed ratio shown |
| UI-704 | Heading level skipped (R4, best practice) |
| UI-705 | Required context role missing (R5) |
| UI-706 | Accessible name missing or not provably non-empty (R7) |
| UI-707 | Focus indicator missing or below threshold (R3) |
| UI-708 | Ink or text style unresolved for a node that shows text; ink unresolved for a mark |
| UI-709 | Non-text contrast failure or missing boundary (R2) |
| UI-710 | Target size below minimum (R12) |
| UI-711 | Call site: context surface not admitted by the callee; or component admits no surface |
| UI-712 | Call site: role parent not admitted by the callee, because of R5 or of R6(a); or component admits no context |
| UI-713 | Focusable content inside presentational children or a link (R9) |
| UI-714 | Call site: heading level not admitted by the callee |
| UI-715 | Declared a11y signature not satisfied by the component body |
| UI-716 | Keyboard structure failure (R11) |
| UI-717 | Required owned elements missing or disallowed child (R6) |
| UI-718 | Element, role, attribute, attribute value or content outside what C.4 allows; expression where C.4 asks for a literal (R10) |
| UI-719 | Form control without a label (R8) |
| UI-720 | Themes disagree on token names or kinds |
| UI-721 | class, className or style attribute |
| UI-722 | Warning: extern style; colour and size rules not evaluated for the subtree |
| UI-723 | Interpolation of a non-text value; VNode outside render syntax |
| UI-724 | More than one slot; children passed to a component without a slot |
| UI-725 | Property not allowed in this variant: a state variant may set only surface, ink, border and focus, a breakpoint variant only layout, pad and gap; or the variant names an undeclared breakpoint |
| UI-726 | Ill-formed breakpoints declaration: more than one, bounds not strictly increasing, or a name declared twice or equal to a state name |
| UI-727 | Warning: handler that does nothing, or key handler that ignores the key (C.6) |
| UI-728 | Warning: every item of a list has a control with the same name (C.6) |
| UI-729 | Warning: `aria-label` does not contain the visible text (C.6) |
| UI-730 | Focusable content at or under `aria-hidden` (R9) |
| UI-731 | Warning: composite whose items the keyboard cannot reach (C.6) |
| UI-732 | Label referred to by `@n` that two nodes of one tree can carry, or that is inside a `for` which does not contain the reference (2.6) |
| UI-733 | `Dom.focus` or `Dom.restoreFocus` on a node that is not focusable (2.7) |
| UI-801 | Undeclared telemetry event |
| UI-802 | Missing required telemetry field |
| UI-803 | Telemetry field type mismatch, or a declared field type that telemetry cannot carry (B.2) |
| UI-804 | PII field emitted without exactly one Cap[Consent] in scope |
| UI-805 | Telemetry schema rename or removal (append-only; see D11) |
| UI-901 | Guarded prop without a degradation clause |
| UI-902 | fail_open on a refinement that is security- or accessibility-bearing, by its type, its tag or its use (6.1) |
| UI-903 | Fallback ill-formed: value not of the refined type, a name of the component other than `it`, or fallback rendering rejected by the rules |
| UI-904 | fail_closed with `fallback value`, or a fail_closed rendering that contains handlers or component calls |
| UI-905 | Exported component with a prop that cannot cross the host boundary, or extern component with a prop type that B.3 does not list |
| UI-906 | Warning: a failure is shown as a value that nobody supplied (6.1) |
| ICE-A1 | Internal compiler error: the core checker rejected an elaborated program with a code of the name, type or effect groups (2.4, D26, D40) |

**What a diagnostic carries.** Position, message and the values computed, as in VERAI F.5, and a list `repairs` when the rule ranges over a finite set: each entry is a text to write and why it passes. UI-703, UI-707 and UI-709 list the tokens that pass in every theme and set of states; UI-711 and UI-712 the surfaces and contexts that the callee admits; UI-602 the heads of the missing clauses; UI-705 and UI-717 the roles that may stand there; UI-706 the sources of a name that the node may have; UI-718 the values that are allowed, the nearest first. A repair is something the checker has verified, not advice, and applying one removes its diagnostic (PT-A6). A repair never proposes an escape of 2.5, the removal of a state, or a weaker prop type.

**Several codes for one defect.** One mistake can break several rules. When this document says that a program is rejected with a code, that code is among those reported.

**Exit status of `aurac`.** 0: accepted, with or without warnings. 1: rejected. 2: could not decide, because of a budget (UI-607), a solver without an answer (E-502) or an internal error. 2 is never an acceptance, and is told apart from 1 because the program may be right.
