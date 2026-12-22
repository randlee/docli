---
id: f.3
title: Schema pages
status: planned
branch: feature/phase-f-f3-schema-render
worktree: ../docli-worktrees/feature/phase-f-f3-schema-render
target: integrate/phase-f
---

# Sprint f.3 — Schema pages

## Goal and closure

Render the `schema/` subtree from a `SchemaSet`. Closes `REQ-DOCLI-SCHEMA-004`, `-005` and `-008`.

## Hard Dependencies

- f.2

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- **`src/render/schema.rs`** renders strings only. `ops` writes the files (ARCH-RULE-002 and ARCH-RULE-009).
  - **`schema/index.html`:** one section per database. Lists its tables with comments and column counts, has an engine selector, and shows membership parity (shared tables, plus engine-only tables labelled with their engines).
  - **`schema/<database>/<table>.html`:**
    - a column table: name, type, nullable, default, comment, plus PK/FK/unique markers;
    - indexes, constraints and triggers;
    - outgoing and incoming relations, linking to the related table pages;
    - collapsible DDL (`def`);
    - **engine tabs:** one tab per engine that has the table. Differences between engines (type or nullability) are highlighted in a per-table "engine differences" list. A table that is missing from an engine shows "not present in <engine>".
  - **Styling and behaviour:** the standalone reference styling shared with `errors/` (ADR-012), with search over table, column and comment, and the 0.4.0 wrap rules for long identifiers.
- **File names** come from the ADR-012 slug function, extracted here from `render/error_catalog.rs` and used by both `errors/` and `schema/`. A test pins the 0.4.0 `errors/` file names for the sc-compose catalog fixture (unchanged); tests cover table names `index`, `con` and two tables differing only in case.
- **Escaping (`REQ-DOCLI-SCHEMA-008`):** every snapshot-derived string (names, types, defaults, comments, DDL, unknown-key values) goes through the crate's existing HTML `escape` for text and attribute contexts; slugs are used for `href`s. `#docli-data` uses a new `templates::embed_json_strict` (schema and changes pages only):

  ```rust
  /// serde_json output with < > & U+2028 U+2029 written as \u003c \u003e \u0026 \u2028 \u2029.
  /// Inside JSON these characters only occur in strings, so the escape is lossless.
  pub(crate) fn embed_json_strict(value: &impl serde::Serialize) -> String;
  ```

  The existing `embed_json` (which escapes only `</`) stays as is, so CLI and error pages are byte-identical. Unit tests cover all five characters, `</script`, `<!--` and a parse-back equality; existing goldens are untouched.
- **`#docli-data` on schema pages** is the serialized `SchemaSet` (`REQ-DOCLI-SCHEMA-005`), carrying logical source names only. The CLI page's `#docli-data` is unchanged when schema inputs are present. Tests prove both.
- **Envelope:** `outputs` lists every schema file with its size and sha256 in deterministic order, and `data.schema` gives `{databases, tables, engines}` counts.
- **README:** a section with a sc-runtime example command; **CHANGELOG** `[Unreleased]` entry.

## Out of Scope

History and badges (f.5), and template-pack styling.

## Acceptance Criteria

- The sc-runtime fixture renders `schema/index.html` and `schema/widgets/widgets.html` with 3 engine tabs.
- The synthetic fixture renders relations linking both directions, indexes and triggers.
- Repeated runs are byte-identical, and renders of the same snapshots copied to two different absolute roots are byte-identical and contain neither root path.
- An adversarial fixture with `</script><script>window.__x=1</script>`, `<img onerror>`, `&`, quotes and U+2028 in a table name, column comment, DDL and an unknown key renders with no raw `</script` other than the page's own closers; headless Chrome loads every page and `window.__x` is undefined; with JS disabled the text shows literally.
- Width sweep at 761/960/1440 for both fixtures: 0 offenders (scrollWidth > clientWidth or a right edge past the viewport).
- Search and engine tabs work without network access, and the pages are readable with JS disabled (all engines shown stacked).

## Required Validation

Run the shared implementation gates in [README.md](README.md), plus the width sweep (headless Chrome, the script from #109 extended to `schema/`).
