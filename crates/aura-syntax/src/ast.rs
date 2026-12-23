//! The tree of AURA's additions (Appendix A.2 to A.6), with spans.
//!
//! The nodes of this module are the extension nodes of VERAI's tree: [`AuraDecl`] stands where a
//! declaration does and [`AuraExpr`] where an expression does. Everything else (types, patterns, the
//! other expressions) is VERAI's, with [`Aura`] as its parameter. As in VERAI, the tree keeps the form
//! that was written, so that it can be printed back.

use verai_syntax::Span;
use verai_syntax::ast::{Ext, NoExt};
pub use verai_syntax::ast::{Name, Pat};

/// The marker of AURA's extension nodes. It has no values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Aura {}

impl Ext for Aura {
    type Decl = AuraDecl;
    type Expr = AuraExpr;
    type Ty = NoExt;
}

/// An expression of VERAI or AURA.
pub type Expr = verai_syntax::ast::Expr<Aura>;
/// The kinds of expression.
pub type ExprKind = verai_syntax::ast::ExprKind<Aura>;
/// A type.
pub type Ty = verai_syntax::ast::Ty<Aura>;
/// A declaration of VERAI or AURA.
pub type Decl = verai_syntax::ast::Decl<Aura>;
/// The kinds of declaration.
pub type DeclKind = verai_syntax::ast::DeclKind<Aura>;
/// A program.
pub type Program = verai_syntax::ast::Program<Aura>;

/// A string literal: its value, without quotes and escapes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Str {
    /// The value.
    pub value: String,
    /// Where it was written.
    pub span: Span,
}

/// A number written with digits, alone or before `px` or `ms`; the digits as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Num {
    /// The digits.
    pub digits: String,
    /// Where it was written, its unit included.
    pub span: Span,
}

impl Num {
    /// The value, or the largest one that fits if the digits say more than that.
    pub fn value(&self) -> u64 {
        self.digits.parse().unwrap_or(u64::MAX)
    }
}

// ---------------------------------------------------------------------------------------------
// A.2 Declarations

/// The declarations that A.2 adds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuraDecl {
    /// `themeDecl`.
    Theme(ThemeDecl),
    /// `breakpointsDecl`.
    Breakpoints(Vec<Breakpoint>),
    /// `componentDecl`.
    Component(Box<Component>),
    /// `externDecl`.
    Extern(ExternDecl),
    /// `fsmDecl`, the form with states.
    Fsm(FsmDecl),
    /// `fsmDecl`, the form with `||`.
    Compose(ComposeDecl),
    /// `telemetryDecl`.
    Telemetry(TelemetryDecl),
    /// A module-scope `signal`.
    Signal(SignalDecl),
    /// A module-scope `derive`.
    Derive(SignalDecl),
}

/// `themeDecl`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeDecl {
    /// The theme's name.
    pub name: Name,
    /// Its tokens, in source order.
    pub tokens: Vec<TokenDef>,
}

/// `tokenDef`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenDef {
    /// The token's name.
    pub name: Name,
    /// Its value.
    pub value: TokenLit,
    /// The whole definition.
    pub span: Span,
}

/// `tokenLit`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenLit {
    /// `colorLit`, with its `#`: six digits, or the eight that UI-701 rejects.
    Color(Str),
    /// `lenLit`.
    Length(Num),
    /// `text(16px, regular)`.
    Text {
        /// The size of the font.
        size: Num,
        /// `bold` and not `regular`.
        bold: bool,
        /// The literal.
        span: Span,
    },
}

/// A breakpoint: `compact: 600px`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Breakpoint {
    /// Its name.
    pub name: Name,
    /// Its bound.
    pub bound: Num,
}

/// `componentDecl`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Component {
    /// `export` was written.
    pub export: bool,
    /// The component's name.
    pub name: Name,
    /// `propsBlock`.
    pub props: Vec<Prop>,
    /// `stateDecl*`.
    pub state: Vec<StateDecl>,
    /// `lifecycle?`.
    pub lifecycle: Option<Lifecycle>,
    /// `a11yBlock?`.
    pub a11y: Option<A11yBlock>,
    /// `styleBlock?`.
    pub style: Option<StyleBlock>,
    /// `degradation?`.
    pub degradation: Option<Degradation>,
    /// `renderClause+`.
    pub renders: Vec<RenderClause>,
}

/// `propDecl`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prop {
    /// The prop's name.
    pub name: Name,
    /// What kind of prop it is.
    pub kind: PropKind,
    /// The whole declaration.
    pub span: Span,
}

