---
id: e.4
title: Multi-input generate and summary-card index page
status: planned
branch: feature/phase-e-e4-multi-cli
worktree: ../docli-worktrees/feature/phase-e-e4-multi-cli
target: integrate/phase-e
---

# Sprint e.4 — Multi-input generate and summary-card index page

## Goal

One `docli generate` run renders several CLIs into one directory and writes an index page of summary cards that leads to each. A single-input run is unchanged.

## Closes

#63, `REQ-DOCLI-CLI-013`, `REQ-DOCLI-HTML-012`, ARCH-RULE-012.

## Hard Dependencies

- e.3 — stack order for shared template-pack edits.

## Deliverables

### Flags (`src/cli.rs`, `Command::Generate`)

| Flag | Type | Default | Meaning |
|------|------|---------|---------|
| `--input <FILE>` | repeatable, `Vec<String>` | `-` (one stdin input) | One model per occurrence; `-` at most once |
| `--index-name <FILE_NAME>` | bare file name | `index.html` | Index file inside `--html` |
| `--index-title <TEXT>` | string | `CLI Reference` | Index `<title>`/`<h1>` |
| `--no-index` | flag | off | Two or more inputs: write pages, no index |

- With one input, `--index-name`, `--index-title`, `--no-index` are `DOCLI.USAGE`.
- `--dotnet-project` stays single-model and exclusive with `--input`. Two stdin inputs, an index name containing a path separator, `.` or `..`, and multi-input `--markdown` are `DOCLI.USAGE` before any output is written.

### Layout (ADR-008)

- One input: `<html>/index.html`, as today.
- Two or more: `<html>/<slug>.html` per model (`search::slug(CliModel.name)`) and `<html>/<index-name>`.
- `DOCLI.USAGE`, nothing written, naming both inputs: two models with the same slug; a page filename equal to the index filename; an empty slug. Name both inputs for duplicate slugs; for the other cases identify the offending input and filename.
- `--preview` writes the same layout under the preview directory.

### Index page (operator decision 4)

- Vertical stack of cards, in `--input` order. Each card shows only: name, version (when present), description (empty → no text), top-level usage.
- The whole card is a link to `<slug>.html`. Below the usage, a row of discrete links, one per visible top-level subcommand, each to `<slug>.html#<anchor>`, with anchors from `anchor_for_path` + `unique_anchor` (ARCH-RULE-012). The discrete links are separate `<a>` elements, not nested inside the card link (nested anchors are invalid HTML); the card link is a stretched link or equivalent.
- Self-contained (`REQ-DOCLI-HTML-001`) and usable without JavaScript.
- Embedded `<script id="docli-site" type="application/json">` with `{"index", "pages": [{"name","file","version","description"}]}` via `page::embed_json`.
- Styled by the selected pack via an optional `index.html.j2` with context `theme`, `style`, `generator`, `site` (`site.title`, `site.index`, `site.pages[]` with `name`, `file`, `version`, `description`, `usage`, `subcommands[] {name, anchor}`). Packs without it fall back to the `default` pack's `index.html.j2`. All four bundled packs provide one. `docli templates validate` compiles `index.html.j2` when present. `_skeleton` shows the pattern.

### Envelope and `show`

- `GenerateResponse`: additive `pages: [{name, path, bytes, sha256}]` and `index: Option<{path, bytes, sha256}>`; existing single-input fields unchanged in value for one input. Envelope shape changes follow ARCH-RULE-007.
- `docli show --html <dir> [--index-name <FILE_NAME>]` reads the selected bare index name (default `index.html`). If it carries `#docli-site`, report the index and each listed page; otherwise report the selected HTML file as today. Reject invalid index names as `DOCLI.USAGE`; a missing index or listed page is `DOCLI.OUTPUT_NOT_FOUND`.

## Out of Scope

- Search across CLIs on the index
- Header-link target changes (e.5) and cross-links (e.6)
- Option tables or subcommand descriptions on the index (operator decision 4)

## Acceptance Criteria

- One input and no new flags: every output file is byte-identical to the e.3 tip (test).
- Two inputs: three files; each card has name, version, description, usage, one card link, and one link per top-level subcommand; a test resolves every `href` on the index against the written files and their element ids.
- Index renders in all four packs; `templates validate` fails on a broken `index.html.j2`.
- Each collision, invalid index name, repeated stdin, index flag with one input, and multi-input Markdown case is `DOCLI.USAGE` and writes nothing (`tests/error_contract.rs`).
- A custom index name and `--no-index` produce the specified file sets; `show --index-name` reads the custom name and reports missing listed pages as `DOCLI.OUTPUT_NOT_FOUND`. Two identical runs produce identical bytes.
- `show` reports index and pages with matching hashes.
- The index page works with JavaScript disabled (test checks the links are in the static HTML, not built by script).
- README "Usage", `docs/templates/AUTHOR.md` (`site`, `index.html.j2`), regenerated `site/cli/`.

## Required Validation

README gates, including the post-commit regeneration stability check.
