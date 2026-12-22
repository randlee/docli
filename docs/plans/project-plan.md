# Project plan

Product requirements: [docs/requirements.md](../requirements.md).  
Architecture (ADRs, `ARCH-RULE-*`): [docs/architecture.md](../architecture.md).

Default `docli generate --html` is `site/cli` per `REQ-DOCLI-HTML-006` and
`REQ-DOCLI-CLI-005`. Omitting `--html` writes `site/cli/index.html`. HTML is
not written to stdout.

## Standard phase Git workflow (all repos)

This repository uses the **same process on every phase** (and the same pattern is used
across sibling repos):

1. **Planning branch** off `develop` — draft and **`/plan-hardening`** on that branch only.
2. **Publish** — merge planning branch → `develop` when the plan is **correct** (again after any fix).
3. **Sync** — `develop` → `integrate/phase-<N>` (bootstrap sprint x.0).
4. **Execute** — operator **go**; **`/sc-gh-stack`** with trunk `integrate/phase-<N>`.
5. **Close** — phase-end QA; `integrate/phase-<N>` → `develop`.

Plan authority is always `docs/plans/phase-<N>/`, not “whatever was merged last.”
Operator guide: [`.plan-hardening/README.md`](../../.plan-hardening/README.md).

| Phase | Integration branch | Plan authority | Status |
|-------|-------------------|----------------|--------|
| A | `integrate/phase-a` | [phase-a/README.md](phase-a/README.md) | Complete (merged to `develop`) |
| B | `integrate/phase-b` | [phase-b/README.md](phase-b/README.md) | Execution complete on integrate; phase-end QA → merge to **develop** |
| C | — | [phase-c/README.md](phase-c/README.md) | Retired redirect. No Phase C release |
| D | `integrate/phase-d` | [phase-d/README.md](phase-d/README.md) | Execution complete on integrate; phase-end QA → merge to **develop** |
| E | `integrate/phase-e` | [phase-e/README.md](phase-e/README.md) | Complete (merged to `develop`; released 0.3.0) |
| F | `integrate/phase-f` | [phase-f/README.md](phase-f/README.md) | Planning (`plan/phase-f`); target 0.5.0 |

## Branch model (every phase)

Two Git tracks, **one phase plan** (`docs/plans/phase-<N>/`):

| Track | Branch | Merge target | Contents |
|-------|--------|--------------|----------|
| **Planning** | `feature/phase-<N>-plan*` (or `plan/phase-<N>`) cut from **`develop`** | **`develop`** | Sprint markdown, [`project-plan.md`](project-plan.md), normative **skill** trees (e.g. creating-ai-clis), template **author/agent** docs. **No** product code, tests, or scripts for the phase. |
| **Execution** | Stacked layers via **`/sc-gh-stack`** | **`integrate/phase-<N>`** (trunk) | Implementation sprints: Rust, tests, scripts, requirements/architecture **as built**. Land with `gh stack merge <stack#> --yes --merge`. |

**Order:**

1. Draft on the **planning branch** (worktree on that branch).
2. **`/plan-hardening` on the planning branch** — vars `branch` / `worktree_path` point at the planning branch; `pr_target` is **`develop`**. Plan edits from hardening land on the planning branch until step 6 PASS.
3. Merge the planning PR to **`develop`** (approved plan only).
4. **x.0:** merge **`develop` → `integrate/phase-<N>`** (Phase D: **d.0**, trunk `integrate/phase-d`).
5. Operator **go** → **`/sc-gh-stack`** on the integration trunk (no stack before **go**).

**Phase end:** QA on the integration trunk → one PR **`integrate/phase-<N>` → `develop`** (merge commit), same pattern as Phase A.

Planning and execution **do not run as two phases**; they are two **merge targets** so docs stay readable on `develop` while code lands atomically on the stack.

Phase D execution is complete on `integrate/phase-d`; phase-end QA merges it to `develop`. Phase B remains the execution record for templating. HTML templating is **b.7–b.10** inside Phase B. [phase-c/README.md](phase-c/README.md) is a retired redirect: there is no Phase C release and no `integrate/phase-c` branch.

Phases B, D and E follow [codex-orchestration](../../.claude/skills/codex-orchestration/SKILL.md):
sprint docs are authoritative for `req-qa` deliverable enumeration.

**Plan authority:** [`docs/plans/phase-e/`](phase-e/README.md) is the Phase E planning authority; [`docs/plans/phase-d/`](phase-d/README.md) remains the Phase D authority.
[`docs/plans/phase-b/`](phase-b/README.md) sprint docs stay the record for Phase B and must be **correct**.
Merging to **`develop`** is how the team shares the plan; it does **not** freeze it. If the
plan is wrong, change it on the **planning branch** (re-run **`/plan-hardening`** when the
edit is material), merge to **`develop`** again, and **`develop` → `integrate/phase-<N>`** if
execution already started.

