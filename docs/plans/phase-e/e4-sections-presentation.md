---
id: e.4
title: Sections presentation and search
status: complete
branch: feature/phase-e-e4-sections-presentation
worktree: ../docli-worktrees/feature/phase-e-e4-sections-presentation
target: integrate/phase-e
---

# Sprint e.4 — Sections presentation and search

## Goal and closure

Render and search section data from e.3b. Closes #70 and `REQ-DOCLI-HTML-011`; requires e.3b.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- Update `templates/html/default/script.js`, `cli-doc/script.js`, `quarto-docs/script.js` and `fancytree-nav/docli-app.js` to read and render the section fields from `#docli-data`; rebuild `fancytree-nav/script.js` using `build-script.sh` and assert its tail matches `docli-app.js` byte-for-byte. e.4 statically checks script structure and data field reads; the runtime harness assertion that sections render lands in e.8, after the tracks join (e.4 and e.6 are on separate tracks, see README).
- All four packs render nonempty Environment, Exit codes and Error codes in that order as labelled tables after arguments/options; empty sections render nothing. Scope the existing argument-table CSS so mobile labels match each section's actual columns; preserve desktop and print layout.
- Markdown renders headings and escaped pipe tables; `src/search.rs` indexes environment names, codes and meanings. Escape all content and reject HTML/Markdown passthrough.
- `src/contract.rs` owns one exhaustive declaration (a macro generating the `ErrorCode` enum, `ErrorCode::ALL`, and metadata/mappings together) and an `EXIT_CODES: &[(i32, &str)]` table used by `exit_code()` and model generation. A new code must be declared in that source, preventing a separate hand-maintained list. Map contract codes to `schema::ErrorCodeSpec` explicitly. A shared docli model-enrichment function is called by both `dump-cli-model` and `gen-fixtures`; test both paths against the contract table, and mutation-check a new declared code appears in the model. Update README and CHANGELOG `[Unreleased]`, regenerate fixture and site.

- Revise e.3a `sections_empty_keys_emit`: keep the same checks for `minimal`, `from_clap`, embedded JSON and dump-model serialization using an explicitly empty fixture model passed through the same serializer function extracted from the dump binary; keep a separate integration test of the real dump binary. Separately assert `dump-cli-model` for docli contains the complete populated contract codes. Do not weaken empty-key checks.
- Update `docs/templates/AUTHOR.md` with the sections context and mobile table labeling contract; e.3a documents model fields and e.5 has no new pack context.


## Out of Scope

Model and adapter changes (e.3a/e.3b), free-form or rich sections and deriving codes from arbitrary consumers’ source.

## Acceptance Criteria

- Parameterized tests render all kinds in order in all four packs and Markdown; empty kinds are absent. Use static CSS-rule and DOM-structure assertions for the 375px, 1280px and print rules: verify each mobile section label matches its header, wrapping/stacking rules are present, and desktop/print table rules remain intact. No layout engine or headless browser is used; actual viewport rendering is not automated.
- The revised empty-model test still asserts all three keys are empty arrays at each emitter, and the docli dump test asserts all contract codes are populated.
- Search finds a command by environment name and error code; values are escaped. docli's page lists every contract error and exit code, and the shared declaration and both generation paths include a newly declared contract code (mutation-checked).

## Required Validation

Run the shared implementation gates in [README.md](README.md).

After committing the intended generated changes, run:

```text
scripts/regenerate-site-cli.sh
git diff --exit-code -- fixtures/repos/docli.json site/cli/
```
