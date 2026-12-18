---
id: e.0
title: integrate/phase-e branch bootstrap
status: complete
branch: integrate/phase-e
worktree: ../docli-worktrees/integrate/phase-e
target: develop
---

# Sprint e.0 — integrate/phase-e branch bootstrap

## Goal

`integrate/phase-e` tracks **`develop`** after this plan is merged. No product commits on this step.

Run after **`/plan-hardening`** PASS on `plan/phase-e` and the plan is merged to **`develop`**. Each later re-sync of **`develop` → `integrate/phase-e`** reuses the Required Validation block below. A re-sync does not add a sprint doc.

## Closes

No requirement id.

## Hard Dependencies

- Planning branch `plan/phase-e` merged to `develop`. No earlier Phase E sprint.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- Branch `integrate/phase-e` exists; tip contains **`origin/develop`** after the create or merge path below.
- Worktree `../docli-worktrees/integrate/phase-e` on `integrate/phase-e` when the team uses worktrees.

## Out of Scope

- Phase E non-closures: see [README.md](README.md)
- Feature commits on `integrate/phase-e` (stack lands only)
- Host gate, `dotnet test`, `cargo test` (no code change)
- Any `.cs`, `.csproj`, or `.sln` file

## Acceptance Criteria

- `git merge-base --is-ancestor origin/develop origin/integrate/phase-e`; verify the integration tip contains the #78 usage-parity and #79 .gitattributes merge commits already present on `origin/develop`.
- `git ls-tree -r origin/integrate/phase-e --name-only` includes `docs/plans/phase-e/README.md`
- When worktrees are used, `git worktree list` contains a row whose path ends with `docli-worktrees/integrate/phase-e` and whose branch is `integrate/phase-e`

## Required Validation

Neither path checks out a branch in the primary worktree. A branch is never checked out in two worktrees.

First time, when `origin/integrate/phase-e` does not exist:

```text
git fetch origin develop
git branch integrate/phase-e origin/develop
git push -u origin integrate/phase-e
git worktree add ../docli-worktrees/integrate/phase-e integrate/phase-e
git merge-base --is-ancestor origin/develop origin/integrate/phase-e
git merge-base --is-ancestor 36b9a7f origin/integrate/phase-e  # #78
git merge-base --is-ancestor edca02c origin/integrate/phase-e  # #79
git ls-tree -r origin/integrate/phase-e --name-only | rg '^docs/plans/phase-e/README.md$'
git worktree list
```

When the branch already exists, merge inside its worktree. Do not recreate or reset without operator approval. If the worktree row is missing, run `git worktree add ../docli-worktrees/integrate/phase-e integrate/phase-e` first, then:

```text
git fetch origin develop integrate/phase-e
git -C ../docli-worktrees/integrate/phase-e merge origin/develop
git -C ../docli-worktrees/integrate/phase-e push origin integrate/phase-e
git merge-base --is-ancestor origin/develop origin/integrate/phase-e
git merge-base --is-ancestor 36b9a7f origin/integrate/phase-e  # #78
git merge-base --is-ancestor edca02c origin/integrate/phase-e  # #79
git ls-tree -r origin/integrate/phase-e --name-only | rg '^docs/plans/phase-e/README.md$'
git worktree list
```