**`/plan-hardening`** runs on the **planning branch**, not on `develop` or any integration branch.
**Go** means execute against the **current correct plan**, not “plan was merged once.”

## Sprint index

Phase B authority is [phase-b/README.md](phase-b/README.md). This index is the
planning entry each sprint confirms before closeout.

| Sprint | Doc | Branch | Worktree |
|--------|-----|--------|----------|
| b.0 | [b0-integrate-branch.md](phase-b/b0-integrate-branch.md) | `integrate/phase-b` | `../docli-worktrees/integrate/phase-b` |
| b.1 | [b1-normative-baselines-and-skill.md](phase-b/b1-normative-baselines-and-skill.md) | `feature/phase-b-b1-baselines` | `../docli-worktrees/feature/phase-b-b1-baselines` |
| b.2 | [b2-error-contract-gate.md](phase-b/b2-error-contract-gate.md) | `feature/phase-b-b2-errors` | `../docli-worktrees/feature/phase-b-b2-errors` |
| b.3 | [b3-verification-tooling.md](phase-b/b3-verification-tooling.md) | `feature/phase-b-b3-verify` | `../docli-worktrees/feature/phase-b-b3-verify` |
| b.5 | [b5-consumer-proof-fixture-policy.md](phase-b/b5-consumer-proof-fixture-policy.md) | `feature/phase-b-b5-consumers` | `../docli-worktrees/feature/phase-b-b5-consumers` |
| b.7 | [b7-template-engine-and-layout.md](phase-b/b7-template-engine-and-layout.md) | `feature/phase-b-b7-engine` | `../docli-worktrees/feature/phase-b-b7-engine` |
| b.8 | [b8-templates-subcommand.md](phase-b/b8-templates-subcommand.md) | `feature/phase-b-b8-templates-cmd` | `../docli-worktrees/feature/phase-b-b8-templates-cmd` |
| b.9 | [b9-generate-preview-and-theme.md](phase-b/b9-generate-preview-and-theme.md) | `feature/phase-b-b9-preview` | `../docli-worktrees/feature/phase-b-b9-preview` |
| b.10 | [b10-cli-doc-pack-and-author-docs.md](phase-b/b10-cli-doc-pack-and-author-docs.md) | `feature/phase-b-b10-cli-doc` | `../docli-worktrees/feature/phase-b-b10-cli-doc` |
| b.11 | [b11-publish-readiness.md](phase-b/b11-publish-readiness.md) | `feature/phase-b-b11-publish` | `../docli-worktrees/feature/phase-b-b11-publish` |

Phase D authority is [phase-d/README.md](phase-d/README.md).

| Sprint | Doc | Branch | Worktree |
|--------|-----|--------|----------|
| d.0 | [d0-integrate-branch.md](phase-d/d0-integrate-branch.md) | `integrate/phase-d` | `../docli-worktrees/integrate/phase-d` |
| d.1 | [d1-normative-baselines.md](phase-d/d1-normative-baselines.md) | `feature/phase-d-d1-baselines` | `../docli-worktrees/feature/phase-d-d1-baselines` |
| d.2 | [d2-cli-model-json.md](phase-d/d2-cli-model-json.md) | `feature/phase-d-d2-model` | `../docli-worktrees/feature/phase-d-d2-model` |
| d.3 | [d3-commandline-walker.md](phase-d/d3-commandline-walker.md) | `feature/phase-d-d3-adapter` | `../docli-worktrees/feature/phase-d-d3-adapter` |
| d.4 | [d4-dotnet-tool-json.md](phase-d/d4-dotnet-tool-json.md) | `feature/phase-d-d4-tool` | `../docli-worktrees/feature/phase-d-d4-tool` |
| d.5 | [d5-sample-rust-html-proof.md](phase-d/d5-sample-rust-html-proof.md) | `feature/phase-d-d5-proof` | `../docli-worktrees/feature/phase-d-d5-proof` |
| d.6 | [d6-generate-docli-dotnet.md](phase-d/d6-generate-docli-dotnet.md) | `feature/phase-d-generate-docli-dotnet` | `../docli-worktrees/feature/phase-d-generate-docli-dotnet` |

Phase E authority is [phase-e/README.md](phase-e/README.md).

