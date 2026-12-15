---
id: e.3
title: Sections model and adapters
status: planned
branch: feature/phase-e-e3-model-sections
worktree: ../docli-worktrees/feature/phase-e-e3-model-sections
target: integrate/phase-e
---

# Sprint e.3 — Sections model and adapters

## Goal and closure

Add the fixed section model and adapters; this closes the model portion of #70, `REQ-DOCLI-INPUT-007` and `REQ-DOCLI-RUST-003`, and implements the sections part of `REQ-DOCLI-INPUT-006` (completed by e.8). Presentation is e.4. Requires e.2. The remaining schema, validation, adapters and compatibility checks are one model contract delivered together; they share one set of fields and tests and fit one PR without deferring any emitter or validation path.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

### Model and adapters

```rust
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct CliModel {
    // existing fields ...
    #[serde(default)]
    pub sections: Sections,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct Sections {
    #[serde(default)] pub environment: Vec<EnvVar>,
    #[serde(default)] pub exit_codes: Vec<ExitCode>,
    #[serde(default)] pub error_codes: Vec<ErrorCodeSpec>,
    #[serde(flatten)] pub extra: serde_json::Map<String, serde_json::Value>,
}
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct EnvVar    { pub name: String, #[serde(default)] pub description: String, #[serde(default)] pub option: Option<String>, #[serde(flatten, default)] pub extra: serde_json::Map<String, serde_json::Value> }
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct ExitCode  { pub code: i32, pub meaning: String, #[serde(flatten, default)] pub extra: serde_json::Map<String, serde_json::Value> }
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct ErrorCodeSpec { pub code: String, pub meaning: String, #[serde(default)] pub exit_code: Option<i32>, #[serde(flatten, default)] pub extra: serde_json::Map<String, serde_json::Value> }
```

No field uses `skip_serializing_if` (ADR-006 b). Unknown keys inside `sections` and every new item are preserved in flattened extra maps, as for `CliModel.extra`; .NET uses `JsonExtensionData` on corresponding types. Test `sections_unknown_keys_round_trip` verifies Rust and .NET JSON round trips including nested unknown keys.

- Semantic validation applies only to new `sections` / `see_also` fields and their items, never to pre-existing fields; every semantic error message names the relevant reserved key; a pre-Phase-E model without reserved keys cannot fail these validators. Validation (`DOCLI.INPUT_INVALID`, `details` carries the command path and the kind): empty `name`/`code`/`meaning`; duplicate `environment.name` or `error_codes.code` or `exit_codes.code` within one command.

Validation is render-free and reusable:

```rust
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ModelIssueKind { EmptyField, DuplicateName, DuplicateCode, InvalidLink, InvalidShape }
pub struct ModelIssue { pub command_path: Vec<String>, pub kind: ModelIssueKind, pub message: String }
pub fn validate_reserved_shapes(value: &serde_json::Value) -> Result<(), ModelIssue>;
impl CliModel { pub fn validate(&self) -> Result<(), ModelIssue>; }
```

`schema` owns this validation and never imports `contract`. The `ModelIssue.kind` strings are exactly `empty_field`, `duplicate_name`, `duplicate_code`, `invalid_link`, and `invalid_shape`; their meaning follows the corresponding validation or loader failure. `command_path` is the root-to-command sequence of names. Before typed deserialization, `ops` parses JSON into `serde_json::Value` and calls the render-free `schema::validate_reserved_shapes`, which recursively walks `subcommands`: check `sections` is an object with array-valued known kinds and appropriately shaped entries, and (from e.8) `see_also` is an array of objects with correctly typed fields. On a shape error, return `invalid_shape`, that command path, and a message naming the offending key; never coerce. Typed deserialization follows via `serde_json::from_value`. Malformed JSON, read failures and other serde failures retain the existing constructors and their current `details: {cause: ...}` or `{}` shapes; they do not use a `ModelIssue` or a typed `kind`. A malformed path without a usable command name follows the existing parse-failure path. `ops::generate` validates each model before any writes, maps an issue to `DOCLI.INPUT_INVALID` using a new `ErrorBody` constructor with `details: {command_path, kind, message}`, and leaves existing parse/read failure construction unchanged. Human-mode formatting continues to show `details.cause` for existing failures and shows `details.message` for the new semantic/shape failures. `from_clap` and the infallible builder APIs do not call validation; adapter consumers may explicitly call `validate()`, and generation always does. `tests/error_contract.rs` verifies path, kind, message and no output for semantic and shape failures; existing malformed JSON, read failure, `details.cause`, and human stderr assertions in `tests/error_contract.rs` and `tests/cli_contract.rs` remain unchanged and pass. e.8 extends this validator for links. Add a pre-Phase-E conflicting-shape `sections` fixture and `tests/phase_e_compat.rs::pre_phase_e_reserved_key_conflict_is_invalid` asserting `DOCLI.INPUT_INVALID` names `sections` and writes nothing; include root and nested-subcommand conflicting shapes and verify their command paths; do not coerce them.


