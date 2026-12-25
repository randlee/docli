---
id: f.4
title: Schema history, changes pages and badges
status: complete
branch: feature/phase-f-f4-history
worktree: ../docli-worktrees/feature/phase-f-f4-history
target: integrate/phase-f
---

# Sprint f.4 — Schema history, changes pages and badges

## Goal

Render version history from labelled snapshot directories.

## Hard Dependencies

- f.2b, f.3

## Deliverables

- **`generate --schema-history <LABEL>=<DIR>`**, repeatable, oldest first. `--schema-dir` is the newest state, labelled by `--schema-label <LABEL>` (required with history).
  - Labels are `SafeName`s (f.1) with `index` reserved, unique case-insensitively including the `--schema-label` value; otherwise `DOCLI.USAGE` before any write. A changes page is named by the label's slug; two labels with the same slug (e.g. `v1.0` and `v1-0`) are `DOCLI.USAGE`.
  - Historic states load with the f.1 loader but without membership parity: `--schema-membership` applies to the newest state only.
- **`schema/changes/index.html`:** versions newest first with Breaking/Unknown/Compatible counts.
- **`schema/changes/<label>.html`:** one page per consecutive pair (`diff_schema(prev, this, prev_label, this_label)`), grouped Breaking → Unknown → Compatible; each change shows rule id, path, before/after, and links to the current table page or names a removed table as text.
- **Badges** on table and column pages: "added in X", "changed in X" (latest), "removed in X". Removed tables get a tombstone entry under "Removed tables" on `schema/index.html`. A table removed and later re-added shows both events.
- **`#docli-data`:** schema pages add `history: [{label, report}]`.
- **Records:** `REQ-DOCLI-SCHEMA-006` (history flags, labels, pages, badges) and `-007` (grouping, links, before/after) closed by f.4. README and CHANGELOG.

## Acceptance Criteria

- A 3-snapshot synthetic history renders 2 changes pages, a correct changes index, and badges matching the f.3 reports.
- A remove-then-re-add table shows both events.
- Hostile labels (`../x`, `a/b`, `.hidden`, `a.`, `a..b`, `index`, `Index`, `con`, `V1` with `v1`, a history label equal to `--schema-label`, 65 characters) are rejected with `DOCLI.USAGE` and nothing is written.
- A history whose oldest snapshot lacks a currently `shared` table renders without a parity error.
- Output is byte-identical across runs; without `--schema-history`, f.2b output is byte-identical.
- Width sweep at 761/960/1440: 0 offenders.

## Required Validation

The README gates, site regeneration and the width sweep.
