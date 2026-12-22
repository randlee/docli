# docli v0.3.1 — Readable Identifier Columns, Multi-CLI Navigation

**Released:** December 19, 2026 · **Install:** `cargo install sc-docli` (Rust/crates.io), `brew install randlee/tap/docli` (macOS), `scoop install randlee/docli` (Windows), `winget install randlee.docli`, or the signed [release archives](https://github.com/randlee/docli/releases/tag/v0.3.1)

[Changelog](https://github.com/randlee/docli/blob/main/CHANGELOG.md) · [Release notes](https://github.com/randlee/docli/releases/tag/v0.3.1)

---

## Docs Maintainer

**As a docs maintainer, I want long argument names to stay readable, so that a real flag list does not turn into a wall of wrapped fragments.**

Identifier columns for arguments and sections now size to their contents, and long
names wrap at hyphens, equals signs or pipes. On narrower desktop screens the
identifier column can wrap so descriptions stay readable instead of being
squeezed.

Multi-CLI indexes stack their cards to the right of a title column that matches
each pack's sidebar, and switcher links are spaced, separated and allowed to wrap.

`cargo docli` also accepts Cargo's subcommand argument, so `cargo docli …` behaves
like the standalone binary.

There are no input-model or output-format changes in this release.
