---
id: f.6
title: Consumer proof and UX review
status: ready-for-qa
branch: feature/phase-f-f6-consumer-proof
worktree: ../docli-worktrees/feature/phase-f-f6-consumer-proof
target: integrate/phase-f
---

# Sprint f.6 — Consumer proof and UX review

## Goal

Prove the feature on both real consumers and get the operator's UX review.

## Hard Dependencies

- f.4, f.5

## Deliverables

- **atm-core:** render `--schema-dir fixtures/schema/atm-core/v1.7.2 --schema-label v1.7.2` with the six earlier tags as `--schema-history`. Commit the expected per-version summaries as a test pinned to the f.5 fixtures. Every Breaking or Unknown change is checked against atm-core's code at that tag (file:line); a misclassification is a defect in f.3's rules, not a test edit.
- **sc-runtime:** scaffold a project from sc-runtime develop (SHA recorded) and render its `schema/widgets/` with `crates/schema/membership.toml`. Send pyr@run the render and any snapshot or membership asks (recorded in the PR); template changes are sc-runtime's.
- **README** "Documenting a database schema": the producer pattern (test + tbls + drift gate, sc-runtime as reference), the flags, and `docli diff --fail-on breaking` in CI.
- **Operator UX review** of both renders; findings fixed here or recorded out of scope with the operator's agreement.

## Acceptance Criteria

- Both renders build with no validation errors.
- The atm-core history shows `SCHEMA.TABLE.REMOVED` for `tasks` on the v1.2.2 page, for the replay tables on the v1.4.2 page, and `tasks` re-added on the v1.6.0 page. A mismatch is investigated as a defect.
- The width sweep is clean; the f.5 Required Validation commands pass on this host.
- The UX review is recorded with its disposition.

## Required Validation

The README gates, the f.5 Required Validation commands, and the width sweep over both renders.

## UX Review Disposition

The operator reviewed both renders on 2026-12-24. The data is correct, but the
pages are confusing: history is mixed into names and comments, and navigation
is weak. Defer the schema-page redesign to a new sprint, f.6b, before f.7;
mock the redesign first. No rendering changes belong in f.6. This disposition
is recorded in PR #127.

The sc-runtime render and widgets detail page were sent to pyr@run in ATM
message `01MAK2AD1V5P6C9FF4JGE4WVG6`, with questions about presentation,
snapshot, and membership representation. ATM confirmed delivery but reported
that the receiver wake hook was blocked; feedback remains pending.
