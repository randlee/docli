# docli v0.3.0 — Sections, See-Also Links, Multi-Page Generation

**Released:** December 18, 2026 · **Install:** `cargo install sc-docli` (Rust/crates.io), `brew install randlee/tap/docli` (macOS), `scoop install randlee/docli` (Windows), `winget install randlee.docli`, or the signed [release archives](https://github.com/randlee/docli/releases/tag/v0.3.0)

[Changelog](https://github.com/randlee/docli/blob/main/CHANGELOG.md) · [Release notes](https://github.com/randlee/docli/releases/tag/v0.3.0)

---

## CLI Author

**As a CLI author, I want environment variables, exit codes and error codes documented as first-class sections, so that the reference answers the questions users actually ask.**

Models gain `sections` for environment variables, exit codes and error codes,
plus typed `see_also` links pointing at local commands or external HTTP(S) URLs.
Rust and .NET emitters preserve unknown nested keys and emit every new key,
including empty arrays; the .NET model exposes `Sections` and `SeeAlso`, including
in `docli-dotnet` output. The clap adapter derives environment variables, and
docli's own model derives its error and exit codes from the versioned contract
declarations. All four HTML packs and Markdown render the section tables.

`generate --input` can be repeated to produce several flat slug-named HTML pages
plus a static index, with `--index-name`, `--index-title` and `--no-index` to
shape it. `--html-file` writes a single input to an exact path. `--up-href`,
`--up-label` and `--no-up-link` configure the header link, and multi-input pages
link to their index by default. `--cross-links` adds a switcher among generated
CLI pages, independently of the index; `--strict-links` fails before writing when
a `see_also` target cannot be resolved, instead of listing it in
`data.unresolved_links`.

## Pack Author

Adapters can depend on `sc-docli` with `default-features = false` to omit renderer
dependencies, while the `docli` and `cargo-docli` binaries keep default features.
Pack authors can supply an optional `index.html.j2` with an index `site` context
and `site_json`; with `--cross-links`, `page.html.j2` receives its own
`site.pages` context carrying each page's `name`, `file` and `current`.

## Upgrading from v0.2.0

A model that already used `sections` or `see_also` with an incompatible shape or
invalid content is now rejected with `DOCLI.INPUT_INVALID` naming the key; models
without those keys load unchanged. Rust callers constructing `GenerateRequest`
must replace `input: InputSource` with `inputs: Vec<InputSource>` and supply the
new fields, and `ShowRequest` gains `html_file` and `index_name`.

Conflicting page, index, HTML and Markdown output paths are now rejected before
writing — including case-insensitive filename and filesystem alias collisions,
duplicate or empty page slugs, and Windows-reserved page names.
