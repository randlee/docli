---
id: e.1
title: Phase E normative baselines
status: planned
branch: feature/phase-e-e1-baselines
worktree: ../docli-worktrees/feature/phase-e-e1-baselines
target: integrate/phase-e
---

# Sprint e.1 — Phase E normative baselines

## Goal

`docs/requirements.md` and `docs/architecture.md` state the Phase E behaviour before any code lands, so e.2–e.9 implement written requirements and `req-qa` has ids to check against. Docs only.

## Closes

No issue. Writes the ids e.2–e.9 close.

## Hard Dependencies

- e.0 — `integrate/phase-e` contains this plan.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

### `docs/architecture.md`

- **ADR-006 — Model additions are backward-readable and forward-complete.** States operator decision 2 of [README.md](README.md): new fields are `#[serde(default)]`; no new field uses `skip_serializing_if`; every emitter writes every key; derivable fields are filled by the adapter. States that the embedded `#docli-data` JSON is model output and therefore gains new keys.
- **ADR-007 — The renderer is an optional, default-on cargo feature.** Without `render`, the library exposes `schema`, `clap_model`, `search` only. `cli`, `contract`, `ops`, `render`, `templates` and the `docli`, `cargo-docli`, `dump-cli-model` binaries require `render`. Amends ADR-001 (the operations boundary exists only with `render`).
- **ADR-008 — A multi-input run writes a flat site.** One directory; `<slug>.html` per CLI; `index.html` (or `--index-name`) for the index; every inter-page link is a bare relative file name. One input keeps `<html>/index.html` and writes no index. The index page is rendered by a pack's optional `index.html.j2`, falling back to the embedded `default` pack's.
- **ARCH-RULE-011** (ADR-007): `src/schema.rs`, `src/clap_model.rs`, `src/search.rs` must compile without `render`, and must not `use` anything from `cli`, `contract`, `ops`, `render`, or `templates`. Gate: `cargo build --no-default-features --lib`.
- **ARCH-RULE-012** (ADR-008): page file names and anchors for links between pages come only from `search::slug`, `anchor_for_path`, and `unique_anchor`. No template or renderer computes its own anchor. Gate: `cargo test --test template_contract index_anchors_match_search_helpers` and `cargo test --test template_contract cross_links_match_search_helpers` once their owning sprints land, plus inspection of `rg -n 'anchor|slug' src/render templates/html --glob '!vendor/**'`.

### `docs/requirements.md`

New ids, each one sentence of behaviour plus the sprint that closes it:

| Id | Behaviour | Sprint |
|----|-----------|--------|
| `REQ-DOCLI-LIB-001` | Adapter-only build with `default-features = false`, no renderer dependencies | e.2 |
| `REQ-DOCLI-INPUT-006` | ADR-006 compatibility rule (a) and (b) | e.3 |
| `REQ-DOCLI-INPUT-007` | `sections` with kinds `environment`, `exit_codes`, `error_codes`; validation | e.3 |
| `REQ-DOCLI-RUST-003` | `from_clap` fills `environment` from clap `env` | e.3 |
| `REQ-DOCLI-HTML-011` | Sections render in every bundled pack and in Markdown, and are searchable | e.4 |
| `REQ-DOCLI-CLI-013` | Repeatable `--input`; flat multi-input generation; index flags `--index-name`, `--index-title`, `--no-index` | e.6 (e.5 implements generation foundation; no closure yet) |
| `REQ-DOCLI-HTML-012` | Summary-card index page | e.6 |
| `REQ-DOCLI-CLI-014` | `--html-file` on `generate` and `show` | e.7 |
| `REQ-DOCLI-HTML-013` | Header link `up` (`--up-href`, `--up-label`, `--no-up-link`) | e.7 |
| `REQ-DOCLI-INPUT-008` | `see_also` model, input validation, local/external HTML links and Markdown behavior | e.8 |
| `REQ-DOCLI-HTML-014` | Other-CLI `see_also` resolution, `--cross-links` switcher, unresolved-link reporting and `--strict-links` | e.9 |

`REQ-DOCLI-HTML-006` gains one sentence: in a multi-input run the default header-link target is the index page (closed by e.7).

## Out of Scope

- Any code, test, fixture, or template change; `docs/templates/AUTHOR.md` belongs to the feature sprints
- Editing sprint docs e.2–e.9 (plan changes go through `plan/phase-e`)

## Acceptance Criteria

- Every id in the table has one normative definition in `docs/requirements.md` with its closing sprint; index references may repeat ids. Feature-sprint template documentation is out of scope for this baseline sprint.
- ADR-006, ADR-007, ADR-008 appear in the ADR index table and as sections; ARCH-RULE-011 and ARCH-RULE-012 appear in the rules table.
- Nothing in either file claims Phase E behaviour as already implemented.

## Required Validation

```text
rg -n 'REQ-DOCLI-(LIB-001|INPUT-00[678]|RUST-003|HTML-01[1-4]|CLI-01[34])' docs/requirements.md  # inspect each normative definition and sprint
rg -n 'ADR-00[678]|ARCH-RULE-01[12]' docs/architecture.md
git diff --check
git diff --name-only origin/integrate/phase-e...  # inspect: only docs/requirements.md and docs/architecture.md
```
