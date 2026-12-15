---
id: e.5
title: --html-file and configurable header link
status: planned
branch: feature/phase-e-e5-html-file-up-link
worktree: ../docli-worktrees/feature/phase-e-e5-html-file-up-link
target: integrate/phase-e
---

# Sprint e.5 — `--html-file` and configurable header link

## Goal

A single page can be written to an exact path, and the header link's target and label can be set or removed. In a multi-input run the header link defaults to the index page.

## Closes

#68, #69, `REQ-DOCLI-CLI-014`, `REQ-DOCLI-HTML-013`, the `REQ-DOCLI-HTML-006` amendment.

## Hard Dependencies

- e.4 — multi-input layout and the index file name exist.

## Deliverables

### `--html-file` (#68)

- `generate --html-file <FILE>`: write the page at exactly that path; parents created. Exclusive with `--html` and `--preview` (`DOCLI.USAGE`, existing wording pattern). **Single input only**: with two or more inputs it is `DOCLI.USAGE` (ADR-008 owns multi-input names).
- `GenerateRequest.html_file: Option<PathBuf>`; `html_dir` in the response is the file's parent; `outputs[0].path` is the file.
- `show --html-file <FILE>` reports that file (`kind: "html"`); missing is `DOCLI.OUTPUT_NOT_FOUND`.
- No flag: default stays `site/cli/index.html`.

### Header link (#69)

| Flag | Default (one input) | Default (multi-input) |
|------|---------------------|-----------------------|
| `--up-href <URL>` | `../` | the index file name (e.g. `index.html`); with `--no-index`, `../` |
| `--up-label <TEXT>` | `Documentation` | the `--index-title` value |
| `--no-up-link` | off | off |

- `--no-up-link` with either other flag is `DOCLI.USAGE`. `--up-href` starting with `javascript:` or `data:` (case-insensitive, after trimming) is `DOCLI.USAGE`.
- Template context `up` (`up.href`, `up.label`; empty with `--no-up-link`) passed by `render_pack`. Every bundled pack that renders a header link uses it; add the same configurable up link to `quarto-docs` and `fancytree-nav` without replacing their existing breadcrumbs, so all four packs support these flags. `_skeleton` shows the pattern.

## Out of Scope

- Multi-link header navigation; checking the target exists
- `--html-file` for multi-input runs

## Acceptance Criteria

- `generate --html-file out/a.html` writes only that file; bytes equal `--html` output for the same model; envelope path/bytes/sha256 are the real file's; `show --html-file` reports the same hash.
- `--html-file` with `--html`, with `--preview`, or with two inputs: `DOCLI.USAGE`, nothing written.
- No `up` flags, one input: output byte-identical to the e.4 tip.
- `--up-href ../../ --up-label Home` renders `<a class="crumb" href="../../">Home</a>`; values are escaped; rejected schemes and flag conflicts are `DOCLI.USAGE`.
- Multi-input: each page's header link points to the index file in all four packs; an explicit `--up-href` wins, and `--no-index` uses `../`.
- `--no-up-link`: no `crumb` link in any pack; header still renders (test).
- README, `docs/templates/AUTHOR.md` (`up`), `REQ-DOCLI-HTML-006`, regenerated `site/cli/`.

## Required Validation

README gates, including the post-commit regeneration stability check.
