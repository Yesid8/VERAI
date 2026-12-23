# SPEC_MAP -- aurac

Each public item and the part of AURA 3.3 it implements (H.9).

| Item | Implements |
|---|---|
| `Source`, `program` | H.1: a program is the files on the command line |
| `check`, `render` | H.1, `aurac check`; Appendix D, how a diagnostic is written |
| `NOT_YET` | I.2: what `aurac check` says that it has not checked |
| `doc_check::check`, `Problem`, `CHECKED` | A-02, R-05, R-19: the mirrors and the references of the specification |
| `doc_check::CONTEXTUAL` | A.1, the contextual keywords (mirror) |
| `doc_check::MILESTONES`, `Milestone`, `cycle` | A-10, R-23: the milestones of I.2 in a form that a program can check |

The commands `build`, `report`, `mutate` and `tclp-serve` do not exist yet, nor does `--profile e`.
