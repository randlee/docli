---
id: e.8
title: See-also model and local links
status: planned
branch: feature/phase-e-e8-see-also
worktree: ../docli-worktrees/feature/phase-e-e8-see-also
target: integrate/phase-e
---

# Sprint e.8 — See-also model and local links

## Goal and closure

Add the `see_also` model and local/external rendering foundation for #66. Requires e.7. `REQ-DOCLI-INPUT-006` and `REQ-DOCLI-INPUT-008` close here; cross-CLI resolution and reporting land in e.9a and #66 closes in e.9b.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

```rust
pub struct CliModel { /* existing fields */ #[serde(default)] pub see_also: Vec<SeeAlso> }
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct SeeAlso {
    #[serde(default)] pub cli: Option<String>,
    #[serde(default)] pub command: Vec<String>,
    #[serde(default)] pub href: Option<String>,
    #[serde(default)] pub label: Option<String>,
    #[serde(flatten, default)] pub extra: serde_json::Map<String, serde_json::Value>,
}
```

- Preserve unknown `SeeAlso` item keys in Rust `extra` and .NET `JsonExtensionData`; round-trip both. No new field skips serialization; `from_clap`, .NET serializer, `docli-dotnet model` and `project` write empty arrays when unknown. Extend `tests/phase_e_compat.rs::pre_phase_e_model_loads_and_renders_unchanged` and `tests/phase_e_compat.rs::phase_e_fields_default_and_serialize` and the embedded HTML golden; Markdown golden is unchanged for empty links.
- Reject any user-supplied `resolved_href` key; also reject `href` together with `cli` or a nonempty command, an entry with neither href nor cli nor nonempty command, and non-http(s) hrefs as `DOCLI.INPUT_INVALID`. A cli alone selects its root; absent and empty command are equivalent.
- All four packs render a detail-panel See also list after sections, resolving same-CLI commands to anchors and external URLs to URLs. Other-CLI and unresolved targets render escaped plain text in this intermediate layer. Markdown renders internal references as text and external URLs as links. Labels default to full path or URL. Use the shared anchor helpers.
- Update README model reference, `docs/templates/AUTHOR.md`, CHANGELOG, and regenerated docli fixture/site; .NET model round-trips the field.

- `ops` owns the e.8 resolver for same-CLI and external links. The pack uses a typed serialize-only `#docli-data` projection preserving existing key order and original fields, adding `resolved_href: string | null` only to each nonempty see-also entry; the detail panel reads that tag alone. Never add projection keys to adapter-emitted model JSON. Reject input `see_also` items with reserved `resolved_href` as `DOCLI.INPUT_INVALID`. The projection makes no further contract-golden change when `see_also` is empty; adding the model field still adds the operator-approved empty `see_also` keys. Test that the golden differs from the prior sprint only by those intended keys. It fills `RenderContext.links` by command path, preserving one positional `ResolvedLink { label, href }` for each `see_also` entry; unresolved/other-CLI entries have `href: None`. e.9a extends this resolver and adds `UnresolvedLink`.
- Extend `CliModel::validate()` and the e.3b `ops` mapping; `from_clap` and builders remain infallible and do not call it. Add `tests/error_contract.rs` assertions for malformed links and their command path/kind, before writes. Add a pre-Phase-E conflicting-shape `see_also` fixture and an extension of `tests/phase_e_compat.rs::pre_phase_e_reserved_key_conflict_is_invalid` asserting `DOCLI.INPUT_INVALID` names `see_also` and writes nothing; include root and nested-subcommand conflicting shapes and verify their command paths; do not coerce them. Extend the e.3b recursive shape walk and `invalid_link` validation kind. `see_also` is an array of objects; `cli`, `href`, `label` are nullable strings, `command` is an array of strings; unknown keys except reserved `resolved_href` are retained. Add named test `see_also_semantic_invalid_names_key` for shape-valid invalid content.

## Out of Scope

Cross-CLI link resolution, strict mode and unresolved reporting (e.9a); switcher (e.9b).

## Acceptance Criteria

- A deterministic test using the e.1 Node/vm in-repo DOM stub runs each unmodified shipped pack script and renders the actual client-side detail panel from `#docli-data` and asserts its local and external hrefs and unresolved plain text; test the projection preserves original data and is escaped.
- Same-CLI links whose `cli` exactly matches the current root name resolve locally, including root targets; e.9a adds cross-CLI name lookup.
- In each pack, local links resolve to actual command anchors (including collisions), external links work and unknown and other-CLI targets remain plain text; escaped values cannot inject markup. Markdown has the stated link behavior.
- Fixtures cover absent reserved keys (loads), wrong shape, and correct shape with invalid content (both fail with the reserved key identified), including nested commands. Invalid combinations fail before writing; old models load subject to the operator-approved wrong-shape or invalid-content exception, and all emitters write empty arrays. Named .NET test `SeeAlsoRoundTrips` checks round-trip and both tool emitters, with the host gate.

## Required Validation

Run the shared implementation gates in [README.md](README.md). Run the .NET host gate in the README; the layer remains open if unavailable. Run `cargo test --test phase_e_compat pre_phase_e_model_loads_and_renders_unchanged`, `cargo test --test phase_e_compat phase_e_fields_default_and_serialize`, and `cargo test --test phase_e_compat pre_phase_e_reserved_key_conflict_is_invalid`.

After committing the intended generated changes, run:

```text
scripts/regenerate-site-cli.sh
git diff --exit-code -- fixtures/repos/docli.json site/cli/
```
