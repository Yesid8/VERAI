//! The surface AST of VERAI 5.1 (Appendix A.2 to A.6), with spans.
//!
//! Every node keeps the form it was written in (parentheses, the unary arrow `t -m-> s`, a row
//! variable alone, the tuple sugar), so that the pretty-printer of S0-B can print what was read and
//! parse, print, parse is a fixpoint. Desugaring is the elaborator's job (A.7).
//!
//! The tree is generic in an extension node `X` (H.3): a client front end such as AURA puts its own
//! declarations, expressions and type atoms in the `Ext` variants, and elaborates them away before
//! verai-elab, which accepts only `X = NoExt`. [`NoExt`] has no values, so a `Program<NoExt>`
//! cannot contain an extension node.

use crate::span::Span;
use std::fmt::Debug;

/// The node types a client front end adds to the surface AST (H.3).
///
/// The implementing type is a marker, usually a unit struct or an empty enum; the associated types
/// are the client's nodes.
pub trait Ext: Clone + Debug + PartialEq + Eq {
    /// A client declaration, in the position of `decl` (A.2).
    type Decl: Clone + Debug + PartialEq + Eq;
    /// A client expression, in the position of `primary` (A.4).
    type Expr: Clone + Debug + PartialEq + Eq;
    /// A client type, in the position of `tyatom` (A.3).
    type Ty: Clone + Debug + PartialEq + Eq;
}

/// No extension: the plain VERAI surface syntax. It has no values, so neither do its node types.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoExt {}

impl Ext for NoExt {
    type Decl = NoExt;
    type Expr = NoExt;
    type Ty = NoExt;
}

/// An identifier (`ident`) or a type identifier (`tyid`) as written, with its span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Name {
    /// The identifier.
    pub text: String,
    /// Where it was written.
    pub span: Span,
}

/// A multiplicity written in the source: `0`, `1` or `w` (`mult`, A.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mult {
    /// `0`: erased, used only in types and proofs.
    Zero,
    /// `1`: used at most once.
    One,
    /// `w`: unrestricted.
    Many,
}

/// A multiplicity annotation with its span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MultAnn {
    /// The multiplicity.
    pub mult: Mult,
    /// Where it was written.
    pub span: Span,
}

/// A binary operator of A.4 (expressions) or A.6 (predicate terms and comparisons).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BinOp {
    /// `||`
    Or,
    /// `&&`
    And,
    /// `=`
    Eq,
    /// `!=`
    Ne,
    /// `<`
    Lt,
    /// `<=`
    Le,
    /// `>`
    Gt,
    /// `>=`
    Ge,
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `++`
    Concat,
    /// `*`
    Mul,
    /// `/`
    Div,
    /// `%`
    Mod,
}

impl BinOp {
    /// The operator as written.
    pub fn as_str(self) -> &'static str {
        match self {
            BinOp::Or => "||",
            BinOp::And => "&&",
            BinOp::Eq => "=",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Concat => "++",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Mod => "%",
        }
    }
}

/// A prefix operator: `!` or `-` (A.4 `unary`, A.6 `pnot` and `punary`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UnOp {
    /// `!`
    Not,
    /// `-`
    Neg,
}

// ---------------------------------------------------------------------------------------------
// A.2 Declarations

/// `program ::= decl*`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program<X: Ext = NoExt> {
    /// The declarations, in source order.
    pub decls: Vec<Decl<X>>,
}

/// A declaration with its span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decl<X: Ext = NoExt> {
    /// What kind of declaration.
    pub kind: DeclKind<X>,
    /// From its first token to its last.
    pub span: Span,
}

/// `decl ::= typedecl | aliasdecl | effectdecl | permdecl | primdecl | defdecl`, or a client's.
// A program has few declarations and none is on a hot path, so the variants are not boxed.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeclKind<X: Ext = NoExt> {
    /// `'affine'? 'type' tyid ident* ('=' ctor ('|' ctor)*)?`
    Type(TypeDecl<X>),
    /// `'alias' tyid ident* '=' ty`
    Alias(AliasDecl<X>),
    /// `'multishot'? 'effect' tyid '{' opsig (';' opsig)* '}'`
    Effect(EffectDecl<X>),
    /// `'permission' tyid`
    Permission(Name),
    /// `'primitive' ident tparams? '(' params? ')' ':' ty ('!' row)?`
    Primitive(PrimDecl<X>),
    /// `'total'? 'def' ident tparams? '(' params? ')' ':' ty ('!' row)? ('decreases' pterm)? '=' expr`
    Def(DefDecl<X>),
    /// A client declaration (H.3).
    Ext(X::Decl),
}

