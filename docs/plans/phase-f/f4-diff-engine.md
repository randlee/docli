---
id: f.4
title: Diff engine and docli diff --kind schema
status: planned
branch: feature/phase-f-f4-diff-engine
worktree: ../docli-worktrees/feature/phase-f-f4-diff-engine
target: integrate/phase-f
---

# Sprint f.4 — Diff engine and `docli diff --kind schema`

## Goal and closure

Build a typed change engine and the `docli diff` command for schema snapshots. Closes `REQ-DOCLI-DIFF-001` and `-002`.

## Hard Dependencies

- f.2. f.3 runs in parallel.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- **New module `src/diff/`**, adapter-side and compiling without `render`. `rules.rs` is the only place that constructs a `Compatibility` (ARCH-RULE-014).

  ```rust
  #[non_exhaustive] pub enum DiffKind { Schema }
  #[non_exhaustive] pub enum ChangeOp { Added, Removed, Modified, Renamed }
  #[non_exhaustive] pub enum Compatibility { Compatible, Breaking, Unknown }
  #[non_exhaustive] pub struct Change {
      pub path: Vec<String>,            // e.g. ["mail","sqlite","tables","tasks","columns","status"]
      pub op: ChangeOp,
      pub attribute: Option<String>,    // "type" | "nullable" | "default" | ...
      pub before: Option<Value>, pub after: Option<Value>,
      pub compatibility: Compatibility,
      pub rule: &'static str,           // stable id from the table below
  }
  #[non_exhaustive] pub struct DiffSummary { pub breaking: usize, pub unknown: usize, pub compatible: usize }
  #[non_exhaustive] pub struct DiffReport { pub kind: DiffKind, pub old: String, pub new: String, pub changes: Vec<Change>, pub summary: DiffSummary }
  pub fn diff_schema(old: &SchemaSet, new: &SchemaSet, renames: &Renames) -> DiffReport;   // pure, deterministic order
  ```

- **Closed rule table** (documented in the module and README; each row has a test):

  | Rule id | Change | Compatibility |
  |---|---|---|
  | `SCHEMA.DATABASE.ADDED` / `.REMOVED` | database folder | Compatible / Breaking |
  | `SCHEMA.ENGINE.ADDED` / `.REMOVED` | engine snapshot | Compatible / Breaking |
  | `SCHEMA.TABLE.ADDED` / `.REMOVED` / `.RENAMED` | table | Compatible / Breaking / Breaking |
  | `SCHEMA.COLUMN.ADDED_NULLABLE` | nullable column added | Compatible |
  | `SCHEMA.COLUMN.ADDED_DEFAULTED` | NOT NULL column with a default | Compatible |
  | `SCHEMA.COLUMN.ADDED_REQUIRED` | NOT NULL column without a default | Breaking |
  | `SCHEMA.COLUMN.REMOVED` / `.RENAMED` | column | Breaking / Breaking |
  | `SCHEMA.COLUMN.NULLABLE_RELAXED` / `.NULLABLE_TIGHTENED` | nullability | Compatible / Breaking |
  | `SCHEMA.COLUMN.TYPE_CHANGED` | any type text change | Unknown (no widening table in this phase) |
  | `SCHEMA.COLUMN.DEFAULT_CHANGED` | default | Unknown |
  | `SCHEMA.COLUMN.COMMENT_CHANGED`, `SCHEMA.TABLE.COMMENT_CHANGED` | comments | Compatible |
  | `SCHEMA.INDEX.ADDED` / `.REMOVED` | non-unique index | Compatible / Compatible |
  | `SCHEMA.INDEX.UNIQUE_ADDED` | unique index or constraint added | Breaking |
  | `SCHEMA.CONSTRAINT.ADDED` / `.REMOVED` | PK, FK or CHECK | Breaking / Compatible |
  | `SCHEMA.CONSTRAINT.MODIFIED` | def changed | Unknown |
  | `SCHEMA.TRIGGER.ADDED` / `.REMOVED` / `.MODIFIED` | trigger | Unknown |
  | `SCHEMA.MEMBERSHIP.SHARED_ADDED` / `.SHARED_REMOVED` | membership | Compatible / Breaking |

  Anything unmatched maps to `SCHEMA.OTHER` with `Unknown`. This is never silent: it's listed in the report.
- **Renames:** `--schema-renames <FILE>`, TOML:

  ```toml
  [[table]]
  database = "mail"
  from = "old"
  to = "new"

  [[column]]
  database = "mail"
  table = "t"
  from = "a"
  to = "b"
  ```

  A hint whose `from` is missing in old or whose `to` is missing in new is `DOCLI.INPUT_INVALID`. A renamed column is also compared attribute by attribute after matching.
- **CLI:** `docli diff --kind schema --old <DIR> --new <DIR> [--schema-membership-old F] [--schema-membership-new F] [--schema-renames F] [--fail-on breaking|unknown] [--json]`.
  - **Human output:** a grouped summary.
  - **JSON:** the standard envelope with `data: DiffReport`.
  - **`--fail-on`:** `breaking` fails on any Breaking change; `unknown` fails on Breaking or Unknown. The failure is the error `DOCLI.DIFF_BREAKING` (f.1 contract), and the report is still in `error.details`.
- **Fixtures:** synthetic before/after pairs, one per rule. If f.6 has landed, add real atm-core pairs and pin their expected `summary`.

## Out of Scope

Rendering changes (f.5), and the `cli-model` and `error-catalog` kinds.

## Acceptance Criteria

- Every rule id has a positive test, and the classification matches the table.
- An unmatched change yields `SCHEMA.OTHER`/Unknown.
- Order is deterministic: by path, then op.
- `--fail-on breaking` exits non-zero with `DOCLI.DIFF_BREAKING` exactly when `summary.breaking > 0`.
- Rename hints turn a remove plus add into `.RENAMED`, and invalid hints are rejected.
- `diff` of a snapshot against itself yields zero changes.
- ARCH-RULE-014 grep gate passes.

## Required Validation

Run the shared implementation gates in [README.md](README.md), the ARCH-RULE-014 gate from f.1, and the site regeneration check (new `diff` subcommand).
