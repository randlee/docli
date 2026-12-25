# docli

Language-agnostic CLI documentation generator. `docli` turns a neutral
command-tree description into a self-contained two-pane HTML reference and a
Markdown manual — mechanically, never hand-authored.

## Website

<https://randlee.github.io/docli/> — deployed via GitHub Pages from `main`
(`.github/workflows/pages.yml`); the self-generated CLI reference lives at
<https://randlee.github.io/docli/cli/>.

## Why

Every CLI framework knows its own command tree (clap in Rust, cobra in Go,
System.CommandLine in .NET). `docli` gives all of them one output: a
navigable website page and a distributable Markdown manual, regenerated on
every release from the same command definitions.

## CLI contract (mandatory)

The `docli` / `cargo docli` tools are **AI-first CLIs** and must follow the
**creating-ai-clis** contract (`.claude/skills/creating-ai-clis/` in the repository).
Hard requirements (`REQ-DOCLI-*`) and QA baselines:
[`docs/requirements.md`](docs/requirements.md). Architecture decisions and
`arch-qa` rules (`ADR-*`, `ARCH-RULE-*`):
[`docs/architecture.md`](docs/architecture.md).

Every `DOCLI.*` error code is integration-tested in
[`tests/error_contract.rs`](tests/error_contract.rs)
(`REQ-DOCLI-CLI-008`–`010`, including the f.3 schema diff gate): one `--json` envelope on stdout, non-empty
`message` and `suggested_action`, and matching human stderr when not using
`--json`. Run that gate with `cargo test --test error_contract`.

## Install

### Homebrew (macOS and Linux)

```sh
brew install randlee/tap/docli
```

