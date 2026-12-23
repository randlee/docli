---
id: f.2b
title: Schema pages
status: planned
branch: feature/phase-f-f2b-schema-pages
worktree: ../docli-worktrees/feature/phase-f-f2b-schema-pages
target: integrate/phase-f
---

# Sprint f.2b — Schema pages

## Goal

Render the `schema/` subtree with the f.2a building blocks (table pages use the `t` hash prefix).

## Hard Dependencies

- f.1 (which includes f.2a)

## Deliverables

- **`src/render/schema.rs`** renders strings; `ops` writes files.
  - **`schema/index.html`:** one section per database: tables with comments and column counts, engines, membership parity (shared tables, engine-only tables labelled with their engines).
  - **`schema/<database>/<table>.html`:** columns (name, type, nullable, default, comment, PK/FK/unique markers); indexes, constraints, triggers; outgoing and incoming relations linking to their pages; collapsible DDL. One tab per engine that has the table; "not present in <engine>" otherwise. With JS disabled, engines show stacked.
  - Search over table, column and comment; the 0.4.0 wrap rules for long identifiers.
- **`#docli-data` on schema pages** is the serialized `SchemaSet` (logical source names only). The CLI page's `#docli-data` is unchanged by schema inputs.
- **Envelope:** `outputs` lists every schema file with size and sha256 in deterministic order; `data.schema` gives `{databases, tables, engines}` counts.
- **Page and directory names:** one rule for files, links and `#docli-data` `href`s. Database directories are the slug of the database `SafeName`; two databases with the same slug are `DOCLI.INPUT_INVALID` (e.g. `a_b` and `a-b`). Table files use `slug` + `unique_anchor` (`-2` suffixes, e.g. `Users` and `users`) with the `t` hash fallback. Engines are tabs, not directories.
- **Records:** `REQ-DOCLI-SCHEMA-004` (pages) and `-005` (`#docli-data`, path-independent) closed by f.2b. README section with an sc-runtime example; CHANGELOG entry.

## Acceptance Criteria

- The sc-runtime fixture renders `schema/index.html` and `schema/widgets/widgets.html` with 3 engine tabs; the synthetic fixture renders relations in both directions, indexes and triggers.
- Repeated runs are byte-identical; renders from two different absolute roots are byte-identical and contain neither root.
- `REQ-DOCLI-SCHEMA-008` on schema pages: an adversarial fixture (`</script><script>window.__x=1</script>`, `<img onerror>`, `&`, quotes, U+2028 in a table name, comment, DDL and unknown key) renders with no raw `</script` other than the page's own; headless Chrome loads every page and `window.__x` is undefined; with JS disabled the text shows literally.
- Width sweep at 761/960/1440 for both fixtures: 0 offenders.

## Required Validation

The README gates and the width sweep (the #109 script extended to `schema/`).
