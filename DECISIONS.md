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
