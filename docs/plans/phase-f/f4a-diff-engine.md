---
id: f.4a
title: Diff engine (types, compared surface, closed rule table)
status: planned
branch: feature/phase-f-f4a-diff-engine
worktree: ../docli-worktrees/feature/phase-f-f4a-diff-engine
target: integrate/phase-f
---

# Sprint f.4a — Diff engine

## Goal and closure

A pure, typed schema diff engine with a closed rule table. No CLI (f.4b). Closes `REQ-DOCLI-DIFF-002` except `--fail-on`, which f.4b closes.

## Hard Dependencies

- f.2. f.3 runs in parallel.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- **New module `src/diff/`**, adapter-side and compiling without `render`. `rules.rs` is the only place that maps a `Rule` to a `Compatibility` (ARCH-RULE-014, enforced by the private fields below).

  ```rust
  #[non_exhaustive] pub enum DiffKind { Schema }
  #[non_exhaustive] pub enum ChangeOp { Added, Removed, Modified, Renamed }
  #[non_exhaustive] pub enum Compatibility { Compatible, Breaking, Unknown }
  // use serde_json::Value;
  #[non_exhaustive] #[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Rule { DatabaseAdded, DatabaseRemoved, /* one variant per table row */ Other }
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
  #[non_exhaustive] pub struct DiffReport {
      pub kind: DiffKind,
      pub old: String, pub new: String,  // logical names supplied by the caller (a history label, or "old"/"new"); never filesystem paths
      pub changes: Vec<Change>, pub summary: DiffSummary,
  }
  pub fn diff_schema(old: &SchemaSet, new: &SchemaSet, renames: &Renames,
                     old_name: &str, new_name: &str) -> DiffReport;   // pure, deterministic order
  ```

- **Rename hint types** (`src/diff/renames.rs`), used by the matcher here; f.4b adds file loading, validation and the CLI:

  ```rust
  #[non_exhaustive] #[derive(Default, Debug)] pub struct Renames { tables: Vec<TableRename>, columns: Vec<ColumnRename> }
  #[non_exhaustive] #[derive(Debug)] pub struct TableRename  { pub database: String, pub engine: Option<Engine>, pub from: String, pub to: String, pub between: Option<String> }
  #[non_exhaustive] #[derive(Debug)] pub struct ColumnRename { pub database: String, pub engine: Option<Engine>, pub table: String, pub from: String, pub to: String, pub between: Option<String> }
  impl Renames { pub(crate) fn new(tables: Vec<TableRename>, columns: Vec<ColumnRename>) -> Self; }
  ```

  The matcher applies the engine-scope and columns-of-renamed-tables semantics stated in f.4b to already-valid hints.

- **Compared surface.** Only these are compared; everything else is ignored, not reported:

  | Entity | Identity | Compared attributes | Not compared |
  |---|---|---|---|
  | database | folder name | engines present | — |
  | engine snapshot | engine | tables present | `name`, `desc`, `driver`, unknown keys |
  | table | name | `type`, `comment`, columns, unique keys, constraints, indexes, triggers | `def` (derived DDL), unknown keys |
  | column | name | `type`, `nullable`, `default`, `comment` | unknown keys |
  | constraint | name | `type`, `def` | unknown keys |
  | index | name | `def` | indexes backing a constraint (see precedence) |
  | trigger | name | `def` | `comment` |
  | relation | — | not compared: tbls derives relations from FK constraints, which are compared | all |
  | membership | table name in `shared` | presence | unknown keys |

- **Uniqueness and precedence** (one logical change yields one `Change`):
  - A *unique key* is a constraint whose `type` is `PRIMARY KEY` or `UNIQUE`, or an index whose `def` contains the word `UNIQUE` (case-insensitive) and that backs no constraint.
  - An index *backs* a constraint when they are on the same table and have the same name, or the same ordered column list. Backing indexes are not compared on their own; the constraint carries the change.
  - FK changes are reported once, as constraint changes.