/// A datatype or abstract type declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeDecl<X: Ext = NoExt> {
    /// `affine` was written.
    pub affine: bool,
    /// The type's name.
    pub name: Name,
    /// The type parameters.
    pub params: Vec<Name>,
    /// The constructors; `None` for an abstract type (no `=`).
    pub ctors: Option<Vec<Ctor<X>>>,
}

/// `ctor ::= tyid ('(' ty (',' ty)* ')')?`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ctor<X: Ext = NoExt> {
    /// The constructor's name.
    pub name: Name,
    /// Its field types; empty when it has no parenthesised list.
    pub fields: Vec<Ty<X>>,
    /// From the name to the closing parenthesis.
    pub span: Span,
}

/// A type alias.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AliasDecl<X: Ext = NoExt> {
    /// The alias's name.
    pub name: Name,
    /// Its parameters.
    pub params: Vec<Name>,
    /// What it stands for.
    pub ty: Ty<X>,
}

/// An effect declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectDecl<X: Ext = NoExt> {
    /// `multishot` was written.
    pub multishot: bool,
    /// The effect's name.
    pub name: Name,
    /// Its operations, at least one.
    pub ops: Vec<OpSig<X>>,
}

/// `opsig ::= ident ':' tyapp '->' ty`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpSig<X: Ext = NoExt> {
    /// The operation's name.
    pub name: Name,
    /// The argument type (a `tyapp`).
    pub arg: Ty<X>,
    /// The result type.
    pub ret: Ty<X>,
    /// From the name to the end of the result type.
    pub span: Span,
}

/// A primitive declaration: a signature without a body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrimDecl<X: Ext = NoExt> {
    /// The primitive's name.
    pub name: Name,
    /// Its type and row parameters; empty when there is no bracketed list.
    pub tparams: Vec<TParam>,
    /// Its parameters; empty for `()`.
    pub params: Vec<Param<X>>,
    /// The result type.
    pub ret: Ty<X>,
    /// The row after `!`, if written.
    pub row: Option<Row>,
}

/// A definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefDecl<X: Ext = NoExt> {
    /// `total` was written.
    pub total: bool,
    /// The definition's name.
    pub name: Name,
    /// Its type and row parameters; empty when there is no bracketed list.
    pub tparams: Vec<TParam>,
    /// Its parameters; empty for `()`.
    pub params: Vec<Param<X>>,
    /// The result type.
    pub ret: Ty<X>,
    /// The row after `!`, if written.
    pub row: Option<Row>,
    /// The `decreases` measure, if written.
    pub decreases: Option<PTerm>,
    /// The body.
    pub body: Expr<X>,
}

/// `tparam ::= ident | 'row' ident | 'multishot' 'row' ident`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TParam {
    /// Which of the three forms.
    pub kind: TParamKind,
    /// The parameter's name.
    pub name: Name,
    /// From the first token to the name.
    pub span: Span,
}

/// The three forms of a type parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TParamKind {
    /// A type variable: `a`.
    Type,
    /// A one-shot row variable: `row r`.
    Row,
    /// A multishot row variable: `multishot row r`.
    MultishotRow,
}

/// `param ::= ident ':' mult? ty`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Param<X: Ext = NoExt> {
    /// The parameter's name.
    pub name: Name,
    /// Its multiplicity, if written.
    pub mult: Option<MultAnn>,
    /// Its type.
    pub ty: Ty<X>,
    /// From the name to the end of the type.
    pub span: Span,
}

// ---------------------------------------------------------------------------------------------
// A.3 Types and rows

/// A type with its span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ty<X: Ext = NoExt> {
    /// What kind of type.
    pub kind: TyKind<X>,
    /// From its first token to its last.
    pub span: Span,
}

