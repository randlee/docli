---
id: e.9b
title: CLI switcher navigation
status: complete
branch: feature/phase-e-e9b-cli-switcher
worktree: ../docli-worktrees/feature/phase-e-e9b-cli-switcher
target: integrate/phase-e
---

# Sprint e.9b — CLI switcher navigation

## Goal and closure

Complete #66 and `REQ-DOCLI-HTML-014` with a CLI switcher. Requires e.9a.

## Deliverables

All deliverables are production-ready within this layer.

- Add `GenerateRequest.cross_links: bool = false`; `cli.rs` maps the flag and `ops::generate` returns `DOCLI.USAGE` with one input. Without the flag no switcher appears; multi-input switcher is in input order.
- `render_pack` passes page-template context `site: {"pages":[{"name":"alpha","file":"alpha.html","current":true},{"name":"beta","file":"beta.html","current":false}]}` in input order when `--cross-links` is enabled; the page-template `site.pages[]` entries contain only `name`, `file`, and `current`. This differs from the index-template `site` shape in e.6; otherwise the switcher is absent. Each of the four page templates places the switcher in its header alongside any up link, using `<nav class="docli-clis" aria-label="Other CLIs">`: current page is `<span aria-current="page">alpha</span>`, other pages are `<a href="beta.html">beta</a>` with values escaped. `--no-index` and `--no-up-link` do not suppress this nav; it does not require an index or up link.
- Add integration test `tests/phase_e_links.rs::phase_e_two_input_site_links_resolve` that generates two CLI models into a fresh scratch directory with an index, switcher, same- and cross-CLI see-also targets including a suffixed anchor, then resolves every generated internal index/switcher/see-also href to its written file and element id. Exclude external URLs and the configurable up link from file checks.
- Update README, `docs/templates/AUTHOR.md` to document the e.6 index-template and page-template `site` shapes together and scope the name per template file, CHANGELOG, fixture and site.

## Out of Scope

Resolver and strict mode (e.9a); generic header navigation.

## Acceptance Criteria

- Each pack keeps switcher navigation when `--cross-links --no-index` or `--cross-links --no-up-link` is used; the corresponding index or up link is absent. `phase_e_two_input_site_links_resolve` passes on the generated scratch site.
- In all four packs test `--cross-links` with two inputs, no flag, one input, `--no-index` and `--no-up-link`. The current CLI is text with `aria-current="page"`; other links resolve to generated pages.

## Required Validation

Run the shared gates in [README.md](README.md). After committing intentional generated changes, run `scripts/regenerate-site-cli.sh` and `git diff --exit-code -- fixtures/repos/docli.json site/cli/`; the second run must be clean.
Run `cargo test --test phase_e_links phase_e_two_input_site_links_resolve`.
