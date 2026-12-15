---
id: e.9
title: Cross-CLI links and unresolved reporting
status: planned
branch: feature/phase-e-e9-cross-links
worktree: ../docli-worktrees/feature/phase-e-e9-cross-links
target: integrate/phase-e
---

# Sprint e.9 — Cross-CLI links and unresolved reporting

## Goal and closure

Complete #66 and `REQ-DOCLI-HTML-014` using e.8 and the flat index from e.6. Requires e.8.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- Resolve same- and other-CLI targets against the current input set; other CLI URLs are `<file>#<anchor>`. Without `--cross-links`, do not render a switcher. With two or more inputs, `--cross-links` renders a nav in every pack, in input order, with the current item as text and `aria-current="page"`; one input is `DOCLI.USAGE`.
- `render_pack` passes page-template context `site: {"pages":[{"name":"alpha","file":"alpha.html","current":true},{"name":"beta","file":"beta.html","current":false}]}` in input order when `--cross-links` is enabled; the page-template `site.pages[]` entries contain only `name`, `file`, and `current`. This differs from the index-template `site` shape in e.6; otherwise the switcher is absent. Each of the four page templates places the switcher in its header alongside any up link, using `<nav class="docli-clis" aria-label="Other CLIs">`: current page is `<span aria-current="page">alpha</span>`, other pages are `<a href="beta.html">beta</a>` with values escaped. `--no-index` and `--no-up-link` do not suppress this nav; it does not require an index or up link.
- Add integration test `tests/phase_e_links.rs::phase_e_two_input_site_links_resolve` that generates two CLI models into a fresh scratch directory with an index, switcher, same- and cross-CLI see-also targets including a suffixed anchor, then resolves every generated internal index/switcher/see-also href to its written file and element id. Exclude external URLs and the configurable up link from file checks.
- Resolver contract: `ResolvedLink { label: String, href: Option<String>, unresolved: Option<UnresolvedLink> }`; `UnresolvedLink { from: String, cli: Option<String>, command: Vec<String> }`, where `from` is the space-joined root-to-source command path. Unresolved targets render as text and appear in `data.unresolved_links` (e.g. `[{"from":"alpha export","cli":"beta","command":["import"]}]`), with a human-mode stderr diagnostic.
- `--strict-links` applies to one or multiple inputs: unresolved targets produce `DOCLI.INPUT_INVALID` with `error.details.unresolved_links` containing that same array and write nothing. Validate all inputs and resolve all targets before writing. External URL validation remains e.8's rule.
- Update README, `docs/templates/AUTHOR.md` to document both the e.6 index-template and e.9 page-template `site` shapes together, CHANGELOG and regenerated docli fixture/site.

## Out of Scope

Links to CLIs in other runs except external href; automatic link derivation; option and argument links; cross-CLI search.

## Acceptance Criteria

- Parameterized tests exercise switcher and see-also links in all four packs; every generated internal target exists, including `-2` anchors. Test `cross_links_match_search_helpers` compares rendered anchor/href mappings to `anchor_for_path` and `unique_anchor`; inspect `rg -n 'anchor|slug' src/render templates/html --glob '!vendor/**'` for independent anchor generation (ARCH-RULE-012).
- Each pack keeps switcher navigation when `--cross-links --no-index` or `--cross-links --no-up-link` is used; the corresponding index or up link is absent. `phase_e_two_input_site_links_resolve` passes on the generated scratch site.
- Unknown CLI or command yields text, successful status, structured report and human stderr; single-input and multi-input `--strict-links` both fail before writing with the documented details. Without switcher flag none appears.

## Required Validation

Run the shared implementation gates in [README.md](README.md). Run `cargo test --test template_contract cross_links_match_search_helpers` and `cargo test --test phase_e_links phase_e_two_input_site_links_resolve`; inspect the anchor search described above.

After committing the intended generated changes, run:

```text
scripts/regenerate-site-cli.sh
git diff --exit-code -- fixtures/repos/docli.json site/cli/
```