/// The forms of `ty`, `tyapp` and `tyatom` (A.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TyKind<X: Ext = NoExt> {
    /// `'(' fparams ')' '->' ty ('!' row)?`
    Fun {
        /// The parameters, at least one.
        params: Vec<FParam<X>>,
        /// The result type.
        ret: Box<Ty<X>>,
        /// The row, if written.
        row: Option<Row>,
    },
    /// `tyapp '-' mult '->' ty ('!' row)?`, the unary sugar `t -m-> s ! eps`.
    Arrow {
        /// The argument type (a `tyapp`).
        arg: Box<Ty<X>>,
        /// The multiplicity between the dashes.
        mult: MultAnn,
        /// The result type.
        ret: Box<Ty<X>>,
        /// The row, if written.
        row: Option<Row>,
    },
    /// `tyid tyatom*`: a datatype or alias, applied to its arguments (none for a bare `tyid`).
    Named {
        /// The type's name.
        name: Name,
        /// The arguments, each a `tyatom`.
        args: Vec<Ty<X>>,
    },
    /// `'Ref' tyatom`
    Ref(Box<Ty<X>>),
    /// `'Int'`, `'Bool'`, `'Str'` or `'Unit'`.
    Base(BaseTy),
    /// A type variable: `ident`.
    Var(Name),
    /// `'Cap' '[' tyid ']'`
    Cap(Name),
    /// `'Hnd' '(' tyid ',' ty ',' ty ',' row ')'`
    Hnd {
        /// The effect handled.
        effect: Name,
        /// The type of the handled computation.
        arg: Box<Ty<X>>,
        /// The result type of the handler.
        ret: Box<Ty<X>>,
        /// The row of its clauses.
        row: Row,
    },
    /// `'Cont' '[' mult ']' '(' ty ',' ty ',' row ')'`, mult `1` or `w`.
    Cont {
        /// One-shot (`1`) or multishot (`w`).
        mult: MultAnn,
        /// The argument type of the continuation.
        arg: Box<Ty<X>>,
        /// Its result type.
        ret: Box<Ty<X>>,
        /// Its row.
        row: Row,
    },
    /// `'(' ty ')'`
    Paren(Box<Ty<X>>),
    /// `'(' ty ',' ty (',' ty)* ')'`, two or more components as written.
    Tuple(Vec<Ty<X>>),
    /// `'{' ident ':' ty '|' pred '}'`
    Refine {
        /// The bound variable.
        var: Name,
        /// The refined type.
        base: Box<Ty<X>>,
        /// The predicate.
        pred: Box<Pred>,
    },
    /// `'{' ident ':' ty (',' ident ':' ty)* '}'`, the fields in the written order.
    Record(Vec<FieldTy<X>>),
    /// A client type (H.3).
    Ext(X::Ty),
}

/// The four base types.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BaseTy {
    /// `Int`
    Int,
    /// `Bool`
    Bool,
    /// `Str`
    Str,
    /// `Unit`
    Unit,
}

/// `fparam ::= ident ':' mult? ty | ty`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FParam<X: Ext = NoExt> {
    /// The parameter's name, if written.
    pub name: Option<Name>,
    /// Its multiplicity, if written (only after a name).
    pub mult: Option<MultAnn>,
    /// Its type.
    pub ty: Ty<X>,
    /// From the first token to the end of the type.
    pub span: Span,
}

/// A field of a record type: `ident ':' ty`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldTy<X: Ext = NoExt> {
    /// The field's name.
    pub name: Name,
    /// Its type.
    pub ty: Ty<X>,
}

/// A row with its span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// What kind of row.
    pub kind: RowKind,
    /// From its first token to its last.
    pub span: Span,
}

/// The forms of `row` (A.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowKind {
    /// `'<' '>'` (no labels, no tail) or `'<' tyid (',' tyid)* ('|' ident)? '>'`.
    Labels {
        /// The effect labels, in the written order.
        labels: Vec<Name>,
        /// The row variable after `|`, if written.
        tail: Option<Name>,
    },
    /// A row variable alone: `ident`.
    Var(Name),
}

// ---------------------------------------------------------------------------------------------
// A.4 Expressions

/// An expression with its span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expr<X: Ext = NoExt> {
    /// What kind of expression.
    pub kind: ExprKind<X>,
    /// From its first token to its last.
    pub span: Span,
}

