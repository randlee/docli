# Phase E — Multi-CLI sites, model sections, adapter-only library (`integrate/phase-e`)

Sprint docs here are the **authority** for deliverables, acceptance, and validation.
[`docs/requirements.md`](../../requirements.md) and [`docs/architecture.md`](../../architecture.md)
are product baselines. Git workflow: [`docs/plans/project-plan.md`](../project-plan.md).

Planning branch: `plan/phase-e` (PR target `develop`). Execution trunk after the plan merges: `integrate/phase-e`.

This planning branch does not edit [`docs/requirements.md`](../../requirements.md) or [`docs/architecture.md`](../../architecture.md). e.1 is the first execution sprint and writes those texts. A planning review treats the e.1 specification as the deliverable for that baseline.

## Source issues

| Issue | Title (short) | Sprint |
|-------|---------------|--------|
| #71 | Renderer as an optional cargo feature | e.2 |
| #70 | `CliModel.sections` (exit codes, error codes, environment) | e.3 |
| #63 | Several CLIs in one `generate` run, plus an index page | e.4 |
| #68 | `--html-file` | e.5 |
| #69 | `--up-href`, `--up-label`, `--no-up-link` | e.5 |
| #66 | Cross-links and `see_also` | e.6 |

The issue bodies are input, not authority. Where a sprint doc differs from its issue, the sprint doc wins, and the difference is listed under **Operator decisions** below.

## Operator decisions (2026-12-15)

These were decided by the operator before drafting. Sprint docs must not reopen them.

