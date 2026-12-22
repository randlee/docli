---
id: f.2
title: Schema snapshot model, loading and validation
status: planned
branch: feature/phase-f-f2-schema-input
worktree: ../docli-worktrees/feature/phase-f-f2-schema-input
target: integrate/phase-f
---

# Sprint f.2 — Schema snapshot model, loading and validation

## Goal and closure

Load and validate tbls snapshots and membership into a typed `SchemaSet`. Closes `REQ-DOCLI-SCHEMA-001`, `-002` and `-003`. There is no rendering in this layer: generate with schema inputs validates, then writes nothing extra until f.3.

## Hard Dependencies

- f.1

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- **New module `src/schema_snapshot.rs`,** adapter-side, compiling without `render` (ARCH-RULE-011):

  ```rust
  #[non_exhaustive] pub enum Engine { Sqlite, Postgres, Mysql }
  #[non_exhaustive] pub struct SchemaSet { pub databases: Vec<DatabaseSchema> }      // sorted by name
  #[non_exhaustive] pub struct DatabaseSchema {
      pub name: String,                      // folder name, the correlation key (#105)
      pub engines: Vec<EngineSnapshot>,      // sorted by Engine
      pub membership: Option<Membership>,
  }
  #[non_exhaustive] pub struct EngineSnapshot {
      pub engine: Engine,
      pub source: String,                    // logical "<database>/<engine>.tbls.json"; serialized
      #[serde(skip)] pub path: PathBuf,      // diagnostics only; never serialized or rendered
      pub tbls: TblsSchema,
  }
  #[non_exhaustive] pub struct TblsSchema {  // tbls JSON; serde(flatten) extra preserves unknown keys
      pub name: String, pub desc: Option<String>, pub tables: Vec<TblsTable>,
      pub relations: Vec<TblsRelation>, pub driver: Option<TblsDriver>, #[serde(flatten)] pub extra: Map<String, Value>,
  }
  // TblsTable{name,type,comment,columns,indexes,constraints,triggers,def,extra}
  // TblsColumn{name,type,nullable,default,comment,extra}
  // TblsIndex{name,def,table,columns,comment,extra}
  // TblsConstraint{name,type,def,table,columns,referenced_table,referenced_columns,extra}
  // TblsTrigger{name,def,comment,extra}
  // TblsRelation{table,columns,cardinality,parent_table,parent_columns,parent_cardinality,def,virtual,extra}
  #[non_exhaustive] pub struct Membership { pub shared: Vec<String>, #[serde(flatten)] pub extra: Map<String, Value> }
  #[non_exhaustive] #[derive(Debug, thiserror::Error)] pub enum SchemaError { /* Io, Parse{file}, Invalid{file,key,detail}, Parity{database,table,engine} */ }
  pub fn load_dir(dir: &Path, membership: Option<&Path>) -> Result<SchemaSet, SchemaError>;
  pub fn load_files(files: &[(String /*database*/, Engine, PathBuf)], membership: Option<&Path>) -> Result<SchemaSet, SchemaError>;
  ```

  Add a constructor for each public struct. Required keys have no `#[serde(default)]`; a missing required key or a wrong JSON type is `SchemaError::Invalid{file, key, detail}` where `key` is the JSON path (e.g. `tables[3].columns[0].nullable`). Optional keys default only when absent; an explicit `null` is accepted only where marked nullable.

  | Entity | Required (type) | Optional (default when absent) |
  |---|---|---|
  | schema | `name` (string), `tables` (array) | `desc` (string\|null), `relations` (`[]`), `driver` (none) |
  | table | `name`, `type` (string), `columns` (array) | `comment` (string\|null), `def` (string), `indexes`/`constraints`/`triggers` (`[]`) |
  | column | `name`, `type` (string), `nullable` (bool) | `default` (string\|null), `comment` (string\|null) |
  | index | `name`, `def` (string) | `table`, `comment` (string\|null), `columns` (`[]`) |
  | constraint | `name`, `type`, `def` (string) | `table`, `referenced_table` (string\|null), `columns`, `referenced_columns` (`[]`) |
  | trigger | `name`, `def` (string) | `comment` (string\|null) |
  | relation | `table`, `parent_table` (string), `columns`, `parent_columns` (array) | `cardinality`, `parent_cardinality`, `def` (string), `virtual` (`false`) |

  An empty array (`"tables": []`) is valid; an absent required array is not.
- **`generate` flags** (mapped in `cli`, validated in `ops`):
  - `--schema-dir <DIR>` reads `<DIR>/<database>/<engine>.tbls.json`. `.tbls.yml` and other files are ignored and listed in the envelope as `ignored`.
  - Repeatable `--schema <database>/<engine>=<FILE>`.
  - `--schema-membership <FILE>`, which applies to every database. Per-database membership is out of scope. Membership describes the current state only: f.5 history does not take per-version membership (see f.5).
  - `--schema-dir` and `--schema` are mutually exclusive (`DOCLI.USAGE`). A schema input without `--input` reads no stdin.
- **Validation per `REQ-DOCLI-SCHEMA-002`/`-003`:** `SchemaError` maps to `DOCLI.INPUT_INVALID` with `details {file, key, detail}` or `{database, table, engine}`. All validation happens before any write.
- **Fixtures (vendored with a source note):**
  - sc-runtime `template/schema/widgets/{sqlite,postgres,mysql}.tbls.json`, `.tbls.yml` and `template/crates/schema/membership.toml`, at the sc-runtime develop SHA recorded in the note;
  - one synthetic multi-table snapshot with FK relations, indexes and triggers;
  - one invalid fixture per rejection rule, including for each entity a missing-required-key fixture, a wrong-type fixture, and a matching present-but-empty fixture that must load.
- `GenerateRequest` gains the schema fields through the #110 builder API. This is not a struct-literal break.

## Out of Scope

Rendering (f.3), diff (f.4) and history flags (f.5).

## Acceptance Criteria

- The sc-runtime fixtures load into the expected `SchemaSet`: 1 database, 3 engines, membership parity passes.
- Each rejection rule has a test asserting `DOCLI.INPUT_INVALID`, the `details` (including the JSON-path `key`) and no writes; every present-but-empty fixture loads.
- `EngineSnapshot.source` is the logical name; serializing a `SchemaSet` loaded from two different absolute roots yields equal JSON containing neither root.
- Unknown tbls keys survive a semantic round-trip: a fixture with unknown keys at the top level and at table, column, index, constraint, trigger and relation level is deserialized, serialized and deserialized again, and every unknown key and its JSON value compare equal (`serde_json::Value` equality, not byte identity).
- `cargo build --no-default-features --lib` passes with the new module.
- An invocation without schema flags is byte-identical to before (CLI page, envelope, goldens).

## Required Validation

Run the shared implementation gates in [README.md](README.md), then the site regeneration check (new flags appear in docli's own help).