/// The two forms of `propDecl`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PropKind {
    /// `x : t`, `x? : t`, `x : t tagged security`.
    Value {
        /// The `?` was written.
        optional: bool,
        /// The type.
        ty: Ty,
        /// `tagged`.
        tag: Option<Tag>,
    },
    /// `signal p : read t`, `signal p : write t`.
    Signal {
        /// `write` and not `read`.
        write: bool,
        /// The type of the signal's content.
        ty: Ty,
    },
}

/// What a refinement bears, by its tag (6.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    /// `tagged security`.
    Security,
    /// `tagged a11y`.
    A11y,
}

/// `signal x : t = e` or `derive x : t = e`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignalDecl {
    /// The signal's name.
    pub name: Name,
    /// The type of its content.
    pub ty: Ty,
    /// The first value of a signal, or the body of a derived one.
    pub body: Expr,
}

/// `stateDecl`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateDecl {
    /// What is declared.
    pub kind: StateKind,
    /// The whole declaration.
    pub span: Span,
}

/// The four forms of `stateDecl`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StateKind {
    /// `signal x : t = e`.
    Signal(SignalDecl),
    /// `derive x : t = e`.
    Derive(SignalDecl),
    /// `machine m : F`.
    Machine {
        /// The instance's name.
        name: Name,
        /// The machine it is an instance of.
        fsm: Name,
    },
    /// `on m enter P => e`.
    Enter {
        /// The machine instance.
        machine: Name,
        /// The states whose entry runs the body.
        pat: SPat,
        /// The reaction.
        body: Expr,
    },
}

/// `lifecycle`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lifecycle {
    /// The expression after `mount`.
    pub mount: Expr,
    /// The name that `unmount` gives to what `mount` returned.
    pub param: Name,
    /// The expression after `unmount (x)`.
    pub unmount: Expr,
    /// From `mount` to the end.
    pub span: Span,
}

/// `externDecl`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExternDecl {
    /// The component's name.
    pub name: Name,
    /// The module it comes from.
    pub module: Str,
    /// Its props.
    pub props: Vec<Prop>,
    /// What it states about itself, which nothing checks (A-7).
    pub a11y: A11yBlock,
}

// ---------------------------------------------------------------------------------------------
// A.3 Signature, style and degradation blocks

/// `a11yBlock`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct A11yBlock {
    /// Its items, in source order.
    pub items: Vec<A11yItem>,
    /// The whole block.
    pub span: Span,
}

/// `a11yItem`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct A11yItem {
    /// What the item says.
    pub kind: A11yKind,
    /// The whole item.
    pub span: Span,
}

/// The forms of `a11yItem`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum A11yKind {
    /// `requires surface in { .. }`.
    Surface(Vec<Name>),
    /// `requires context in { .. }`.
    Context(Vec<CtxRole>),
    /// `requires heading >= n`.
    Heading(Num),
    /// `provides roots { .. }`.
    Roots(Vec<Name>),
    /// `provides headings { .. } passthrough`.
    Headings {
        /// The levels.
        levels: Vec<Num>,
        /// `passthrough` was written.
        passthrough: bool,
    },
    /// `provides interactive`.
    Interactive,
    /// `provides tabstop`.
    Tabstop,
    /// `slot { .. }`.
    Slot(Vec<SlotField>),
}

/// `slotField`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotField {
    /// What the field says.
    pub kind: SlotKind,
    /// The whole field.
    pub span: Span,
}

/// The forms of `slotField`; `None` is `inherit`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlotKind {
    /// `surface: { .. }`.
    Surface(Option<Vec<Name>>),
    /// `context: r`.
    Context(Option<CtxRole>),
    /// `within: presentational` (true) or `within: inherit`.
    Within(bool),
    /// `hidden`.
    Hidden,
    /// `root`.
    Root,
    /// `needs: item`.
    NeedsItem,
    /// `needs: tabstop`.
    NeedsTabstop,
}

/// `ctxRole`: `r`, or `r in s`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CtxRole {
    /// The role.
    pub role: Name,
    /// The role that a group stands in.
    pub within: Option<Name>,
}

/// `styleBlock`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyleBlock {
    /// Its rules, in source order.
    pub rules: Vec<StyleRule>,
    /// The whole block.
    pub span: Span,
}

/// `styleRule`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyleRule {
    /// The node that the rule is for.
    pub label: Name,
    /// What the rule says.
    pub kind: StyleKind,
    /// The whole rule.
    pub span: Span,
}

/// The two forms of `styleRule`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StyleKind {
    /// `@n { .. }`.
    Rule {
        /// The properties of the node at rest.
        props: Vec<StyleProp>,
        /// The variants, in source order.
        variants: Vec<Variant>,
    },
    /// `extern style @n "class"`.
    Extern(Str),
}

/// The name of a `styleProp`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[allow(missing_docs)]
pub enum StyleName {
    Surface,
    Ink,
    Border,
    Focus,
    Text,
    Fill,
    Size,
    Pad,
    Gap,
    Layout,
    Layer,
}

