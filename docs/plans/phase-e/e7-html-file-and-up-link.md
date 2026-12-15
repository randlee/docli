---
id: e.7
title: --html-file and configurable header link
status: planned
branch: feature/phase-e-e7-html-file-up-link
worktree: ../docli-worktrees/feature/phase-e-e7-html-file-up-link
target: integrate/phase-e
---

# Sprint e.7 — `--html-file` and configurable header link

## Goal

A single page can be written to an exact path, and the header link's target and label can be set or removed. In a multi-input run the header link defaults to the index page.

## Closes

#68, #69, `REQ-DOCLI-CLI-014`, `REQ-DOCLI-HTML-013`, the `REQ-DOCLI-HTML-006` amendment.

## Hard Dependencies

- e.6 — multi-input layout and the index file name exist.

## Deliverables

Every deliverable in this sprint must be production-ready for the scope it claims; any stated non-closure remains open for its owning sprint.

### `--html-file` (#68)

- `generate --html-file <FILE>`: write the page at exactly that path; parents created. Exclusive with `--html` and `--preview` (`DOCLI.USAGE`, existing wording pattern). **Single input only**: with two or more inputs it is `DOCLI.USAGE` (ADR-008 owns multi-input names).
- Add `GenerateRequest { html_file: Option<PathBuf>, up_href: Option<String>, up_label: Option<String>, no_up_link: bool, .. }` with defaults `None`, `None`, `None`, `false`; add `ShowRequest.html_file: Option<PathBuf> = None`. `ops::generate` and `ops::show` own mutual-exclusion and URL validation, returning `DOCLI.USAGE`; `cli.rs` maps flags only. `GenerateRequest.html_file: Option<PathBuf>`; `html_dir` in the response is the file's parent; `outputs[0].path` is the file.
- `show --html-file <FILE>` reports that file (`kind: "html"`); missing is `DOCLI.OUTPUT_NOT_FOUND`.
- No flag: default stays `site/cli/index.html`.

### Header link (#69)

| Flag | Default (one input) | Default (multi-input) |
|------|---------------------|-----------------------|
| `--up-href <URL>` | `../` | the index file name (e.g. `index.html`); with `--no-index`, `../` |
| `--up-label <TEXT>` | `Documentation` | the `--index-title` value; with `--no-index`, `Documentation` |
| `--no-up-link` | off | off |

- `--no-up-link` with either other flag is `DOCLI.USAGE`. `--up-href` accepts relative references and absolute `http:`, `https:` or `mailto:` URLs only; reject ASCII control characters and any other explicit scheme, case-insensitively, as `DOCLI.USAGE`.
- Template context `up` (`up.href`, `up.label`; empty with `--no-up-link`) passed by `render_pack`. Every bundled pack that renders a header link uses it; in `quarto-docs` and `fancytree-nav`, render the link on multi-input runs or when an up flag is explicit, without replacing existing breadcrumbs; in each header use `<a class="crumb" href="...">...</a>` adjacent to the breadcrumbs. Omit it by default for a single input to preserve existing bytes. `_skeleton` shows the pattern.

- Update README, `docs/templates/AUTHOR.md` for `up`, and CHANGELOG; regenerate the docli fixture and site. Requirements baseline and `REQ-DOCLI-HTML-006` amendment are owned by e.1.
- Boundary contract: `GenerateRequest { html_file: Option<PathBuf>, .. }`; `up` is `None` or `{ "href": "../", "label": "Documentation" }`. `show --html-file` returns the existing envelope with an `outputs` item `{ "kind": "html", "path": "out/a.html", "bytes": 123, "sha256": "..." }`.

## Out of Scope

- Multi-link header navigation; checking the target exists
- `--html-file` for multi-input runs

## Acceptance Criteria

- `generate --html-file out/a.html` writes only that file; bytes equal `--html` output for the same model; envelope path/bytes/sha256 are the real file's; `show --html-file` reports the same hash.
- `--html-file` with `--html`, with `--preview`, or with two inputs: `DOCLI.USAGE`, nothing written.
- No `up` flags, one input: output byte-identical to the e.6 tip.
- `--up-href ../../ --up-label Home` renders `<a class="crumb" href="../../">Home</a>`; values are escaped; rejected schemes and flag conflicts are `DOCLI.USAGE`.
- Multi-input: each page's header link points to the index file in all four packs; an explicit `--up-href` wins, and `--no-index` uses `../`.
- Each pack uses the `crumb` marker in its header when the link is enabled; `--no-up-link` removes it in each pack and the header still renders. Test relative, http(s), mailto, disallowed schemes and embedded ASCII controls.
- Multi-input defaults render the configured index title as label; with `--no-index`, the label is `Documentation`.

## Required Validation

Run the shared implementation gates in [README.md](README.md).

After committing the intended generated changes, run:

```text
scripts/regenerate-site-cli.sh
git diff --exit-code -- fixtures/repos/docli.json site/cli/
```
