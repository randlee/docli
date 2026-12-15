---
id: e.4
title: Sections presentation and search
status: planned
branch: feature/phase-e-e4-sections-presentation
worktree: ../docli-worktrees/feature/phase-e-e4-sections-presentation
target: integrate/phase-e
---

# Sprint e.4 — Sections presentation and search

## Goal and closure

Render and search section data from e.3. Closes #70 and `REQ-DOCLI-HTML-011`; requires e.3.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- All four packs render nonempty Environment, Exit codes and Error codes in that order as labelled tables after arguments/options; empty sections render nothing. Scope the existing argument-table CSS so mobile labels match each section's actual columns; preserve desktop and print layout.
- Markdown renders headings and escaped pipe tables; `src/search.rs` indexes environment names, codes and meanings. Escape all content and reject HTML/Markdown passthrough.
- `src/contract.rs` owns one exhaustive declaration (a macro generating the `ErrorCode` enum, `ErrorCode::ALL`, and metadata/mappings together) and an `EXIT_CODES: &[(i32, &str)]` table used by `exit_code()` and model generation. A new code must be declared in that source, preventing a separate hand-maintained list. Map contract codes to `schema::ErrorCodeSpec` explicitly. A shared docli model-enrichment function is called by both `dump-cli-model` and `gen-fixtures`; test both paths against the contract table, and mutation-check a new declared code appears in the model. Update README and CHANGELOG `[Unreleased]`, regenerate fixture and site.

## Out of Scope

Model and adapter changes (e.3), free-form or rich sections and deriving codes from source.

## Acceptance Criteria

- Parameterized tests render all kinds in order in all four packs and Markdown; empty kinds are absent. A mobile test checks section labels and width, while desktop and print retain table layout.
- Search finds a command by environment name and error code; values are escaped. docli's page lists every contract error and exit code, and the shared declaration and both generation paths include a newly declared contract code (mutation-checked).

## Required Validation

Run the shared implementation gates in [README.md](README.md).

After committing the intended generated changes, run:

```text
scripts/regenerate-site-cli.sh
git diff --exit-code -- fixtures/repos/docli.json site/cli/
```
