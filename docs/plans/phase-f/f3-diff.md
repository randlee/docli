---
id: f.3
title: Schema diff engine and docli diff
status: complete
branch: feature/phase-f-f3-diff
worktree: ../docli-worktrees/feature/phase-f-f3-diff
target: integrate/phase-f
---

# Sprint f.3 — Schema diff engine and `docli diff`

## Goal

A pure schema differ with one closed rule table, kind-neutral report types, and the `docli diff` command.

## Hard Dependencies

- f.1. Runs beside f.2b.

## Deliverables

- **Modules** (build without `render`):
  - `src/diff/report.rs` — kind-neutral report types:

    ```rust
    #[non_exhaustive] #[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Compatibility { Compatible, Breaking, Unknown }
    #[non_exhaustive] #[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum ChangeOp { Added, Removed, Modified }
    #[derive(Clone, Copy, Debug)] pub struct RuleRow { pub id: &'static str, pub compatibility: Compatibility, pub summary: &'static str }
    #[non_exhaustive] pub struct Change {        // fields private; built only inside src/diff
        path: Vec<String>, op: ChangeOp, attribute: Option<String>,
        before: Option<serde_json::Value>, after: Option<serde_json::Value>,
        rule: &'static RuleRow,
    }
    impl Change {   // read-only accessors; compatibility comes from the rule row
        pub fn path(&self) -> &[String]; pub fn op(&self) -> ChangeOp; pub fn attribute(&self) -> Option<&str>;
        pub fn before(&self) -> Option<&serde_json::Value>; pub fn after(&self) -> Option<&serde_json::Value>;
        pub fn rule_id(&self) -> &'static str; pub fn compatibility(&self) -> Compatibility;
    }
    #[non_exhaustive] pub struct DiffSummary { pub breaking: usize, pub unknown: usize, pub compatible: usize }
    #[non_exhaustive] pub struct DiffReport { pub old: String, pub new: String, pub changes: Vec<Change>, pub summary: DiffSummary }
    // old/new are caller-supplied logical names (a label, or "old"/"new"); never paths.
    // Serialized: Change = {path, op: "added"|"removed"|"modified", attribute, before, after, rule: id, compatibility: "compatible"|"breaking"|"unknown"};
    // DiffReport = {old, new, changes, summary: {breaking, unknown, compatible}}.
    ```

  - `src/diff/schema/` — the schema differ: `rules.rs` holds one named `pub const` per row (e.g. `COLUMN_ADDED_REQUIRED: RuleRow`) and `pub const RULES: &[&RuleRow]` listing them (the only copy of the table); the matcher refers to rows by const name, so a typo fails to compile and the matcher in `mod.rs` exposes

    ```rust
    pub fn diff_schema(old: &SchemaSet, new: &SchemaSet, old_name: &str, new_name: &str) -> DiffReport;  // pure, deterministic
    ```

- **Compared surface** (everything else is ignored, not reported):

  | Entity | Identity | Compared | Not compared |
  |---|---|---|---|
  | database | name | engines present | — |
  | engine snapshot | engine name | tables present | `name`, `desc`, `driver`, unknown keys |
  | table | name | `type`, `comment`, columns, unique keys, constraints, indexes, triggers | `def`, unknown keys |
  | column | name | `type`, `nullable`, `default`, `comment` | unknown keys |
  | constraint | name when nonempty and not `-`; otherwise an unnamed multiset keyed by normalized `type` and `def` | `type`, `def` | unknown keys |
  | index | name | `def` | indexes backing a constraint |
  | trigger | name | `def` | `comment` |
  | relation | — | not compared (derived from FK constraints, which are) | all |

  **Uniqueness and precedence:** a unique key is a `PRIMARY KEY`/`UNIQUE` constraint, or an index whose `def` contains `UNIQUE` (case-insensitive) and backs no constraint. An index backs a constraint when on the same table with the same name or the same ordered columns; backing indexes are not compared separately. One logical change yields one `Change`.

  For unnamed constraints, type is trimmed, uppercased, and underscores become spaces; definition is trimmed while internal whitespace and case are preserved. Counts of identical normalized `(type, def)` pairs are compared. After identical pairs cancel, exactly one old and one new surplus of the same normalized type are paired as a `SCHEMA.CONSTRAINT.MODIFIED` change with compatibility `unknown` and attribute `def`. Larger or cross-type surplus sets remain additions and removals because their pairing is ambiguous. Unnamed changes use `-` as the path segment for both `-` and empty constraint names.
