---
id: f.1
title: Schema snapshot loading and validation
status: complete
branch: feature/phase-f-f1-schema-input
worktree: ../docli-worktrees/feature/phase-f-f1-schema-input
target: integrate/phase-f
---

# Sprint f.1 — Schema snapshot loading and validation

## Goal

Load and validate tbls snapshots and an optional membership file into a typed `SchemaSet`. No rendering yet: a schema run validates and writes nothing until f.2b.

## Hard Dependencies

- Plan merged; `integrate/phase-f` created. Runs beside f.2a and f.5.

## Deliverables

- **Pure data module `src/schema_snapshot.rs`** (builds without `render`; serde and serde_json only, so no dependency changes):

  ```rust
  pub struct SafeName(String);            // validated; crate-private constructor
  impl SafeName { pub(crate) fn parse(s: &str, reserved: &[&str]) -> Result<SafeName, String>; pub fn as_str(&self) -> &str; }
  // reserved list: search::RESERVED_NAMES (pub(crate) const added to search.rs by f.1)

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
  #[non_exhaustive] pub struct TblsSchema { pub name: Option<String>,   // optional in the tbls spec
      pub desc: Option<String>, pub tables: Vec<TblsTable>,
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
- **`InputError`** in `src/input_error.rs`, one shape for committed-file inputs, mapped once to `DOCLI.INPUT_INVALID` with `details {cause, file, key, detail}`; `cause` preserves the 0.4.0 wire field and equals `detail`:

  ```rust
  #[non_exhaustive] #[derive(Debug)] pub struct InputError { pub file: String, pub key: String, pub detail: String }
  // hand-written Display + std::error::Error
  ```

  The 0.4.0 `CatalogError` is replaced by `InputError`: its message becomes `detail`, `file` is the catalog or overlay file, and `key` is the JSON Pointer for schema-validation failures and empty otherwise. Schema directory errors use a forward-slash logical path relative to the directory root. Catalog error output gains these details while retaining `cause`; existing catalog tests are updated for that stated reason only.
- **Shape validation like the error catalog:** `ops` validates each snapshot with the existing `jsonschema` path, before `parse_snapshot`, against `spec/tbls.schema.json_schema.json` vendored from the tbls release matching sc-runtime's pin (v1.97.0 at planning). The vendored copy has every `additionalProperties: false` removed so newer tbls keys are kept, not rejected; the source note records the tag, the upstream file's sha256 and that one edit. Its required keys are the contract (including constraint `table`, index `table` and `columns`, relation `def`). `key` is the JSON Pointer the validator reports; for a serde failure after validation it is the `serde_path_to_error` path (the parent path plus the field name for a missing key).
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
- Unknown keys at every tbls level pass validation in an `ops` run and survive deserialize → serialize → deserialize with `serde_json::Value` equality; the sc-runtime fixtures validate with zero errors.
- Serializing a `SchemaSet` loaded from two different absolute roots gives equal JSON containing neither root.
- A schema-only run with stdin closed succeeds without reading stdin or writing a CLI page; a schema run plus `--error-catalog` writes no CLI page; an `--error-catalog`-only run behaves as in 0.4.0 except for the added `file`/`key` error details.
- An invocation without schema flags produces the same CLI page and envelope as before.
- `cargo build --no-default-features --lib` passes.

## Required Validation

The README gates and site regeneration.
