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

- **New module `src/diff/`**, adapter-side and compiling without `render`. `rules.rs` is the only place that maps a `Rule` to a `Compatibility` (ARCH-RULE-014, enforced by the types below).

  ```rust
  #[non_exhaustive] pub enum DiffKind { Schema }
  #[non_exhaustive] pub enum ChangeOp { Added, Removed, Modified, Renamed }
  #[non_exhaustive] pub enum Compatibility { Compatible, Breaking, Unknown }
  #[non_exhaustive] pub enum Rule { DatabaseAdded, DatabaseRemoved, /* one variant per table row */ Other }
  impl Rule {
      pub fn id(self) -> &'static str;              // e.g. "SCHEMA.COLUMN.ADDED_REQUIRED"
      pub fn compatibility(self) -> Compatibility;  // defined only in rules.rs (ARCH-RULE-014)
  }
  #[non_exhaustive] pub struct Change {             // fields private; constructed only in src/diff
      path: Vec<String>,                // e.g. ["mail","sqlite","tables","tasks","columns","status"]
      op: ChangeOp,
      attribute: Option<String>,        // "type" | "nullable" | "default" | ...
      before: Option<Value>, after: Option<Value>,
      rule: Rule,
  }
  impl Change {   // read-only accessors
      pub fn path(&self) -> &[String]; pub fn op(&self) -> ChangeOp; pub fn attribute(&self) -> Option<&str>;
      pub fn before(&self) -> Option<&Value>; pub fn after(&self) -> Option<&Value>;
      pub fn rule(&self) -> Rule; pub fn compatibility(&self) -> Compatibility { self.rule.compatibility() }
  }
  // Serialize emits {path, op, attribute, before, after, rule: rule.id(), compatibility}.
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

  Semantics (all violations are `DOCLI.INPUT_INVALID` naming the hint, before any output):
  - **Engine scope:** an optional `engine` key limits a hint to one engine. Without it, the hint applies to every engine of the database where `from` exists in old; in each such engine `to` must exist in new and `from` must not exist in new. An engine where `from` is absent in old is skipped. A hint that applies to no engine is invalid.
  - **One-to-one:** within one database (and table, for columns) and engine, no two hints share a `from` or a `to`, and no `to` is another hint's `from` (no chains or swaps).
  - **Columns of renamed tables:** a column hint's `table` is the new table name; renamed tables are matched first, then their columns are compared under the column hints.
  - A renamed table or column is also compared attribute by attribute after matching.
  - Tests: a table present in only one engine, an `engine`-scoped hint, duplicate `from`, duplicate `to`, a chain, and a column rename inside a renamed table.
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
- ARCH-RULE-014: the compile-fail test (constructing a `Change` or setting compatibility outside the crate) fails to compile, and the rule-table test maps every `Rule` variant to its table compatibility.
- Membership rules fire only when both `--schema-membership-old` and `--schema-membership-new` are given; a synthetic shared-to-engine-only transition yields `SCHEMA.MEMBERSHIP.SHARED_REMOVED`.

## Required Validation

Run the shared implementation gates in [README.md](README.md), the ARCH-RULE-014 tests from f.1, and the site regeneration check (new `diff` subcommand).
