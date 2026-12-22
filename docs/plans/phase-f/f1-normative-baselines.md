---
id: f.1
title: Phase F normative baselines
status: planned
branch: feature/phase-f-f1-baselines
worktree: ../docli-worktrees/feature/phase-f-f1-baselines
target: integrate/phase-f
---

# Sprint f.1 — Phase F normative baselines

## Goal

`docs/requirements.md` and `docs/architecture.md` state the Phase F behaviour before any code lands, so f.2–f.7 implement written requirements and `req-qa` has ids to check. Docs only.

## Closes

No issue. Writes the ids that f.2–f.7 close.

## Hard Dependencies

- f.0

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

### `docs/architecture.md`

- **ADR-010 — Documentation inputs are committed snapshots.**
  - **Scope:** schema and error-catalog inputs only. Schema and catalog data reach docli only as committed files produced by the consumer (sc-error catalogs, tbls schema snapshots); for these inputs docli never connects to a database, runs migrations, runs tbls or parses source code.
  - Existing CLI-model inputs (stdin, `--input`, and the dotnet project export) are out of this ADR's scope and unchanged; no existing test or behaviour changes.
  - Producers own snapshot generation and the drift gate.
  - Records the 0.4.0 error-catalog input as the first instance (as built) and tbls JSON as the second.
- **ADR-011 — Change reports are typed and rule-classified.**
  - A diff is a list of `Change` records (f.4 signatures). Each carries a stable `rule` id and a `Compatibility` of `Compatible`, `Breaking` or `Unknown`.
  - The rules are a closed, documented table. There is no heuristic rename detection: renames come only from a producer hints file.
  - `Unknown` is never reported as compatible.
  - The engine is kind-generic, and this phase implements `schema` only.
- **ADR-012 — Generated reference subtrees.**
  - `errors/` (0.4.0) and `schema/` are subtrees of the HTML output directory, written by `ops`, and use the standalone reference styling.
  - Their file names come from one crate-private slug function with a reserved-name list (`index`, `changes`). Collisions are resolved deterministically.
  - A run with a schema input and no `--input` writes no CLI page. stdin is read only when no input of any kind is given.
- **ARCH-RULE-013** (ADR-010): no module may open a database connection or spawn `tbls`.
  - Gate: `! grep -rnE 'rusqlite|sqlx|Command::new\("tbls"' src/` (allow-list: none).
