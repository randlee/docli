# Changelog

The Rust crate is **`sc-docli`**; CLI binaries remain **`docli`** and
**`cargo-docli`**. Current version **`0.5.0`**. Until `CHANGELOG.md` declares
a stable API, versions follow semver **0.x**. Pin with
`cargo install sc-docli --version 0.5.0` when you need a fixed binary.
`1.0.0` is the stable-API release. It is not this version.

Release and channel checklists for maintainers are in
[docs/release-first-crates-io.md](docs/release-first-crates-io.md) and
[README.sc-publish.md](README.sc-publish.md).

## [0.5.0] — 2026-12-25

### Added

- Schema overview relationship diagrams, removed-table snapshot pages, and
  actionable missing-input warnings in human and JSON output. Warning codes are
  `DOCLI.SCHEMA.TABLE_COMMENT`, `DOCLI.SCHEMA.COLUMN_COMMENT`,
  `DOCLI.SCHEMA.UNNAMED_CONSTRAINT`, `DOCLI.SCHEMA.DEFINITION`, and
  `DOCLI.SCHEMA.NO_HISTORY_LABELS`.
- Schema history from labelled snapshots, with classified changes pages, table
  and column badges, and tombstones for removed tables.
- `docli diff --kind schema` compares validated tbls snapshots with typed,
  rule-classified changes and optional breaking/unknown compatibility gates.
- Offline schema index and per-table pages with engine tabs, search, relations,
  and path-independent embedded snapshot data.
- Schema snapshot validation from tbls JSON through `--schema-dir` and repeatable
  `--schema`, with optional shared-table membership parity checks.
- Historical tbls snapshots of atm-core's fresh SQLite schema at seven
  releases, with a reproducible backfill script and provenance.

### Changed (breaking)

- Rust callers constructing or destructuring `GenerateResponse` must account
  for its new `schema`, `ignored`, and `warnings` fields.
- Rust library callers constructing `GenerateRequest` must initialize its schema
  fields `schema_dir`, `schema_files`, `schema_membership`, `schema_history`,
  and `schema_label`; use `GenerateRequest::new(inputs)` or `Default` and set
  options afterward. `GenerateRequest` and `GenerateResponse` are now
  non-exhaustive. `error_catalog::load` returns `InputError` instead of
  `CatalogError`; committed input failures expose file/key/detail.
- `ErrorCode` and `ErrorKind` are non-exhaustive. Matches must account for the
  new `DiffGateFailed` variant (`DOCLI.DIFF_GATE_FAILED`).
  Its insertion changes the numeric discriminant of `ErrorCode::Internal` from 7
  to 8; callers casting variants to integers must account for the change.
- `diff::diff_schema` validates both inputs and returns `Result`; `SafeName::new`
  validates library-supplied names. `SchemaWarning`, `RuleRow`, and `ErrorPage`
  are non-exhaustive and have constructors; `ErrorPage.kind` now uses
  `ErrorPageKind`. `DiffReport` exposes immutable changes and summary through
  accessors. `ErrorBody` implements `Error`.
- `render::error_catalog::render_pages` returns a `Result` so callers can
  handle embedded JSON serialization errors.
- Schema history labels now reserve `changes` as well as `index`.
- Error codes whose slug is a reserved Windows device name now receive a
  numeric suffix (for example, `CON` renders as `con-2.html`).

### Changed

- Schema and error references share the CLI shell and selected pack theme;
  schema navigation, table details, and release descriptions were redesigned.
- Default and reference layouts stack their navigation at narrow desktop
  widths; the `cli-doc` pack also contains long section-table identifiers.
- Embedded JSON in generated CLI and error pages escapes HTML-sensitive and
  JavaScript line-separator characters while preserving the JSON values.
  Custom template packs receive these strict serialized strings in
  `model_json`, `search_json`, and `site_json`.

## [0.4.0] — 2026-12-20

### Changed (breaking)

- Rust library callers using struct literals for `GenerateRequest`,
  `ErrorCodeSpec`, or `CliModel` must initialize their new fields. Existing CLI
  behavior and model JSON remain compatible; embedded `#docli-data` gains the
  additive `error_catalog` key.

### Added

