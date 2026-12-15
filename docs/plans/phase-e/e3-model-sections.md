---
id: e.3
title: CliModel sections (environment, exit codes, error codes)
status: planned
branch: feature/phase-e-e3-sections
worktree: ../docli-worktrees/feature/phase-e-e3-sections
target: integrate/phase-e
---

# Sprint e.3 — CliModel sections

## Goal

A command in the neutral model can carry its environment variables, exit codes, and error codes as structured data. Every pack and the Markdown renderer show them, search finds them, `from_clap` fills environment automatically, and docli's own page lists its `DOCLI.*` codes and exit codes. First sprint to apply ADR-006, so it also establishes the compatibility tests e.6 reuses.

## Closes

#70, `REQ-DOCLI-INPUT-006`, `REQ-DOCLI-INPUT-007`, `REQ-DOCLI-RUST-003`, `REQ-DOCLI-HTML-011`.

## Hard Dependencies

- e.2 — the new types live in `src/schema.rs`, which must stay in the no-`render` set.

## Deliverables

### Model (`src/schema.rs`)

```rust
pub struct CliModel {
    // existing fields ...
    #[serde(default)]
    pub sections: Sections,
}

#[derive(Default)]
#[serde(rename_all = "snake_case")]
pub struct Sections {
    #[serde(default)] pub environment: Vec<EnvVar>,
    #[serde(default)] pub exit_codes: Vec<ExitCode>,
    #[serde(default)] pub error_codes: Vec<ErrorCode>,
}
pub struct EnvVar    { pub name: String, #[serde(default)] pub description: String, #[serde(default)] pub option: Option<String> }
pub struct ExitCode  { pub code: i32,    pub meaning: String }
pub struct ErrorCode { pub code: String, pub meaning: String, #[serde(default)] pub exit_code: Option<i32> }
```

No field uses `skip_serializing_if` (ADR-006 b). Unknown keys inside `sections` are preserved the way `CliModel.extra` is, or rejected — the PR states which and why, and tests it.

- Validation (`DOCLI.INPUT_INVALID`, `details` carries the command path and the kind): empty `name`/`code`/`meaning`; duplicate `environment.name` or `error_codes.code` or `exit_codes.code` within one command.

### Adapters

- `from_clap`: enable clap's `env` feature. For each visible arg with `get_env()`, add `EnvVar { name, description: <arg help>, option: Some(<--long or -s or positional name>) }`, de-duplicated by name, on the command that defines the arg (globals: on the root only).
- A small builder so a Rust caller can attach codes after `from_clap`: e.g. `CliModel::with_exit_codes(...)`, `with_error_codes(...)`. Exact API is the developer's call; it must not require `render`.
- .NET: `dotnet/src/Docli/CliModel.cs` gains the same types with the same snake_case names; serializer writes all keys. `FromCommand` fills `environment` only if `System.CommandLine` exposes an env binding; otherwise empty, stated in the PR.

### Rendering

- Every bundled pack (`default`, `cli-doc`, `quarto-docs`, `fancytree-nav`) renders non-empty kinds in the detail panel after the options table, in the fixed order Environment, Exit codes, Error codes, as tables. Empty kinds render nothing. Mobile rules from #60 apply to the new tables, with labels matching each section's actual columns; do not apply the seven argument-table labels to section cells. Scope the existing argument-table CSS to its own table, and keep desktop and print tables unchanged.
- `src/render/markdown.rs`: a heading and pipe table per non-empty kind.
- `src/search.rs`: env names, codes, and meanings are indexed against the command.
- All content escaped; no HTML/Markdown passthrough.

### docli itself

- docli's own CLI attaches its `DOCLI.*` error codes and exit codes from the same constants `src/contract.rs` uses (one source of truth: a test asserts the model's list equals the contract's list). `fixtures/repos/docli.json` and `site/cli/` regenerated once.

### Compatibility tests (ADR-006; reused by e.6)

- **(a)** `fixtures/compat/pre-phase-e.model.json`: a copy of `fixtures/contract/model.json` as of the e.0 base, committed unchanged. Test: it loads, validates, and renders; the rendered page's visible content (HTML with `#docli-data`/`#docli-search` script bodies removed) equals today's `fixtures/contract/index.html` with the same removal.
- **(b)** Test: `serde_json::to_value(&CliModel::minimal())` contains `sections.environment`, `sections.exit_codes`, `sections.error_codes` as empty arrays. Same assertion on `from_clap` output for a command with no env args, and on `dump-cli-model` output.
- `fixtures/contract/index.html` and `fixtures/contract/manual.md` change only by the new empty keys in the embedded JSON (HTML) and not at all (Markdown). The PR body shows the diff.

## Out of Scope

- Free-form sections, rich text, sections on options/arguments (operator decision 3)
- Deriving codes from source
- `see_also` (e.6)

## Acceptance Criteria

- A model with all three kinds renders all three, in order, in every bundled pack and in Markdown; a test checks each pack.
- Page search finds a command by an error code and by an env name.
- `from_clap` on a command with `#[arg(env = "X")]` yields an `environment` entry for `X`; built and unbuilt give the same model (extend the existing usage parity tests from #78, preserving explicit and derived usage and multicall behavior).
- Malformed sections fail with `DOCLI.INPUT_INVALID` and the documented `details` (tests in `tests/error_contract.rs`).
- Compatibility tests (a) and (b) pass and fail when, respectively, `#[serde(default)]` is removed or `skip_serializing_if` is added (mutation-checked by the reviewer).
- docli's page lists every `DOCLI.*` code and exit code; the source-of-truth test fails if a code is added to `contract.rs` only.
- .NET host gate output in the PR body, or the PR stays open with the reason (README gates).

## Required Validation

README gates, including the .NET host gate and the post-commit regeneration stability check.
