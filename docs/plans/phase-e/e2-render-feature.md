---
id: e.2
title: Renderer as an optional default-on cargo feature
status: planned
branch: feature/phase-e-e2-render-feature
worktree: ../docli-worktrees/feature/phase-e-e2-render-feature
target: integrate/phase-e
---

# Sprint e.2 — Renderer as an optional default-on cargo feature

## Goal

A Rust project that only needs `from_clap` and the model types depends on `sc-docli` with `default-features = false` and pulls no renderer dependencies. Default builds, `cargo install sc-docli`, and existing dependents are unchanged.

## Closes

#71, `REQ-DOCLI-LIB-001`, ARCH-RULE-011 gate.

## Hard Dependencies

- e.1 — ADR-007 and ARCH-RULE-011 are written.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- `Cargo.toml`:

  ```toml
  [features]
  default = ["render"]
  render = ["dep:include_dir", "dep:minijinja", "dep:sha2", "dep:toml"]
  gen-fixtures = ["render"]
  ```

  `include_dir`, `minijinja`, `sha2`, `toml` become `optional = true`. `docli`, `cargo-docli`, `dump-cli-model` get `required-features = ["render"]`. `gen-fixtures` retains its feature and requires `render` transitively.
- `src/lib.rs`: `cli`, `contract`, `ops`, `render`, `templates` and their re-exports behind `#[cfg(feature = "render")]`. `schema`, `clap_model`, `search` and `from_clap` always available.
- Any item in `schema`, `clap_model`, or `search` that today reaches into a gated module is moved or split so ARCH-RULE-011 holds. List each such move in the PR body.
- Tests that use gated modules carry `#![cfg(feature = "render")]` (or `required-features` in `Cargo.toml` `[[test]]` entries). A new test file `tests/adapter_only.rs` exercises `from_clap` → `serde_json` round-trip with no gated module.
- CI (`.github/workflows/ci.yml`): add an `adapter-only` job as an ubuntu-latest, windows-latest and macos-latest matrix running `cargo build --no-default-features --lib` and `cargo test --no-default-features --lib --test adapter_only`; retain the existing all-targets CI checks.
- README "Language adapters": the adapter-only dependency line

  ```toml
  [dev-dependencies]
  sc-docli = { version = "0.3", default-features = false }
  ```

  The 0.3 dependency line is usable after the 0.3.0 release. Document the model compatibility rule (ADR-006): a model written by library version X renders with any `docli` binary of the same `0.x` line or later, except that old models which used `sections` or `see_also` with an incompatible shape or invalid content will be rejected starting in e.3b for `sections` and e.8 for `see_also` with `DOCLI.INPUT_INVALID` naming the key.
- CHANGELOG `[Unreleased]` entry.

## Out of Scope

- A separate model crate; making `clap` optional
- Any model field (e.3a)
- Publishing

## Acceptance Criteria

- `cargo build --no-default-features --lib` succeeds.
- `cargo tree --no-default-features -e normal` lists none of `minijinja`, `include_dir`, `sha2`, `toml`.
- `cargo test --no-default-features --lib --test adapter_only` passes.
- Default `cargo test --no-fail-fast` has no test removed: the PR body lists the test count before and after and applies the README known-host-failure rule.
- `cargo install --path . --root <scratch>` installs `docli` and `cargo-docli`.
- `cargo package --list` still includes the template packs.
- CI contains and runs the no-default-features build and adapter-only test step on the prescribed job. Once e.6 adds the parity and index tests, `cargo test --no-default-features --lib -- --list` excludes all six named render-gated e.6/e.8/e.9a tests (including the e.6 stub self-test), and the adapter-only job runs without Node installed or on PATH.

## Required Validation

README gates, plus:

```text
SCRATCH="$(mktemp -d)"
cargo tree --no-default-features -e normal > "$SCRATCH/adapter-tree.txt"
if rg 'minijinja|include_dir|sha2|toml' "$SCRATCH/adapter-tree.txt"; then exit 1; fi
cargo test --no-default-features --lib --test adapter_only
RUSTDOCFLAGS="-D warnings" cargo doc --no-default-features --no-deps
cargo install --path . --root "$SCRATCH/install" && ls "$SCRATCH/install/bin"
```
