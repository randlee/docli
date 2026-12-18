---
id: e.5
title: Multi-input generation
status: complete
branch: feature/phase-e-e5-multi-input
worktree: ../docli-worktrees/feature/phase-e-e5-multi-input
target: integrate/phase-e
---

# Sprint e.5 — Multi-input generation

## Goal and closure

Add the repeatable-input and flat page output foundation for #63. Requires e.2 (track B; independent of the e.3a-e.4 sections track, see README). This layer closes no requirement id: `REQ-DOCLI-CLI-013` closes with e.6 after index support; this layer deliberately does not yet claim #63 complete.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

- Widen `search::slug` from private to `pub(crate)` and have `ops` call it for page filenames and collisions; do not duplicate it. e.6 checks and names the helper’s callers.
- `generate --input <FILE>` is repeatable in input order; no occurrence means one stdin input, and `-` occurs at most once. `--dotnet-project` is single-model and mutually exclusive with `--input`; multi-input `--markdown` is `DOCLI.USAGE`.
- One input retains `<html>/index.html` and byte-identical output and envelope. Two or more write `<html>/<slug>.html` per model and no index in this intermediate layer; preview uses the same layout. Empty slugs, duplicate root names, duplicate page names, duplicate stdin and invalid combinations return `DOCLI.USAGE` before any file is written. Report the offending inputs in the existing `DOCLI.USAGE` human message and JSON `error.details.cause`; tests assert both and no writes.
- Extend `GenerateResponse` additively with `pages: Option<Vec<PageOutput>>` and `index: Option<Option<PageOutput>>`, with `PageOutput { name, path, bytes, sha256 }`; the index is null until e.6. Existing single-input response fields retain their values. Record one html output per page in input order. Update README and CHANGELOG; regenerate fixture and site.

- In `ops`, base request fields remain `html_dir: Option<PathBuf> = None`, `preview: bool = false`, `template: Option<TemplateRef> = None`, `theme: Option<ThemeMap> = None`, `markdown: Option<PathBuf> = None`; CLI maps flags to request fields only. `ops::generate` owns all conflict validation and returns `DOCLI.USAGE` before writing (ARCH-RULE-001/003).
- Replace `GenerateRequest.input: InputSource` with `GenerateRequest.inputs: Vec<InputSource>`; CLI parsing converts an absent flag to a singleton stdin source. This is an intentional library API change in 0.3. Internal call sites and `cargo-docli` are migrated in this layer.
- The outer `Option` omits each field for single input; for multi-input `pages` is `Some` and `index` is `Some(None)`, which serializes as null. e.6 can use `Some(Some(page))` for a generated index. This preserves the specified wire shape.
- `pages` exists in addition to `outputs` to associate model names with per-page paths and hashes; `outputs` remains the artifact list. For one input omit both new `pages` and `index` keys so the legacy envelope is byte-identical (ADR-006 governs model emitters, not response envelopes). For multiple inputs `input` and `model_name` retain the first input and model name, `html_dir` is the common destination (or preview directory), `outputs` contains each HTML page in input order, `pages` contains the associated named page records and `index` is null until e.6. Acceptance must compare full single-input JSON and multi-input paths/hashes and first-input compatibility fields.


## Out of Scope

Index flags and page, index template contexts and index readback (e.6); page-to-page navigation (e.8/e.9a/e.9b).

## Acceptance Criteria

- One input with no new flags remains byte-identical and retains the prior envelope, including omission of `pages` and `index`; multi-input has the documented first-input fields and artifact mappings. Two inputs write two distinct slug files, and `pages`/`outputs` report their real sizes and hashes in input order.
- Repeat stdin, duplicate or empty slugs, multi-input Markdown and `--dotnet-project` conflicts fail before writing; preview gives the same page names. Repeated runs have identical bytes.

## Required Validation

Run the shared implementation gates in [README.md](README.md).

After committing the intended generated changes, run:

```text
scripts/regenerate-site-cli.sh
git diff --exit-code -- fixtures/repos/docli.json site/cli/
```
