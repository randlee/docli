---
id: e.10
title: Phase-end QA and close
status: in progress
branch: feature/phase-e-e10-phase-close
worktree: ../docli-worktrees/feature/phase-e-e10-phase-close
target: integrate/phase-e
---

# Sprint e.10 — Phase-end QA and close

## Goal and closure

After e.9b and independent review, prepare and verify the Phase E release and integrate it to `develop`. Publication is separate.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

1. At integration tip **T** after e.9b, independent `doc-quality` runs the pre-release commands below and the Phase D .NET host gate on a host with the pinned SDK; record exact T, command outputs and failures. Failure or unavailable required host leaves the layer open.
2. From T, prepare the release commit on `feature/phase-e-e10-phase-close`: bump the crate to 0.3.0, move Phase E CHANGELOG entries to a dated release section, and update Phase E sprint statuses and the project-plan row. Run `scripts/regenerate-site-cli.sh` after the bump and include the resulting `fixtures/repos/docli.json` and `site/cli/` in the release commit; review their expected version changes. Review and merge this feature branch into `integrate/phase-e`. Record the resulting integration revision **R**. The phase-end PR has head `integrate/phase-e` at R and base `develop`.
3. Independently rerun the full commands below and .NET host gate at R, after the release commit is integrated, and record R and outputs in the phase-end PR. Merge that PR only after required checks pass. Record its final merge revision **M**, check out M in a separate worktree, rerun the post-merge commands below, and record M and outputs. A failure at M keeps closeout open until corrected and reverified.

## Out of Scope

Publishing to crates.io; a new .NET CI job.

## Acceptance Criteria

- Pre-release verification at T, full verification at R, and post-merge verification at M each have independent, revision-specific evidence; required host gates pass. The release commit and status changes are covered at R and M.
- The named compatibility and scratch-site tests pass; the dependency tree excludes all four renderer dependencies. Version, CHANGELOG, and statuses agree. Phase-end PR head/base and merge revision are recorded.

## Required Validation

At T and R run from the relevant worktree (all commands must exit zero). `phase_e_two_input_site_links_resolve` creates a scratch two-input site and verifies all generated internal index, switcher and see-also targets, including anchors; external and configurable up links are excluded.

```sh
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --no-fail-fast
cargo build --no-default-features --lib
cargo test --test phase_e_compat pre_phase_e_model_loads_and_renders_unchanged
cargo test --test phase_e_compat phase_e_fields_default_and_serialize
cargo test --test phase_e_compat pre_phase_e_reserved_key_conflict_is_invalid
cargo test --test phase_e_compat sections_semantic_invalid_names_key
cargo test --test phase_e_compat see_also_semantic_invalid_names_key
cargo test --lib dom_stub_surface_self_test
cargo test --lib javascript_anchor_parity
cargo test --lib javascript_see_also_panel
cargo test --lib javascript_sections_render
cargo test --lib render_projection_drops_reserved_extra
cargo test --test error_contract see_also_reserved_resolved_href_rejected
cargo test --lib index_anchors_match_search_helpers
cargo test --lib cross_links_match_search_helpers
cargo test --test phase_e_links phase_e_two_input_site_links_resolve
scratch="$(mktemp -d)"
cargo tree --no-default-features -e normal > "$scratch/tree.txt"
if rg 'minijinja|include_dir|sha2|toml' "$scratch/tree.txt"; then exit 1; fi
git diff --check
```

The `rg` check must print nothing. At T and R also run the e.3a and e.8 required host gates from [Phase D](../phase-d/README.md), with the pinned SDK; paste results. At R, review the release commit and its diff, including both regenerated paths. Run `scripts/regenerate-site-cli.sh` again at R and `git diff --exit-code -- fixtures/repos/docli.json site/cli/`; the second run must leave no changes.

At M, in its separate worktree, run all commands below; each must exit zero. Record the exact M and results in the phase-end PR or its linked closeout record.

```sh
cargo fmt --check
cargo test --no-fail-fast
cargo build --no-default-features --lib
git diff --check
```
