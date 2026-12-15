---
id: e.6
title: Cross-links between CLI pages and see_also
status: planned
branch: feature/phase-e-e6-cross-links
worktree: ../docli-worktrees/feature/phase-e-e6-cross-links
target: integrate/phase-e
---

# Sprint e.6 — Cross-links between CLI pages and `see_also`

## Goal

Pages of one multi-input run can link to each other (CLI switcher), and any command can point at related commands in the same CLI, in another CLI of the run, or at an external URL. No page ever contains a dead internal link.

## Closes

#66, `REQ-DOCLI-INPUT-008`, `REQ-DOCLI-HTML-014`.

## Hard Dependencies

- e.4 — `site.pages` and the flat layout. (e.5 precedes it only by stack order.)

## Deliverables

### Model (`src/schema.rs`, ADR-006)

```rust
pub struct CliModel { /* ... */ #[serde(default)] pub see_also: Vec<SeeAlso> }
pub struct SeeAlso {
    #[serde(default)] pub cli: Option<String>,
    #[serde(default)] pub command: Vec<String>,
    #[serde(default)] pub href: Option<String>,
    #[serde(default)] pub label: Option<String>,
}
```

- No `skip_serializing_if`. `from_clap` and the .NET adapter write `"see_also": []`.
- `DOCLI.INPUT_INVALID` regardless of other flags: `href` together with `cli` or a nonempty `command`; neither `href` nor `cli` nor a nonempty `command`; `href` not starting with `https://` or `http://`. A `cli` alone targets that CLI's root. An absent or empty `command` has the same meaning; this matches its defaulted vector representation.

### Flags

- `--cross-links` (two or more inputs; with one input `DOCLI.USAGE`): each page header renders `<nav class="docli-clis" aria-label="Other CLIs">` from `site.pages`, `--input` order, current page as text with `aria-current="page"`. Every bundled pack renders it.
- `--strict-links`: any unresolved `see_also` fails the run with `DOCLI.INPUT_INVALID`, `details.unresolved_links`, nothing written.

### Rendering

- Detail panel "See also" list after sections (e.3). Same CLI: `#<anchor>`; other CLI in the run: `<file>#<anchor>`; external: the URL. Anchors via ARCH-RULE-012 only.
- Unresolved target (unknown `cli`, or `command` not a path in that CLI): rendered as plain text (its label); the run exits 0; reported in additive envelope field `data.unresolved_links: [{from, cli, command}]` and on stderr in human mode.
- Markdown: "See also" bullet list; internal targets as text, external as links.
- Labels and hrefs escaped. Default label: full command path or the URL.

### Compatibility

- Extend e.3's ADR-006 tests: the pre-Phase-E model still loads and renders (visible content unchanged); `minimal()` and `from_clap` output contain `"see_also": []`.
- Without `--cross-links` and with empty `see_also`, visible page output equals the e.5 tip. The contract HTML golden may change only by the embedded new empty keys; Markdown stays unchanged.

## Out of Scope

- Links to CLIs rendered in another run, other than `href`

## Acceptance Criteria

- `--cross-links` with two inputs: each page links to the other and marks itself current; without the flag no switcher; with one input `DOCLI.USAGE`.
- `see_also` to the same CLI, to another CLI in the run, and to an external URL each render as working links; a test resolves every generated internal `href` against the written files and element ids, including a suffixed (`-2`) anchor.
- Unresolved target: text, exit 0, listed in `data.unresolved_links`; with `--strict-links`: `DOCLI.INPUT_INVALID`, nothing written.
- Invalid entries and non-http(s) `href` are `DOCLI.INPUT_INVALID`.
- README field reference, `docs/requirements.md`, `docs/templates/AUTHOR.md`; the .NET `CliModel` round-trips the field (host gate output in the PR, per README gates).

## Required Validation

README gates, including the .NET host gate and the post-commit regeneration stability check.
