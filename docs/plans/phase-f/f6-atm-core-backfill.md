---
id: f.6
title: atm-core historical schema snapshots (backfill)
status: planned
branch: feature/phase-f-f6-atm-core-backfill
worktree: ../docli-worktrees/feature/phase-f-f6-atm-core-backfill
target: integrate/phase-f
---

# Sprint f.6 — atm-core historical schema snapshots (backfill)

## Goal and closure

Produce real tbls snapshots of atm-core's `mail.db` at seven release tags, as committed fixtures. This is docli-owned (operator decision 4). It closes no requirement id: it supplies real evidence for f.4a, f.5 and f.7.

## Hard Dependencies

- f.0. This is track B; it needs no docli code from this phase.

## Background (investigation of 2026-12-21; facts to re-verify in this sprint)

- **One DB, `mail.db`.** The DDL is in `crates/atm-storage-rusqlite/src/` (the crate was `atm-rusqlite` before v1.2.2).
- **Schema entry point:** `shared_db::ensure_schema`.
- **Creating a DB without a daemon:** `SqliteStorageBackend::new(path)` (`lib.rs:497` at v1.7.2).
- **No migrations table.** There are idempotent creates, `ensure_column` ALTERs and table rebuilds. A version marker exists only from v1.7.0.
- **Tags:**

  | Tag | Why |
  |---|---|
  | v1.2.0 | baseline before the tasks removal (`tasks` created in `crates/atm-rusqlite/src/shared_db.rs`, verified 2026-12-21) |
  | v1.2.2 | tasks dropped (breaking) |
  | v1.4.2 | search, templates and peers; replay tables dropped (breaking) |
  | v1.5.0 | nullable and roster rebuilds |
  | v1.6.0 | tasks return |
  | v1.7.0 | hook and cron tables, version marker 2.2.0 |
  | v1.7.2 | cron retry cause, 2.3.0 |

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- **`scripts/backfill-atm-core-schema.sh <atm-core-repo> <out-dir> <tag>...`**, deterministic and re-runnable. Per tag:
  1. `git worktree add --detach` in a temp directory;
  2. build a tiny driver (a Rust example written into the scratch worktree, not committed to atm-core) that calls that tag's DB constructor on a fresh path;
  3. run pinned tbls (`tbls doc --format json sqlite://<path>` or `tbls out -t json`);
  4. write `<out-dir>/<tag>/mail/sqlite.tbls.json`, then remove the worktree.

  If the constructor's name differs at a tag, the per-tag driver is selected from a table in the script, with a comment citing the tag's file:line. The script fails loudly; it never skips a tag.
- **tbls pin:** the same version as sc-runtime's `template/tools/tbls.toml`. The script checks `tbls version` and fails on a mismatch.
- **Committed fixtures:** `fixtures/schema/atm-core/<tag>/mail/sqlite.tbls.json` for the seven tags, with `fixtures/schema/atm-core/SOURCE.md` recording:
  - the atm-core commit SHA of each tag;
  - the tbls version;
  - the script command;
  - the date.
- **Fixture freshness test:** an `#[ignore]` test that reruns the script for one tag and compares the output. It runs in f.7 and f.8 on a host with atm-core and tbls. It isn't in CI: no atm-core checkout or tbls there, which is stated, not hidden.
- **An offer to atm-core** (a message to atm-core's owner, recorded in the PR): to adopt a drift-gated snapshot test like sc-runtime's, so future versions are produced by atm-core itself. Acceptance is atm-core's decision and is not a deliverable here.

## Out of Scope

Committing anything to atm-core. Postgres and MySQL (atm-core is SQLite only). CLI and hook schemas.

## Acceptance Criteria

- Seven snapshot files exist, each a valid tbls JSON that loads under f.2 rules once f.2 lands. Before f.2, `python3 -m json.tool` validates them.
- Each tag's table set matches the investigation's summary (e.g. v1.2.0 has `tasks`, v1.2.2 has no `tasks`, v1.6.0 has `tasks`, v1.7.0 has `atm_storage_schema_version`). Any mismatch is reported, not edited.
- Rerunning the script for any tag on the same host and tbls version reproduces a byte-identical file (across hosts, bundled SQLite versions may change `driver` metadata; that is not compared by f.4a).
- SOURCE.md is complete.

## Required Validation

```sh
scripts/backfill-atm-core-schema.sh ~/github/atm-core /tmp/bf v1.2.0 v1.2.2 v1.4.2 v1.5.0 v1.6.0 v1.7.0 v1.7.2
diff -r -x SOURCE.md /tmp/bf fixtures/schema/atm-core   # exit 0 only when every snapshot exists on both sides and is identical
```

Also run the shared implementation gates in [README.md](README.md).
