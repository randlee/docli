---
id: f.8
title: Phase-end QA and close
status: planned
branch: feature/phase-f-f8-phase-close
worktree: ../docli-worktrees/feature/phase-f-f8-phase-close
target: integrate/phase-f
---

# Sprint f.8 — Phase-end QA and close

## Goal and closure

After f.7, verify Phase F independently, prepare 0.5.0 and integrate to `develop`. Publication is separate.

## Hard Dependencies

- f.7

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

1. **At integration tip T after f.7:** independent `doc-quality` runs the full gates, the width sweep, the f.6 freshness test and `cargo semver-checks` against v0.4.0. It records T and the outputs.
2. **Release commit:**
   - bump to 0.5.0;
   - date the CHANGELOG section;
   - regenerate `site/cli/`;
   - update the Phase F sprint statuses and the project-plan row.

   Merge it to `integrate/phase-f` and record R.
3. **Rerun the gates at R.** The phase-end PR is `integrate/phase-f` → `develop` (merge commit). After the merge, rerun at the merge revision M, and record it.

## Out of Scope

Publishing (a release step via `publisher`).

## Acceptance Criteria

- T, R and M each have independent, revision-specific evidence.
- Every Phase F requirement id is closed by a cited test.
- The semver report matches the CHANGELOG.
- Version, CHANGELOG and statuses agree.

## Required Validation

The shared implementation gates in [README.md](README.md) at T, R and M; the width sweep; and `cargo semver-checks check-release --baseline-rev v0.4.0`.