- **Rule table** (`RULES`; each row has a positive fixture):

  | Rule id | Change | Compatibility |
  |---|---|---|
  | `SCHEMA.DATABASE.ADDED` / `.REMOVED` | database | Compatible / Breaking |
  | `SCHEMA.ENGINE.ADDED` / `.REMOVED` | engine snapshot | Compatible / Breaking |
  | `SCHEMA.TABLE.ADDED` / `.REMOVED` | table | Compatible / Breaking |
  | `SCHEMA.TABLE.TYPE_CHANGED` | table ↔ view | Unknown |
  | `SCHEMA.COLUMN.ADDED_NULLABLE` / `.ADDED_DEFAULTED` / `.ADDED_REQUIRED` | column added | Compatible / Compatible / Breaking |
  | `SCHEMA.COLUMN.REMOVED` | column | Breaking |
  | `SCHEMA.COLUMN.NULLABLE_RELAXED` / `.NULLABLE_TIGHTENED` | nullability | Compatible / Breaking |
  | `SCHEMA.COLUMN.TYPE_CHANGED`, `.DEFAULT_CHANGED` | type, default | Unknown |
  | `SCHEMA.COLUMN.COMMENT_CHANGED`, `SCHEMA.TABLE.COMMENT_CHANGED` | comments | Compatible |
  | `SCHEMA.INDEX.ADDED` / `.REMOVED` / `.MODIFIED` | non-unique index | Compatible |
  | `SCHEMA.UNIQUE.ADDED` / `.REMOVED` | unique key | Breaking / Compatible |
  | `SCHEMA.CONSTRAINT.ADDED` / `.REMOVED` | FK or CHECK | Breaking / Compatible |
  | `SCHEMA.CONSTRAINT.MODIFIED` | constraint or unique-key `type`/`def` | Unknown |
  | `SCHEMA.TRIGGER.ADDED` / `.REMOVED` / `.MODIFIED` | trigger | Unknown |
  | `SCHEMA.OTHER` | a compared attribute no row matches | Unknown |

- **CLI:** `docli diff --kind schema --old <DIR> --new <DIR> [--fail-on breaking|unknown] [--json]`. `--kind` is required and accepts only `schema` in this phase (a private clap value list, no public enum). Inputs load through f.1 (`ops` does IO). Human output: grouped summary. JSON: the standard envelope with `data: DiffReport`.
- **`--fail-on`:** `breaking` fails when `summary.breaking > 0`; `unknown` when `breaking + unknown > 0`. The failure is `DOCLI.DIFF_GATE_FAILED` (kind validation, exit 2) with `details {summary, report}`. Without `--fail-on` the command exits 0.
- **Fixtures:** synthetic before/after pairs, one per rule and per precedence case; real atm-core pairs from f.5 with pinned `summary` once it lands.
- **Records:** `REQ-DOCLI-DIFF-001` (command, envelope) and `-002` (rule ids and compatibility from `RULES`, `--fail-on`) closed by f.3; ADR-011 "Change reports are typed and rule-classified: kind-neutral report types, one data table per differ, no heuristic renames; `Unknown` never reported as compatible"; ARCH-RULE-013 "Compatibility comes only from a `RuleRow`; `Change` fields are private"; `DOCLI.DIFF_GATE_FAILED` in the error contract. README "Comparing schema versions" with the rule table; CHANGELOG entry.

## Acceptance Criteria

- Every `RULES` row is reached by a positive fixture; rule ids are unique (test); the README rule table equals `RULES` (test).
- Differences in not-compared fields yield no change; an unmatched compared difference yields `SCHEMA.OTHER`.
- Adding an FK yields exactly one `SCHEMA.CONSTRAINT.ADDED`; adding a UNIQUE constraint with its backing index yields exactly one `SCHEMA.UNIQUE.ADDED`; tested on the sc-runtime shape (PK index `def` without the word UNIQUE).
- Order is by path, then attribute, then op, then rule id. A snapshot diffed against itself yields zero changes.
- `--fail-on` exits as specified, including Unknown-only reports with `--fail-on unknown` and `--fail-on breaking`.
- `docli diff --json` for the same snapshots under two absolute roots is byte-identical and contains no path.

## Required Validation

The README gates and site regeneration.
