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

`docs/requirements.md` and `docs/architecture.md` state the Phase E behaviour before any code lands, so e.2–e.9b implement written requirements and `req-qa` has ids to check against. Docs only.

## Closes

No issue. Writes the ids e.2–e.9b close.

## Hard Dependencies

- e.0 — `integrate/phase-e` contains this plan.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

### `docs/architecture.md`

- **ADR-006 — Model additions are backward-readable and forward-complete.** States operator decision 2 of [README.md](README.md): new fields are `#[serde(default)]`; no new field uses `skip_serializing_if`; every emitter writes every key; derivable fields are filled by the adapter. States that the embedded `#docli-data` contains model output and therefore gains new keys, except the serialize-only resolved-link projection defined by ADR-002/009 is rendering data rather than model output. Record the operator-approved narrowing: pre-Phase-E models that already used `sections` or `see_also` with an incompatible shape or invalid content fail with `DOCLI.INPUT_INVALID` naming the key; old models without either reserved key remain valid. Semantic validators apply only to the new `sections`, `see_also`, and their items, never to pre-existing fields. No tolerant deserializer.
- **ADR-007 — The renderer is an optional, default-on cargo feature.** Without `render`, the library exposes `schema`, `clap_model`, `search` only. `cli`, `contract`, `ops`, `render`, `templates` and the `docli`, `cargo-docli`, `dump-cli-model` binaries require `render`. Amends ADR-001 (the operations boundary exists only with `render`).
- **ADR-008 — A multi-input run writes a flat site.** One directory; `<slug>.html` per CLI; `index.html` (or `--index-name`) for the index unless `--no-index` is set; every inter-page link is a bare relative file name. One input keeps `<html>/index.html` and writes no index. The index page is rendered by a pack's optional `index.html.j2`, falling back to the embedded `default` pack's.
- **ADR-002 and ARCH-RULE-006 amendment:** a CLI page embeds `#docli-data` and `#docli-search`; `#docli-data` is the full CliModel plus a per-entry `resolved_href` projection for nonempty `see_also` (the projection does not change the contract golden when it is empty, aside from the separately intended new empty model keys); an index page instead embeds only `#docli-site` with `{index, pages:[{name,file,version,description}]}` and does not require the two CLI tags. Index links and content are static and work without JS.
- **ADR-005 amendment:** the Rust and .NET types for sections and see-also items preserve unknown keys via flattened maps / `JsonExtensionData`; add round-trip tests for each nested type.
- **ADR-004 amendment:** `index.html.j2` is optional pack input; bundled packs provide it, `templates validate` compiles it when present, and its absence uses the embedded default. Update the pack file-set and layer table. Record `GenerateRequest.inputs`, `render_pack` context and `render_index_pack` as intentional 0.3 public API changes, with `ops` still owning writes/envelopes.
- **ADR-003 and requirements section 9 amendment:** document all `DOCLI.INPUT_INVALID` details variants from CLI-015 and conditional `data.unresolved_links`, including their human diagnostics; verify each against the creating-ai-clis error and envelope rules rather than weakening existing constructors or assertions.


- **ADR-009 — cross-link resolution:** resolution matches exact root model names and shared anchors, strict mode rejects unresolved targets before writes, and external see-also URLs use http(s); up links use the e.7 allowed-reference policy. Document resolver ownership in `ops` and its render-context handoff. The renderer embeds resolved see-also data into `#docli-data` as a rendering projection, not a model emitter change; the client-side detail panel reads only that tag as required by ADR-002. Use a typed serialize-only projection in render-gated `src/templates`, built by `render_pack`, preserving existing JSON field order: `resolved_href` follows typed item fields and precedes flattened, sorted `extra`. The projection drops any `extra["resolved_href"]` to prevent duplicate keys even for library callers bypassing ops validation. With `html::render` and default `RenderContext`, all resolved hrefs are null; this intentionally differs from the ops-resolved path. Reject an input item carrying reserved `resolved_href` as `DOCLI.INPUT_INVALID`, rather than overwriting it.
- **ARCH-RULE-009 amendment:** `render_pack` accepts explicit render context and `render_index_pack` renders the index; both return strings only. `ops` owns link resolution, output writes and envelopes, preserving ARCH-RULE-002.
- **ARCH-RULE-011** (ADR-007): `src/schema.rs`, `src/clap_model.rs`, `src/search.rs` must compile without `render`, and must not `use` anything from `cli`, `contract`, `ops`, `render`, or `templates`. Gate: `cargo build --no-default-features --lib`.
- **ARCH-RULE-012** (ADR-008): Rust and `.j2` derive page filenames and anchors only through crate-private `search::slug`, `anchor_for_path`, and `unique_anchor`; templates do not independently compute them. JavaScript mirrors exist in `templates/html/default/script.js`, `cli-doc/script.js`, `quarto-docs/script.js`, `fancytree-nav/docli-app.js` and generated `fancytree-nav/script.js`. e.6 owns and closes a JS-versus-Rust parity gate against shared fixtures, including collisions, Unicode, punctuation and nested paths; e.9a extends the same gate for cross-link targets. The fancytree bundle is rebuilt from `docli-app.js` using its build script. CI installs Node and runs the deterministic parity test on all supported OS jobs; it observes actual unmodified application scripts with controlled fixture input and checks the fancytree bundle tail, with no timing or sleep assumptions.