Tap: [randlee/homebrew-tap](https://github.com/randlee/homebrew-tap).

### Scoop (Windows)

```powershell
scoop bucket add randlee https://github.com/randlee/scoop-bucket
scoop install randlee/docli
```

Bucket: [randlee/scoop-bucket](https://github.com/randlee/scoop-bucket).

### crates.io (Rust)

```sh
cargo install sc-docli
```

The commands on your PATH are `docli` and `cargo-docli`. Pin a release if you
need a specific version, for example `cargo install sc-docli --version 0.5.0`.

### GitHub Releases (prebuilt binaries)

Download the archive for your platform from
[GitHub Releases](https://github.com/randlee/docli/releases/latest)
(`docli_*` tarballs on macOS/Linux, `.zip` on Windows). Extract it and put the
`bin/` directory on your `PATH` (`docli` and `cargo-docli`). Each release
includes a `checksums.txt` you can use to verify downloads.

### winget (Windows)

Submitted to [microsoft/winget-pkgs#511090](https://github.com/microsoft/winget-pkgs/pull/511090). Once approved:

```powershell
winget install randlee.docli
```

### .NET helper (`docli-dotnet`)

The .NET adapter is built from source and is not published to NuGet. Put
`docli-dotnet` on `PATH`, or build the solution in a docli checkout as shown
under [Usage](#usage).

### Build from source

Building from source requires Rust 1.94 or newer.

```sh
cargo install --path . --locked
```

The installed binary embeds the `default` and `cli-doc` HTML packs. It does
not need this checkout to render them.

`0.x` versions may break the CLI or library until a stable API is declared.
See [CHANGELOG.md](CHANGELOG.md) and the
[first-release checklist](docs/release-first-crates-io.md).

List packs, preview one page, and re-run the error-contract tests:

```sh
docli templates list --json
docli generate --input fixtures/contract/model.json --preview --json
cargo test --test error_contract
```

`docli templates` is `list`, `show`, and `validate` (`REQ-DOCLI-CLI-011`).
The agent preview workflow is
[AGENT-PREVIEW.md](docs/templates/AGENT-PREVIEW.md).

The optional browser layout gate needs Node.js, `playwright-core` and Chrome.
It checks every generated schema page at 761, 960 and 1440 pixels, engine
switching, search, JavaScript-disabled rendering and the hostile fixture. It
also checks the `docli-generate` CLI route at widths from 761 to 1440. Set
`DOCLI_CHROME` to your Chrome executable and run from the repository root:

```sh
work="$(mktemp -d)"
npm install --prefix "$work" playwright-core
cargo build --bin docli
target/debug/docli generate --schema widgets/sqlite=tests/fixtures/schema/widgets/sqlite.tbls.json \
  --schema widgets/mysql=tests/fixtures/schema/widgets/mysql.tbls.json \
  --schema widgets/postgres=tests/fixtures/schema/widgets/postgres.tbls.json \
  --schema synthetic/sqlite=tests/fixtures/schema/synthetic/sqlite.tbls.json \
  --schema hostile/sqlite=tests/fixtures/schema/hostile/sqlite.tbls.json \
  --html "$work/site" --json
NODE_PATH="$work/node_modules" DOCLI_CHROME="/path/to/chrome" DOCLI_EXPECT_HOSTILE=1 \
  node scripts/check-argument-layout.cjs --schema "$work/site"

target/debug/docli generate \
  --schema-history v1.2.0=fixtures/schema/atm-core/v1.2.0 \
  --schema-dir fixtures/schema/atm-core/v1.7.2 --schema-label v1.7.2 \
  --html "$work/history" --json
NODE_PATH="$work/node_modules" DOCLI_CHROME="/path/to/chrome" \
  node scripts/check-argument-layout.cjs --schema "$work/history"

target/debug/docli generate --input fixtures/repos/docli.json --html "$work/docli" --json
NODE_PATH="$work/node_modules" DOCLI_CHROME="/path/to/chrome" \
  node scripts/check-argument-layout.cjs --cli "$work/docli" docli-generate
```

For each of the `default`, `cli-doc`, `quarto-docs`, and `fancytree-nav`
template packs, generate a site with CLI, schema, and error inputs and run
`NODE_PATH="$work/node_modules" DOCLI_CHROME="/path/to/chrome" node scripts/check-reference-layout.cjs "$work/site"`. The check visits every schema and error page and CLI route at 761, 800, 900, 901, 960, and 1440 pixels. It checks aside positioning and overlap on schema and error pages across the 900px stacking boundary, checks width and table overflow on CLI routes, and verifies local links.


## Usage

```sh
# Render both the HTML site page and the Markdown manual:
docli generate --input cli-model.json --html site/cli --markdown docs/manual/cli-reference.md

# Render HTML only (reads JSON from stdin):
docli generate --html site/cli < cli-model.json

# Choose a bundled pack and override a theme color:
docli generate --input cli-model.json --template cli-doc --theme '{"accent":"#007acc"}'
```

`--template` accepts a bundled id (`default`, `cli-doc`) or a pack directory;
`--theme` accepts a JSON object of string overrides.

The default `--html` directory is `site/cli` (`REQ-DOCLI-HTML-006`,
`REQ-DOCLI-CLI-005`). Omitting `--html` writes `site/cli/index.html`. HTML is
not written to stdout. With no `--markdown`, no Markdown file is written.
`docli show --markdown FILE --json` reports that file's size and hash.

Repeat `--input` to render multiple models in input order, for example
`docli generate --input alpha.json --input beta.json --html site/cli --json`.
Multiple inputs write flat `<slug>.html` pages and an `index.html` page with
static cards and subcommand links. Use `--index-name FILE_NAME` and
`--index-title TEXT` to customize the index, or `--no-index` to omit it.
`docli show --html site/cli [--index-name FILE_NAME] --json` reads the index
and reports sizes and hashes for it and its pages under `data.artifacts`.
A multi-input `generate --json` response lists ordered `pages`, an `index`
record, and `outputs`. One model still writes
`index.html` and retains its original response. Use `-` for stdin at most once.
Duplicate names or page slugs, collisions with the selected index, empty slugs,
and Markdown with multiple inputs are rejected before writing. Preview follows
the same layout.

For one model, `--html-file out/reference.html` writes exactly that file;
`docli show --html-file out/reference.html --json` reports its size and hash.
`--html-file` cannot be combined with `--html`, `--preview`, or multiple inputs.

Use `--up-href URL` and `--up-label TEXT` to configure the page header link,
or `--no-up-link` to hide it. Relative references and `http`, `https`, and
`mailto` URLs are accepted. Multi-input pages link to the index by default;
with `--no-index` they link to `../` with the label `Documentation`.

For multiple inputs, pass `--cross-links` to add a header switcher linking the
generated CLI pages. The switcher stays available with `--no-index` and
`--no-up-link`; it is hidden unless requested and cannot be used with one input.

Cross-CLI `see_also` targets resolve against the exact names of models in the
same generation. Unresolved targets remain text and appear in JSON
`data.unresolved_links`; human output reports them on stderr. Pass
`--strict-links` to reject unresolved targets before writing any files.

To render committed tbls schema snapshots, use `--schema-dir schema` (files
at `schema/<database>/<engine>.tbls.json`) or repeat
`--schema <database>/<engine>=<FILE>`. A `--schema-membership FILE` TOML may
list `shared = ["table_name"]`; each listed table must appear in every engine
snapshot for that database. Unknown tbls fields are preserved. Schema-only
generation reads no stdin and writes `schema/index.html` and per-table pages,
without a CLI page. Non-JSON directory entries are returned in
`data.ignored`. The vendored tbls schema is pinned to v1.97.0. For example, with
the checked-in sc-runtime snapshots:

```sh
docli generate --schema widgets/sqlite=tests/fixtures/schema/widgets/sqlite.tbls.json \
  --schema widgets/mysql=tests/fixtures/schema/widgets/mysql.tbls.json \
  --schema widgets/postgres=tests/fixtures/schema/widgets/postgres.tbls.json \
  --schema-membership tests/fixtures/schema/widgets/membership.toml --html site/reference --json
```

When using a directory, include only databases intended for the same membership
file; alternatively copy the `widgets` fixture into a dedicated schema directory.
Schema pages work offline and show engine sections stacked when JavaScript is off.
The overview links related tables in a static diagram; release and removed-table
pages are available from the navigation. Schema and error pages use the selected
CLI template pack's theme. The CLI header links to the generated references.

Schema generation reports missing comments, unnamed constraints, missing
DDL or definitions, and missing history labels without changing the exit code.
Human-readable warnings are summarized on stderr by code, count, up to three locations, and fix. With `--json`, `data.warnings` is an array
of objects containing a stable `code`, logical `snapshot`, `table`, `field`, and
suggested `fix`; an empty array means none were found. Codes are
`DOCLI.SCHEMA.TABLE_COMMENT`, `DOCLI.SCHEMA.COLUMN_COMMENT`,
`DOCLI.SCHEMA.UNNAMED_CONSTRAINT`, `DOCLI.SCHEMA.DEFINITION`, and
`DOCLI.SCHEMA.NO_HISTORY_LABELS`. Snapshot names are logical paths; when
history is supplied they are prefixed by the release label. Empty definitions
are warned about; omitting a property required by the vendored tbls schema
remains an input validation error.

## Documenting a database schema

Treat schema snapshots as generated test artifacts. Keep migrations in source
control, test them against a fresh temporary database, and export the migrated
schema with the pinned tbls release. Commit the resulting
`schema/<database>/<engine>.tbls.json` files and a
`crates/schema/membership.toml` when tables are shared across engines. A drift
gate should regenerate each engine snapshot from its migrated test database
and compare it with the committed file; fail the test when they differ.

The sc-runtime template is a working example: its store membership tests open
the migrated SQLite, Postgres, and MySQL stores and compare their live schemas
with the membership file. `just tbls-install` installs the pinned tbls binary,
and `just schema-check` runs those tests in check mode. See the [SQLite test](https://github.com/randlee/sc-runtime/blob/e81aac9edb2d02d15c5c193b2f7a64ad2a864a55/template/crates/store-sqlite/tests/membership.rs)
and [`schema-check` task](https://github.com/randlee/sc-runtime/blob/e81aac9edb2d02d15c5c193b2f7a64ad2a864a55/template/Justfile) at sc-runtime develop `e81aac9`.

Render committed snapshots with `--schema-dir`, or pass individual files with
`--schema <database>/<engine>=<FILE>`. Add `--schema-membership` when the
shared-table list should be checked. In CI, compare a regenerated snapshot
directory with the checked-in one and gate breaking changes:

```sh
docli diff --kind schema --old schema --new "$GENERATED_SCHEMA" \
  --fail-on breaking --json
```

Use repeated `--schema-history <label>=<directory>` flags and
`--schema-label` to publish release-to-release history; `--html` selects the
output directory and `--json` returns the result envelope for CI logs.
`--fail-on unknown` also fails on changes whose compatibility needs review.

To include version history, pass older directories in chronological order and
label the current directory. Each directory has the same `<database>/<engine>.tbls.json`
layout. For example, the checked-in atm-core snapshots can be rendered with:

```sh
docli generate \
  --schema-history v1.2.0=fixtures/schema/atm-core/v1.2.0 \
  --schema-history v1.2.2=fixtures/schema/atm-core/v1.2.2 \
  --schema-history v1.4.2=fixtures/schema/atm-core/v1.4.2 \
  --schema-history v1.5.0=fixtures/schema/atm-core/v1.5.0 \
  --schema-history v1.6.0=fixtures/schema/atm-core/v1.6.0 \
  --schema-history v1.7.0=fixtures/schema/atm-core/v1.7.0 \
  --schema-dir fixtures/schema/atm-core/v1.7.2 --schema-label v1.7.2 \
  --html site/reference --json
```

The changes index lists each consecutive comparison newest first. Table and
column badges link to the changes, and the schema index lists removed tables.
Labels must be distinct safe names with distinct slugs; `index` and Windows
device names are reserved. `--schema-membership` applies only to the current
snapshot. Generated history is self-contained and works offline.

To add sc-error documentation to a generated site, repeat `--error-catalog`
for base catalogs and `--error-overlay` for adapter overlays, or use
`--error-catalog-dir` for a directory containing `*.errors.json` and
`*.overlay.json` files. The long flag names identify the two input shapes at
the call site. Directory mode reads only those filename patterns; other files
are ignored. docli validates both against its vendored sc-error schema and
rejects invalid inputs with `DOCLI.INPUT_INVALID`. It merges entries by code,
and writes `errors/index.html` plus one page per code. With `--html-file`,
`errors/` is written beside that file; existing files at those paths can be
overwritten. The index groups codes by crate and class and offers search and a
module filter. Generated CLI models include the merged `error_catalog` array in `#docli-data` (empty
when no catalog is supplied).

For example, from a docli checkout with a neighboring sc-compose checkout
containing its `docs/errors` catalogs and overlays:

```sh
docli generate --input fixtures/repos/docli.json --html out/docli \
  --error-catalog-dir ../sc-compose/docs/errors
```

The error reference includes an index and a page for each code. Overlay codes
marked as omitted show “varies by command” for the exit status. `raised_by`
and links from CLI pages to the `errors/` reference are not included.

`docli generate --dotnet-project path/to/export.csproj` executes that project.
`docli-dotnet project` builds and runs the csproj, and the host must write one
CliModel JSON document to stdout. Rust `docli` renders that JSON. The temporary
export file under the system temp directory is removed when `generate` finishes.
`--dotnet-project` is mutually exclusive with any `--input`. The helper is not
published: put `docli-dotnet` on `PATH`, or build `dotnet/Docli.sln` in a docli
checkout using the .NET 10 SDK:

```sh
dotnet build dotnet/Docli.sln -c Release
```

`DOCLI_DOTNET_PROJECT_TIMEOUT_SECS` overrides the build-and-run deadline.

`CliModel.see_also` accepts local command targets (`cli` plus an optional
`command` path) and external HTTP(S) `href` values. Internal references resolve
against the exact CLI names in the current input set; missing targets remain
plain text and are reported as described above. An item may set `label`; by
default HTML and Markdown use its command path or URL. `resolved_href` is a
render-only field embedded in `#docli-data`, not valid input model data.

## Comparing schema versions

Compare two schema snapshot directories without rendering a CLI page:

```sh
docli diff --kind schema --old schema-before --new schema-after --json
```

The JSON result uses the standard version `"1"` envelope. `data.changes` is
sorted by path, attribute, operation, and rule id. `--fail-on breaking` exits
with `DOCLI.DIFF_GATE_FAILED` when any breaking change is present;
`--fail-on unknown` fails on breaking or unknown changes. Without a gate, the
command succeeds and reports the complete diff.

Named constraints match by name. Unnamed constraints (`-` or an empty name)
match by trimmed, uppercased type (underscores become spaces) and trimmed
definition counts, preserving internal definition whitespace and case. Adding
or removing duplicate constraints is reported once per extra occurrence.
For unnamed constraints, one surplus old and one surplus new definition of the same type are paired as a single unknown modification. Larger or cross-type surplus sets stay as additions and removals because their pairing is ambiguous. Unnamed changes use `-` as the path segment for both `-` and empty constraint names.
Snapshot validation errors name files relative to an opened schema directory.
If the directory itself cannot be opened, `details.file` preserves the path
supplied to the command. Constraint changes without a classified rule are reported as
`SCHEMA.OTHER` with unknown compatibility.

Compatibility comes from these schema rules:

| Rule ID | Compatibility |
| --- | --- |
| `SCHEMA.DATABASE.ADDED` | `compatible` |
| `SCHEMA.DATABASE.REMOVED` | `breaking` |
| `SCHEMA.ENGINE.ADDED` | `compatible` |
| `SCHEMA.ENGINE.REMOVED` | `breaking` |
| `SCHEMA.TABLE.ADDED` | `compatible` |
| `SCHEMA.TABLE.REMOVED` | `breaking` |
| `SCHEMA.TABLE.TYPE_CHANGED` | `unknown` |
| `SCHEMA.COLUMN.ADDED_NULLABLE` | `compatible` |
| `SCHEMA.COLUMN.ADDED_DEFAULTED` | `compatible` |
| `SCHEMA.COLUMN.ADDED_REQUIRED` | `breaking` |
| `SCHEMA.COLUMN.REMOVED` | `breaking` |
| `SCHEMA.COLUMN.NULLABLE_RELAXED` | `compatible` |
| `SCHEMA.COLUMN.NULLABLE_TIGHTENED` | `breaking` |
| `SCHEMA.COLUMN.TYPE_CHANGED` | `unknown` |
| `SCHEMA.COLUMN.DEFAULT_CHANGED` | `unknown` |
| `SCHEMA.COLUMN.COMMENT_CHANGED` | `compatible` |
| `SCHEMA.TABLE.COMMENT_CHANGED` | `compatible` |
| `SCHEMA.INDEX.ADDED` | `compatible` |
| `SCHEMA.INDEX.REMOVED` | `compatible` |
| `SCHEMA.INDEX.MODIFIED` | `compatible` |
| `SCHEMA.UNIQUE.ADDED` | `breaking` |
| `SCHEMA.UNIQUE.REMOVED` | `compatible` |
| `SCHEMA.CONSTRAINT.ADDED` | `breaking` |
| `SCHEMA.CONSTRAINT.REMOVED` | `compatible` |
| `SCHEMA.CONSTRAINT.MODIFIED` | `unknown` |
| `SCHEMA.TRIGGER.ADDED` | `unknown` |
| `SCHEMA.TRIGGER.REMOVED` | `unknown` |
| `SCHEMA.TRIGGER.MODIFIED` | `unknown` |
| `SCHEMA.OTHER` | `unknown` |

## HTML templates

Bundled packs are `default` and `cli-doc`. Discover them with
`docli templates list` (`show` and `validate` take a pack id or a directory).
`_skeleton` is a starter you copy; `docli templates list` does not include it.
`templates/html/fancytree-nav` and `templates/html/quarto-docs` are optional
on-disk packs; pass their directory to `--template`.

- [Authoring a pack](docs/templates/AUTHOR.md)
- [Agent preview workflow](docs/templates/AGENT-PREVIEW.md)

## Candidate repo verification

CI uses checked-in JSON under `fixtures/repos/` (see `tests/repo_fixtures.rs`).
To regenerate those models from live clap trees and run `generate` / `show` in
**docli**, **atm-core**, **sc-compose**, and **sc-observability** (contract
smoke only — no sc-observability CLI model):

```sh
./scripts/verify-candidate-repos.sh
```

The script runs `docli … --json` and requires `ok: true`. On failure it prints
the envelope `code`, `message`, and `suggested_action` (per **creating-ai-clis**
/ `REQ-DOCLI-CLI-003`), not a silent exit.

Set `DOCLI_ROOT` to override the docli checkout (default: repo root). Consumer
paths resolve in order: the env var, `../<repo>` next to docli, then
`~/Documents/github/<repo>`. Use `DOCLI_SKIP_GEN_FIXTURES=1` to skip
`gen-fixtures` and run `generate` / `show` against committed JSON only.

By default the script runs `cargo build --release` and uses
`target/release/docli` (pre-publish). After `cargo install sc-docli`, set
`DOCLI_BIN` to that binary or to the command name on `PATH`
(`DOCLI_BIN=docli` or `DOCLI_BIN="$(command -v docli)"`). That skips the
release build. `gen-fixtures` still builds from this checkout unless
`DOCLI_SKIP_GEN_FIXTURES=1`.

Committed JSON rules, including `DOCLI_REFRESH_FIXTURES`, are the
[Fixture policy](docs/requirements.md#fixture-policy) in `docs/requirements.md`.

Override checkout paths with `ATM_CORE_ROOT`, `SC_COMPOSE_ROOT`, and
`SC_OBSERVABILITY_ROOT`. Optional Rust test:

```sh
DOCLI_LIVE_CANDIDATE_REPOS=1 \
  ATM_CORE_ROOT=~/Documents/github/atm-core \
  SC_COMPOSE_ROOT=~/Documents/github/sc-compose \
  SC_OBSERVABILITY_ROOT=~/Documents/github/sc-observability \
  cargo test --test live_candidate_repos -- --nocapture
```

## The neutral model

`docli` consumes one JSON document describing a CLI command tree. It carries
no framework-specific concepts, so any adapter can emit it:

```json
{
  "name": "demo",
  "version": "1.0.0",
  "description": "A demo CLI",
  "long_description": "Longer text...",
  "usage": "demo [OPTIONS] <COMMAND>",
  "epilogue": "Trailing notes...",
  "options": [
    {"name": "output", "long": "--output", "short": "-o", "value_name": "PATH",
     "help": "Write output to PATH", "required": false,
     "default_value": null, "choices": ["json", "yaml"]}
  ],
  "arguments": [
    {"name": "config", "help": "Config file", "required": false}
  ],
  "subcommands": [],
  "sections": {"environment": [], "exit_codes": [], "error_codes": []},
  "see_also": []
}
```

Each `subcommands` entry is another command object of the same shape.

Field reference:

- **command**: `name`, `version`, `description`, `long_description`,
  `epilogue`, `usage`, `options`, `arguments`, `subcommands`, `sections`, `see_also`.
- **option**: `name`, `long`, `short`, `help`, `long_help`, `value_name`,
  `required`, `default_value`, `choices`, `min_values`, `max_values`.
- **argument**: `name`, `help`, `required`, `default_value`, `choices`.
- **see_also**: `cli`, `command`, `href`, `label`.
- **sections**: `environment` (`name`, `description`, `option`), `exit_codes`
  (`code`, `meaning`), and `error_codes` (`code`, `meaning`, `exit_code`).
  Every command emits all three arrays; unknown section and item keys are
  preserved for forward compatibility.

The bundled packs (`default`, `cli-doc`), the optional on-disk packs
(`fancytree-nav`, `quarto-docs`), and Markdown render nonempty sections in
Environment, Exit codes, Error codes order after arguments and options. The
built-in `docli` model lists its contract error and process exit codes in those
sections; search indexes their names, codes, and meanings.

## Language adapters

Rust adapters that only need `from_clap` and the model types can omit the
renderer dependencies:

```toml
[dev-dependencies]
sc-docli = { version = "0.5", default-features = false }
```

A model written by library version X renders with any `docli` binary from the
same `0.x` line or later. Since 0.3.0, models whose `sections` or `see_also`
have an incompatible shape or invalid content are rejected with
`DOCLI.INPUT_INVALID` naming the key.

### Rust (clap) — built in

`docli::clap_model::from_clap` maps a live `clap::Command` onto the model.
The command need not be built first; global options appear on each applicable
subcommand, while clap's generated `help` command is omitted.
The crate is published as `sc-docli`; its library is imported as `docli`:

```toml
[dependencies]
sc-docli = "0.3"   # `use docli::...` in code
```

For a CLI type that `main` can reach:

```rust
use clap::{Parser, CommandFactory};

#[derive(Parser)]
#[command(name = "demo", version, about)]
struct Demo { /* ... */ }

fn main() {
    let model = docli::clap_model::from_clap(&Demo::command());
    println!("{}", serde_json::to_string(&model).unwrap());
}
```

Pipe that JSON into `docli generate` (or write a hidden dump subcommand) and
regenerate on every release.

When the `Parser` type is private to a binary crate, nothing outside the crate
can call `Demo::command()`. Make `sc-docli` (and `serde_json`) a
dev-dependency and write the model from an ignored unit test next to the type:

```rust
#[cfg(test)]
mod docli_model {
    use clap::CommandFactory;

    /// Writes the clap tree as docli's model to the file `DOCLI_MODEL_OUT` names.
    #[test]
    #[ignore = "run on demand; needs DOCLI_MODEL_OUT"]
    fn dump() {
        let out = std::env::var_os("DOCLI_MODEL_OUT").expect("DOCLI_MODEL_OUT is set");
        let model = docli::from_clap(&super::Demo::command());
        let json = serde_json::to_string_pretty(&model).expect("model serializes");
        std::fs::write(out, json).expect("write model");
    }
}
```

```sh
DOCLI_MODEL_OUT="$PWD/target/demo.cli-model.json" \
  cargo test -- --ignored --exact docli_model::dump
docli generate --input target/demo.cli-model.json --html site/cli
```

clap's `possible_values` maps to `choices`,
`value_names` to `value_name`, and `num_args` to `min_values`/`max_values`.

### .NET (System.CommandLine)

The `dotnet/` solution contains a System.CommandLine adapter and the
`docli-dotnet` host used by `docli generate --dotnet-project`. It is built
from source and is not published to NuGet.

### Go (cobra) — planned

A Go adapter is not implemented; any adapter that emits the JSON above works.

Historical atm-core SQLite schema fixtures are documented in
[`fixtures/schema/atm-core/SOURCE.md`](fixtures/schema/atm-core/SOURCE.md).
The backfill script runs the tagged atm-core constructors and pinned tbls; it
requires a local atm-core checkout and does not connect to a live database.

## Output

Embedded JSON in generated pages uses HTML-safe escapes while retaining the
same decoded data. Custom packs receive those escaped JSON strings through
`model_json`, `search_json`, and `site_json`.


- HTML — one self-contained two-pane page per model: `index.html` for one,
  `<slug>.html` pages plus an index for several, or the exact `--html-file`
  path. Pages have a command tree, detail panel, hash routing, and search.
- Markdown — a flat offline reference for one input. Bundling Markdown with
  installers is not supported (REQ-DOCLI-MD-002 in `docs/requirements.md`).

## License

MIT