1. **Renderer on by default.** `default = ["render"]`. Adapter-only users opt out with `default-features = false`. CI builds the library with `--no-default-features`. (#71)
2. **Model compatibility rule, both halves:**
   - **(a) Old JSON stays valid.** Every field added in this phase is `#[serde(default)]`. A model file written before Phase E loads, validates, and renders without being regenerated.
   - **(b) New output is complete.** No field added in this phase uses `skip_serializing_if`. Every emitter (`from_clap`, `dump-cli-model`, the .NET `CliModel` serializer, `docli-dotnet model`, `docli-dotnet project`) writes every key, including empty ones. Fields an adapter can derive are filled (environment variables from clap `env`). Regenerating a model therefore shows every available feature.
   - Consequence of (b): the model JSON embedded in each page (`#docli-data`) gains the new keys, so `fixtures/contract/index.html` changes once in the sprint that adds a field. That golden update is intended and is limited to the embedded JSON; visible page output for a model without the new data is unchanged. This replaces the issues' "byte-identical HTML" criterion, which conflicts with (b).
3. **Section kinds are fixed, not free-form:** `environment`, `exit_codes`, `error_codes`. (#70; the issue proposed free-form titled tables.)
4. **Index page content is limited** to, per CLI: name, version, description, top-level usage. Layout is a vertical stack of summary cards. The whole card links to the CLI page; a row of discrete links jumps straight to each top-level subcommand on that page. No option tables or subcommand descriptions on the index. Same pack styling as the CLI pages. (#63)
5. **Plan location:** `docs/plans/phase-e/`.

## Decisions taken in this plan (operator may overrule at review)

- **Multi-CLI file layout follows #63: flat.** `<html>/<slug>.html` per CLI plus `<html>/index.html`, all in one directory, so every link is a bare relative file name. This supersedes the `<out>/<cli>/index.html` layout floated in discussion, because it lets #68's `--html-file` and #66's links work without path arithmetic. One input keeps today's `<html>/index.html` byte-for-byte (apart from decision 2's embedded keys).
- **Environment is derived by `from_clap`.** The crate enables clap's `env` feature (additive under Cargo feature unification). An arg with `env = "X"` yields an `environment` entry naming `X` and the option it sets.
- **Version bump to 0.3.0** at phase end: decision 1 changes the crate's feature surface and decision 2 changes model output.

## Pipeline after Phase E

1. An adapter (`from_clap`, .NET `FromCommand`, or a hand-written file) produces `CliModel` JSON, now with `sections` and `see_also` on every command (empty when unknown).
2. `docli generate --input A [--input B ...]` renders one page per model. With two or more inputs it also writes the index page.
3. Adapter-only Rust users depend on `sc-docli` with `default-features = false` and get `schema`, `clap_model`, `search` only.

## What Phase E closes

- #71 — `render` cargo feature; adapter-only library build (e.2)
- #70 — `sections` with fixed kinds; `from_clap` environment derivation; docli's own page lists its `DOCLI.*` codes and exit codes (e.3)
- #63 — multi-input `generate`, flat layout, summary-card index page, `docli show` support (e.4)
- #68 — `--html-file` for `generate` and `show`, single-input only (e.5)
- #69 — configurable header link; default target is the index page in a multi-input run (e.5)
- #66 — `--cross-links` CLI switcher and per-command `see_also`, with unresolved-link reporting and `--strict-links` (e.6)

## What Phase E does not close

- Splitting the adapter into a separate crate (`sc-docli-model`)
- Making `clap` optional
- Free-form or rich-text sections; sections on options or arguments
- Deriving exit or error codes from source code
- Links to CLIs rendered in a different `generate` run, other than `see_also[].href`
- A general header navigation with several links
- Search across CLIs on the index page
- A .NET CI job (unchanged from Phase D)
- crates.io publication of 0.3.0 (a release step after phase end)

## Sprint index

| Sprint | Doc | Closes | Depends on |
|--------|-----|--------|------------|
| e.0 | [e0-integrate-branch.md](e0-integrate-branch.md) | Sync `develop` → `integrate/phase-e` | plan merged |
| e.1 | [e1-normative-baselines.md](e1-normative-baselines.md) | Requirement ids, ADR-006, ADR-007, ADR-008 | e.0 |
| e.2 | [e2-render-feature.md](e2-render-feature.md) | #71 | e.1 |
| e.3 | [e3-model-sections.md](e3-model-sections.md) | #70 | e.2 |
| e.4 | [e4-multi-cli-index.md](e4-multi-cli-index.md) | #63 | e.3 |
| e.5 | [e5-html-file-and-up-link.md](e5-html-file-and-up-link.md) | #68, #69 | e.4 |
| e.6 | [e6-cross-links-see-also.md](e6-cross-links-see-also.md) | #66 | e.4 (e.5 for stack order only) |

The e.0 base includes the `develop` changes from #78 (clap usage parity for built and unbuilt command trees) and #79 (`.gitattributes`). e.3 must preserve the existing usage behavior and tests while adding environment derivation; fixture refreshes start from that base.

The stack is linear on trunk `integrate/phase-e` (`/sc-gh-stack`, after operator **go**). e.3 precedes e.4 because both touch every template pack and the stack order fixes the merge order of those edits.

## Gates (every implementation sprint, e.2–e.6)

From the sprint worktree root:

```text
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --no-fail-fast
cargo build --no-default-features --lib
git diff --check
```

`--no-fail-fast` is required: on hosts without the SDK pinned in `global.json`, `generate_dotnet_project_writes_sample_html_when_tool_is_available` fails, and a fail-fast run hides every later test binary. A PR may list that one test as the known host failure only with the SDK diagnostic in the PR body. CI (which installs the pinned SDK) must be green on all three OS jobs before a layer is accepted.

`cargo build --no-default-features --lib` applies from e.2 onward (e.2 creates the feature).

Sprints that change `dotnet/` (e.3, e.6) also run the Phase D host gate from [phase-d/README.md](../phase-d/README.md) on a host with the pinned SDK and paste its output in the PR body. If no such host is available, the PR says so explicitly and the layer stays open until it is run.

Sprints that change docli's own CLI or model output (e.3, e.4, e.5, e.6) regenerate `fixtures/repos/docli.json` and `site/cli/` with `scripts/regenerate-site-cli.sh` and keep the freshness tests (`tests/repo_fixtures.rs`) green. Commit the intended changes, rerun the script, and verify `git diff --exit-code -- fixtures/repos/docli.json site/cli/` is empty to prove a second run is stable. Explain each regenerated change in the PR body.

## Review

Each layer is reviewed by `doc-quality` (independent, read-only) before it is accepted onto the stack. The reviewer re-runs the gates, mutation-checks the new tests, and checks every golden diff against the sprint's stated intent.

## Phase-end QA

After e.6 lands on `integrate/phase-e`, `doc-quality` re-runs the gates on the trunk tip, plus:

- a model file from `develop` before Phase E (`fixtures/contract/model.json` at the e.0 base) loads and renders with only the embedded-JSON difference of decision 2;
- `cargo tree --no-default-features -e normal` lists no `minijinja`, `include_dir`, `sha2`, or `toml`;
- a two-input `generate` into a scratch directory produces pages whose generated internal CLI and index links resolve to written files and anchors. External URLs and the configurable up link are excluded from that file-and-anchor check.

Then a phase-end docs commit sets the sprint doc statuses and the project-plan row, bumps the crate to 0.3.0, and `integrate/phase-e` merges to `develop`.
