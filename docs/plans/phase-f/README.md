# Phase F — Database schema documentation and version diff (`integrate/phase-f`)

Sprint docs here are the **authority** for deliverables, acceptance and validation.
[`docs/requirements.md`](../../requirements.md) and [`docs/architecture.md`](../../architecture.md)
are product baselines. Git workflow: [`docs/plans/project-plan.md`](../project-plan.md).

- **Planning branch:** `plan/phase-f` (PR target `develop`).
- **Execution trunk** after the plan merges: `integrate/phase-f`.
- **Target release:** 0.5.0.

This planning branch does not edit `docs/requirements.md` or `docs/architecture.md`. f.1 is the first execution sprint and writes them.

## Source issues

- #118 is the epic, with the operator decisions of 2026-12-21.
- #105 contains Phase F decisions D1–D9; its file-layout decisions for databases still hold.
- #110 is **not** a Phase F dependency. New `GenerateRequest` fields (f.2) are a documented breaking change for struct-literal library users in 0.5.0 (pre-1.0 minor; no known library users).

Issue bodies are input, not authority. The operator decisions below govern any differences.

## Operator decisions (2026-12-21)

These were decided by the operator before drafting. Sprint docs must not reopen them.

1. **Scope is the database schema.** atm-core's CLI-output and hook schemas are included only if they fit the same snapshot, diff and history pattern. As of 2026-12-21 they do not: they are Rust types only, with no JSON Schema files and no version history. They are out of scope for this phase (see "What Phase F does not close").
2. **The snapshot format is tbls JSON** (#105): `schema/<database>/<engine>.tbls.json` plus `.tbls.yml`, with a hand-kept membership file. docli reads committed files only. It never connects to a database, runs migrations or parses Rust.
3. **Both renders and diffs are in scope.** Diffs are a general engine that the database schema uses first.
4. **Consumers and ownership:**
   - **sc-runtime is a scaffold.** Changes at the sc-runtime level are worthwhile when they help every generated project. pyr@run is the contact.
   - **atm-core is a mature product** with a rich history and real breaking changes. docli owns its backfill of historical snapshots.

## Decisions taken in this plan (operator may overrule at review)

- **Output layout** is a subtree next to the CLI page, the same pattern as `errors/` in 0.4.0:
  - `<html>/schema/index.html`
  - `<html>/schema/<database>/<table>.html`
  - `<html>/schema/changes/<version>.html`
- **Schema pages use the standalone error-page styling**, not the template packs. Pack integration for `errors/` and `schema/` is one later item.
- **Schema-only runs.** `docli generate` with a schema input and no `--input` writes no CLI page. stdin is suppressed only when a schema input is present and neither `--input` nor `--dotnet-project` is given. Runs without schema flags, including error-catalog-only runs, keep 0.4.0 behaviour.
- **Membership semantics follow sc-runtime as built.** `shared = [table, ...]` lists the tables that must exist in every engine snapshot of that database. docli verifies parity and labels the extra tables as engine-specific. Unknown keys are preserved, so per-table ownership can be added later without breaking anything.
- **Renames come only from a producer-owned hints file** (`--schema-renames`), never from heuristics. Without a hint, a rename shows as a removal plus an addition, and is therefore breaking.
- **The diff classification rules are a closed table** with stable rule ids (f.4a). `Unknown` is a valid classification; it is never silently mapped to `Compatible`.
- **Version bump to 0.5.0** at phase end.

## Pipeline after Phase F

1. **Producer:** a test in the consumer repo creates a real database through its own migrations and runs tbls. It commits `schema/<database>/<engine>.tbls.json` and gates drift in CI (sc-runtime as built; atm-core backfill in f.6).
2. **Render:** `docli generate --schema-dir schema [--schema-membership <file>] [--schema-history <label>=<dir> ...] [--schema-renames <file>] --html site/cli` writes the schema pages and, when history is given, the changes pages and badges.
3. **Diff:** `docli diff --kind schema --old <dir> --new <dir> [--fail-on breaking] --json` emits a typed change report. With `--fail-on breaking` it exits non-zero when any change is breaking, for use in consumer CI.

## What Phase F closes

The sprint index names the closing layer for each part of #118.

## What Phase F does not close

- atm-core CLI-output and hook JSON schemas: they need atm-core to emit JSON Schema snapshots first (a separate ask).
- OpenAPI and MCP documentation (#105, later phase).
- Diffs of CLI models and error catalogs (the engine is built to be reusable, but only `schema` is a supported `--kind` in this phase).
- Template-pack styling for `errors/` and `schema/` pages.
- Live database introspection; any tbls invocation inside docli.
- Committing the atm-core snapshots to atm-core itself. f.6 offers them; acceptance there is atm-core's decision.
- crates.io publication of 0.5.0 (a release step after phase end).

## Sprint index

| Sprint | Doc | Closes | Depends on |
|--------|-----|--------|------------|
| f.0 | [f0-integrate-branch.md](f0-integrate-branch.md) | Sync develop to integration | plan merged |
| f.1 | [f1-normative-baselines.md](f1-normative-baselines.md) | Requirements and ADRs | f.0 |
| f.2 | [f2-schema-input.md](f2-schema-input.md) | Snapshot model, loading, validation | f.1 |
| f.3 | [f3-schema-render.md](f3-schema-render.md) | Schema pages | f.2 |
| f.4a | [f4a-diff-engine.md](f4a-diff-engine.md) | Diff engine and rule table | f.2 |
| f.4b | [f4b-diff-cli.md](f4b-diff-cli.md) | Rename hints, `docli diff --kind schema` | f.4a |
| f.5 | [f5-history.md](f5-history.md) | Changes pages and badges | f.3, f.4b |
| f.6 | [f6-atm-core-backfill.md](f6-atm-core-backfill.md) | atm-core historical snapshots | f.0 (track B, no docli code dependency) |
| f.7 | [f7-consumer-proof.md](f7-consumer-proof.md) | sc-runtime and atm-core renders, UX review | f.5, f.6 |
| f.8 | [f8-phase-close.md](f8-phase-close.md) | Phase-end QA and close | f.7 |

**Tracks:**
- **Track A:** f.1 → f.2 → (f.3 ∥ f.4a → f.4b) → f.5.
- **Track B:** f.6 runs from f.0 in parallel. Its snapshots become test fixtures for f.4a and f.5 as soon as they land. If f.6 is not ready, f.4a/f.5 use synthetic fixtures and f.7 adds the real ones.

## Gates (every implementation sprint, f.2–f.7)

From the sprint worktree root:

```text
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --no-fail-fast
cargo build --no-default-features --lib
git diff --check
```

- **`--no-fail-fast`** is required (see Phase E for the .NET host-failure rule).
- **CI** must be green on all three OS jobs before a layer is accepted.
- **Site regeneration:** sprints that change docli's own CLI (f.2, f.4b) regenerate `fixtures/repos/docli.json` and `site/cli/` with `scripts/regenerate-site-cli.sh`. Commit the result, rerun, and require `git diff --exit-code -- fixtures/repos/docli.json site/cli/` to be empty.
- **.NET:** sprints that add a `#docli-data` key run the .NET host gate (Phase D README) with the pinned SDK.
- **New public types** are `#[non_exhaustive]` and get constructors.

**Documentation ownership:** f.1 alone owns requirements and architecture. Feature sprints own their README and CHANGELOG entries.

## Review

Each layer is reviewed by `doc-quality` (independent, read-only) before it is accepted onto the stack. The reviewer:
- reruns the gates;
- mutation-checks the new tests;
- checks every golden diff against the sprint's stated intent;
- for layout, runs the width sweep at 761/960/1440.

## Phase-end QA

[f.8](f8-phase-close.md) owns independent phase-end verification, release preparation and the merge to `develop`.
