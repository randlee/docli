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

Complete #66, `REQ-DOCLI-CLI-015` and `REQ-DOCLI-HTML-014` using e.8 and the flat index and ARCH-RULE-012 parity gate from e.6; e.9 extends the gate but does not own rule closure. The resolver, report and nav are one cross-link runtime path sharing the same resolved input and tests; e.8 already owns model, local rendering and .NET, so this remaining work fits one PR without deferring any pack or error behavior. Requires e.8.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- Add `GenerateRequest { cross_links: bool, strict_links: bool, .. }`, both default `false`. `cli.rs` maps flags; `ops::generate` validates conflicts and link errors before writes.
- Resolve same- and other-CLI targets against the current input set; other CLI URLs are `<file>#<anchor>`. Without `--cross-links`, do not render a switcher. With two or more inputs, `--cross-links` renders a nav in every pack, in input order, with the current item as text and `aria-current="page"`; one input is `DOCLI.USAGE`.
- `render_pack` passes page-template context `site: {"pages":[{"name":"alpha","file":"alpha.html","current":true},{"name":"beta","file":"beta.html","current":false}]}` in input order when `--cross-links` is enabled; the page-template `site.pages[]` entries contain only `name`, `file`, and `current`. This differs from the index-template `site` shape in e.6; otherwise the switcher is absent. Each of the four page templates places the switcher in its header alongside any up link, using `<nav class="docli-clis" aria-label="Other CLIs">`: current page is `<span aria-current="page">alpha</span>`, other pages are `<a href="beta.html">beta</a>` with values escaped. `--no-index` and `--no-up-link` do not suppress this nav; it does not require an index or up link.
- Add integration test `tests/phase_e_links.rs::phase_e_two_input_site_links_resolve` that generates two CLI models into a fresh scratch directory with an index, switcher, same- and cross-CLI see-also targets including a suffixed anchor, then resolves every generated internal index/switcher/see-also href to its written file and element id. Exclude external URLs and the configurable up link from file checks.
- Extend e.8’s resolver contract to `ResolvedLink { label: String, href: Option<String>, unresolved: Option<UnresolvedLink> }`; retain the command-path keys and positional association; `UnresolvedLink { from: String, cli: Option<String>, command: Vec<String> }`, where `from` is the space-joined root-to-source command path. Unresolved targets render as text and appear in `data.unresolved_links` only when at least one exists; omit that key and produce no unresolved-link stderr when none exist. Single-input responses omit `pages` and `index` as in e.5; with no unresolved links the single-input response remains byte-identical. The field appears (e.g. `[{"from":"alpha export","cli":"beta","command":["import"]}]`), with a human-mode stderr diagnostic.
- `--strict-links` applies to one or multiple inputs: unresolved targets produce `DOCLI.INPUT_INVALID` with `error.details: {unresolved_links: [...]}` containing that same array (no typed `kind` or `command_path`) and write nothing. In human mode, print the same unresolved-link diagnostic as in the successful non-strict case. Validate all inputs and resolve all targets before writing. External URL validation remains e.8's rule.
- Update README, `docs/templates/AUTHOR.md` to document both the e.6 index-template and e.9 page-template `site` shapes together and state that the name is scoped per template file, CHANGELOG and regenerated docli fixture/site.

- Match `SeeAlso.cli` against the exact, case-sensitive root `CliModel.name` before slugging. Duplicate root names are rejected by e.5 as `DOCLI.USAGE` before writes; e.9 adds link-resolution test coverage for that rule; a name equal to the current model targets the same page. An empty command selects that CLI's root anchor. The report `from` is a space-joined full path for display; individual names containing spaces make it ambiguous, so it is not a machine-parseable identifier.


## Out of Scope

Links to CLIs in other runs except external href; automatic link derivation; option and argument links; cross-CLI search.

## Acceptance Criteria

- Extend e.8’s actual client-side detail-panel test to assert a cross-CLI `resolved_href` read from `#docli-data` renders the expected link in all four packs; extend the JS/Rust anchor parity fixture with cross-link targets.
- Parameterized tests exercise switcher and see-also links in all four packs; every generated internal target exists, including `-2` anchors. In-crate `#[cfg(test)]` test `cross_links_match_search_helpers` compares rendered anchor/href mappings to `anchor_for_path` and `unique_anchor`; the test also compares output filenames generated by `ops` and links from `src/templates` to the shared slug helper (ARCH-RULE-012).
- Tests cover case-sensitive name matching, duplicate root names, same-name current CLI, root anchors, and names containing spaces in the display-only `from` field.
- Each pack keeps switcher navigation when `--cross-links --no-index` or `--cross-links --no-up-link` is used; the corresponding index or up link is absent. `phase_e_two_input_site_links_resolve` passes on the generated scratch site.
- `tests/error_contract.rs` checks `DOCLI.INPUT_INVALID` and `details.unresolved_links` for strict mode, confirms no writes, and checks the human-mode unresolved-link diagnostic matches the non-strict diagnostic.
- Test single-input success with no unresolved links retains the e.5 envelope exactly and has no unresolved stderr; one unresolved entry adds the field and human-mode diagnostic without adding `pages` or `index`.
- Unknown CLI or command yields text, successful status, structured report and human stderr; single-input and multi-input `--strict-links` both fail before writing with the documented details. Without switcher flag none appears.

## Required Validation

Run the shared implementation gates in [README.md](README.md). Run `cargo test --lib cross_links_match_search_helpers` and `cargo test --test phase_e_links phase_e_two_input_site_links_resolve`.

After committing the intended generated changes, run:

```text
scripts/regenerate-site-cli.sh
git diff --exit-code -- fixtures/repos/docli.json site/cli/
```