/// The forms of `expr`, `seq`, the operator levels, `postfix` and `primary` (A.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExprKind<X: Ext = NoExt> {
    /// `'let' letlhs '=' expr 'in' expr`
    Let {
        /// What is bound.
        lhs: LetLhs<X>,
        /// The bound computation.
        rhs: Box<Expr<X>>,
        /// The body.
        body: Box<Expr<X>>,
    },
    /// `'if' expr 'then' expr 'else' expr`
    If {
        /// The condition.
        cond: Box<Expr<X>>,
        /// The `then` branch.
        then: Box<Expr<X>>,
        /// The `else` branch.
        els: Box<Expr<X>>,
    },
    /// `'match' expr 'with' ('|' pat '=>' expr)+ 'end'`
    Match {
        /// The scrutinee.
        scrut: Box<Expr<X>>,
        /// The arms, at least one.
        arms: Vec<Arm<X>>,
    },
    /// `'fn' '(' params ')' (':' ty ('!' row)?)? '=>' expr`
    Fn {
        /// The parameters, at least one.
        params: Vec<Param<X>>,
        /// The result type, if written.
        ret: Option<Ty<X>>,
        /// The row, if written (only with a result type).
        row: Option<Row>,
        /// The body.
        body: Box<Expr<X>>,
    },
    /// `'handle' expr 'with' expr`
    Handle {
        /// The handled computation.
        body: Box<Expr<X>>,
        /// The handler.
        handler: Box<Expr<X>>,
    },
    /// `e1 ; e2`
    Seq(Box<Expr<X>>, Box<Expr<X>>),
    /// A binary operator.
    Binary {
        /// The operator.
        op: BinOp,
        /// The left operand.
        lhs: Box<Expr<X>>,
        /// The right operand.
        rhs: Box<Expr<X>>,
    },
    /// `'!' unary` or `'-' unary`
    Unary {
        /// The operator.
        op: UnOp,
        /// The operand.
        operand: Box<Expr<X>>,
    },
    /// `postfix '(' args? ')'`
    Call {
        /// The function.
        callee: Box<Expr<X>>,
        /// The arguments; empty for `()`.
        args: Vec<Expr<X>>,
    },
    /// `postfix '[' tyargs ']'`
    TyApp {
        /// The polymorphic name.
        callee: Box<Expr<X>>,
        /// The type arguments.
        tys: Vec<Ty<X>>,
        /// The row arguments, after `;`.
        rows: Vec<Row>,
    },
    /// `postfix '.' ident`
    Field {
        /// The record.
        record: Box<Expr<X>>,
        /// The field.
        field: Name,
    },
    /// `ident`
    Var(Name),
    /// `intlit`: its decimal digits as written.
    Int(String),
    /// `strlit`: its value, escapes decoded.
    Str(String),
    /// `'true'` or `'false'`
    Bool(bool),
    /// `tyid ('(' args ')')?`; no arguments for a bare `tyid`.
    Ctor {
        /// The constructor.
        name: Name,
        /// Its arguments.
        args: Vec<Expr<X>>,
    },
    /// `'(' ')'`
    Unit,
    /// `'(' expr ')'`
    Paren(Box<Expr<X>>),
    /// `'(' expr ',' expr (',' expr)* ')'`, two or more components as written.
    Tuple(Vec<Expr<X>>),
    /// `'{' ident '=' expr (',' ident '=' expr)* '}'`
    Record(Vec<FieldExpr<X>>),
    /// `'do' tyid '.' ident primary`
    Do {
        /// The effect.
        effect: Name,
        /// The operation.
        op: Name,
        /// The argument, a `primary`.
        arg: Box<Expr<X>>,
    },
    /// `'resume' ident '(' expr ')'`
    Resume {
        /// The continuation.
        k: Name,
        /// The value it is resumed with.
        arg: Box<Expr<X>>,
    },
    /// `'new' '(' expr ')'`
    New(Box<Expr<X>>),
    /// `'get' '(' expr ')'`
    Get(Box<Expr<X>>),
    /// `'put' '(' expr ',' expr ')'`
    Put(Box<Expr<X>>, Box<Expr<X>>),
    /// `'unfold' ident '(' pterm (',' pterm)* ')'`
    Unfold {
        /// The definition unfolded.
        def: Name,
        /// The arguments, predicate terms.
        args: Vec<PTerm>,
    },
    /// `'handler' tyid '{' '|' 'return' '(' ident ')' '=>' expr ('|' ident '(' ident ',' ident ')' '=>' expr)* '}'`
    Handler {
        /// The effect handled.
        effect: Name,
        /// The variable of the return clause.
        ret_var: Name,
        /// The body of the return clause.
        ret_body: Box<Expr<X>>,
        /// The operation clauses.
        clauses: Vec<OpClause<X>>,
    },
    /// `hole`: the name after `?`.
    Hole(Name),
    /// A client expression (H.3).
    Ext(X::Expr),
}

/// `letlhs ::= (ident | '_') (':' mult? ty?)? | '(' ident ',' ident ')'`
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LetLhs<X: Ext = NoExt> {
    /// One binder, with what was written after its `:`.
    Bind {
        /// The variable, or the wildcard.
        binder: Binder,
        /// The multiplicity, if written.
        mult: Option<MultAnn>,
        /// The type, if written.
        ty: Option<Ty<X>>,
    },
    /// `'(' ident ',' ident ')'`
    Pair(Name, Name),
}

/// A variable or the wildcard `_`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Binder {
    /// `ident`
    Name(Name),
    /// `_`, with its span.
    Wildcard(Span),
}

/// `'|' pat '=>' expr`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arm<X: Ext = NoExt> {
    /// The pattern.
    pub pat: Pat,
    /// The body.
    pub body: Expr<X>,
    /// From the `|` to the end of the body.
    pub span: Span,
}

