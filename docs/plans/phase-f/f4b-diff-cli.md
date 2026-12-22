---
id: f.4b
title: Rename hints and docli diff --kind schema
status: planned
branch: feature/phase-f-f4b-diff-cli
worktree: ../docli-worktrees/feature/phase-f-f4b-diff-cli
target: integrate/phase-f
---

# Sprint f.4b — Rename hints and `docli diff --kind schema`

## Goal and closure

Producer-supplied rename hints and the `docli diff` command over the f.4a engine. Closes `REQ-DOCLI-DIFF-001` and the `--fail-on` part of `REQ-DOCLI-DIFF-002`.

## Hard Dependencies

- f.4a

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- **Rename hints** in `src/diff/renames.rs`:

  ```rust
  #[non_exhaustive] #[derive(Default)] pub struct Renames { tables: Vec<TableRename>, columns: Vec<ColumnRename> }
  #[non_exhaustive] pub struct TableRename  { pub database: String, pub engine: Option<Engine>, pub from: String, pub to: String, pub between: Option<String> }
  #[non_exhaustive] pub struct ColumnRename { pub database: String, pub engine: Option<Engine>, pub table: String, pub from: String, pub to: String, pub between: Option<String> }
  pub fn load_renames(path: &Path) -> Result<Renames, SchemaError>;            // parse + shape checks only
  impl Renames { pub fn for_pair(&self, old: &str, new: &str) -> Result<Renames, SchemaError>; }  // used by f.5
  ```

  TOML (`--schema-renames <FILE>`):

  ```toml
  [[table]]
  database = "mail"
  engine = "sqlite"        # optional
  from = "old"
  to = "new"
  between = "v1..v2"       # optional; only meaningful with --schema-history (f.5)

  [[column]]
  database = "mail"
  table = "t"              # the table's name in the NEW snapshot
  from = "a"
  to = "b"
  ```

  Semantics (all violations are `DOCLI.INPUT_INVALID` with `details {file, hint, detail}`, before any output; `SchemaError` maps as in f.2):
  - **Engine scope:** with `engine`, the hint applies to that engine only. Without it, the hint applies to every engine of the database where `from` exists in old; in each such engine `to` must exist in new and `from` must not exist in new. An engine where `from` is absent in old is skipped. A hint that applies to no engine is invalid.
  - **One-to-one:** within one database (and table, for columns) and engine, no two hints share a `from` or a `to`, and no `to` is another hint's `from` (no chains or swaps).
  - **Columns of renamed tables:** renamed tables are matched first, then their columns under the column hints.
  - A renamed table or column is also compared attribute by attribute after matching.
  - **`between` in `docli diff`:** a hint carrying `between` is `DOCLI.INPUT_INVALID` (it belongs to history; f.5 defines it).
- **CLI:** `docli diff --kind schema --old <DIR> --new <DIR> [--schema-membership-old F] [--schema-membership-new F] [--schema-renames F] [--fail-on breaking|unknown] [--json]`.
  - `--old`/`--new` are loaded with the f.2 loader. The report names them `old` and `new`; paths appear only in error `details`.
  - **Human output:** a grouped summary. **JSON:** the standard envelope with `data: DiffReport`.
  - **`--fail-on`:** `breaking` fails on any Breaking change; `unknown` fails on Breaking or Unknown. The failure is the error `DOCLI.DIFF_BREAKING` (f.1 contract) with `details {summary, report}`.
- **README** "Comparing schema versions" section and a **CHANGELOG** entry; regenerate docli's own `site/cli/` (new subcommand).

## Out of Scope

Rendering changes (f.5), and the `cli-model` and `error-catalog` kinds.

## Acceptance Criteria

- Rename hints turn a remove plus add into `.RENAMED`. Tests: a table in only one engine, an `engine`-scoped hint, duplicate `from`, duplicate `to`, a chain, a swap, a column rename inside a renamed table, and a `between` hint in `docli diff`.
- `--fail-on breaking` exits with `DOCLI.DIFF_BREAKING` exactly when `summary.breaking > 0`; `--fail-on unknown` exactly when `breaking + unknown > 0`; without `--fail-on` the command exits 0 whatever the report.
- `docli diff --json` output for the same snapshots copied under two different absolute roots is byte-identical.
- Envelope, human output and error details are tested.

## Required Validation

Run the shared implementation gates in [README.md](README.md) and the site regeneration check.
