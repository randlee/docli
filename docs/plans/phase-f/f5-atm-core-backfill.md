---
id: f.5
title: atm-core historical schema snapshots (backfill)
status: complete
branch: feature/phase-f-f5-atm-core-backfill
worktree: ../docli-worktrees/feature/phase-f-f5-atm-core-backfill
target: integrate/phase-f
---

# Sprint f.5 — atm-core historical schema snapshots

## Goal

Real tbls snapshots of atm-core's `mail.db` at seven tags, committed as fixtures (operator decision 4). Evidence for f.3, f.4 and f.6; no requirement id.

## Hard Dependencies

- Plan merged (track B; no docli code needed).

## Background (2026-12-21 investigation; re-verify here)

- One database, `mail.db`; DDL in `crates/atm-storage-rusqlite/src/` (`atm-rusqlite` before v1.2.2); entry point `shared_db::ensure_schema`; daemon-free constructor `SqliteStorageBackend::new(path)` (`lib.rs:497` at v1.7.2).
- No migrations table; a version marker exists from v1.7.0.

  | Tag | Why |
  |---|---|
  | v1.2.0 | baseline with `tasks` (`crates/atm-rusqlite/src/shared_db.rs`) |
  | v1.2.2 | `tasks` dropped (breaking) |
  | v1.4.2 | search, templates, peers; replay tables dropped (breaking) |
  | v1.5.0 | nullable and roster rebuilds |
  | v1.6.0 | `tasks` return |
  | v1.7.0 | hook and cron tables, version marker 2.2.0 |
  | v1.7.2 | cron retry cause, 2.3.0 |

## Deliverables

- **`scripts/backfill-atm-core-schema.sh <atm-core-repo> <out-dir> <tag>...`**, deterministic, failing loudly (never skipping a tag). Per tag: detached temp worktree; a small driver (written into the scratch worktree, never committed to atm-core) calling that tag's DB constructor on a fresh path, selected from a per-tag table citing file:line; pinned tbls to JSON with a committed tbls config setting `name: mail` and the DB at a fixed relative path, so no temp path reaches the output; write `<out-dir>/<tag>/mail/sqlite.tbls.json`; remove the worktree.
- **tbls pin:** the version in sc-runtime's `template/tools/tbls.toml`; the script fails on a mismatch.
- **Fixtures:** `fixtures/schema/atm-core/<tag>/mail/sqlite.tbls.json` for the seven tags, plus `fixtures/schema/atm-core/SOURCE.md` (tag SHAs, tbls version, command, date).
- **Offer to atm-core** (message recorded in the PR): adopt a drift-gated snapshot test like sc-runtime's. Acceptance is atm-core's decision.

## Acceptance Criteria

- Seven snapshots, each loading under f.1 rules once f.1 lands (before that, `python3 -m json.tool` passes).
- Table sets match the investigation (v1.2.0 has `tasks`, v1.2.2 does not, v1.6.0 does, v1.7.0 has `atm_storage_schema_version`); a mismatch is reported, not edited.
- Rerunning on the same host and tbls version reproduces identical files.

## Required Validation

```sh
scripts/backfill-atm-core-schema.sh ~/github/atm-core /tmp/bf v1.2.0 v1.2.2 v1.4.2 v1.5.0 v1.6.0 v1.7.0 v1.7.2
diff -r -x SOURCE.md /tmp/bf fixtures/schema/atm-core   # exit 0 only when every snapshot exists on both sides and is identical
```

Plus the README gates. f.6 and f.7 rerun these two commands on a host with atm-core and tbls (not in CI, which has neither).
