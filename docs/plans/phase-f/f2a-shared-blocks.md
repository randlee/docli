---
id: f.2a
title: Shared page building blocks
status: complete
branch: feature/phase-f-f2a-shared-blocks
worktree: ../docli-worktrees/feature/phase-f-f2a-shared-blocks
target: integrate/phase-f
---

# Sprint f.2a — Shared page building blocks

## Goal

One copy of each page building block, used by the CLI page, `errors/` and (from f.2b) `schema/`. No new feature.

## Hard Dependencies

- Plan merged; `integrate/phase-f` created. Runs beside f.1 and f.5; whichever merges second rebases over the shared `search.rs` constant.

## Deliverables

- **Names:** page and directory names use `search::slug` and `search::unique_anchor`, plus a hash fallback `<prefix>-<sha8>` when the slug is empty (`error` for `errors/`, reproducing 0.4.0), and a reserved set (`index` plus `RESERVED_NAMES`, the `pub(crate) const` in `search.rs` that f.1 adds for `SafeName`; if f.2a merges first it adds the same constant and f.1 reuses it). `render/error_catalog::slug` and `filenames` are deleted. A test pins the 0.4.0 `errors/` file names for the sc-compose catalog fixture, unchanged.
- **Escaping:** `templates::page::escape_html` is the only HTML escaper; `render/error_catalog::escape` is deleted.
- **Embedding:** `templates::embed_json` becomes strict and fallible:

  ```rust
  /// serde_json output with < > & U+2028 U+2029 written as \u003c \u003e \u0026 \u2028 \u2029 (lossless inside JSON strings).
  pub(crate) fn embed_json(value: &impl serde::Serialize) -> Result<String, serde_json::Error>;
  ```

  All callers change: `#docli-data`, `#docli-search` and `docli-site` on CLI pages (`templates/mod.rs` `model_json`, `search_json`, `site_json`), and the error catalog's `#docli-data`. The minijinja context closures propagate the error as a value. The `model_json`/`search_json`/`site_json` template context values change for custom template packs; the CHANGELOG says so.
- **Styling:** `render/reference_style.rs` holds the generic reference styling plus per-subtree additions; the private `STYLE` in `render/error_catalog.rs` moves there.
- **Site regeneration:** docli's own `site/cli/` and `fixtures/repos/docli.json` are regenerated for the escaping change.
- **Records:** `REQ-DOCLI-SCHEMA-008` (the shared escaper and strict embedder, used for every embedded JSON script) closed by f.2a; f.2b's adversarial test proves it on schema pages; ADR-012 "Generated reference subtrees share one naming, escaping, embedding and styling implementation". CHANGELOG entry.

## Acceptance Criteria

- 0.4.0 `errors/` file names are unchanged, and `errors/` pages differ from 0.4.0 only in the stylesheet text and the embedded-JSON escapes.
- For every golden fixture, every embedded JSON script (`docli-data`, `docli-search`, `docli-site`, the error catalog's `docli-data`) parses to JSON equal to its 0.4.0 value; the golden diffs contain nothing else except the stylesheet text move.
- Unit tests cover the five escaped characters, `</script`, `<!--`, and a serialization failure returned as an error.
- Width sweep at 761/960/1440 over the CLI fixture and the sc-compose `errors/` render: 0 offenders.

## Required Validation

The README gates, site regeneration, the .NET host gate, and the width sweep.