impl StyleName {
    /// Every name, in the order of A.3.
    pub const ALL: [StyleName; 11] = [
        StyleName::Surface,
        StyleName::Ink,
        StyleName::Border,
        StyleName::Focus,
        StyleName::Text,
        StyleName::Fill,
        StyleName::Size,
        StyleName::Pad,
        StyleName::Gap,
        StyleName::Layout,
        StyleName::Layer,
    ];

    /// The name as written.
    pub fn as_str(self) -> &'static str {
        match self {
            StyleName::Surface => "surface",
            StyleName::Ink => "ink",
            StyleName::Border => "border",
            StyleName::Focus => "focus",
            StyleName::Text => "text",
            StyleName::Fill => "fill",
            StyleName::Size => "size",
            StyleName::Pad => "pad",
            StyleName::Gap => "gap",
            StyleName::Layout => "layout",
            StyleName::Layer => "layer",
        }
    }
}

/// `styleProp`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyleProp {
    /// The property.
    pub name: StyleName,
    /// The token it takes, or the word of `layout` and `layer`; two tokens for `size`.
    pub values: Vec<Name>,
    /// The whole property.
    pub span: Span,
}

/// `variant`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variant {
    /// The state or the breakpoint.
    pub name: Name,
    /// What it sets.
    pub props: Vec<StyleProp>,
    /// The whole variant.
    pub span: Span,
}

/// `degradation`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Degradation {
    /// Its clauses.
    pub clauses: Vec<DegClause>,
    /// The whole block.
    pub span: Span,
}

/// `degClause`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DegClause {
    /// The prop whose guard can fail.
    pub prop: Name,
    /// What takes its place.
    pub fallback: Fallback,
    /// `fail_open` and not `fail_closed`.
    pub open: bool,
    /// The whole clause.
    pub span: Span,
}

/// `fallback`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fallback {
    /// `fallback value e`.
    Value(Expr),
    /// `fallback render v`.
    Render(VNode),
}

// ---------------------------------------------------------------------------------------------
// A.4 Render syntax

/// `renderClause`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderClause {
    /// `when m in P`.
    pub when: Option<(Name, SPat)>,
    /// What is rendered.
    pub node: VNode,
    /// The whole clause.
    pub span: Span,
}

/// `spat`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SPat {
    /// The form of the pattern.
    pub kind: SPatKind,
    /// The whole pattern.
    pub span: Span,
}

/// The forms of `spat`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SPatKind {
    /// A state.
    State(Name),
    /// `_`.
    Any,
    /// `(p, q)`: a state of a composite.
    Pair(Box<SPat>, Box<SPat>),
}

/// `vnode`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VNode {
    /// `<slot/>`.
    Slot(Span),
    /// An element or a component call.
    Node(Box<Element>),
}

impl VNode {
    /// Where the node was written.
    pub fn span(&self) -> Span {
        match self {
            VNode::Slot(s) => *s,
            VNode::Node(e) => e.span,
        }
    }
}

/// An element or a component call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    /// The tag.
    pub tag: Name,
    /// `@n`.
    pub label: Option<Name>,
    /// The attributes, in source order.
    pub attrs: Vec<Attr>,
    /// The children.
    pub children: Vec<Child>,
    /// It was written `<t/>` and not `<t></t>`.
    pub closed: bool,
    /// The whole node.
    pub span: Span,
}

impl Element {
    /// True for a component call: a tag that begins with an upper-case letter (`tag`, A.1).
    pub fn is_call(&self) -> bool {
        self.tag.text.starts_with(char::is_uppercase)
    }

    /// The attribute called `name`, if it is there.
    pub fn attr(&self, name: &str) -> Option<&Attr> {
        self.attrs
            .iter()
            .find(|a| a.name.text == name && !matches!(a.value, AttrValue::Signal(_)))
    }
}

/// `attr`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attr {
    /// The attribute's name, for example `aria-label`.
    pub name: Name,
    /// Its value.
    pub value: AttrValue,
    /// The whole attribute.
    pub span: Span,
}

/// The value of an attribute.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AttrValue {
    /// `a="text"`.
    Str(Str),
    /// `a={e}`.
    Expr(Expr),
    /// `signal p = x`: the signal bound to the signal prop `p`.
    Signal(Name),
}

/// `child`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Child {
    /// The form of the child.
    pub kind: ChildKind,
    /// The whole child.
    pub span: Span,
}

