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

Add the fixed section model and adapters; this closes the model portion of #70 and `REQ-DOCLI-INPUT-006`, `REQ-DOCLI-INPUT-007`, `REQ-DOCLI-RUST-003`. Presentation is e.4. Requires e.2.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

### Model and adapters

```rust
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CliModel {
    // existing fields ...
    #[serde(default)]
    pub sections: Sections,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Sections {
    #[serde(default)] pub environment: Vec<EnvVar>,
    #[serde(default)] pub exit_codes: Vec<ExitCode>,
    #[serde(default)] pub error_codes: Vec<ErrorCode>,
    #[serde(flatten)] pub extra: BTreeMap<String, serde_json::Value>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EnvVar    { pub name: String, #[serde(default)] pub description: String, #[serde(default)] pub option: Option<String> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExitCode  { pub code: i32,    pub meaning: String }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ErrorCode { pub code: String, pub meaning: String, #[serde(default)] pub exit_code: Option<i32> }
```

No field uses `skip_serializing_if` (ADR-006 b). Unknown keys inside `sections` are preserved in a flattened extra map, as for `CliModel.extra`; test `sections_unknown_keys_round_trip` verifies that they survive a JSON round trip.

- Validation (`DOCLI.INPUT_INVALID`, `details` carries the command path and the kind): empty `name`/`code`/`meaning`; duplicate `environment.name` or `error_codes.code` or `exit_codes.code` within one command.

### Adapters

- `from_clap`: enable clap's `env` feature. For each visible arg with `get_env()`, add `EnvVar { name, description: <arg help>, option: Some(<--long or -s or positional name>) }`, de-duplicated by name, on the command that defines the arg (globals: on the root only).
- A builder available without `render`: `fn with_exit_codes(self, codes: Vec<ExitCode>) -> Self` and `fn with_error_codes(self, codes: Vec<ErrorCode>) -> Self`.
- .NET: `dotnet/src/Docli/CliModel.cs` gains the same types with the same snake_case names; serializer writes all keys. `FromCommand` leaves `environment` empty: deriving .NET environment bindings is not part of this phase. The `docli-dotnet model` and `docli-dotnet project` emitters both include the empty keys.

### Compatibility and emitters

- Compatibility fixture `fixtures/compat/pre-phase-e.model.json` copies the e.0 base contract model unchanged. Check old input loads, validates and renders, comparing visible HTML after removing embedded model/search script bodies. Add empty sections keys only to the embedded JSON in the HTML contract golden; Markdown golden is unchanged.
- Every emitter (`minimal`, `from_clap`, `dump-cli-model`, .NET serializer, `docli-dotnet model`, `docli-dotnet project`, and embedded `#docli-data`) writes all three empty arrays. Update README field reference and CHANGELOG `[Unreleased]`; regenerate the docli fixture and site as in README gates.

## Out of Scope

- Section presentation and docli contract codes (e.4); deriving .NET environment bindings; free-form sections, rich text, option/argument sections, and `see_also`.

## Acceptance Criteria

- Test `sections_unknown_keys_round_trip` preserves unknown keys; malformed entries and duplicates return `DOCLI.INPUT_INVALID` with command path and kind.
- Test `sections_empty_keys_emit` checks `minimal`, `from_clap`, `dump-cli-model` and `#docli-data`. Named .NET tests `SectionsModelEmitsEmptyKeys` and `SectionsProjectEmitsEmptyKeys` exercise `docli-dotnet model` and `docli-dotnet project`, respectively, including the serializer and `FromCommand`.
- `tests/phase_e_compat.rs::pre_phase_e_model_loads_and_renders_unchanged` loads and validates the old model and compares visible HTML. `tests/phase_e_compat.rs::phase_e_fields_default_and_serialize` deserializes models missing each added field and checks all added empty keys in serialized models, including nested fields. Both are extended in e.8. Reviewer mutation-checks behavior: removing `serde(default)` from each field for which Serde otherwise rejects a missing key, or adding `skip_serializing_if` to each empty field, makes the corresponding test fail. Serde already treats a missing `Option` as `None` without the attribute, so inspect those fields directly for the explicitly required `serde(default)`; do not claim that removing it is detectable by a behavior test. The golden diff contains only the intended embedded keys.
- A clap env argument is derived with built and unbuilt parity, preserving #78 explicit and multicall usages; builder works without `render`. .NET environment is empty by design.

## Required Validation

Run the shared implementation gates in [README.md](README.md). Run the .NET host gate in the README; the layer remains open if unavailable. Run `cargo test --test phase_e_compat pre_phase_e_model_loads_and_renders_unchanged` and `cargo test --test phase_e_compat phase_e_fields_default_and_serialize`; both must pass. Independently apply the behavior mutations and inspect the `Option` attributes as described in acceptance, restoring the code after each mutation.

After committing the intended generated changes, run:

```text
scripts/regenerate-site-cli.sh
git diff --exit-code -- fixtures/repos/docli.json site/cli/
```
