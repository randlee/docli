---
id: f.2
title: Schema pages and shared page building blocks
status: planned
branch: feature/phase-f-f2-schema-render
worktree: ../docli-worktrees/feature/phase-f-f2-schema-render
target: integrate/phase-f
---

# Sprint f.2 — Schema pages and shared page building blocks

## Goal

Render the `schema/` subtree, and make `errors/` and `schema/` share one copy of each page building block.

## Hard Dependencies

- f.1

## Deliverables

- **Shared building blocks** (README table), each replacing an existing duplicate:
  - **Names:** page and directory names use `search::slug` and `search::unique_anchor`, plus a hash fallback (the 0.4.0 `error-<sha8>` form) when the slug is empty, and a reserved set (`index`, `RESERVED_NAMES`). `render/error_catalog::slug` and `filenames` are deleted. A test pins the 0.4.0 `errors/` file names for the sc-compose catalog fixture, unchanged.
  - **Escaping:** `templates::page::escape_html` is the only HTML escaper; `render/error_catalog::escape` is deleted.
  - **Embedding:** `templates::embed_json` becomes strict and fallible, used by every page:

    ```rust
    /// serde_json output with < > & U+2028 U+2029 written as < > &     (lossless inside JSON strings).
    pub(crate) fn embed_json(value: &impl serde::Serialize) -> Result<String, serde_json::Error>;
    ```

    Callers return the error as a value. CLI and error page goldens change **only** in `#docli-data`; a test parses old and new embedded data and asserts JSON equality, so the golden diff is proven to be escaping only.
  - **Styling:** `render/reference_style.rs` holds the generic reference styling plus per-subtree additions; the private `STYLE` in `render/error_catalog.rs` moves there. `errors/` output is unchanged apart from the shared stylesheet text.
- **`src/render/schema.rs`** renders strings; `ops` writes files.
  - **`schema/index.html`:** one section per database: tables with comments and column counts, engines, membership parity (shared tables, engine-only tables labelled with their engines).
  - **`schema/<database>/<table>.html`:** columns (name, type, nullable, default, comment, PK/FK/unique markers); indexes, constraints, triggers; outgoing and incoming relations linking to their pages; collapsible DDL. One tab per engine that has the table; "not present in <engine>" otherwise. With JS disabled, engines show stacked.
  - Search over table, column and comment; the 0.4.0 wrap rules for long identifiers.
- **`#docli-data` on schema pages** is the serialized `SchemaSet` (logical source names only). The CLI page's `#docli-data` is unchanged by schema inputs.
- **Envelope:** `outputs` lists every schema file with size and sha256 in deterministic order; `data.schema` gives `{databases, tables, engines}` counts.
- **Records:** `REQ-DOCLI-SCHEMA-004` (pages), `-005` (`#docli-data`, path-independent), `-008` (escaping and strict embedding on every page) closed by f.2; ADR-012 "Generated reference subtrees" naming the shared building blocks. README section with an sc-runtime example; CHANGELOG entry including the `#docli-data` escaping change.

## Acceptance Criteria

- The sc-runtime fixture renders `schema/index.html` and `schema/widgets/widgets.html` with 3 engine tabs; the synthetic fixture renders relations in both directions, indexes and triggers.
- Repeated runs are byte-identical; renders from two different absolute roots are byte-identical and contain neither root.
- An adversarial fixture (`</script><script>window.__x=1</script>`, `<img onerror>`, `&`, quotes, U+2028 in a table name, comment, DDL and unknown key) renders with no raw `</script` other than the page's own; headless Chrome loads every page and `window.__x` is undefined; with JS disabled the text shows literally.
- 0.4.0 `errors/` file names are unchanged; the only CLI and error page golden changes are `#docli-data` escapes, proven by the JSON-equality test.
- Width sweep at 761/960/1440 for both fixtures and the sc-compose `errors/` render: 0 offenders.

## Required Validation

The README gates, the .NET host gate, and the width sweep (the #109 script extended to `schema/`).
