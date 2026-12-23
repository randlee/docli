---
id: f.1
title: Schema snapshot loading and validation
status: planned
branch: feature/phase-f-f1-schema-input
worktree: ../docli-worktrees/feature/phase-f-f1-schema-input
target: integrate/phase-f
---

# Sprint f.1 — Schema snapshot loading and validation

## Goal

Load and validate tbls snapshots and an optional membership file into a typed `SchemaSet`. No rendering yet: a schema run validates and writes nothing until f.2.

## Hard Dependencies

- Plan merged; `integrate/phase-f` created.

## Deliverables

- **Pure data module `src/schema_snapshot.rs`** (builds without `render`; serde and serde_json only, so no dependency changes):

  ```rust
  pub struct SafeName(String);            // validated; crate-private constructor
  impl SafeName { pub(crate) fn parse(s: &str, reserved: &[&str]) -> Result<SafeName, String>; pub fn as_str(&self) -> &str; }
  pub(crate) const RESERVED_NAMES: &[&str] = &["con","prn","aux","nul","com1",/*..*/"com9","lpt1",/*..*/"lpt9"];

  #[non_exhaustive] pub struct SchemaSet { pub databases: Vec<DatabaseSchema> }   // sorted by name
  #[non_exhaustive] pub struct DatabaseSchema {
      pub name: SafeName,
      pub engines: Vec<EngineSnapshot>,   // sorted by engine name
      pub membership: Option<Membership>,
  }
  #[non_exhaustive] pub struct EngineSnapshot {
      pub engine: SafeName,               // e.g. "sqlite"; not a closed list
      pub source: String,                 // logical "<database>/<engine>.tbls.json"; never a filesystem path
      pub tbls: TblsSchema,
  }
  // tbls types; every struct keeps unknown keys in #[serde(flatten)] extra: Map<String, Value>
  #[non_exhaustive] pub struct TblsSchema { pub name: String, pub desc: Option<String>, pub tables: Vec<TblsTable>,
      pub relations: Vec<TblsRelation>, pub driver: Option<Value>, pub extra: Map<String, Value> }
  // TblsTable{name,type,comment,columns,indexes,constraints,triggers,def,extra}
  // TblsColumn{name,type,nullable,default,comment,extra}
  // TblsIndex{name,def,table,columns,comment,extra}
  // TblsConstraint{name,type,def,table,columns,referenced_table,referenced_columns,extra}
  // TblsTrigger{name,def,comment,extra}
  // TblsRelation{table,columns,cardinality,parent_table,parent_columns,parent_cardinality,def,virtual,extra}
  #[non_exhaustive] pub struct Membership { pub shared: Vec<String>, pub extra: Map<String, Value> }

  pub fn parse_snapshot(json: &str, database: &SafeName, engine: &SafeName) -> Result<EngineSnapshot, InputError>;
  pub fn check_set(set: &SchemaSet) -> Result<(), InputError>;   // duplicates, relation targets, membership parity
  ```

  Each tbls struct gets a constructor.
- **`InputError`** in `src/input_error.rs`, one shape for committed-file inputs, mapped once to `DOCLI.INPUT_INVALID` with `details {file, key, detail}`:

  ```rust
  #[non_exhaustive] #[derive(Debug)] pub struct InputError { pub file: String, pub key: String, pub detail: String }
  // hand-written Display + std::error::Error
  ```

  The 0.4.0 `CatalogError` is replaced by `InputError` (its message becomes `detail`; `file` and `key` filled where the catalog loader knows them). Catalog error output gains `file`/`key` details; existing catalog tests are updated for that stated reason only.
- **Shape validation like the error catalog:** `ops` validates each snapshot against tbls's JSON Schema, vendored from the pinned tbls release with a source note, using the existing `jsonschema` path, before `parse_snapshot`. If the pinned tbls release publishes no JSON Schema, f.1 writes one covering the keys docli reads (required: schema `name`, `tables`; table `name`, `type`, `columns`; column `name`, `type`, `nullable`; index `name`, `def`; constraint `name`, `type`, `def`; trigger `name`, `def`; relation `table`, `columns`, `parent_table`, `parent_columns`), records that in the source note, and offers it upstream. `key` is the JSON Pointer the validator reports.
- **`ops` does all IO** (under `render`): walks `--schema-dir`, reads files, parses `--schema-membership` TOML, calls the pure functions. `toml` stays optional.
- **`generate` flags** (mapped in `cli`, validated in `ops`):
  - `--schema-dir <DIR>`: every `<DIR>/<database>/<engine>.tbls.json`. `.tbls.yml` and other files are ignored and listed in the envelope as `ignored`.
  - repeatable `--schema <database>/<engine>=<FILE>`; mutually exclusive with `--schema-dir` (`DOCLI.USAGE`).
  - `--schema-membership <FILE>`, applied to every database.
- **Validation** (all before any write):
  - Database and engine names are `SafeName`s: 1–64 of `[A-Za-z0-9._-]`, first and last alphanumeric, no `..`, not a reserved name in any case, unique case-insensitively. Databases also reserve `changes` and `index`. `DOCLI.USAGE` for the flag form, `DOCLI.INPUT_INVALID` for a folder.
  - Snapshot shape (JSON Schema), duplicate table names within a snapshot, a relation naming an unknown table.
  - Membership: every `shared` table exists in every engine of the database (`key` = `shared[i]`, `detail` names the engine); engine-only tables are reported, not rejected.
- **Schema-only runs:** with a schema input and neither `--input` nor `--dotnet-project`, stdin is not read and no CLI page is written.
- **`GenerateRequest`** gains the schema fields; the CHANGELOG records the struct-literal break.
- **Fixtures:** sc-runtime `template/schema/widgets/{sqlite,postgres,mysql}.tbls.json` and `template/crates/schema/membership.toml` at a recorded sc-runtime develop SHA; one synthetic multi-table snapshot with relations, indexes and triggers; one invalid fixture per rejection rule.
- **Records:** requirement rows `REQ-DOCLI-SCHEMA-001` (loading, unknown keys kept), `-002` (validation, names), `-003` (membership parity) closed by f.1; ADR-010 "Documentation inputs are committed snapshots; tbls is the schema model on purpose (no second format planned), validated by vendored JSON Schema"; the ARCH-RULE-011 note that `schema_snapshot` builds without `render`. README flags section and CHANGELOG entry.

## Acceptance Criteria

- The sc-runtime fixtures load: 1 database, 3 engines, parity passes.
- Each rejection rule has a test asserting `DOCLI.INPUT_INVALID` or `DOCLI.USAGE`, its `details`, and no writes. Hostile names include `../x`, `a/b` (flag form), `changes`, `Changes`, `con`, `a.`, and `Mail` with `mail`.
- Unknown keys at every tbls level survive deserialize → serialize → deserialize with `serde_json::Value` equality.
- Serializing a `SchemaSet` loaded from two different absolute roots gives equal JSON containing neither root.
- A schema-only run with stdin closed succeeds without reading stdin or writing a CLI page; a schema run plus `--error-catalog` writes no CLI page; an `--error-catalog`-only run behaves as in 0.4.0 except for the added `file`/`key` error details.
- An invocation without schema flags produces the same CLI page and envelope as before.
- `cargo build --no-default-features --lib` passes.

## Required Validation

The README gates and site regeneration.
