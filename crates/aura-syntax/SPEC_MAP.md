# SPEC_MAP -- aura-syntax

Each public item and the part of AURA 3.3 it implements (H.9). `VERAI` marks a section of VERAI 5.1.

| Item | Implements |
|---|---|
| `ast::Aura` | H.3: AURA as an extension of VERAI's tree |
| `ast::Expr`, `ExprKind`, `Ty`, `Decl`, `DeclKind`, `Program` | VERAI Appendix A with the nodes of A.2 and A.6 |
| `ast::Str`, `Num`, `Num::value` | A.1, literals |
| `ast::AuraDecl`, `ThemeDecl`, `TokenDef`, `TokenLit`, `Breakpoint`, `Component`, `Prop`, `PropKind`, `Tag`, `SignalDecl`, `StateDecl`, `StateKind`, `Lifecycle`, `ExternDecl` | A.2, one node per production |
| `ast::A11yBlock`, `A11yItem`, `A11yKind`, `SlotField`, `SlotKind`, `CtxRole`, `StyleBlock`, `StyleRule`, `StyleKind`, `StyleName`, `StyleName::ALL`, `StyleProp`, `Variant`, `Degradation`, `DegClause`, `Fallback` | A.3 |
| `ast::RenderClause`, `SPat`, `SPatKind`, `VNode`, `Element`, `Attr`, `AttrValue`, `Child`, `ChildKind`, `ChildArm` | A.4 |
| `ast::FsmDecl`, `EventDef`, `CtxField`, `Transition`, `Trigger`, `Action`, `ActionKind`, `Invariant`, `ComposeDecl`, `TelemetryDecl`, `TelemetryEvent`, `FieldDecl` | A.5 |
| `ast::AuraExpr` | A.6 |
| `diag::UiCode`, `ALL`, `as_str`, `meaning`, `lookup`, `is_runtime`, `is_retired`, `severity` | Appendix D, every row, verbatim (mirror; checked by `aurac doc-check`) |
| `diag::Code`, `Severity` | Appendix D and VERAI F.5: one type for the codes of both languages |
| `diag::Diag`, `diag::Repair` | H.2; Appendix D, first paragraph (a machine-applicable repair) |
| `lexer::KEYWORDS` | A.1, the reserved words (mirror; same check) |
| `lexer::lex` | A.1 |
| `parser::parse`, `parser::Front` | A.2 to A.6 through the extension points of verai-syntax (R-17); UI-102, UI-106 and UI-606; the nesting limit of A.4 |
| `printer::print` | H.3: the inverse of the parser up to layout |
| `visit::children`, `walk`, `plain` | none: walks over expressions, for the crates that analyse them |

Not here: `aurac fmt` does not keep comments yet (D-028).
