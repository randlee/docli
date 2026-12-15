---
id: e.6
title: Multi-CLI index and show
status: planned
branch: feature/phase-e-e6-multi-index
worktree: ../docli-worktrees/feature/phase-e-e6-multi-index
target: integrate/phase-e
---

# Sprint e.6 — Multi-CLI index and show

## Goal and closure

Complete #63, `REQ-DOCLI-CLI-013`, `REQ-DOCLI-HTML-012`, and ARCH-RULE-012. Requires e.5.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- Add `--index-name <FILE_NAME>` (default `index.html`), `--index-title <TEXT>` (default `CLI Reference`), and `--no-index`; these are `DOCLI.USAGE` with one input. Index names must be bare filenames, not `.` or `..`, or paths. Reject collision with a page name before writing. Multi-input writes the index unless `--no-index`.
- Every pack has `index.html.j2`; the selected pack and theme render a self-contained static vertical card list in input order. Each card contains only name, version, description, top-level usage and separate top-level subcommand links; card and subcommand links are not nested anchors. A pack without the optional template falls back to embedded default. `templates validate` compiles it when present; `_skeleton` demonstrates it.
- Index context is `site: {title, index, pages: [{name,file,version,description,usage,subcommands:[{name,anchor}]}]}`; the embedded machine-readable block is `<script id="docli-site" type="application/json">` containing `{"index":"index.html","pages":[{"name":"alpha","file":"alpha.html","version":"1","description":"..."}]}` through `page::embed_json`. The block is deliberately a subset of the index template context; it contains no hashes and does not hash itself.
- `GenerateResponse.index` from e.5 contains the real index path/size/hash, and `outputs` reports it after pages. `show --html <dir> [--index-name <FILE_NAME>]` reads that file, reports computed byte counts and SHA-256 for it and all listed pages if `#docli-site` exists, otherwise reports the selected HTML file; it does not compare against stored hashes; reject invalid names and report missing index or page as `DOCLI.OUTPUT_NOT_FOUND`. For example the existing show envelope's `data.outputs` contains `[{"kind":"index","path":"site/cli/index.html","bytes":123,"sha256":"..."},{"kind":"html","path":"site/cli/alpha.html","bytes":456,"sha256":"..."}]`.
- Update README, `docs/templates/AUTHOR.md` (`site`, `index.html.j2`), CHANGELOG and regenerated docli fixture/site.

- Template boundary (e.6 adds the index entry point; e.7/e.9 extend context):

```rust
pub struct RenderContext { pub up: Option<UpLink>, pub site: Option<SiteNav>, pub links: Vec<ResolvedLink> }
pub fn render_pack(pack: &Pack, model: &CliModel, theme: &ThemeMap, context: &RenderContext) -> Result<String, RenderError>;
pub fn render_index_pack(pack: &Pack, entries: &[IndexEntry], theme: &ThemeMap, title: &str, index: &str) -> Result<String, RenderError>;
```

These return strings only: `ops` owns file writes and envelopes (ARCH-RULE-002/009). e.6 introduces the context with optional/default empty fields and `render_index_pack`; e.7 populates `up`, e.9 populates `site` and pre-resolved `links`. `Pack` stores an optional `index.html.j2` source; loading and `templates validate` compile it when present and the embedded default is the fallback. `ops` owns link resolution and supplies resolved values; templates do not resolve or write files. Link types may be introduced at their owning layers; no stubs claim behavior prematurely.


- With `--no-index`, `show --html <dir>` reports `DOCLI.OUTPUT_NOT_FOUND` when `index.html` is absent. Per-page `show --html-file` becomes available in e.7; until then callers inspect the files directly.

## Out of Scope

Cross-CLI search; option tables and subcommand descriptions on the index; header up-link defaults (e.7).

## Acceptance Criteria

- All four packs produce self-contained static cards and links usable without JavaScript; custom index name, no-index, preview, collision and one-input errors are covered. One input with no flags stays byte-identical to e.5.
- `show` reads default and custom index names and computes sizes and hashes for every listed output; a missing listed page fails. Two identical runs have identical bytes.
- In-crate `#[cfg(test)]` test `index_anchors_match_search_helpers` compares all rendered page anchors and index hrefs to `anchor_for_path` and `unique_anchor`, including collisions; resolve each generated internal link to a written file and element. Compare page filenames from `ops` and links from `src/templates` to the shared slug helper (ARCH-RULE-012).

## Required Validation

Run the shared implementation gates in [README.md](README.md). Run `cargo test --lib index_anchors_match_search_helpers`.

After committing the intended generated changes, run:

```text
scripts/regenerate-site-cli.sh
git diff --exit-code -- fixtures/repos/docli.json site/cli/
```
