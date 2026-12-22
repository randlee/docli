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

1. **At integration tip T after f.7:** independent `doc-quality` runs the full gates, the width sweep, the f.6 freshness test, `cargo semver-checks` against v0.4.0, and a `cargo public-api` diff against v0.4.0 (semver-checks alone missed the #109 struct-literal break). It reports T and the outputs.
2. **Release commit:**
   - bump to 0.5.0;
   - date the CHANGELOG section;
   - regenerate `site/cli/`;
   - update the Phase F sprint statuses and the project-plan row.

   Merge it to `integrate/phase-f`.
3. **Phase-end PR** `integrate/phase-f` → `develop` (merge commit) once CI is green on it.

## Out of Scope

Publishing (a release step via `publisher`).

## Acceptance Criteria

- T has independent, revision-specific evidence; the release commit and the phase-end PR are CI-green.
- Every Phase F requirement id is closed by a cited test.
- The semver and public-api reports match the CHANGELOG (the `GenerateRequest` field additions are the only break).
- Version, CHANGELOG and statuses agree.

## Required Validation

The shared implementation gates in [README.md](README.md) at T; the width sweep; `cargo semver-checks check-release --baseline-rev v0.4.0`; and the `cargo public-api` diff.