### JavaScript test harness decision (owned by e.6, reused by e.8 and e.9a)

Use Node 22 pinned by `actions/setup-node` in the existing three-OS test matrix. Node is a test prerequisite; a missing executable fails the test with a clear message and never skips. Node's built-in `vm` runs the default, cli-doc and quarto-docs shipped scripts and fancytree-nav `docli-app.js` unmodified with the e.6 in-repo `tests/js/dom-stub.js` DOM/window stub; no npm, jsdom, lockfile or network fetch. Feed `#docli-data`, collect observable generated anchor ids and hrefs, and compare against Rust search helpers, which are authoritative, including Unicode. A fresh VM context per case resets `uniqueAnchor`; fancytree's app gets stubbed jQuery/fancytree. A separate byte test asserts shipped `fancytree-nav/script.js` ends with `docli-app.js` exactly; do not execute bundled jQuery/fancytree. Do not add hooks into the IIFEs. The stub models a browser; it does not prove browser behavior. It supports `getElementById`, `createElement`, node append/before/replaceChildren, attributes, classList and text, `:scope > .children`, `:scope > .docli-caret`, `#tree .docli-cmd`, `#tree li.node`, click/input/hashchange listeners and dispatch, `location.hash`, and the fancytree methods used by the app. Unsupported DOM, selector, event or location operations throw rather than silently succeeding. Use controlled inputs, never sleeps. Layout has no engine: 375px/1280px/print checks inspect CSS rules and DOM structure, not actual computed viewport rendering; real viewport rendering is not automated.

### `docs/requirements.md`

New ids, each one sentence of behaviour plus the sprint that closes it:

| Id | Behaviour | Sprint |
|----|-----------|--------|
| `REQ-DOCLI-LIB-001` | Adapter-only build with `default-features = false`, no renderer dependencies | e.2 |
| `REQ-DOCLI-INPUT-006` | ADR-006 compatibility rule (a) and (b), including the operator-approved incompatible `sections`/`see_also` shape or invalid-content exception | e.8 (sections in e.3a/e.3b; see-also in e.8) |
| `REQ-DOCLI-INPUT-007` | `sections` with kinds `environment`, `exit_codes`, `error_codes`; validation | e.3b |
| `REQ-DOCLI-RUST-003` | `from_clap` fills `environment` from clap `env` | e.3a |
| `REQ-DOCLI-HTML-011` | Sections render in every bundled pack and in Markdown, and are searchable | e.4 |
| `REQ-DOCLI-CLI-013` | Repeatable `--input`; flat multi-input generation; index flags `--index-name`, `--index-title`, `--no-index` | e.6 (e.5 implements generation foundation; no closure yet) |
| `REQ-DOCLI-HTML-012` | Summary-card index page | e.6 |
| `REQ-DOCLI-CLI-014` | `--html-file` on `generate` and `show` | e.7 |
| `REQ-DOCLI-HTML-013` | Header link `up` (`--up-href`, `--up-label`, `--no-up-link`) | e.7 |
| `REQ-DOCLI-INPUT-008` | `see_also` model, input validation, local/external HTML links and Markdown behavior | e.8 |
| `REQ-DOCLI-CLI-015` | `DOCLI.INPUT_INVALID` details: existing parse/read failures retain their `{cause}` or `{}` shapes and human cause output; semantic/shape issues use `{command_path, kind, message}` with kinds `empty_field`, `duplicate_name`, `duplicate_code`, `invalid_link`, `invalid_shape`; strict unresolved links use `{unresolved_links}` | e.9a (model details in e.3b and link validation in e.8) |
| `REQ-DOCLI-HTML-014` | Other-CLI `see_also` resolution, `--cross-links` switcher, unresolved-link reporting and `--strict-links` | e.9b |

`REQ-DOCLI-HTML-006` gains one sentence: in a multi-input run the default header-link target is the index page (closed by e.7).

## Out of Scope

- Any code, test, fixture, or template change; `docs/templates/AUTHOR.md` belongs to the feature sprints
- Editing sprint docs e.2–e.9b (plan changes go through `plan/phase-e`)

## Acceptance Criteria

- Every id in the table has one normative definition in `docs/requirements.md` with its closing sprint; index references may repeat ids. Feature-sprint template documentation is out of scope for this baseline sprint.
- Edit the existing ADR-002 body and ADR-004 consequence in place to reflect the projection and index amendments; appending alone is insufficient. ADR-006, ADR-007, ADR-008, ADR-009 appear in the ADR index table and as sections; ARCH-RULE-011 and ARCH-RULE-012 appear in the rules table.
- Nothing in either file claims Phase E behaviour as already implemented.

## Required Validation

```text
rg -n 'REQ-DOCLI-(LIB-001|INPUT-00[678]|RUST-003|HTML-01[1-4]|CLI-01[345])' docs/requirements.md  # inspect each normative definition and sprint
rg -n 'ADR-00[6789]|ARCH-RULE-01[12]' docs/architecture.md
git diff --check
git diff --name-only origin/integrate/phase-e...  # inspect: only docs/requirements.md and docs/architecture.md
```
