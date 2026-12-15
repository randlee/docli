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

- Resolve same- and other-CLI targets against the current input set; other CLI URLs are `<file>#<anchor>`. Without `--cross-links`, do not render a switcher. With two or more inputs, `--cross-links` renders a nav in every pack, in input order, with the current item as text and `aria-current="page"`; one input is `DOCLI.USAGE`.
- Resolver contract: `ResolvedLink { label: String, href: Option<String>, unresolved: Option<UnresolvedLink> }`; `UnresolvedLink { from: String, cli: Option<String>, command: Vec<String> }`, where `from` is the space-joined root-to-source command path. Unresolved targets render as text and appear in `data.unresolved_links` (e.g. `[{"from":"alpha export","cli":"beta","command":["import"]}]`), with a human-mode stderr diagnostic.
- `--strict-links` applies to one or multiple inputs: unresolved targets produce `DOCLI.INPUT_INVALID` with `error.details.unresolved_links` containing that same array and write nothing. Validate all inputs and resolve all targets before writing. External URL validation remains e.8's rule.
- Update README, `docs/templates/AUTHOR.md` for switcher context, CHANGELOG and regenerated docli fixture/site.

## Out of Scope

Links to CLIs in other runs except external href; automatic link derivation; option and argument links; cross-CLI search.

## Acceptance Criteria

- Parameterized tests exercise switcher and see-also links in all four packs; every generated internal target exists, including `-2` anchors. Test `cross_links_match_search_helpers` compares rendered anchor/href mappings to `anchor_for_path` and `unique_anchor`; inspect `rg -n 'anchor|slug' src/render templates/html --glob '!vendor/**'` for independent anchor generation (ARCH-RULE-012).
- Unknown CLI or command yields text, successful status, structured report and human stderr; single-input and multi-input `--strict-links` both fail before writing with the documented details. Without switcher flag none appears.

## Required Validation

Run the shared implementation gates in [README.md](README.md). Run `cargo test --test template_contract cross_links_match_search_helpers` and inspect the anchor search described above.

After committing the intended generated changes, run:

```text
scripts/regenerate-site-cli.sh
git diff --exit-code -- fixtures/repos/docli.json site/cli/
```
