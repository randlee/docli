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

Complete #63, `REQ-DOCLI-CLI-013`, `REQ-DOCLI-HTML-012`, and ARCH-RULE-012, including the JS/Rust parity gate. Requires e.5.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- Add `GenerateRequest { index_name: Option<String>, index_title: Option<String>, no_index: bool, .. }` and `ShowRequest { index_name: Option<String>, .. }`; defaults are `None`, `None`, `false`, and `None`, respectively. `None` resolves to `index.html`/`CLI Reference` in `ops`; the `Option`s preserve whether flags were supplied for single-input conflict checks. `ShowRequest` retains `html_dir: Option<PathBuf>` and `markdown: Option<PathBuf>`, both default `None`. `cli.rs` only maps flags; `ops::generate`/`ops::show` validate their own conflicts and names as `DOCLI.USAGE` before reading or writing.
- Add `--index-name <FILE_NAME>` (default `index.html`), `--index-title <TEXT>` (default `CLI Reference`), and `--no-index`; these are `DOCLI.USAGE` with one input. Index names must be bare filenames, not `.` or `..`, or paths. Reject collision with a page name before writing. Multi-input writes the index unless `--no-index`.
- Every pack has `index.html.j2`; the selected pack and theme render a self-contained static vertical card list in input order. Each card contains only name, version, description, top-level usage and separate top-level subcommand links; card and subcommand links are not nested anchors. A pack without the optional template falls back to embedded default. `templates validate` compiles it when present; `_skeleton` demonstrates it.
- Index context is `site: {title, index, pages: [{name,file,version,description,usage,subcommands:[{name,anchor}]}]}`; the embedded machine-readable block is `<script id="docli-site" type="application/json">` containing `{"index":"index.html","pages":[{"name":"alpha","file":"alpha.html","version":"1","description":"..."}]}` through `page::embed_json`. The block is deliberately a subset of the index template context; it contains no hashes and does not hash itself.
- `GenerateResponse.index` from e.5 contains the real index path/size/hash, and `outputs` reports it after pages. `show --html <dir> [--index-name <FILE_NAME>]` reads that file, reports computed byte counts and SHA-256 for it and all listed pages if `#docli-site` exists, otherwise reports the selected HTML file; it does not compare against stored hashes; reject invalid names and report missing index or page as `DOCLI.OUTPUT_NOT_FOUND`. For example the existing show envelope's `data.artifacts` contains `[{"kind":"index","path":"site/cli/index.html","bytes":123,"sha256":"..."},{"kind":"html","path":"site/cli/alpha.html","bytes":456,"sha256":"..."}]`.
- Update README, `docs/templates/AUTHOR.md` (`site`, `index.html.j2`), CHANGELOG and regenerated docli fixture/site.

- Template boundary (e.6 adds the index entry point; e.7/e.9b extend context):

```rust
#[derive(Default)]
pub struct RenderContext {
    pub up: Option<UpLink>,
    pub site: Option<SiteNav>,
    pub links: BTreeMap<Vec<String>, Vec<ResolvedLink>>,
}
pub struct UpLink { pub href: String, pub label: String, pub explicit: bool }
pub struct SiteNav { pub pages: Vec<SiteNavEntry> }
pub struct SiteNavEntry { pub name: String, pub file: String, pub current: bool }
pub struct IndexEntry {
    pub name: String, pub file: String, pub version: Option<String>,
    pub description: String, pub usage: String, pub subcommands: Vec<IndexSubcommand>,
}
pub struct IndexSubcommand { pub name: String, pub anchor: String }
pub struct ResolvedLink { pub href: Option<String>, pub unresolved: Option<UnresolvedLink> }
pub struct UnresolvedLink { pub from: String, pub cli: Option<String>, pub command: Vec<String> }
pub fn render_pack(pack: &Pack, model: &CliModel, theme: &ThemeMap, context: &RenderContext) -> Result<String, RenderError>;
pub fn render_index_pack(pack: &Pack, entries: &[IndexEntry], theme: &ThemeMap, title: &str, index: &str) -> Result<String, RenderError>;
```

These return strings only: `ops` owns file writes and envelopes (ARCH-RULE-002/009). e.6 introduces the context with optional/default empty fields and `render_index_pack`; e.7 populates `up`; e.8 introduces `ResolvedLink` and populates `links`; e.9a extends resolution; e.9b populates `site`. `links` maps root-to-command name paths to vectors in precisely the same order and length as that command’s `model.see_also`; an empty vector means no entries. The snippet is the final target type: introduce only fields and types owned by the current layer, and derive `Default` at e.6. `Pack` stores an optional `index.html.j2` source; loading and `templates validate` compile it when present and the embedded default is the fallback. `ops` owns link resolution and supplies resolved values; templates do not resolve or write files. Link types may be introduced at their owning layers; no stubs claim behavior prematurely.


