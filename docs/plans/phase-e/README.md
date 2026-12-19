# Phase E — Multi-CLI sites, model sections, adapter-only library (`integrate/phase-e`)

Sprint docs here are the **authority** for deliverables, acceptance, and validation.
[`docs/requirements.md`](../../requirements.md) and [`docs/architecture.md`](../../architecture.md)
are product baselines. Git workflow: [`docs/plans/project-plan.md`](../project-plan.md).

Planning branch: `plan/phase-e` (PR target `develop`). Execution trunk after the plan merges: `integrate/phase-e`.

This planning branch does not edit [`docs/requirements.md`](../../requirements.md) or [`docs/architecture.md`](../../architecture.md). e.1 is the first execution sprint and writes those texts. A planning review treats the e.1 specification as the deliverable for that baseline.

## Source issues

The sprint index maps the six source issues to their closing layers: #71 optional renderer, #70 model sections, #63 multi-CLI index, #68 exact HTML path, #69 configurable up link, and #66 cross-links. Issue bodies are input, not authority; operator decisions below govern differences.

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

## Operator clarification (2026-12-15)

**This clarification narrows decision 2(a) above and takes precedence over its unqualified old-JSON sentence.** The operator approved one narrowing of compatibility rule (a): a pre-Phase-E model that already used `sections` or `see_also` with an incompatible shape or invalid content fails with `DOCLI.INPUT_INVALID` naming the key. Old models without those keys continue to load, validate and render. No tolerant deserializer is used.

## Decisions taken in this plan (operator may overrule at review)

- **Multi-CLI file layout follows #63: flat.** `<html>/<slug>.html` per CLI plus `<html>/index.html`, all in one directory, so every link is a bare relative file name. This supersedes the `<out>/<cli>/index.html` layout floated in discussion, because it lets #68's `--html-file` and #66's links work without path arithmetic. One input keeps today's `<html>/index.html` byte-for-byte (apart from decision 2's embedded keys).
- **Environment is derived by `from_clap`.** The crate enables clap's `env` feature (additive under Cargo feature unification). An arg with `env = "X"` yields an `environment` entry naming `X` and the option it sets.
- **Version bump to 0.3.0** at phase end: decision 1 changes the crate's feature surface and decision 2 changes model output.

## Pipeline after Phase E

1. An adapter (`from_clap`, .NET `FromCommand`, or a hand-written file) produces `CliModel` JSON, now with `sections` and `see_also` on every command (empty when unknown).
2. `docli generate --input A [--input B ...]` renders one page per model. With two or more inputs it also writes the index page unless `--no-index` is set.
3. Adapter-only Rust users depend on `sc-docli` with `default-features = false` and get `schema`, `clap_model`, `search` only.

## What Phase E closes

The sprint index names the closing layer for each issue.

## What Phase E does not close

- Splitting the adapter into a separate crate (`sc-docli-model`)
- Making `clap` optional
- Free-form or rich-text sections; sections on options or arguments
- Automatically deriving exit or error codes from arbitrary adapter consumers’ source code (docli supplies its own contract codes from shared declarations)
- Links to CLIs rendered in a different `generate` run, other than `see_also[].href`
- General user-configured multi-link header navigation (the e.9b CLI switcher is included)
- Search across CLIs on the index page
- A .NET CI job (unchanged from Phase D)
- crates.io publication of 0.3.0 (a release step after phase end)

## Sprint index

Phase E is complete: all sprints (e.0–e.10) and the join landed on `integrate/phase-e`, phase-end QA passed at T `217b702`, R `676c306` and M `8f95c43`, and #86 merged it into `develop` at `7db8c16` (2026-12-18). The crates.io publication of 0.3.0 remains a separate release step.

| Sprint | Doc | Closes | Depends on |
|--------|-----|--------|------------|
| e.0 | [e0-integrate-branch.md](e0-integrate-branch.md) | Sync develop to integration | plan merged |
| e.1 | [e1-normative-baselines.md](e1-normative-baselines.md) | Requirements and ADRs | e.0 |
| e.2 | [e2-render-feature.md](e2-render-feature.md) | #71 | e.1 |
| e.3a | [e3a-model-adapters.md](e3a-model-adapters.md) | #70 types/adapters | e.2 (track A) |
| e.3b | [e3b-model-validation.md](e3b-model-validation.md) | #70 validation | e.3a |
| e.4 | [e4-sections-presentation.md](e4-sections-presentation.md) | #70 presentation | e.3b |
| e.5 | [e5-multi-input.md](e5-multi-input.md) | #63 generation foundation | e.2 (track B) |
| e.6 | [e6-multi-index.md](e6-multi-index.md) | #63 index and show | e.5 |
| e.7 | [e7-html-file-and-up-link.md](e7-html-file-and-up-link.md) | #68, #69 | e.6 |
| join | README (Join section) | Merge track A into track B | e.4 landed and e.7 |
| e.8 | [e8-see-also.md](e8-see-also.md) | #66 see-also foundation | join |
| e.9a | [e9a-cross-resolution.md](e9a-cross-resolution.md) | #66 resolution/strict | e.8 |
| e.9b | [e9b-cli-switcher.md](e9b-cli-switcher.md) | #66 switcher | e.9a |
| e.10 | [e10-phase-close.md](e10-phase-close.md) | Phase-end QA and close | e.9b |

