---
id: f.7
title: Consumer proof and UX review
status: planned
branch: feature/phase-f-f7-consumer-proof
worktree: ../docli-worktrees/feature/phase-f-f7-consumer-proof
target: integrate/phase-f
---

# Sprint f.7 — Consumer proof and UX review

## Goal and closure

Prove the feature on both real consumers and get the operator's UX review before phase close. Closes no new id. It is the evidence layer for #118.

## Hard Dependencies

- f.5
- f.6

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- **atm-core:**
  - Render with `--schema-dir fixtures/schema/atm-core/v1.7.2 --schema-label v1.7.2` plus the six earlier tags (v1.2.0 … v1.7.0) as `--schema-history`.
  - Commit the expected report summaries (Breaking/Unknown/Compatible per version) as a test pinned to the f.6 fixtures.
  - Write the render to a scratch directory for the operator.
  - Each Breaking or Unknown change in the real history is checked by the reviewer against atm-core's code at that tag (file:line). Any misclassification is a defect to fix in f.4a's rules, not a test edit.
- **sc-runtime:**
  - Scaffold a project from sc-runtime develop (the SHA is recorded), then render its `schema/widgets/` with membership `crates/schema/membership.toml`.
  - Send pyr@run the render path and any membership or snapshot asks (e.g. per-table ownership), as a message recorded in the PR.
  - Template changes are sc-runtime's to make.
- **docli's own docs:** README section "Documenting a database schema" covering:
  - the producer pattern: a test plus tbls and a drift gate, with sc-runtime as the reference;
  - the flags;
  - `docli diff` in CI with `--fail-on breaking`.
- **Operator UX review:** present both renders. The operator's findings are fixed in this layer, or recorded as out of scope in the plan with the operator's agreement. Findings are never silently dropped.

## Out of Scope

Changes to sc-runtime or atm-core repositories.

## Acceptance Criteria

- Both renders build with 0 validation errors.
- The atm-core history shows `SCHEMA.TABLE.REMOVED` (Breaking) for `tasks` on the v1.2.0→v1.2.2 page and for the replay tables on the v1.2.2→v1.4.2 page, and `tasks` re-added at v1.6.0. A mismatch is a defect to investigate (fixture or rule), not a criterion to revise.
- The width sweep is clean.
- The operator UX review is recorded with its disposition.

## Required Validation

Run the shared implementation gates in [README.md](README.md), the f.6 `#[ignore]` freshness test on a host with atm-core and tbls, and the width sweep over both renders.
