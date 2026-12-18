---
id: e.3a
title: Sections types and adapters
status: complete
branch: feature/phase-e-e3a-model-adapters
worktree: ../docli-worktrees/feature/phase-e-e3a-model-adapters
target: integrate/phase-e
---

# Sprint e.3a — Sections types and adapters

## Goal and closure

Implement types, serde and adapter emitters for #70 and `REQ-DOCLI-RUST-003`; requires e.2. Semantic validation and `REQ-DOCLI-INPUT-007` close in e.3b; section presentation remains e.4.

## Deliverables

All deliverables are production-ready within this layer.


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


### Adapters and compatibility

- `from_clap`: enable clap's `env` feature. For each visible arg with `get_env()`, add `EnvVar { name, description: <arg help>, option: Some(<--long or -s or positional name>) }`, de-duplicated by name, on the command that defines the arg (globals: on the declaring command only, suppressed on descendants that inherit them).
- A builder available without `render`: `fn with_exit_codes(self, codes: Vec<ExitCode>) -> Self` and `fn with_error_codes(self, codes: Vec<ErrorCodeSpec>) -> Self`.
- .NET: `dotnet/src/Docli/CliModel.cs` gains the same types with the same snake_case names; serializer writes all keys. `FromCommand` leaves `environment` empty: deriving .NET environment bindings is not part of this phase. The `docli-dotnet model` and `docli-dotnet project` emitters both include the empty keys.

### Compatibility and emitters

- Compatibility fixture `fixtures/compat/pre-phase-e.model.json` copies the e.0 base contract model unchanged. Check old input loads and renders, comparing visible HTML after removing embedded model/search script bodies. Add empty sections keys only to the embedded JSON in the HTML contract golden; Markdown golden is unchanged.
- Every emitter (`minimal`, `from_clap`, `dump-cli-model`, .NET serializer, `docli-dotnet model`, `docli-dotnet project`, and embedded `#docli-data`) writes all three empty arrays. Update README field reference and CHANGELOG `[Unreleased]`; regenerate the docli fixture and site as in README gates.

## Out of Scope

Semantic/shape validation and structured error details (e.3b), presentation (e.4), .NET environment derivation, free-form and option/argument sections.

## Acceptance Criteria

- `sections_unknown_keys_round_trip` verifies Rust and .NET nested extra maps; `sections_empty_keys_emit` checks `minimal`, `from_clap`, dump serialization and `#docli-data`; .NET `SectionsModelEmitsEmptyKeys` and `SectionsProjectEmitsEmptyKeys` exercise both tool paths.
- `tests/phase_e_compat.rs::pre_phase_e_model_loads_and_renders_unchanged` tests the e.0 model; `phase_e_fields_default_and_serialize` checks absent defaults and emitted empty keys. Mutation-check behavior and inspect `Option` defaults; the contract HTML diff has only intended embedded keys and Markdown stays unchanged. e.3b adds validation to the first test.
- `from_clap` env derivation and both built/unbuilt variants preserve #78 usage behavior; builders work without `render`. Every emitter includes the keys; .NET env remains empty.

## Required Validation

Run the shared gates in [README.md](README.md). After committing intentional generated changes, run `scripts/regenerate-site-cli.sh` and `git diff --exit-code -- fixtures/repos/docli.json site/cli/`; the second run must be clean.
Also run `cargo test --test phase_e_compat pre_phase_e_model_loads_and_renders_unchanged`, `cargo test --test phase_e_compat phase_e_fields_default_and_serialize` and the Phase D .NET host gate on the pinned SDK; missing host evidence keeps the layer open.
