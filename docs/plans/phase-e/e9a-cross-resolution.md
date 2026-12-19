---
id: e.9a
title: Cross-CLI resolution and strict links
status: complete
branch: feature/phase-e-e9a-cross-resolution
worktree: ../docli-worktrees/feature/phase-e-e9a-cross-resolution
target: integrate/phase-e
---

# Sprint e.9a — Cross-CLI resolution and strict links

## Goal and closure

Extend e.8 to other-CLI links, unresolved reporting and strict mode. Requires e.8. Closes `REQ-DOCLI-CLI-015`; #66 and `REQ-DOCLI-HTML-014` close with switcher in e.9b.

## Deliverables

All deliverables are production-ready within this layer.

- Add `GenerateRequest.strict_links: bool = false`; `cli.rs` maps it and `ops::generate` owns validation. Resolve exact case-sensitive root model names to `<file>#<anchor>` using the current input set.
- e.9a introduces the `ResolvedLink.unresolved` field. Extend e.8’s resolver contract to `ResolvedLink { href: Option<String>, unresolved: Option<UnresolvedLink> }`; retain the command-path keys and positional association; `UnresolvedLink { from: String, cli: Option<String>, command: Vec<String> }`, where `from` is the space-joined root-to-source command path. Unresolved targets render as text and appear in `data.unresolved_links` only when at least one exists; omit that key and produce no unresolved-link stderr when none exist. Single-input responses omit `pages` and `index` as in e.5; with no unresolved links the single-input response remains byte-identical. The field appears (e.g. `[{"from":"alpha export","cli":"beta","command":["import"]}]`), with a human-mode stderr diagnostic.
- `--strict-links` applies to one or multiple inputs: unresolved targets produce `DOCLI.INPUT_INVALID` with `error.details: {unresolved_links: [...]}` containing that same array (no typed `kind` or `command_path`) and write nothing. In human mode, print the same unresolved-link diagnostic as in the successful non-strict case. Validate all inputs and resolve all targets before writing. External URL validation remains e.8's rule.
- Match `SeeAlso.cli` against the exact, case-sensitive root `CliModel.name` before slugging. Duplicate root names are rejected by e.5 as `DOCLI.USAGE` before writes; e.9a adds link-resolution test coverage for that rule; a name equal to the current model targets the same page. An empty command selects that CLI's root anchor. The report `from` is a space-joined full path for display; individual names containing spaces make it ambiguous, so it is not a machine-parseable identifier.
- e.9a may extend the e.6 DOM stub for panel APIs; record every addition in its exported surface list and cover it in `dom_stub_surface_self_test`.
- Add in-crate `cross_links_match_search_helpers` comparing generated cross-CLI hrefs, anchors and filenames to the shared Rust helpers across packs and collision cases.
- Update README, CHANGELOG, fixture and site; e.8 owns the AUTHOR.md resolved-projection introduction. Extend the e.6 JS/Rust parity fixture for cross-CLI targets.

## Out of Scope

Switcher and `--cross-links` (e.9b), external CLI runs and option/argument links.

## Acceptance Criteria

- Extend e.8’s `javascript_see_also_panel` test (selecting the command by hash or click) to assert a cross-CLI `resolved_href` read from `#docli-data` renders the expected link in all four packs; extend the JS/Rust anchor parity fixture with cross-link targets.
- `tests/error_contract.rs` checks `DOCLI.INPUT_INVALID` and `details.unresolved_links` for strict mode, confirms no writes, and checks the human-mode unresolved-link diagnostic matches the non-strict diagnostic.
- Test single-input success with no unresolved links retains the e.5 envelope exactly and has no unresolved stderr; one unresolved entry adds the field and human-mode diagnostic without adding `pages` or `index`.
- Unknown CLI or command yields text, successful status, structured report and human stderr; single-input and multi-input `--strict-links` both fail before writing with the documented details.
- Test exact root name, duplicate-name rejection already owned by e.5, current model and root target; cross-CLI hrefs resolve against generated files and anchors in all packs. Run `cargo test --lib cross_links_match_search_helpers`.

## Required Validation

Run the shared gates in [README.md](README.md), plus `cargo test --lib javascript_see_also_panel` and `cargo test --lib cross_links_match_search_helpers`. If `fancytree-nav/docli-app.js` changes, rebuild `script.js` with its build script and verify the bundle tail. After committing intentional generated changes, run `scripts/regenerate-site-cli.sh` and `git diff --exit-code -- fixtures/repos/docli.json site/cli/`; the second run must be clean.