- **ARCH-RULE-014** (ADR-011): classification lives only in `src/diff/rules.rs`. Renderers and the CLI consume `Change` records and never reclassify.
  - Enforced by the type system, not grep: a `Change` stores a `Rule` (crate-private construction) and has no settable compatibility; `Change::compatibility()` returns `self.rule.compatibility()`, and `Rule::compatibility()` is defined only in `src/diff/rules.rs` (f.4 signatures). Code outside `src/diff/` can read compatibility but cannot produce a `Change` with a different one.
  - Gate: a compile-fail test (the #110 harness) proving `Change` cannot be constructed or its compatibility set outside the crate, plus a unit test asserting every `Rule` maps to the compatibility in the f.4 table.
- **Amend ARCH-RULE-011:** the new `src/schema_snapshot.rs` and `src/diff/` modules compile without `render`. They are adapter-side data and logic.

### `docs/requirements.md`

New ids, each one sentence of behaviour plus the sprint that closes it:

| Id | Behaviour | Sprint |
|----|-----------|--------|
| `REQ-DOCLI-SCHEMA-001` | Load tbls JSON snapshots from `--schema-dir` (`<database>/<engine>.tbls.json`) or repeatable `--schema <database>/<engine>=<file>`; unknown keys preserved | f.2 |
| `REQ-DOCLI-SCHEMA-002` | Validate snapshots: malformed JSON, a missing required key or wrong JSON type (required keys per the f.2 field table), duplicate table names within a snapshot, a column referencing an unknown table in a relation, and an engine not in {sqlite, postgres, mysql} fail with `DOCLI.INPUT_INVALID` naming file and key | f.2 |
| `REQ-DOCLI-SCHEMA-003` | `--schema-membership <file>`: every `shared` table exists in every engine snapshot of that database, else `DOCLI.INPUT_INVALID` naming table and engine; engine-only tables are reported, not rejected | f.2 |
| `REQ-DOCLI-SCHEMA-008` | All snapshot-derived text is HTML-escaped by context, and `#docli-data` on schema pages is embedded with a new `templates::embed_json_strict` that writes `<`, `>`, `&`, U+2028 and U+2029 as `\u003c`, `\u003e`, `\u0026`, `\u2028`, `\u2029` (the existing `embed_json` and the CLI and error pages are unchanged); hostile names, comments, DDL and unknown keys cannot inject markup or script | f.3 |
| `REQ-DOCLI-SCHEMA-004` | Schema pages: database index, one page per table (columns, type, nullability, default, comment, PK, FK, indexes, constraints, triggers, DDL), engine tabs, relations list with links | f.3 |
| `REQ-DOCLI-SCHEMA-005` | `#docli-data` of schema pages carries the loaded snapshot set with path-independent source names (`<database>/<engine>.tbls.json`, never a filesystem path); the CLI page's `#docli-data` is unchanged by schema inputs | f.3 |
| `REQ-DOCLI-DIFF-001` | `docli diff --kind schema --old <dir> --new <dir> [--schema-renames <file>] --json` emits a `DiffReport` envelope | f.4 |
| `REQ-DOCLI-DIFF-002` | Each change carries a rule id and compatibility from the closed rule table; `--fail-on breaking` exits with `DOCLI.DIFF_BREAKING` when any change is Breaking, and `--fail-on unknown` also fails on Unknown | f.4 |
| `REQ-DOCLI-SCHEMA-006` | `--schema-history <label>=<dir>` (repeatable, oldest first; labels are 1–64 characters from `[A-Za-z0-9._-]`, first and last characters alphanumeric, no `..` anywhere, not `index` in any case, unique case-insensitively, else `DOCLI.USAGE` before any write) renders `schema/changes/<label>.html` per consecutive pair, plus added/changed/removed badges with the version on tables and columns | f.5 |
| `REQ-DOCLI-SCHEMA-007` | Changes pages group by Breaking / Unknown / Compatible, link to the affected table pages, and show before and after values | f.5 |
| `REQ-DOCLI-ERRCAT-001` | As built in 0.4.0, recorded for traceability: `--error-catalog`, `--error-overlay`, `--error-catalog-dir`, the validation and merge rules from #104, and the `errors/` subtree | already closed (0.4.0) |

- **Error-contract section:** add `DOCLI.DIFF_BREAKING` (kind `validation`, non-zero exit; the exact exit code follows the existing contract table) with its human message and `details` shape (`{breaking: n, unknown: n, rules: [..]}`), verified against creating-ai-clis error rules.

## Out of Scope

Code, tests and README.

## Acceptance Criteria

- Every id in the table exists in `docs/requirements.md` with its closing sprint.
- ADR-010, ADR-011 and ADR-012, ARCH-RULE-013 and ARCH-RULE-014, and the ARCH-RULE-011 amendment exist.
- `DOCLI.DIFF_BREAKING` is in the error contract.
- No text contradicts the operator decisions in [README.md](README.md).

## Required Validation

```sh
grep -c 'REQ-DOCLI-SCHEMA-00[1-8]' docs/requirements.md   # expect >= 8
grep -c 'REQ-DOCLI-DIFF-00[12]' docs/requirements.md      # expect >= 2
grep -n 'ADR-01[012]\|ARCH-RULE-01[34]' docs/architecture.md
grep -n 'DOCLI.DIFF_BREAKING' docs/requirements.md
git diff --check
```
