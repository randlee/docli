---
id: f.0
title: integrate/phase-f branch bootstrap
status: planned
branch: integrate/phase-f
worktree: ../docli-worktrees/integrate/phase-f
target: develop
---

# Sprint f.0 — integrate/phase-f branch bootstrap

## Goal

`integrate/phase-f` tracks `develop` after this plan and #110 have merged. No product commits.

## Closes

No requirement id.

## Hard Dependencies

- `plan/phase-f` merged to `develop` after `/plan-hardening` PASS.
- #110 (`#[non_exhaustive]` public API) merged to `develop`.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- Branch `integrate/phase-f` exists, and its tip contains `origin/develop`.

## Acceptance Criteria

- `git merge-base --is-ancestor origin/develop origin/integrate/phase-f` exits 0.
- `docs/plans/phase-f/README.md` exists at the tip.
- The #110 merge commit is an ancestor of the tip.

## Required Validation

```sh
git fetch origin
git merge-base --is-ancestor origin/develop origin/integrate/phase-f
git show origin/integrate/phase-f:docs/plans/phase-f/README.md >/dev/null
```