- `generate` accepts repeatable `--error-catalog` base catalogs and
  `--error-overlay` adapter overlays, or `--error-catalog-dir` to discover
  both in a directory. Inputs are validated against the sc-error schemas;
  entries sharing a wire code through `shares_wire` are grouped. An overlay's
  omitted code displays its exit status as “varies by command”. The generated
  error reference includes an index and per-code pages (#113).
  The CLI page embeds the merged catalog in `#docli-data`.
- Error page filenames reserve `index.html` and use stable hash-based names
  for codes with no ASCII slug. Duplicate codes require exactly one primary
  (`shares_wire: false`) row. Unsafe link and image URL schemes in catalog
  Markdown descriptions are neutralized.
- The error index displays severity, code, and description in tables, falling
  back to the message template when a description is absent. Search and module
  filtering hide empty crate and class groups, and long codes wrap (#114).

`raised_by` and links from CLI pages to the `errors/` reference are not included.

## [0.3.1] — 2026-12-19

### Fixed

- Multi-CLI indexes stack cards to the right of a title column matching each
  pack's sidebar; switcher links are spaced, separated, and wrap (#106).
- Argument and section identifiers size to their contents, with long names
  wrapping at hyphens, equals signs, or pipes (#107). On narrower desktop screens,
  identifier columns can wrap to keep descriptions readable.
- `cargo docli` accepts Cargo's subcommand argument.

There are no input model or output format changes.

## [0.3.0] — 2026-12-18

### Breaking

- A model that already used `sections` or `see_also` with an incompatible
  shape or invalid content is now rejected with `DOCLI.INPUT_INVALID` naming
  the key. Models without those keys load unchanged.
- Rust callers constructing `GenerateRequest` must replace `input: InputSource`
  with `inputs: Vec<InputSource>` and provide the new public fields `html_file`,
  `up_href`, `up_label`, `no_up_link`, `index_name`, `index_title`, `no_index`,
  `cross_links`, and `strict_links`. `InputSource::DotnetProject` represents a
  .NET project. Callers constructing `ShowRequest` must also provide its new
  `html_file` and `index_name` fields.

### Added

- The default-on `render` feature allows Rust adapters to depend on `sc-docli`
  with `default-features = false` and omit renderer dependencies; the `docli`
  and `cargo-docli` binaries remain available with default features.
- Models have `sections` for environment variables, exit codes, and error codes,
  and typed `see_also` links for local commands and external HTTP(S) URLs. Rust
  and .NET emitters preserve unknown nested keys and emit every new key,
  including empty arrays; embedded `#docli-data` gains those keys. The .NET
  model exposes `Sections` and `SeeAlso`, including in `docli-dotnet` output.
  The clap adapter derives environment variables, and docli's own model
  derives its error and exit codes from the versioned contract declarations.
- All four HTML packs and Markdown render the section tables. HTML embeds
  resolved see-also links in its render projection; Markdown renders external
  links and local targets as text.
- Repeat `generate --input` to produce multiple flat slug-named HTML pages and
  a static index. `--index-name` and `--index-title` customize the index;
  `--no-index` omits it. The JSON response includes ordered `pages`, `index`,
  and `outputs`. `show` reads the index and hashes its pages.
- Single-input `--html-file` writes to an exact path, which `show` can inspect.
  `--up-href`, `--up-label`, and `--no-up-link` configure the header link;
  multi-input pages link to their index by default.
- `see_also` targets can resolve across models in one generation. Unresolved
  targets appear in `data.unresolved_links`; `--strict-links` instead fails
  before writing with `DOCLI.INPUT_INVALID` and `unresolved_links` details.
  `--cross-links` adds a switcher among generated CLI pages, independently of
  the index and up link; using it with one input returns `DOCLI.USAGE`.
- Pack authors can provide an optional `index.html.j2` with an index `site`
  context and `site_json`. With `--cross-links`, `page.html.j2` receives its
  own `site.pages` context with each page's `name`, `file`, and `current`.

### Changed

- Conflicting page, index, HTML, and Markdown output paths are rejected before
  writing, including case-insensitive filename and filesystem alias collisions.
  Duplicate or empty page slugs and Windows-reserved page names are rejected.
- `docli::from_clap` builds a clone before adapting it, so built and unbuilt
  inputs produce the same model. Global options appear on applicable
  subcommands, clap's generated `help` command is omitted, and an
  application-defined `help` command is retained when help-subcommand support
  is disabled. User arguments whose ids are `help` or `version` are retained
  when they are not help/version actions; hidden arguments are omitted.
- Usage normally follows clap's `--help` output, including required parent
  arguments and configured binary names. Usage can differ with `flatten_help`
  or when a multicall applet sets its own `bin_name`. For multicall roots, clap
  help prints `Usage: <COMMAND>` while the model keeps the built root usage;
  clap dispatches `argv[0]` to applets, including a same-named root applet, and
  an unmatched root name returns `InvalidSubcommand`.
- `docli::from_clap` no longer assigns a `value_name`, `default_value`, or
  `choices` to flags that take no value (`SetTrue`, `SetFalse`, `Count`).
  clap reports derived values that `--help` does not print. Options that take
  a value are unchanged.

## [0.2.0] — 2026-10-14

- Published on crates.io as **`sc-docli`** (the `docli` crate name is owned elsewhere).
- CLI commands unchanged: `docli`, `cargo-docli`.
- GitHub Release archives keep the **`docli`** product prefix; only the crates.io package id is **`sc-docli`**.

## [0.1.0] — 2026-10-14

First public GitHub Release (`v0.1.0`); crates.io publish blocked on crate name.
The published crate embeds the HTML template packs.
`cargo install sc-docli` is the primary install after the 0.2.0 publish.

### Phase A

- Rust library plus the `docli` and `cargo docli` binaries.
- Neutral command-tree JSON, clap adapter (`docli::from_clap`), and
  deterministic HTML and Markdown renderers.
- `generate` / `show` with the version `"1"` JSON envelope.
- Contract fixtures under `fixtures/contract/`.

### Phase B

- Normative requirements and architecture, including the error contract.
- `tests/error_contract.rs` covers every `DOCLI.*` code (`REQ-DOCLI-CLI-008`–`010`).
- `scripts/verify-candidate-repos.sh` checks consumer repos. The default still
  builds `target/release/docli`. After publish, set `DOCLI_BIN` to the
  installed binary or to `docli` on `PATH`.
- Checked-in consumer fixtures and the fixture-policy modes
  (`DOCLI_SKIP_GEN_FIXTURES`, default drift restore, `DOCLI_REFRESH_FIXTURES`).
- Bundled HTML packs `default` and `cli-doc`, embedded with `include_dir` from
  `templates/html/`. `_skeleton` ships as an author starter and is not a
  listed pack id.
- `docli templates list|show|validate`.
- `docli generate --preview`, `--template`, and `--theme`.
- crates.io metadata and the package file list so a registry install compiles
  the bundled packs. See the release checklist for what ships and what stays
  in git only.
