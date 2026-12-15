---
id: e.10
title: Phase-end QA and close
status: planned
branch: feature/phase-e-e10-phase-close
worktree: ../docli-worktrees/feature/phase-e-e10-phase-close
target: integrate/phase-e
---

# Sprint e.10 — Phase-end QA and close

## Goal and closure

Verify the complete phase and close it only after e.9 and independent review. This sprint owns the release preparation and integration merge, not package publication.

## Deliverables

- Independent `doc-quality` re-runs the shared implementation gates at the exact integration tip and the .NET host gate for changed .NET work. Record commands, outputs, revision and failures on the phase-end PR; do not merge until green on required hosts.
- Verify the e.0-base pre-Phase-E model loads and renders with only the intended embedded JSON difference; the no-default-feature dependency tree excludes `minijinja`, `include_dir`, `sha2`, `toml`; and a two-input scratch site has every generated internal index, cross-CLI and see-also href resolve to a written file and anchor. External and configurable up links are excluded.
- Bump crate version to 0.3.0, move CHANGELOG unreleased Phase E entries to a dated release section, update all Phase E sprint frontmatter and the Phase E row in `docs/plans/project-plan.md`, and merge `integrate/phase-e` to `develop` through a phase-end PR. crates.io publication is separate.

## Out of Scope

Publishing to crates.io; a new .NET CI job.

## Acceptance Criteria

- Independent reviewer cites passing gates and the three additional checks at the exact integration revision; no required .NET host check is missing. Version, changelog and statuses agree and all Phase E sprint work is closed before merge.
- The phase-end PR contains the validated release commit and merges to `develop`; its merge revision is recorded.

## Required Validation

Run the shared gates in README and Phase D .NET host gate. Run `cargo tree --no-default-features -e normal` and inspect the four exclusions. Run the compatibility test and link-resolution tests specified by e.3, e.6 and e.9 on the e.0-base fixture and a scratch two-input site. `git diff --check` must pass. Verify version and status changes in the phase-end PR before merge.