### Adapters

- `from_clap`: enable clap's `env` feature. For each visible arg with `get_env()`, add `EnvVar { name, description: <arg help>, option: Some(<--long or -s or positional name>) }`, de-duplicated by name, on the command that defines the arg (globals: on the root only).
- A builder available without `render`: `fn with_exit_codes(self, codes: Vec<ExitCode>) -> Self` and `fn with_error_codes(self, codes: Vec<ErrorCodeSpec>) -> Self`.
- .NET: `dotnet/src/Docli/CliModel.cs` gains the same types with the same snake_case names; serializer writes all keys. `FromCommand` leaves `environment` empty: deriving .NET environment bindings is not part of this phase. The `docli-dotnet model` and `docli-dotnet project` emitters both include the empty keys.

### Compatibility and emitters

- Compatibility fixture `fixtures/compat/pre-phase-e.model.json` copies the e.0 base contract model unchanged. Check old input loads, validates and renders, comparing visible HTML after removing embedded model/search script bodies. Add empty sections keys only to the embedded JSON in the HTML contract golden; Markdown golden is unchanged.
- Every emitter (`minimal`, `from_clap`, `dump-cli-model`, .NET serializer, `docli-dotnet model`, `docli-dotnet project`, and embedded `#docli-data`) writes all three empty arrays. Update README field reference and CHANGELOG `[Unreleased]`; regenerate the docli fixture and site as in README gates.

## Out of Scope

- Section presentation and docli contract codes (e.4); deriving .NET environment bindings; free-form sections, rich text, option/argument sections, and `see_also`.

## Acceptance Criteria

- Fixtures cover a pre-phase model with no reserved keys (loads), pre-phase reserved key with wrong shape (typed error naming it), and a pre-phase reserved key with correct shape but invalid content (typed semantic error naming it); e.8 adds the corresponding `see_also` cases.
- Test `sections_unknown_keys_round_trip` preserves unknown keys; malformed entries and duplicates return `DOCLI.INPUT_INVALID` with command path and kind.
- Test `sections_empty_keys_emit` checks `minimal`, `from_clap`, `dump-cli-model` and `#docli-data`. Named .NET tests `SectionsModelEmitsEmptyKeys` and `SectionsProjectEmitsEmptyKeys` exercise `docli-dotnet model` and `docli-dotnet project`, respectively, including the serializer and `FromCommand`.
- `tests/phase_e_compat.rs::pre_phase_e_model_loads_and_renders_unchanged` loads and validates the old model and compares visible HTML. `tests/phase_e_compat.rs::phase_e_fields_default_and_serialize` deserializes models missing each added field and checks all added empty keys in serialized models, including nested fields. Both are extended in e.8. Reviewer mutation-checks behavior: removing `serde(default)` from each field for which Serde otherwise rejects a missing key, or adding `skip_serializing_if` to each empty field, makes the corresponding test fail. Serde already treats a missing `Option` as `None` without the attribute, so inspect those fields directly for the explicitly required `serde(default)`; do not claim that removing it is detectable by a behavior test. The golden diff contains only the intended embedded keys.
- A clap env argument is derived with built and unbuilt parity, preserving #78 explicit and multicall usages; builder works without `render`. .NET environment is empty by design.

## Required Validation

Run the shared implementation gates in [README.md](README.md). Run the .NET host gate in the README; the layer remains open if unavailable. Run `cargo test --test phase_e_compat pre_phase_e_model_loads_and_renders_unchanged`, `cargo test --test phase_e_compat phase_e_fields_default_and_serialize`, and `cargo test --test phase_e_compat pre_phase_e_reserved_key_conflict_is_invalid`; all must pass. Independently apply the behavior mutations and inspect the `Option` attributes as described in acceptance, restoring the code after each mutation.

After committing the intended generated changes, run:

```text
scripts/regenerate-site-cli.sh
git diff --exit-code -- fixtures/repos/docli.json site/cli/
```