| Sprint | Doc | Branch | Worktree |
|--------|-----|--------|----------|
| e.0 | [e0-integrate-branch.md](phase-e/e0-integrate-branch.md) | `integrate/phase-e` | `../docli-worktrees/integrate/phase-e` |
| e.1 | [e1-normative-baselines.md](phase-e/e1-normative-baselines.md) | `feature/phase-e-e1-baselines` | `../docli-worktrees/feature/phase-e-e1-baselines` |
| e.2 | [e2-render-feature.md](phase-e/e2-render-feature.md) | `feature/phase-e-e2-render-feature` | `../docli-worktrees/feature/phase-e-e2-render-feature` |
| e.3a | [e3a-model-adapters.md](phase-e/e3a-model-adapters.md) | `feature/phase-e-e3a-model-adapters` | `../docli-worktrees/feature/phase-e-e3a-model-adapters` |
| e.3b | [e3b-model-validation.md](phase-e/e3b-model-validation.md) | `feature/phase-e-e3b-model-validation` | `../docli-worktrees/feature/phase-e-e3b-model-validation` |
| e.4 | [e4-sections-presentation.md](phase-e/e4-sections-presentation.md) | `feature/phase-e-e4-sections-presentation` | `../docli-worktrees/feature/phase-e-e4-sections-presentation` |
| e.5 | [e5-multi-input.md](phase-e/e5-multi-input.md) | `feature/phase-e-e5-multi-input` | `../docli-worktrees/feature/phase-e-e5-multi-input` |
| e.6 | [e6-multi-index.md](phase-e/e6-multi-index.md) | `feature/phase-e-e6-multi-index` | `../docli-worktrees/feature/phase-e-e6-multi-index` |
| e.7 | [e7-html-file-and-up-link.md](phase-e/e7-html-file-and-up-link.md) | `feature/phase-e-e7-html-file-up-link` | `../docli-worktrees/feature/phase-e-e7-html-file-up-link` |
| e.8 | [e8-see-also.md](phase-e/e8-see-also.md) | `feature/phase-e-e8-see-also` | `../docli-worktrees/feature/phase-e-e8-see-also` |
| e.9a | [e9a-cross-resolution.md](phase-e/e9a-cross-resolution.md) | `feature/phase-e-e9a-cross-resolution` | `../docli-worktrees/feature/phase-e-e9a-cross-resolution` |
| e.9b | [e9b-cli-switcher.md](phase-e/e9b-cli-switcher.md) | `feature/phase-e-e9b-cli-switcher` | `../docli-worktrees/feature/phase-e-e9b-cli-switcher` |
| e.10 | [e10-phase-close.md](phase-e/e10-phase-close.md) | `feature/phase-e-e10-phase-close` | `../docli-worktrees/feature/phase-e-e10-phase-close` |

Phase F authority is [phase-f/README.md](phase-f/README.md).

| Sprint | Doc | Branch | Worktree |
|--------|-----|--------|----------|
| f.0 | [f0-integrate-branch.md](phase-f/f0-integrate-branch.md) | `integrate/phase-f` | `../docli-worktrees/integrate/phase-f` |
| f.1 | [f1-normative-baselines.md](phase-f/f1-normative-baselines.md) | `feature/phase-f-f1-baselines` | `../docli-worktrees/feature/phase-f-f1-baselines` |
| f.2 | [f2-schema-input.md](phase-f/f2-schema-input.md) | `feature/phase-f-f2-schema-input` | `../docli-worktrees/feature/phase-f-f2-schema-input` |
| f.3 | [f3-schema-render.md](phase-f/f3-schema-render.md) | `feature/phase-f-f3-schema-render` | `../docli-worktrees/feature/phase-f-f3-schema-render` |
| f.4a | [f4a-diff-engine.md](phase-f/f4a-diff-engine.md) | `feature/phase-f-f4a-diff-engine` | `../docli-worktrees/feature/phase-f-f4a-diff-engine` |
| f.4b | [f4b-diff-cli.md](phase-f/f4b-diff-cli.md) | `feature/phase-f-f4b-diff-cli` | `../docli-worktrees/feature/phase-f-f4b-diff-cli` |
| f.5 | [f5-history.md](phase-f/f5-history.md) | `feature/phase-f-f5-history` | `../docli-worktrees/feature/phase-f-f5-history` |
| f.6 | [f6-atm-core-backfill.md](phase-f/f6-atm-core-backfill.md) | `feature/phase-f-f6-atm-core-backfill` | `../docli-worktrees/feature/phase-f-f6-atm-core-backfill` |
| f.7 | [f7-consumer-proof.md](phase-f/f7-consumer-proof.md) | `feature/phase-f-f7-consumer-proof` | `../docli-worktrees/feature/phase-f-f7-consumer-proof` |
| f.8 | [f8-phase-close.md](phase-f/f8-phase-close.md) | `feature/phase-f-f8-phase-close` | `../docli-worktrees/feature/phase-f-f8-phase-close` |