/// The forms of `child`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChildKind {
    /// A node.
    Node(VNode),
    /// Text.
    Text(String),
    /// `{e}`.
    Interp(Expr),
    /// `if e { .. } else { .. }`.
    If {
        /// The condition.
        cond: Expr,
        /// The children when it holds.
        then: Vec<Child>,
        /// The children when it does not.
        els: Option<Vec<Child>>,
    },
    /// `match e { | p => { .. } }`.
    Match {
        /// What is matched.
        scrut: Expr,
        /// The arms.
        arms: Vec<ChildArm>,
    },
    /// `for x in e key k { .. }`.
    For {
        /// The item.
        var: Name,
        /// The list.
        list: Expr,
        /// The key.
        key: Expr,
        /// The children of each item.
        body: Vec<Child>,
    },
}

/// An arm of a `match` among children.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChildArm {
    /// The pattern.
    pub pat: Pat,
    /// The children.
    pub body: Vec<Child>,
    /// The whole arm.
    pub span: Span,
}

// ---------------------------------------------------------------------------------------------
// A.5 Machines and telemetry

/// `fsmDecl`, the form with states.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FsmDecl {
    /// The machine's name.
    pub name: Name,
    /// Its states; the first is the initial one.
    pub states: Vec<Name>,
    /// Its events.
    pub events: Vec<EventDef>,
    /// `context`, if it is written.
    pub context: Option<Vec<CtxField>>,
    /// `clock c`.
    pub clock: Option<Name>,
    /// Its transitions, in declaration order.
    pub transitions: Vec<Transition>,
    /// Its invariants.
    pub invariants: Vec<Invariant>,
}

/// `eventDef`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventDef {
    /// The event's name.
    pub name: Name,
    /// The type of its payload.
    pub payload: Option<Ty>,
}

/// `ctxField`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CtxField {
    /// The field's name.
    pub name: Name,
    /// Its type.
    pub ty: Ty,
    /// Its first value.
    pub init: Expr,
}

/// `transition`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transition {
    /// The state it leaves.
    pub from: Name,
    /// What it answers to.
    pub trigger: Trigger,
    /// The state it goes to.
    pub to: Name,
    /// `when e`.
    pub guard: Option<Expr>,
    /// Its actions; empty when no block is written.
    pub actions: Vec<Action>,
    /// The whole transition.
    pub span: Span,
}

/// `trigger`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// `E` or `E(x)`.
    Event {
        /// The event.
        name: Name,
        /// The name of its payload.
        binder: Option<Name>,
    },
    /// `after(180ms)`.
    After(Num),
}

/// `action`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    /// What it does.
    pub kind: ActionKind,
    /// The whole action.
    pub span: Span,
}

/// The two forms of `action`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionKind {
    /// `reset c`.
    Reset(Name),
    /// `set f = e`.
    Set {
        /// The context field.
        field: Name,
        /// Its new value.
        value: Expr,
    },
}

/// `invariant`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invariant {
    /// The state.
    pub state: Name,
    /// The clock.
    pub clock: Name,
    /// The bound.
    pub bound: Num,
    /// The whole invariant.
    pub span: Span,
}

/// `fsmDecl`, the form with `||`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposeDecl {
    /// The composite's name.
    pub name: Name,
    /// The first machine.
    pub left: Name,
    /// The second machine.
    pub right: Name,
    /// The synchronised events.
    pub sync: Vec<Name>,
}

/// `telemetryDecl`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TelemetryDecl {
    /// The schema's name.
    pub name: Name,
    /// Its events.
    pub events: Vec<TelemetryEvent>,
}

/// An event of a telemetry schema.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TelemetryEvent {
    /// The event's name.
    pub name: Str,
    /// Its fields.
    pub fields: Vec<FieldDecl>,
}

/// `fieldDecl`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldDecl {
    /// The field's name.
    pub name: Name,
    /// The `?` was written.
    pub optional: bool,
    /// `pii` was written.
    pub pii: bool,
    /// The type.
    pub ty: Ty,
}

// ---------------------------------------------------------------------------------------------
// A.6 Expressions

/// The expressions that A.6 adds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuraExpr {
    /// `x := e`, and what follows its `;`.
    Write {
        /// The signal.
        target: Name,
        /// `rhs`: what is written.
        rhs: Box<Expr>,
        /// The expression after the `;`.
        then: Option<Box<Expr>>,
    },
    /// `m is P`.
    Is {
        /// The machine instance.
        machine: Name,
        /// The states.
        pat: SPat,
    },
    /// `read x`.
    Read(Name),
    /// `send m.E`, `send m.E(e)`.
    Send {
        /// The machine instance.
        machine: Name,
        /// The event.
        event: Name,
        /// Its payload.
        arg: Option<Box<Expr>>,
    },
    /// `emit T."e" { f = e, .. }`.
    Emit {
        /// The schema.
        schema: Name,
        /// The event.
        event: Str,
        /// Its fields.
        fields: Vec<(Name, Expr)>,
    },
    /// `@n`.
    NodeRef(Name),
    /// `it`.
    It,
}
