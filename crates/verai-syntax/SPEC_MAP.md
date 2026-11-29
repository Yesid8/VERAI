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
