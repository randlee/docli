---
id: f.5
title: Schema history, changes pages and badges
status: planned
branch: feature/phase-f-f5-history
worktree: ../docli-worktrees/feature/phase-f-f5-history
target: integrate/phase-f
---

# Sprint f.5 — Schema history, changes pages and badges

## Goal and closure

Render version history from labelled snapshots. Closes `REQ-DOCLI-SCHEMA-006` and `-007`.

## Hard Dependencies

- f.3
- f.4

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- **`generate --schema-history <LABEL>=<DIR>`**, repeatable, oldest first.
  - `--schema-dir` is the newest state, labelled by `--schema-label <LABEL>` (required when history is given).
  - Duplicate labels or an empty label are `DOCLI.USAGE`.
  - `--schema-renames` applies per consecutive pair: the TOML gains an optional `between = "<old-label>..<new-label>"` key per entry.
- **`schema/changes/index.html`:** lists the versions newest first, with Breaking/Unknown/Compatible counts per version.
- **`schema/changes/<label>.html`:** one page per consecutive pair.
  - Grouped Breaking → Unknown → Compatible.
  - Each change shows its rule id, its path, and before/after values.
  - Each change links to the current table page, or names a removed table as text.
- **Badges on table and column pages:** "added in X", "changed in X" (latest change) and "removed in X".
  - Removed tables get a tombstone entry on `schema/index.html` under "Removed tables", rather than a page.
  - A table that is removed and later re-added (atm-core `tasks`) shows both events.
- **`#docli-data`:** schema pages carry `history: [{label, report: DiffReport}]` alongside the current `SchemaSet`.
- **README and CHANGELOG.**

## Out of Scope

Git-tag reading (history is supplied as directories) and cross-kind history.

## Acceptance Criteria

- A 3-snapshot synthetic history renders 2 changes pages, a correct changes index, and badges matching the f.4 reports.
- A remove-then-re-add table shows both events.
- Output is byte-identical across runs.
- Width sweep at 761/960/1440: 0 offenders.
- Without `--schema-history`, f.3 output is byte-identical.

## Required Validation

Run the shared implementation gates in [README.md](README.md), plus the width sweep.
