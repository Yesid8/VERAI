# SPEC_MAP -- verai-syntax

Each public item and the part of VERAI 5.1 it implements (H.9).

| Item | Implements |
|---|---|
| `span::FileId` | H.1 (a program is the prelude followed by the files on the command line); D-005 |
| `span::Span`, `Span::new`, `Span::point`, `file`, `start`, `end`, `len`, `is_empty`, `join` | H.1 (surface AST with spans); byte offsets per D-005 |
| `diag::Code`, `Code::ALL`, `as_str`, `lookup`, `meaning` | F.5, every row, in order, verbatim (mirror; checked by `tests/f5_mirror.rs`) |
| `diag::Group`, `Group::heading`, `Code::group` | F.5, the seven groups of the table |
| `diag::Severity`, `Severity::as_str`, `Code::severity` | F.5 ("Severity is error unless stated"); F.1 (`"error"` / `"warning"`) |
| `Code::is_trap` | F.5 "Runtime" group; B.6 (trap codes, not checker diagnostics) |
| `diag::Diag`, `Diag::new`, `with_rule`, `with_note`, `with_countermodel`, accessors, `is_error` | H.2 (`Diag` shape); H.9 (the single diagnostic type) |
| `diag::Note` | H.2 (`notes: Vec<Note>`) |
| `diag::Model`, `diag::ModelEntry` | H.2 (`countermodel: Option<Model>`); F.1 (`countermodel: [{name, value}]`); E-505 |
| `token::Keyword`, `Keyword::ALL`, `as_str`, `lookup` | A.1, the keyword list, in order (mirror; checked by `tests/a1_mirror.rs`) |
| `token::ReservedTy`, `ReservedTy::ALL`, `as_str`, `lookup` | A.1, the reserved type names, in order (mirror; same test) |
| `token::Sym`, `Sym::ALL`, `as_str`, `lookup` | A.1 (punctuation and operator tokens): the quoted terminals of A.2 to A.6 that contain neither a letter nor `_` (mirror; same test) |
| `token::TokenKind`, `is_keyword`, `is_sym`, `Display` | A.1: `ident`, `tyid`, the wildcard, `intlit`, `strlit`, `hole`; `mult` is left to the parser (A.1, last paragraph) |
| `token::Token` | H.1 (tokens with spans) |
| `lexer::lex`, `lexer::Lexed`, `Lexed::into_result` | A.1; raises E-101, E-102 and E-105 (F.5); lexical details per D-006 |
| `lexer::lex_with_keywords`, `TokenKind::ExtKeyword` | H.3 (a client registers extra keywords) |
| `ast::Program`, `Decl`, `DeclKind`, `TypeDecl`, `Ctor`, `AliasDecl`, `EffectDecl`, `OpSig`, `PrimDecl`, `DefDecl`, `TParam`, `TParamKind`, `Param` | A.2, one node per production |
| `ast::Ty`, `TyKind`, `BaseTy`, `FParam`, `FieldTy`, `Row`, `RowKind`, `Mult`, `MultAnn` | A.3 (and `mult` of A.1); the unary arrow and parentheses are kept as written |
| `ast::Expr`, `ExprKind`, `LetLhs`, `Binder`, `Arm`, `FieldExpr`, `OpClause`, `BinOp`, `UnOp` | A.4, with the precedence and associativity of A.4 |
| `ast::Pat`, `PatKind` | A.5 |
| `ast::Pred`, `PredKind`, `PTerm`, `PTermKind` | A.6 |
| `ast::Name` | `ident` and `tyid` of A.1, with spans (H.1) |
| `ast::Ext`, `ast::NoExt`, the `Ext` variants of `DeclKind`, `ExprKind`, `TyKind` | H.3 (surface AST generic in an extension node; verai-elab takes `NoExt` only) |
| `ast::Nesting`, `Nesting::deeper_than` | A.6, "Nesting limit": the depth of a tree, measured without recursion; D-007 |
| `parser::Parser`, `new`, `at`, `parse_program`, `parse_decl`, `parse_expr`, `parse_type`, `parse_pattern`, `parse_pred`, `parse_pterm`, `parse_row` | H.3 entry points on a token stream positioned by the caller; A.2 to A.6 |
| `Parser::peek`, `peek_nth`, `pos`, `bump`, `span_from`, `at_sym`, `at_keyword`, `eat_sym`, `eat_keyword`, `expect_sym`, `expect_keyword`, `expect_open`, `expect_close`, `expect_ident`, `expect_tyid`, `unexpected`, `ext` | H.3 (what a client hook needs to parse its constructs); E-103, E-104, E-105 per A.6 "Syntax errors" and D-008 |
| `parser::SyntaxExt`, `parser::Plain` | H.3 (extra keywords and three hooks: declarations, primary expressions, type atoms) |
| `parser::parse_source`, `parse_source_with`, `parse_fragment` | A.1 to A.6 on text; the depth check of A.6 |
| `parser::MAX_NESTING`, `parser::PARSE_STACK_SIZE` | A.6, "Nesting limit" (1024, E-107, the first fault from left to right); D-007, D-009 |
| `parser::on_deep_stack`, `parser::on_stack` | A.6, "Nesting limit": run a recursive pass on a stack large enough for it |
| `Parser::with_nesting_limit` (hidden) | A.6, "Nesting limit", at small limits, for tests only; D-009 |
| `printer::print_program`, `print_program_with`, `print_expr` | H.3: the pretty-printer, the inverse of the parser up to layout (the stage 0 fixpoint, RV-06) |
| `printer::format_source`, `format_source_with` | H.1 `veraic fmt`: parse and print, keeping every comment; D-010 |
| `printer::PrintExt`, `printer::Printer` | H.3: the matching hook of the pretty-printer for client nodes |
