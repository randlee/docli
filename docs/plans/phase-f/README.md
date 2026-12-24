# Phase F — Database schema documentation and version diff (`integrate/phase-f`)

Sprint docs here are the **authority** for deliverables, acceptance and validation.
[`docs/requirements.md`](../../requirements.md) and [`docs/architecture.md`](../../architecture.md)
are product baselines; each sprint writes its own requirement rows and decision records in the same PR as the code that meets them. Git workflow: [`docs/plans/project-plan.md`](../project-plan.md).

- **Planning branch:** `plan/phase-f` (PR target `develop`).
- **Execution trunk:** `integrate/phase-f`, created from `develop` right after this plan merges (`git switch -c integrate/phase-f origin/develop && git push -u origin integrate/phase-f`). That is a step, not a sprint.
- **Target release:** 0.5.0.

## Source issues

- #118 is the epic, with the operator decisions of 2026-12-21.
- #105 contains decisions D1–D9; its file-layout decisions for databases still hold.

Issue bodies are input, not authority. The decisions below govern any differences.

## Operator decisions (2026-12-21, 2026-12-23)

Sprint docs must not reopen them.

1. **Scope is the database schema.** atm-core's CLI-output and hook schemas are out of scope: they are Rust types only, with no JSON Schema files or version history.
2. **The snapshot format is tbls JSON** (#105): `schema/<database>/<engine>.tbls.json`. docli reads committed files only; it never connects to a database, runs migrations, runs tbls or parses source.
3. **Renders and diffs are both in scope.**
4. **Consumers:** sc-runtime is a scaffold (changes there are worthwhile when they help every generated project; pyr@run is the contact). atm-core is a mature product with real breaking changes; docli owns its historical backfill.
5. **Simplifications accepted 2026-12-23** (Hexide review of the plan at `9ddc411`):
   - tbls is docli's schema model on purpose (no second snapshot format is planned); engines are validated names, not a closed list.
   - One JSON-in-script embedder, the strict one, for every page. The resulting CLI and error page `#docli-data` byte change is intended hardening, reviewed as such.
   - The change-report types are kind-neutral; the schema differ is the first and only differ. No `DiffKind` enum until a second kind exists.
   - Cut from 0.5.0: membership diff rules, rename hints, and the per-table engine-differences list. Membership parity is still checked and shown when rendering.
   - tbls input is validated like the 0.4.0 error catalog: against a vendored JSON Schema.
   - Requirements and decisions are written by the sprint that implements them; there is no separate docs sprint.

## Decisions taken in this plan (operator may overrule at review)

- **Output layout:** a subtree next to the CLI page, like `errors/` in 0.4.0: `<html>/schema/index.html`, `<html>/schema/<database>/<table>.html`, `<html>/schema/changes/<label>.html`.
- **Schema pages use the standalone reference styling** shared with `errors/`, not the template packs.
- **Schema-only runs:** with a schema input and neither `--input` nor `--dotnet-project`, docli writes no CLI page and does not read stdin. Runs without schema inputs, including error-catalog-only runs, keep 0.4.0 behaviour.
- **Membership** follows sc-runtime as built: `shared = [table, ...]` lists tables that must exist in every engine of the database; extra tables are labelled engine-specific. Unknown keys are preserved.
- **The diff rules are one closed data table** with stable rule ids (f.3). `Unknown` is never mapped to `Compatible`. A rename appears as a removal plus an addition, and is therefore Breaking.
- **Version bump to 0.5.0** at phase end. Adding fields to `GenerateRequest` breaks struct-literal construction by library users; that is documented in the CHANGELOG (pre-1.0 minor; no known library users).

## Shared building blocks (one copy each)

| Need | The one implementation | Owner |
|---|---|---|
| Page and directory names | `search::slug` + `search::unique_anchor`, with a hash fallback (`<prefix>-<sha8>`; prefix `error` for `errors/`, `t` for schema tables) for names that slug to empty and a reserved set; reproduces the 0.4.0 `errors/` file names exactly | f.2a |
| HTML escaping | `templates::page::escape_html` | f.2a |
| JSON in `<script>` | `templates::embed_json`, strict (`<` `>` `&` U+2028 U+2029 as `\uXXXX`), returning `Result`, for every embedded JSON script | f.2a |
| Reference page styling | `render/reference_style.rs`, used by `errors/` and `schema/` | f.2a |
| Safe names (databases, engines, labels) | `SafeName` newtype (f.1), using `search::RESERVED_NAMES` (Windows device names; added by f.1, reused by f.2a's slug function) | f.1, f.2a |
| Input errors | `InputError { file, key, detail }`, one mapping to `DOCLI.INPUT_INVALID` with the compatible `cause` field retained; the 0.4.0 `CatalogError` moves onto it | f.1 |

## Pipeline after Phase F

1. **Producer:** a test in the consumer repo builds a real database through its own migrations, runs tbls, commits `schema/<database>/<engine>.tbls.json`, and gates drift in CI (sc-runtime as built; atm-core backfill in f.5).
2. **Render:** `docli generate --schema-dir schema [--schema-membership <file>] [--schema-label <L> --schema-history <label>=<dir> ...] --html site/cli`.
3. **Diff:** `docli diff --kind schema --old <dir> --new <dir> [--fail-on breaking|unknown] --json`, for consumer CI.

## What Phase F does not close

- atm-core CLI-output and hook schemas (need JSON Schema snapshots from atm-core first).
- OpenAPI and MCP documentation (#105, later phase).
- Diffs of CLI models and error catalogs.
- Rename hints, membership diffing and per-table engine comparison (cut 2026-12-23).
- Template-pack styling for `errors/` and `schema/`.
- Committing snapshots to atm-core itself (f.5 offers; atm-core decides).
- crates.io publication of 0.5.0 (release step after phase end).

## Sprint index

| Sprint | Doc | Delivers | Depends on |
|--------|-----|----------|------------|
| f.1 | [f1-schema-input.md](f1-schema-input.md) | Snapshot loading and validation, `SafeName`, `InputError` | plan merged |
| f.2a | [f2a-shared-blocks.md](f2a-shared-blocks.md) | One shared copy of each page building block | plan merged |
| f.2b | [f2b-schema-pages.md](f2b-schema-pages.md) | Schema pages | f.1, f.2a |
| f.3 | [f3-diff.md](f3-diff.md) | Diff engine, rule table, `docli diff` | f.1 |
| f.4 | [f4-history.md](f4-history.md) | Changes pages and badges | f.2b, f.3 |
| f.5 | [f5-atm-core-backfill.md](f5-atm-core-backfill.md) | atm-core historical snapshots | plan merged (track B) |
| f.6 | [f6-consumer-proof.md](f6-consumer-proof.md) | sc-runtime and atm-core renders, UX review | f.4, f.5 |
| f.6b | [f6b-schema-ux.md](f6b-schema-ux.md) | Schema page UX redesign, site style parity, input-completeness warnings | f.6 |
| f.7 | [f7-phase-close.md](f7-phase-close.md) | Phase-end QA and close | f.6b |

**Tracks:** f.1, f.2a and f.5 start together. f.3 follows f.1; f.2b follows f.1 and f.2a; f.4 follows f.2b and f.3. f.1 only adds `RESERVED_NAMES` to `search.rs` and f.2a does the slug refactor there, so their overlap is one constant. B: f.5 from the start. f.5's snapshots become f.3/f.4 fixtures as soon as they land; until then those sprints use synthetic fixtures.

## Gates (every sprint)

From the sprint worktree root:

```text
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --no-fail-fast
cargo build --no-default-features --lib
git diff --check integrate/phase-f...HEAD
```

- **CI** green on all three OS jobs before a layer is accepted.
- **Site regeneration:** sprints that change docli's own CLI (f.1, f.2a, f.3, f.4) run `scripts/regenerate-site-cli.sh`, commit, rerun, and require `git diff --exit-code -- fixtures/repos/docli.json site/cli/` to be empty.
- **.NET host gate** (Phase D README) for sprints that change embedded JSON (f.2a).
- **New public types** are `#[non_exhaustive]` and get constructors.
- **Records:** each sprint adds its requirement rows (with its sprint as closer) and decision records to `docs/requirements.md` and `docs/architecture.md`, and its README and CHANGELOG entries.

## Review

`doc-quality` reviews each layer (independent, read-only) before it joins the stack: reruns the gates, mutation-checks new tests, checks every golden diff against the sprint's stated intent, and runs the width sweep at 761/960/1440 for layout changes. f.7 owns phase-end verification.
