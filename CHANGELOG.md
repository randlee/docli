# Changelog

The Rust crate is **`sc-docli`**; CLI binaries remain **`docli`** and
**`cargo-docli`**. Current version **`0.3.0`**. Until `CHANGELOG.md` declares
a stable API, versions follow semver **0.x**. Pin with
`cargo install sc-docli --version 0.3.0` when you need a fixed binary.
`1.0.0` is the stable-API release. It is not this version.

Release and channel checklists for maintainers are in
[docs/release-first-crates-io.md](docs/release-first-crates-io.md) and
[README.sc-publish.md](README.sc-publish.md).

## [Unreleased]

## [0.3.0] — 2026-12-18

- Resolve `see_also` links across models in the same generation. Unresolved
  links are reported, and `--strict-links` rejects them before writing.

- Add `generate --cross-links` to render a switcher among generated CLI pages,
  independently of the index page and the configurable up link.

- The clap adapter retains user arguments whose ids are `help` or `version`
  when they are not help/version actions, and omits hidden arguments.

- Reject conflicting page, index, HTML, and Markdown output paths before
  writing, including case-insensitive filename and filesystem alias collisions.

- Single-input generation supports an exact `--html-file` path and `show`
  can inspect that file. `--up-href`, `--up-label`, and `--no-up-link`
  configure the header link; multi-input pages link to their index by default.

- `generate --input` may be repeated to render multiple flat slug-named HTML
  pages and a static index; the JSON response includes ordered `pages`, `index`,
  and `outputs`. `show` reads the index and hashes its pages. `GenerateRequest.input` becomes `inputs`,
  and .NET projects are represented by `InputSource::DotnetProject`.

- Rendered Environment, Exit codes, and Error codes tables in all four HTML
  packs and Markdown, with section-aware mobile labels, escaped cells, and
  searchable reserved values. The built-in `docli` model now derives its error
  and exit code tables from the versioned contract declarations.
- Added typed `see_also` links for local command anchors and external HTTP(S)
  URLs. HTML embeds resolved links only in its render projection; Markdown
  renders external links and local targets as text.
- Added `sections` to every model with environment variables, exit codes, and
  error codes. The clap adapter derives environment variables, and Rust and
  .NET emitters preserve unknown nested keys and serialize empty arrays.
- Added the default-on `render` feature. Rust adapters can depend on
  `sc-docli` with `default-features = false` to use the model and clap adapter
  without renderer dependencies; the `docli` and `cargo-docli` binaries remain
  available with default features.
- `docli::from_clap` builds a clone of the clap command before adapting it, so
  built and unbuilt inputs produce the same model. Global options are listed on
  applicable subcommands, clap's generated `help` command is omitted, and an
  application-defined `help` command is retained when help-subcommand support
  is disabled.
- Usage normally follows clap's `--help` output, including required parent
  arguments and configured binary names. Usage can differ with `flatten_help`
  or when a multicall applet sets its own `bin_name`. For multicall roots, clap
  help prints `Usage: <COMMAND>` while the model keeps the built root usage;
  clap dispatches `argv[0]` to applets, including a same-named root applet, and
  an unmatched root name returns `InvalidSubcommand`.
- `docli::from_clap`: a flag that takes no value (`SetTrue`, `SetFalse`,
  `Count`) no longer gets a `value_name`, a `default_value` or `choices` in the
  model. clap reports a derived value name, `true`/`false`, and (once the
  command is built) an implicit `false` or `0` for such flags; `--help` prints
  none of them. Options that take a value are unchanged.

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
