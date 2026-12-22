# docli v0.4.0 — Error Catalog Rendering, Honest Severity Tables

**Released:** December 20, 2026 · **Install:** `cargo install sc-docli` (Rust/crates.io), `brew install randlee/tap/docli` (macOS), `scoop install randlee/docli` (Windows), `winget install randlee.docli`, or the signed [release archives](https://github.com/randlee/docli/releases/tag/v0.4.0)

[Changelog](https://github.com/randlee/docli/blob/main/CHANGELOG.md) · [Release notes](https://github.com/randlee/docli/releases/tag/v0.4.0)

---

## CLI Author

**As a CLI author, I want my error reference generated from the same catalog the binary enforces, so that the docs cannot drift from the codes users actually see.**

`generate` now takes error catalogs directly: repeat `--error-catalog` for base
catalogs, `--error-overlay` for adapter overlays, or `--error-catalog-dir` to
discover both in one directory. Inputs are validated against the sc-error
schemas, and entries that share a wire code through `shares_wire` are grouped
into a single page. When an overlay omits a code, that code's exit status is
rendered as "varies by command" rather than guessed.

The generated reference gains an index plus a page per code. The index shows
severity, code and description in tables, falling back to the message template
when a description is absent; search and module filtering hide empty crate and
class groups. Long codes wrap instead of stretching the table.

Error page filenames reserve `index.html` and use stable hash-based names for
codes without an ASCII slug. Duplicate codes require exactly one primary
(`shares_wire: false`) row, and unsafe link or image schemes in catalog
Markdown descriptions are neutralized rather than emitted.

## Rust Adapter Author

This release is breaking for library callers, not for CLI users. Code that
builds `GenerateRequest`, `ErrorCodeSpec` or `CliModel` with struct literals
must initialize their new fields. CLI behavior and model JSON stay compatible,
and the embedded `#docli-data` block gains an additive `error_catalog` key.