- **Closed rule table** (documented in the module and README; each row has a test):

  | Rule id | Change | Compatibility |
  |---|---|---|
  | `SCHEMA.DATABASE.ADDED` / `.REMOVED` | database folder | Compatible / Breaking |
  | `SCHEMA.ENGINE.ADDED` / `.REMOVED` | engine snapshot | Compatible / Breaking |
  | `SCHEMA.TABLE.ADDED` / `.REMOVED` / `.RENAMED` | table | Compatible / Breaking / Breaking |
  | `SCHEMA.TABLE.TYPE_CHANGED` | table `type` (e.g. table ↔ view) | Unknown |
  | `SCHEMA.COLUMN.ADDED_NULLABLE` | nullable column added | Compatible |
  | `SCHEMA.COLUMN.ADDED_DEFAULTED` | NOT NULL column with a default | Compatible |
  | `SCHEMA.COLUMN.ADDED_REQUIRED` | NOT NULL column without a default | Breaking |
  | `SCHEMA.COLUMN.REMOVED` / `.RENAMED` | column | Breaking / Breaking |
  | `SCHEMA.COLUMN.NULLABLE_RELAXED` / `.NULLABLE_TIGHTENED` | nullability | Compatible / Breaking |
  | `SCHEMA.COLUMN.TYPE_CHANGED` | any type text change | Unknown (no widening table in this phase) |
  | `SCHEMA.COLUMN.DEFAULT_CHANGED` | default | Unknown |
  | `SCHEMA.COLUMN.COMMENT_CHANGED`, `SCHEMA.TABLE.COMMENT_CHANGED` | comments | Compatible |
  | `SCHEMA.INDEX.ADDED` / `.REMOVED` / `.MODIFIED` | non-unique index | Compatible / Compatible / Compatible |
  | `SCHEMA.UNIQUE.ADDED` / `.REMOVED` | unique key (constraint or unique index) | Breaking / Compatible |
  | `SCHEMA.CONSTRAINT.ADDED` / `.REMOVED` | FK or CHECK | Breaking / Compatible |
  | `SCHEMA.CONSTRAINT.MODIFIED` | constraint or unique-key `def` or `type` changed | Unknown |
  | `SCHEMA.TRIGGER.ADDED` / `.REMOVED` / `.MODIFIED` | trigger | Unknown |
  | `SCHEMA.MEMBERSHIP.SHARED_ADDED` / `.SHARED_REMOVED` | membership | Compatible / Breaking |

  A difference in a compared attribute that no row matches maps to `SCHEMA.OTHER` with `Unknown`, and is listed in the report.
- **Fixtures:** synthetic before/after pairs, one per rule, plus one for each precedence case. If f.6 has landed, add real atm-core pairs and pin their expected `summary`.

## Out of Scope

Rename-file loading and validation, the `docli diff` command and `--fail-on` (f.4b); rendering changes (f.5); the `cli-model` and `error-catalog` kinds.

## Acceptance Criteria

- Every rule id has a positive test (the two `.RENAMED` rules via hints built with `Renames::new`), and a table test maps every `Rule` variant to its table compatibility.
- An unmatched difference in a compared attribute yields `SCHEMA.OTHER`/Unknown; differences in not-compared fields yield no change.
- Adding an FK yields exactly one change (`SCHEMA.CONSTRAINT.ADDED`), not an extra relation or index change; adding a UNIQUE constraint with its backing index yields exactly one `SCHEMA.UNIQUE.ADDED`. Tested on the sc-runtime fixture shape (PK index `def` without the word UNIQUE).
- Order is deterministic: by path, then attribute, then op, then rule id.
- A snapshot diffed against itself yields zero changes.
- `DiffReport.old`/`new` are the caller's names; no path appears in the serialized report.
- Membership rules fire only when both sides carry membership; a synthetic shared-to-engine-only transition yields `SCHEMA.MEMBERSHIP.SHARED_REMOVED`.

## Required Validation

Run the shared implementation gates in [README.md](README.md).
