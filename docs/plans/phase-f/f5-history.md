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
- f.4b

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- **`generate --schema-history <LABEL>=<DIR>`**, repeatable, oldest first.
  - `--schema-dir` is the newest state, labelled by `--schema-label <LABEL>` (required when history is given).
  - **Labels** are 1–64 characters from `[A-Za-z0-9._-]`, first and last characters alphanumeric, no `..` anywhere, not `index` or a Windows device name in any case, unique case-insensitively including the `--schema-label` value (the `REQ-DOCLI-SCHEMA-006` predicate); otherwise `DOCLI.USAGE` before any write. Because labels start and end alphanumeric and contain no `..`, a `between` value is split at its first `..`, and both halves must be known labels forming a consecutive pair. The changes page file name is the label lowercased, so no two labels can collide and none can escape `schema/changes/`.
  - `--schema-renames` with history: every hint must carry `between = "<old-label>..<new-label>"` naming one consecutive pair; a hint without `between`, or naming a non-consecutive or unknown pair, is `DOCLI.INPUT_INVALID`. Each pair is then validated under the f.4b rename semantics (`Renames::for_pair`).
  - **Membership:** `--schema-membership` validates the newest state only. Historic states are loaded without parity checks, and the `SCHEMA.MEMBERSHIP.*` rules do not fire in history (membership history is out of scope; `docli diff` covers a two-state membership change).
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

Git-tag reading (history is supplied as directories), cross-kind history, and per-version membership.

## Acceptance Criteria

- A 3-snapshot synthetic history renders 2 changes pages, a correct changes index, and badges matching the f.4a reports.
- A remove-then-re-add table shows both events.
- Hostile labels (`../x`, `a/b`, `.hidden`, `a.`, `a..b`, `index`, `Index`, `con`, `V1` with `v1`, a history label equal to `--schema-label`, a 65-character label) are rejected with `DOCLI.USAGE` and nothing is written.
- A `between` value with other than exactly one `..` (e.g. `a...b`), or naming a non-consecutive or unknown pair, is rejected with `DOCLI.INPUT_INVALID` (it is renames-file content, not a flag) and nothing is written; `v1.2..v1.3` is accepted.
- A history whose oldest snapshot lacks a table listed as `shared` in the current membership renders without a parity error and with no membership changes.
- Output is byte-identical across runs.
- Width sweep at 761/960/1440: 0 offenders.
- Without `--schema-history`, f.3 output is byte-identical.

## Required Validation

Run the shared implementation gates in [README.md](README.md), plus the width sweep.
