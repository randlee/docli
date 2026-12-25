---
id: f.7
title: Phase-end QA and close
status: ready-for-qa
branch: feature/phase-f-f7-phase-close
worktree: ../docli-worktrees/feature/phase-f-f7-phase-close
target: integrate/phase-f
---

# Sprint f.7 — Phase-end QA and close

## Goal

Verify Phase F independently, prepare 0.5.0 and integrate to `develop`. Publication is separate.

## Hard Dependencies

- f.6

## Deliverables

1. **At integration tip T:** independent `doc-quality` runs the README gates, the width sweep, the f.5 Required Validation commands, `cargo semver-checks check-release --baseline-rev v0.4.0`, and a `cargo public-api` diff against v0.4.0 (semver-checks alone missed the #109 struct-literal break), and reports T with the outputs.
2. **Release commit:** bump to 0.5.0, date the CHANGELOG section, regenerate `site/cli/`, update sprint statuses and the project-plan row.
3. **Phase-end PR** `integrate/phase-f` → `develop` (merge commit) once CI is green.

## Acceptance Criteria

- T has independent, revision-specific evidence; the release commit and phase-end PR are CI-green.
- Every Phase F requirement id is closed by a cited test.
- The semver and public-api reports match the CHANGELOG (expected breaks: `GenerateRequest` fields, `CatalogError` → `InputError`, `render::error_catalog::render_pages` returning `Result`).
- Version, CHANGELOG and statuses agree.

## Required Validation

The README gates at T, the width sweep, the f.5 commands, `cargo semver-checks`, and the `cargo public-api` diff.