- With `--no-index`, `show --html <dir>` reports `DOCLI.OUTPUT_NOT_FOUND` when `index.html` is absent. Per-page `show --html-file` becomes available in e.7; until then callers inspect the files directly.

- The `tests/js/dom-stub.js` stub exports its supported surface list, derived from actual pack script operations. It includes `document.getElementById` (including dynamically attached ids), `createElement`, generic `querySelectorAll` with iterable/forEach results, element `querySelector`, append/before/replaceChildren/remove, `dataset`, `hidden`, `className`, `type`, `value`, `id`, attributes, text, `classList.add/toggle(name, force)` and `addEventListener` on element/window; selectors `:scope > .children`, `:scope > .docli-caret`, `#tree .docli-cmd`, `#tree li.node`; click/input/hashchange events; and `location.hash`. Stub jQuery(fn), `jQuery.fn.fancytree`, `jQuery.ui.fancytree.getTree`, tree `getNodeByKey` / `getRootNode().visit`, and node `key`, `parent`, `isRootNode`, `show`, `hide`, `setExpanded`, `setActive`, `makeVisible`. Assigning `location.hash` queues hashchange; tests explicitly drain that queue without timers or sleeps. Unsupported APIs throw. Test `dom_stub_surface_self_test` asserts out-of-list operations throw and runs every pack app script to completion on shared fixtures. e.8/e.9a may extend the stub; every addition enters its exported surface list and self-test.
- Own the Node/vm harness decision from e.1: implement the in-repo `tests/js/dom-stub.js` stub and shared parity-case fixture, and pin Node 22 using `actions/setup-node` in the existing three-OS test matrix. Implement render-gated `javascript_anchor_parity`: run default, cli-doc, quarto-docs and fancytree `docli-app.js` unmodified with the e.6 stub; compare observable ids/hrefs against authoritative Rust helpers. Fresh contexts reset state; include nested paths, Unicode, punctuation, empty slugs and collisions. Independently assert the shipped fancytree `script.js` ends with `docli-app.js` byte-for-byte; do not execute bundled jQuery/fancytree. Missing Node fails, never skips. Add a harness assertion that the shipped scripts render each nonempty section from `#docli-data` in all four packs, including the rebuilt fancytree app. e.9a extends fixtures. Document the mirrors in AUTHOR.md.


## Out of Scope

Cross-CLI search; option tables and subcommand descriptions on the index; header up-link defaults (e.7).

## Acceptance Criteria

- With JavaScript disabled, parse the generated static index in each of the four packs and resolve each card and subcommand href to a generated file and element; verify card data is present without executing scripts. All four packs produce self-contained static cards and links usable without JavaScript; custom index name, no-index, preview, collision and one-input errors are covered. One input with no flags stays byte-identical to e.5.
- `show` reads default and custom index names and computes sizes and hashes for every listed output; a missing listed page fails. Two identical runs have identical bytes.
- All six in-crate tests `dom_stub_surface_self_test`, `javascript_anchor_parity`, `index_anchors_match_search_helpers`, `javascript_see_also_panel`, `render_projection_drops_reserved_extra` and `cross_links_match_search_helpers` are `#[cfg(feature = "render")]`; the no-default-feature adapter job runs none and needs no Node. The `--no-default-features --lib -- --list` negative check covers all six as they land.
- In-crate `#[cfg(test)]` test `index_anchors_match_search_helpers` compares all rendered page anchors and index hrefs to `anchor_for_path` and `unique_anchor`, including collisions; resolve each generated internal link to a written file and element. Compare page filenames from `ops` and links from `src/templates` to the shared slug helper; name all `search::slug` callers and assert `ops` uses that helper (ARCH-RULE-012).

## Required Validation

Run the shared implementation gates in [README.md](README.md). Run `cargo test --lib index_anchors_match_search_helpers` and `cargo test --lib javascript_anchor_parity`; both must pass on each CI OS. In the adapter-only job, with Node unavailable on PATH, run `cargo test --no-default-features --lib --test adapter_only` and capture `cargo test --no-default-features --lib -- --list`; fail if that list contains any of the six named render-gated tests. Run `cargo test --lib dom_stub_surface_self_test`; it must pass.

After committing the intended generated changes, run:

```text
scripts/regenerate-site-cli.sh
git diff --exit-code -- fixtures/repos/docli.json site/cli/
```