The e.0 base includes the `develop` changes from #78 (clap usage parity for built and unbuilt command trees) and #79 (`.gitattributes`). e.3a must preserve the existing usage behavior and tests while adding environment derivation; fixture refreshes start from that base.

Operator decision (2026-12-17): after e.2 the work runs as two tracks on trunk `integrate/phase-e` (`/sc-gh-stack`):

- Track A (#70 sections): e.3a → e.3b → e.4.
- Track B (#63 multi-input, #68/#69): e.5 → e.6 → e.7.

The tracks have no dependency on each other until the join, except the two join obligations listed below. They do touch the same files: schema, ops::generate, pack templates and scripts, the contract golden `fixtures/contract/index.html`, and the docli fixture and site.

Each track is its own linear stack, cut from `integrate/phase-e` once e.2 has landed. Track A lands first.

**Join (owned by track B; a new layer `feature/phase-e-join` cut on top of e.7, since layers below the top are frozen).** It merges `origin/integrate/phase-e` forward with one plain merge commit, with no rebase or force-push, and must:

1. Resolve textual conflicts, and also fix non-conflicting semantic breaks. For example, track A tests that call the pre-e.6 `render_pack` signature, or that build a `GenerateRequest` with the pre-e.5 `input` field, must compile against the track B APIs.
2. Join obligation (e.3b × e.5): `ops::generate` validates every input model before the first write. Add the named test `multi_input_invalid_second_input_writes_nothing`: an invalid second input returns `DOCLI.INPUT_INVALID`, and no page or index is written.
3. Join obligation (e.4 × e.6): extend the e.6 DOM stub's exported surface list, and `dom_stub_surface_self_test`, to cover the script operations e.4 added. The self-test must still run every pack script to completion.
4. Regenerate `fixtures/repos/docli.json` and `site/cli/` with `scripts/regenerate-site-cli.sh`. Resolve the contract golden `fixtures/contract/index.html` by rendering, never by hand-editing, and verify it with the `render_fixtures` and `template_contract` tests.
5. Pass the full implementation gates in this README, and be green in CI on every job at that exact head, before track B lands.
6. Be independently reviewed like any sprint layer.

e.8 → e.9a → e.9b → e.10 then continue linearly from the joined trunk. Partial foundation layers explicitly identify what remains open.

## Gates (every implementation sprint, e.2–e.9b)

Node 22 on PATH is a test prerequisite for the e.6-and-later render-enabled JS parity/panel checks; missing Node fails those tests. The no-default-features adapter-only job does not require Node. From the sprint worktree root:

```text
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --no-fail-fast
cargo build --no-default-features --lib
git diff --check
```

`--no-fail-fast` is required: on hosts without the SDK pinned in `global.json`, `generate_dotnet_project_writes_sample_html_when_tool_is_available` fails, and a fail-fast run hides every later test binary. A PR may list that one test as the known host failure only with the SDK diagnostic in the PR body. CI (which installs the pinned SDK) must be green on all three OS jobs before a layer is accepted.

`cargo build --no-default-features --lib` applies from e.2 onward (e.2 creates the feature).

Sprints that change `dotnet/` (e.3a, e.8) also run the Phase D host gate from [phase-d/README.md](../phase-d/README.md) on a host with the pinned SDK and paste its output in the PR body. If no such host is available, the PR says so explicitly and the layer stays open until it is run.

Sprints that change docli's own CLI or model output (e.3a–e.10) regenerate `fixtures/repos/docli.json` and `site/cli/` with `scripts/regenerate-site-cli.sh` and keep the freshness tests (`tests/repo_fixtures.rs`) green. Commit the intended changes, rerun the script, and verify `git diff --exit-code -- fixtures/repos/docli.json site/cli/` is empty to prove a second run is stable. Explain each regenerated change in the PR body.

Documentation ownership: e.1 alone owns requirements and architecture (including the `REQ-DOCLI-HTML-006` amendment); feature sprints own their respective `docs/templates/AUTHOR.md` sections and README/CHANGELOG updates. Later sprints check the e.1 baseline against implementation and resolve discrepancies through the plan, rather than duplicating the deliverable.

## Review

Each layer is reviewed by `doc-quality` (independent, read-only) before it is accepted onto the stack. The reviewer re-runs the gates, mutation-checks the new tests, and checks every golden diff against the sprint's stated intent.

## Phase-end QA

[e.10](e10-phase-close.md) owns independent phase-end verification, release preparation and the merge to `develop`.
