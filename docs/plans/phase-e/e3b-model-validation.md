---
id: e.3b
title: Sections validation and errors
status: complete
branch: feature/phase-e-e3b-model-validation
worktree: ../docli-worktrees/feature/phase-e-e3b-model-validation
target: integrate/phase-e
---

# Sprint e.3b — Sections validation and errors

## Goal and closure

Complete `REQ-DOCLI-INPUT-007` and the e.3a/e.3b contribution to `REQ-DOCLI-INPUT-006` and CLI-015. Requires e.3a. Section presentation remains e.4.

## Deliverables

All deliverables are production-ready within this layer.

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

`schema` owns this validation and never imports `contract`. The `ModelIssue.kind` strings are exactly `empty_field`, `duplicate_name`, `duplicate_code`, `invalid_link`, and `invalid_shape`; their meaning follows the corresponding validation or loader failure. `command_path` is the root-to-command sequence of names. Before typed deserialization, `ops` parses JSON into `serde_json::Value` and calls the render-free `schema::validate_reserved_shapes`, which recursively walks `subcommands`: check `sections` is an object with array-valued known kinds and appropriately shaped entries, and (from e.8) `see_also` is an array of objects with correctly typed fields. On a shape error, return `invalid_shape`, that command path, and a message naming the offending key; never coerce. Typed deserialization follows via `serde_json::from_str` on the original JSON text, preserving duplicate-key detection and source locations. Malformed JSON, read failures and other serde failures retain the existing constructors and their current `details: {cause: ...}` or `{}` shapes; they do not use a `ModelIssue` or a typed `kind`. A malformed path without a usable command name follows the existing parse-failure path. `ops::generate` validates each model before any writes, maps an issue to `DOCLI.INPUT_INVALID` using a new `ErrorBody` constructor with `details: {command_path, kind, message}`, and leaves existing parse/read failure construction unchanged. Human-mode formatting continues to show `details.cause` for existing failures and shows `details.message` for the new semantic/shape failures. `from_clap` and the infallible builder APIs do not call validation; adapter consumers may explicitly call `validate()`, and generation always does. `tests/error_contract.rs` verifies path, kind, message and no output for semantic and shape failures; existing malformed JSON, read failure, `details.cause`, and human stderr assertions in `tests/error_contract.rs` and `tests/cli_contract.rs` remain unchanged and pass. e.8 extends this validator for links. Add a pre-Phase-E conflicting-shape `sections` fixture and `tests/phase_e_compat.rs::pre_phase_e_reserved_key_conflict_is_invalid` asserting `DOCLI.INPUT_INVALID` names `sections` and writes nothing; include root and nested-subcommand conflicting shapes and verify their command paths; do not coerce them.


- Shape checks for `sections`: object; `environment`, `exit_codes`, `error_codes` are arrays; each item is an object. `EnvVar.name` and `ErrorCodeSpec.code` and every `meaning` are required strings, `ExitCode.code` is an integer; optional `description` is a string and `option`/`exit_code` are respectively nullable string/integer. Unknown fields remain preserved. Reject wrong shapes naming `sections`; correct shapes with empty required values or duplicate names/codes are semantic errors naming `sections`.
- Extend `tests/phase_e_compat.rs::pre_phase_e_model_loads_and_renders_unchanged` to validate the old model and create `pre_phase_e_reserved_key_conflict_is_invalid` for no reserved key, wrong shape and shape-valid invalid content, at root and nested commands. Add named test `sections_semantic_invalid_names_key` for shape-valid invalid content. Existing parse/read errors remain unchanged.

## Out of Scope

Types and adapters (e.3a), presentation (e.4), and `see_also` validation (e.8).

## Acceptance Criteria

- The compatibility fixtures pass or fail exactly as specified; malformed and duplicate sections produce `DOCLI.INPUT_INVALID` with `command_path`, `kind`, `message`, naming `sections`, before any writes. Existing parse and read error/human stderr assertions pass unchanged.
- Both validation functions work with `--no-default-features`; adapter callers can explicitly validate, and ops maps issues as specified. e.8 extends the same validator.

## Required Validation

Run the shared gates in [README.md](README.md). After committing intentional generated changes, run `scripts/regenerate-site-cli.sh` and `git diff --exit-code -- fixtures/repos/docli.json site/cli/`; the second run must be clean.
Run `cargo test --test phase_e_compat sections_semantic_invalid_names_key`, `cargo test --test phase_e_compat pre_phase_e_model_loads_and_renders_unchanged`, `cargo test --test phase_e_compat pre_phase_e_reserved_key_conflict_is_invalid`, and `cargo test --test error_contract`; all must pass.