/// A field of a record expression: `ident '=' expr`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldExpr<X: Ext = NoExt> {
    /// The field's name.
    pub name: Name,
    /// Its value.
    pub value: Expr<X>,
}

/// `'|' ident '(' ident ',' ident ')' '=>' expr`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpClause<X: Ext = NoExt> {
    /// The operation.
    pub op: Name,
    /// The variable bound to its argument.
    pub arg: Name,
    /// The variable bound to the continuation.
    pub k: Name,
    /// The body.
    pub body: Expr<X>,
    /// From the `|` to the end of the body.
    pub span: Span,
}

// ---------------------------------------------------------------------------------------------
// A.5 Patterns

/// A pattern with its span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pat {
    /// What kind of pattern.
    pub kind: PatKind,
    /// From its first token to its last.
    pub span: Span,
}

/// The forms of `pat` (A.5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatKind {
    /// `ident`
    Var(Name),
    /// `'_'`
    Wildcard,
    /// `intlit`
    Int(String),
    /// `strlit`, escapes decoded.
    Str(String),
    /// `'true'` or `'false'`
    Bool(bool),
    /// `tyid ('(' pat (',' pat)* ')')?`; no arguments for a bare `tyid`.
    Ctor {
        /// The constructor.
        name: Name,
        /// Its argument patterns.
        args: Vec<Pat>,
    },
    /// `'(' ')'`
    Unit,
    /// `'(' pat ',' pat (',' pat)* ')'`, two or more components as written.
    Tuple(Vec<Pat>),
}

// ---------------------------------------------------------------------------------------------
// A.6 Predicates

/// A predicate with its span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pred {
    /// What kind of predicate.
    pub kind: PredKind,
    /// From its first token to its last.
    pub span: Span,
}

/// The forms of `pred`, `pimp`, `por`, `pand`, `pnot` and `patom` (A.6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PredKind {
    /// `por '==>' pimp`, right associative.
    Implies(Box<Pred>, Box<Pred>),
    /// `pand '||' pand`
    Or(Box<Pred>, Box<Pred>),
    /// `pnot '&&' pnot`
    And(Box<Pred>, Box<Pred>),
    /// `'!' pnot`
    Not(Box<Pred>),
    /// `pterm op pterm` with a comparison operator.
    Cmp {
        /// The comparison.
        op: BinOp,
        /// The left term.
        lhs: PTerm,
        /// The right term.
        rhs: PTerm,
    },
    /// A term alone, of type `Bool`.
    Term(PTerm),
    /// `'forall' ident 'in' '[' intlit ',' intlit ')' '.' pred`
    Forall {
        /// The bound variable.
        var: Name,
        /// The lower bound, included: its digits.
        lo: String,
        /// The upper bound, excluded: its digits.
        hi: String,
        /// The body.
        body: Box<Pred>,
    },
    /// `'(' pred ')'`, when what is inside is not a term alone.
    Paren(Box<Pred>),
}

/// A predicate term with its span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PTerm {
    /// What kind of term.
    pub kind: PTermKind,
    /// From its first token to its last.
    pub span: Span,
}

/// The forms of `pterm`, `pmul`, `punary` and `pprim` (A.6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PTermKind {
    /// `+`, `-`, `*`, `/` or `%`.
    Binary {
        /// The operator.
        op: BinOp,
        /// The left operand.
        lhs: Box<PTerm>,
        /// The right operand.
        rhs: Box<PTerm>,
    },
    /// `'-' punary`
    Neg(Box<PTerm>),
    /// `ident`
    Var(Name),
    /// `intlit`
    Int(String),
    /// `strlit`, escapes decoded.
    Str(String),
    /// `'true'` or `'false'`
    Bool(bool),
    /// `'(' ')'`
    Unit,
    /// `ident '(' pterm (',' pterm)* ')'`: a total function or reflected primitive.
    Call {
        /// The function.
        func: Name,
        /// The arguments, at least one.
        args: Vec<PTerm>,
    },
    /// `tyid ('(' pterm (',' pterm)* ')')?`; no arguments for a bare `tyid`.
    Ctor {
        /// The constructor.
        name: Name,
        /// Its arguments.
        args: Vec<PTerm>,
    },
    /// `'(' pterm ')'`
    Paren(Box<PTerm>),
    /// `'(' pterm ',' pterm ')'`
    Pair(Box<PTerm>, Box<PTerm>),
    /// `'if' pred 'then' pterm 'else' pterm`
    If {
        /// The condition.
        cond: Box<Pred>,
        /// The `then` term.
        then: Box<PTerm>,
        /// The `else` term.
        els: Box<PTerm>,
    },
}
