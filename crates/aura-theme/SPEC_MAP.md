# SPEC_MAP -- aura-theme

Each public item and the part of AURA 3.3 it implements (H.9).

| Item | Implements |
|---|---|
| `Kind`, `Token`, `Token::kind`, `Theme`, `Tables`, `Tables::kind` | 5.1: themes, tokens and their kinds; 5.2: breakpoints |
| `tables` | 5.1 (every theme has the same tokens, UI-720); UI-701, UI-726 and E-203 |
| `STATES`, `check_styles` | A.3 and 5.2: the tokens, state names and breakpoints that a style block names (E-201, E-401) |

What a style resolves to, and the rules on contrast and size, are aura-a11y's (S-M2).
