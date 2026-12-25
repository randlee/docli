# docli Requirements

**Status**: Authoritative requirements baseline for this repository.  
**Applies to**: `docli`  
**Consumers**: `req-qa` (compliance), implementers, sprint plans.

**Hard requirements**: every `REQ-DOCLI-*` id with a requirement sentence in
this document is normative for **Phases A, B, D, E, and F** unless marked
**(later)**. Phase E requirements were implemented in the named sprints.
Use **MUST** / **MUST NOT** semantics when implementing or reviewing. Section 11
rows whose body is not yet written are traceability-only until the owning sprint
lands the normative sentence in this file (Phase B bodies for **b.7–b.11** are
in sections 6, 8, and 9).

**Source of truth (product)**

- This file — requirement ids and acceptance criteria
- [`architecture.md`](architecture.md) — ADRs and `ARCH-RULE-*` (validated by `arch-qa`)
- `src/schema.rs` — input model fields for `REQ-DOCLI-INPUT-*`
- `fixtures/contract/` — rendered HTML/Markdown byte lock for `REQ-DOCLI-GEN-*`

**QA validation (`req-qa`)**

1. Read this file, [`architecture.md`](architecture.md), and
   [`plans/project-plan.md`](plans/project-plan.md) before analysis.
2. Map each in-scope deliverable and acceptance criterion to one or more
   `REQ-DOCLI-*` ids (cite `requirements.md` line or section).
3. Map structural boundaries to `ADR-*` / `ARCH-RULE-*` in `architecture.md`
   (arch-qa primary; req-qa flags cross-doc conflicts).
4. **FAIL** on missing deliverables, unverifiable acceptance, or contradiction
   between sprint docs and these baselines.
5. External skill rules apply where cited (see `REQ-DOCLI-NORM-001`); skill text
   lives under `.claude/skills/creating-ai-clis/`.

**Mandatory CLI design basis**: the **creating-ai-clis** skill supplied for this
project (vendored at `.claude/skills/creating-ai-clis/`, from
`synaptic-canvas/packages/sc-ai-cli`). The `docli` and `cargo docli` binaries,
their `--json` envelope, typed actionable errors, and `generate` / `show`
readback pair MUST conform to that skill and its references (`core-contract.md`,
`error-contracts.md`, `mcp-compatibility.md`, `simulation-and-auditability.md`
where applicable). This file names stable requirement ids and docli-specific
product scope; it does not replace the skill.

Phase A is Rust only. Go, .NET, and Python stay in the contract so later phases match the same bytes and the same CLI envelope, and they are not Phase A deliverables.

## 1. Purpose And Scope

`docli` is a build tool that generates CLI documentation. It converts a
neutral command-tree description into a self-contained two-pane HTML reference
and a Markdown manual, mechanically and deterministically. Reference pages are
generated, never hand-authored.

Callers extract the command tree from their own CLI framework and hand `docli`
the neutral model. `docli` does not parse rendered `--help` text, and it is
not a site framework or a theme library.

## 2. Phases

| Phase | Closes | Does not close |
|---|---|---|
| A | Rust library, `docli` CLI, `cargo docli`, clap adapter, HTML and Markdown renderer, `generate` / `show` envelope, and `fixtures/contract/` produced by that Rust tool | Go, .NET, Python, crates.io publish, MCP wrapper |
| D | REQ-DOCLI-NET-002: host FromCommand JSON, the tool's own docli-dotnet model JSON, and Rust docli generate --input HTML | a .NET HTML or Markdown renderer, a template-engine port, Go, Python, MCP, NuGet publish, and a tool that walks a third-party app |
| E (implemented) | Phase E model, renderer feature, multi-CLI sites and links as assigned in [the Phase E plan](plans/phase-e/README.md) | database schema documentation (Phase F), other language renderers |
| Later | `REQ-DOCLI-GO-001`, `REQ-DOCLI-PY-001`, the renderer sentence of `REQ-DOCLI-NET-001`, `REQ-DOCLI-PRODUCT-004`, `REQ-DOCLI-GEN-003`, and `REQ-DOCLI-MD-002`. The crates.io upload (`cargo publish`) stays a maintainer step after publish-readiness | — |

Phase A acceptance is the Rust rows in the sections below. A later-phase id is not a Phase A gap.

## 3. Product Definition

Rust is the reference implementation. Go, .NET, and Python are later peer
implementations of the same generator and the same command contract.

- `REQ-DOCLI-PRODUCT-001`: the Rust implementation is a library and a
  command-line tool (`docli` and `cargo docli`). The crates.io package is
  versioned under semver `0.x` until `CHANGELOG.md` declares a stable
  API. Package metadata MUST include `description`, `license`, `repository`,
  `readme`, and `keywords`. Published sources MUST include `templates/html/`
  so `include_dir!` embeds `default` and `cli-doc` when a user runs
  `cargo install sc-docli`; that install MUST NOT read those packs from disk.
  After publish, `cargo install sc-docli` is the primary install (commands on PATH remain `docli` and `cargo-docli`).
  `cargo publish` runs only after this work merges to `develop`
  (`docs/release-first-crates-io.md`). Publish-readiness means
  `cargo publish --dry-run` succeeds and `cargo package --list` includes
  `README.md`, `LICENSE`, the template packs, and the fixtures the tests
  read.
- `REQ-DOCLI-PRODUCT-002`: a Rust project runs the tool in either of two ways,
  and both ways perform the same operations:
  - CLI: `docli <command> [flags]`
  - Cargo: `cargo docli <command> [flags]` (a `cargo-docli` binary; arguments
    after `cargo docli` match `docli`)
- `REQ-DOCLI-PRODUCT-003`: a Rust build script or test can call the library
  in-process (`from_clap` plus the HTML and Markdown renderers, and the
  `generate` / `show` operations) and get the same artifacts and the same
  result data the CLI would emit.
- `REQ-DOCLI-PRODUCT-004` (later): Go, .NET, and Python implementations
  generate the same HTML and Markdown from the same neutral model, and expose
  the same `generate` and `show` commands, flags, exit codes, and JSON envelope:
  - Go: a `docli` command
  - .NET: a `dotnet docli` tool
  - Python: a `docli` console script and `python -m docli`

The tool runs in CI and release pipelines. It is a local build tool, not a
service.

## 4. Neutral Input Model

The input is one JSON document describing a CLI command tree, carrying no
framework-specific concepts. Every implementation accepts this document.

- `REQ-DOCLI-INPUT-001`: a command carries `name`, `version`, `description`,
  `long_description`, `epilogue`, `usage`, `options`, `arguments`,
  `subcommands`.
- `REQ-DOCLI-INPUT-002`: an option carries `name`, `long`, `short`, `help`,
  `long_help`, `value_name`, `required`, `default_value`, `choices`,
  `min_values`, `max_values`.
- `REQ-DOCLI-INPUT-003`: an argument carries `name`, `help`, `required`,
  `default_value`, `choices`.
- `REQ-DOCLI-INPUT-004`: input is read from a file path or stdin (`-`).
- `REQ-DOCLI-INPUT-005`: unknown input fields are preserved for forward
  compatibility. Implementations still render the known fields the same way.

## 5. Language Adapters

Each language adapter walks its native command definition and emits CliModel JSON. Phase D's .NET adapter does not render. HTML and Markdown bytes for that JSON come from the Rust generator.

- `REQ-DOCLI-RUST-001`: Rust maps a live `clap::Command` through
  `docli::from_clap`. clap's `possible_values` map to `choices`,
  `value_names` to `value_name`, and `num_args` to `min_values`/`max_values`.
- `REQ-DOCLI-RUST-002`: the clap adapter excludes auto-injected
  `--help`/`--version` and the generated `help` subcommand, includes ancestor
  global options on applicable subcommands, and preserves clap's command path
  in usage. Usage ordinarily matches clap's `--help` output, including
  required parent arguments and configured binary names. Known exceptions are
  `flatten_help` (which changes usage formatting, including a trailing `...`
  and continuation indentation) and multicall applets with their own
  `bin_name`. An applet whose name equals the root `bin_name` and an
  `override_usage` beginning with that name are covered by the adapter's
  parity handling. Multicall root usage is not a parity guarantee: clap help
  prints `Usage: <COMMAND>`, while the model keeps the built root usage (for
  example, `Usage: box <COMMAND>`). clap dispatches `argv[0]` as an applet, so
  a same-named root applet follows applet help (BusyBox style), and an
  unmatched root name returns `InvalidSubcommand`.
  The adapter builds a clone so built and unbuilt commands produce the same
  model; an application-defined `help` subcommand is retained when
  help-subcommand support is disabled.
- `REQ-DOCLI-GO-001` (later): a Go adapter emits the same JSON from a cobra
  command tree, and the Go generator renders that JSON to the shared HTML and
  Markdown.
- `REQ-DOCLI-NET-001` (later): a .NET generator renders the neutral JSON to the shared HTML and Markdown. Phase D does not implement this sentence and does not close this id.
- `REQ-DOCLI-NET-002`: a library under `dotnet/` walks a `System.CommandLine.Command` and writes the snake_case JSON documented by `REQ-DOCLI-INPUT-001` through `REQ-DOCLI-INPUT-005` and `src/schema.rs` (`CliModel`, `OptionSpec`, `ArgumentSpec`, unknown fields preserved). Same JSON means the schema field set and snake_case names, not byte-identical output with `from_clap` for an arbitrary tree. A host app emits its own tree by calling `Docli.CommandLineAdapter.FromCommand`. The Rust command `docli generate --input <that-json>` writes the HTML. `--markdown` remains a flag on that same Rust command. The dotnet global tool command name is `docli-dotnet`. `docli-dotnet model` emits JSON for the command tree the tool owns. `docli-dotnet project` is an allowed JSON-only export-host command: it runs the .NET project named by `--project` and writes that host's CliModel JSON. It does not walk a third-party app without an export host and does not render HTML or Markdown. The Rust `docli` binary is the user-facing doc product for `generate` and `show`. This phase's tests and proofs invoke the built DLL or a local tool path, not a global install. `REQ-DOCLI-PRODUCT-004` stays later and must document NuGet install alongside `cargo install sc-docli`. Error ownership for this id: Rust `docli generate --input` and `docli generate --dotnet-project` failures use the existing section 9 `DOCLI.*` codes (ADR-003), including `DOCLI.USAGE`, `DOCLI.IO`, and `DOCLI.INPUT_INVALID`, and this requirement adds no codes. The dotnet tool is not the Rust version `"1"` envelope. Host `FromCommand` and library errors, including an exception from `DefaultValueFactory`, propagate unchanged from the adapter as specified in `docs/plans/phase-d/d3-commandline-walker.md`. Tool `Write` failures use the human stderr and exit semantics in the normative failure-mode table in `docs/plans/phase-d/d4-dotnet-tool-json.md` (sprint d.4); this baseline does not copy that table. `docli generate --dotnet-project` orchestrates `docli-dotnet project` to obtain CliModel JSON from a .NET export host; Rust `docli` remains the user-facing generate product.
- `REQ-DOCLI-PY-001` (later): a Python adapter emits the same JSON from the project's Python CLI definition (argparse, Typer, or click), and the Python generator renders that JSON to the shared HTML and Markdown.

## 6. HTML Output

These rules apply to every language implementation.

- `REQ-DOCLI-HTML-001`: output is a self-contained page (single file, inline
  CSS and JS, embedded data), hash-routed per command with readable slug
  anchors.
- `REQ-DOCLI-HTML-002`: layout is two-pane — an indented, collapsible command
  tree on the left and a detail panel on the right.
- `REQ-DOCLI-HTML-003`: the tree has indentation by depth, a selected
  highlight, a hover state, and expand/collapse carets (cli_doc-style).
  Activating a caret expands or collapses that node. Activating the command
  name selects it and leaves the expanded state unchanged.
- `REQ-DOCLI-HTML-004`: the detail panel shows description, usage, and an
  arguments/options table (name/short/value/required/default/choices/
  description).
- `REQ-DOCLI-HTML-005`: a search box filters commands and options. A match on
  a nested command or option stays visible, including its ancestor nodes.
- `REQ-DOCLI-HTML-006`: the default HTML directory is `site/cli`, which
  writes `site/cli/index.html`. The page's up-link (`../`) resolves to
  `site/index.html`. Callers pass `--html` explicitly in scripts, CI, and the
  test repos (atm-core, sc-compose, sc-observability all use `--html site/cli`).
  The default applies only when `--html` is omitted and `--preview` is not set
  (`REQ-DOCLI-CLI-012`). The resolved path is still reported in the `generate`
  envelope. The generator creates the directory when it is missing. **Implemented
  (e.7):** in a multi-input run the default header-link target is the index
  filename; with `--no-index` it remains `../`.
- `REQ-DOCLI-HTML-007`: the `default` HTML template pack is embedded in the
  binary from `templates/html/default/`. `html::render` MUST render that pack
  with its `theme_schema` defaults and MUST match `fixtures/contract/index.html`
  when the caller does not pass `--template`. The page MUST include
  `id="docli-default-pack"`, and that marker MUST be defined only in the
  default pack. Optional extra packs MAY live under `share/docli/templates`;
  they are not the source of `default`. A failure rendering the embedded
  default pack MUST surface from `ops::generate` as `DOCLI.INTERNAL`.
  `resolve_pack` MUST classify a filesystem read failure as `DOCLI.IO`. This
  requirement MUST NOT introduce a `DOCLI.TEMPLATE_*` code.
- `REQ-DOCLI-HTML-008`: the `cli-doc` HTML template pack is embedded in the
  binary from `templates/html/cli-doc/`. `docli templates list` MUST include
  it with `path` `embedded:cli-doc`. Rendering that pack MUST include layout
  markers that the `default` pack does not emit: two-column layout markup
  (`data-layout="two-column"`) and card option markup (`class="option-card"`).
  The page MUST stay one self-contained file (inline CSS and JS, no external
  stylesheet or script URL) and MUST embed `#docli-data` and `#docli-search`.
  `html::render` without `--template` MUST still use `default`
  (`REQ-DOCLI-HTML-007`).
- `REQ-DOCLI-HTML-009`: `templates/html/_skeleton/` is an author starter, not
  a bundled pack id. `docli templates validate` on that directory MUST succeed
  and report id `_skeleton`. `docli templates list` MUST NOT include a pack
  whose id is `_skeleton` or any other id that starts with `_`, including an
  extra pack installed under `share/docli/templates`. Copy the starter and
  change `id` before treating it as an installable extra.
- `REQ-DOCLI-HTML-010`: `docs/templates/AUTHOR.md` documents the ADR-004
  install layout (`default` and `cli-doc` embedded with `include_dir`;
  `quarto-docs` and `fancytree-nav` loaded from disk;
  `share/docli/templates` holds optional extra packs only) and the b.7
  `theme_schema` object form (`type`, `default`, and `description` on every
  key). `docs/templates/AGENT-PREVIEW.md` discovers `default` and `cli-doc`
  and previews them with `--template` and `--theme`. Those docs use Phase B
  requirement and sprint ids only.

- `REQ-DOCLI-SCHEMA-004` (f.2b): schema generation writes an offline index
  and per-table pages with engine-specific details, relations, search and
  JavaScript-free stacked engine sections. Outputs include sizes and hashes;
  the envelope reports database, table and engine counts. Coverage: `tests/schema_snapshot.rs::schema_pages_render_relations_and_details`.

- `REQ-DOCLI-SCHEMA-005` (f.2b): each schema page embeds the serialized
  SchemaSet and its logical href mapping without absolute input paths. Adding
  schema inputs does not alter CLI pages' embedded data. Coverage: `tests/schema_snapshot.rs::schema_pages_group_engines_and_are_independent_of_input_paths`.

- `REQ-DOCLI-SCHEMA-006` (f.4): ordered `--schema-history LABEL=DIR`
  snapshots and `--schema-label LABEL` for the current `--schema-dir` produce
  history pages, table and column badges, and removed-table tombstones. Labels
  are unique safe names with unique slugs. Labels must not be `index`,
  `changes`, or a reserved Windows device name, case-insensitively. Membership
  applies only to the current state. Schema page data contains labelled f.3 reports. Coverage: `tests/schema_history.rs::lifecycle_badges_and_removed_column_tombstones_are_scoped`.

- `REQ-DOCLI-SCHEMA-007` (f.4): consecutive schema comparisons are grouped
  Breaking, Unknown, Compatible, with rule id, path, before and after values,
  and links to current tables where present. The history index lists versions
  newest first with counts from those reports. Coverage: `tests/schema_history.rs::three_versions_match_diff_reports_and_show_readdition`.

- `REQ-DOCLI-SCHEMA-008` (f.2a; schema-page proof f.2b): all
  snapshot-derived text is escaped in its HTML context, and JSON embedded in
  every generated HTML script escapes `<`, `>`, `&`, U+2028 and U+2029 while
  preserving the original JSON value. Serialization failures are reported. Coverage: `tests/schema_snapshot.rs::schema_pages_escape_hostile_snapshot_values`.

## 7. Markdown Output

- `REQ-DOCLI-MD-001`: a flat Markdown reference with one section per command,
  including description, usage, arguments, and options.
- `REQ-DOCLI-MD-002` (later): the Markdown manual is distributed with each
  language's installer for offline use.

## 8. Generation Guarantees

- `REQ-DOCLI-GEN-001`: output is deterministic and mechanically generated from
  the command model. The same input bytes produce the same HTML bytes and the
  same Markdown bytes on every run.
- `REQ-DOCLI-GEN-002`: consumers regenerate both outputs on every release; CI
  rejects missing or stale outputs.
- `REQ-DOCLI-GEN-003` (later): Go, .NET, and Python match the fixture corpus
  Phase A writes. `fixtures/contract/` holds input models plus the HTML and
  Markdown produced by the Rust tool. Phase A fails CI when the Rust renderer
  drifts from those fixtures. Later implementations fail CI when their bytes
  differ from the same files.

### Fixture policy

CI (`cargo test`, including `tests/repo_fixtures.rs`) reads only the committed files `fixtures/repos/atm-core.json` and `fixtures/repos/sc-compose.json`.

`fixtures/repos/sc-observability.json` is not a file in this repository. sc-observability has no clap `Command` to capture.

`./scripts/verify-candidate-repos.sh` has three modes:

1. `DOCLI_SKIP_GEN_FIXTURES=1` — do not run `gen-fixtures`. `generate` and `show` use the committed JSON. This is the pre-publish proof command. When `DOCLI_REFRESH_FIXTURES` is also set, skip still wins and the script does not write fixtures.
2. Default (neither flag set) — snapshot `fixtures/repos/*.json`, run `gen-fixtures`, and diff against the snapshot. If the bytes differ, call `restore_committed_fixtures`, print the diff, and exit non-zero. The script does not leave a dirty fixture behind.
3. `DOCLI_REFRESH_FIXTURES=1` (and skip unset) — write the captured JSON over the committed files. That write is a reviewed pull request. It is not the proof command.

Live capture may differ from committed JSON when upstream help text is empty. That difference is a refresh pull request, not a silent verify success.

When `DOCLI_BIN` is unset, the script builds `target/release/docli` with `cargo build --release` and uses that binary. That is the pre-publish default. After `cargo install sc-docli`, set `DOCLI_BIN` to the installed path, or to the bare command name `docli` so `PATH` is searched (`DOCLI_BIN=docli` or `DOCLI_BIN="$(command -v docli)"`). A set `DOCLI_BIN` skips `cargo build --release`. `gen-fixtures` still runs via `cargo run` in this checkout unless `DOCLI_SKIP_GEN_FIXTURES=1`.

## 9. CLI Contract

The machine contract is primary. Human output is a presentation of the same
result. Section 9 implements the mandatory **creating-ai-clis** skill (see header):
read `.claude/skills/creating-ai-clis/SKILL.md` and
`references/core-contract.md` / `references/error-contracts.md` before changing
CLI behavior. Every command has a stable operation name, a request model, a
response model, `--json`, and one envelope for success and failure. Failures
must expose `kind`, stable `code`, structured `details`, and `suggested_action`
so automated callers (and wrapper scripts) can recover without guessing. Request
and response types live outside the CLI entrypoint so a later MCP wrapper can
call the same operations without reshaping the payload.

- `REQ-DOCLI-NORM-001`: `docli` CLI contract changes are invalid unless they
  remain conformant with the in-repo **creating-ai-clis** skill and references.

There is no interactive prompt. JSON mode emits no color, progress, or
prompts.

- `REQ-DOCLI-CLI-001`: every command accepts a global `--json` flag. With
  `--json`, stdout is only the envelope, on success and on failure. Exit
  status is still non-zero on failure.
- `REQ-DOCLI-CLI-002`: the envelope is the same shape for every command:

```json
{
  "version": "1",
  "ok": true,
  "data": {},
  "error": null
}
```

  `version` is the string `"1"`. `data` and `error` are always present.
  Success sets `ok` true, `data` to the response, and `error` null. Failure
  sets `ok` false, `data` null, and `error` to the error object.
- `REQ-DOCLI-CLI-003`: `error` carries `kind`, `code`, `message`, `details`,
  `suggested_action`, and `docs`. This matches sc-ai-cli actionable error
  guidance: callers must be able to branch on `kind`/`code` and act on
  `suggested_action` without parsing prose-only stderr. `kind` is one of
  `validation`, `not_found`, `dependency`, or `internal`. `code` is one of the
  stable strings below. `details` is an object. `docs` is a string or null.
  Codes are stable:

  | Code | Kind | When |
  |---|---|---|
  | `DOCLI.USAGE` | `validation` | unknown command or invalid flags |
  | `DOCLI.INPUT_INVALID` | `validation` | model JSON is missing, empty, or does not match the input model; also committed error catalogs, overlays, and tbls schema inputs that cannot be read or validated; empty, non-UTF-8, or non-CliModel stdout from `docli generate --dotnet-project`; and a `docli-dotnet project` exit 2 whose stderr reports an empty or invalid JSON export |
  | `DOCLI.INPUT_NOT_FOUND` | `not_found` | `--input` path does not exist |
  | `DOCLI.OUTPUT_NOT_FOUND` | `not_found` | `show` was asked for an artifact that is not on disk |
  | `DOCLI.IO` | `dependency` | reading or writing a file failed; also a missing `docli-dotnet` tool, a failure to start `docli-dotnet` or `dotnet`, a `docli-dotnet project` child that exceeds the project deadline, or a non-zero `docli-dotnet project` exit other than exit 2 whose stderr reports an empty or invalid JSON export |
  | `DOCLI.TEMPLATE_INVALID` | `validation` | a template pack manifest or template does not compile |
  | `DOCLI.TEMPLATE_NOT_FOUND` | `not_found` | `--template` names a pack id that is not bundled or installed |
  | `DOCLI.INTERNAL` | `internal` | an unexpected failure |

- `REQ-DOCLI-CLI-004`: exit codes are `0` success, `2` validation, `3` not
  found, `4` dependency, `1` internal. `--help` and `--version` exit `0` and
  stay human-readable.
- `REQ-DOCLI-CLI-005`: `generate` is the mutating build operation.
  - Request: exactly one model source. `--input` is a file path or `-`
    (default `-`, which reads stdin). `--dotnet-project CSPROJ` is the other
    source: Rust runs `docli-dotnet project` and renders that export host's
    CliModel JSON. Passing a non-stdin `--input` together with
    `--dotnet-project` is `DOCLI.USAGE`. `--html DIR` (default `site/cli` when
    `--preview` is omitted), optional `--markdown FILE` (no default; omitted
    means no Markdown file). `--template`, `--theme`, and `--preview` are
    `REQ-DOCLI-CLI-012`.
  - It renders HTML from the model and writes `DIR/index.html`. It renders
    Markdown only when `--markdown` is set, and writes that file. Parent
    directories are created as needed.
  - Response `data` includes `operation` (`"generate"`), `input` (`"stdin"`
    or the path), `model_name`, `html_dir` (the resolved directory),
    `preview_dir` (that directory when `--preview` is set, otherwise null),
    and `outputs` (each written artifact's `kind`, `path`, `bytes`, and
    `sha256`).
  - `--json` writes the files and prints the envelope. It does not print the
    page on stdout.
  - A failed write after another output was already written is `ok: false`
    with `DOCLI.IO`. `error.details.outputs_written` lists the artifacts
    that were written.
  - `--dotnet-project` failures reuse section 9 codes and add none. Empty,
    non-UTF-8, or non-CliModel export stdout is `DOCLI.INPUT_INVALID`
    (`details` is `{ "cause" }`). The same code applies when `docli-dotnet
    project` exits 2 and stderr reports an empty or invalid JSON export.
    A missing `docli-dotnet`, a failure to start `docli-dotnet` or `dotnet`,
    a child that exceeds the project deadline, or any other non-zero child
    exit is `DOCLI.IO` (`details` is `{ "cause" }`).
- `REQ-DOCLI-CLI-006`: `show` is the readback for `generate`.
  - Request: at least one of `--html DIR` or `--markdown FILE`.
  - Response `data` includes `operation` (`"show"`) and `artifacts` with the
    same `kind`, `path`, `bytes`, and `sha256` fields `generate` reports.
  - A missing requested artifact is `DOCLI.OUTPUT_NOT_FOUND`. `details`
    lists every requested artifact and whether it exists, so a partial set
    is visible.
- `REQ-DOCLI-CLI-007`: human-readable output uses only fields that `--json`
  also returns. Human `generate` with output paths prints each path, byte
  length, and sha256. Human `show` prints the same fields.
- `REQ-DOCLI-CLI-008`: every stable error code in the table below **MUST**
  have integration coverage in `tests/error_contract.rs` that asserts:
  - exit code per `REQ-DOCLI-CLI-004`
  - envelope shape per `REQ-DOCLI-CLI-002` (`data: null` on failure)
  - `error.message` and `error.suggested_action` are non-empty strings agents
    can act on without parsing stderr
  - `error.details` matches the schema row for that code
- `REQ-DOCLI-CLI-009`: with `--json`, failures **MUST** emit exactly one JSON
  envelope on stdout. Contract fields **MUST NOT** appear only on stderr.
  Human mode **MUST** print the same stable `DOCLI.*` code and recovery text on
  stderr via `ErrorBody`'s display format (code, message, suggested_action,
  optional cause).
- `REQ-DOCLI-CLI-010`: `cargo docli` **MUST** match `docli` exit status and
  stdout bytes for each error scenario exercised in `tests/error_contract.rs`
  (see `cargo_docli_matches_docli_error_envelopes` and extended cases).
- `REQ-DOCLI-CLI-011`: `docli templates` discovers and validates template packs.
  Subcommands are `list`, `show <ID|PATH>`, and `validate <PATH>`. Each accepts
  the global `--json` flag and returns a version `"1"` envelope.
  - `list` data includes `operation` (`"templates_list"`), `install_root`
    (optional extra packs at `<prefix>/share/docli/templates`), and `templates`.
    Each template has `id`, `name`, `version`, and `path`. The embedded
    `default` pack is always listed. Its `path` is `embedded:default`. The
    embedded `cli-doc` pack is listed as `embedded:cli-doc`
    (`REQ-DOCLI-HTML-008`). `default` and `cli-doc` are embedded with
    `include_dir`; the in-repo `quarto-docs` and `fancytree-nav` packs are
    loaded from disk when selected by path. A pack id that starts with `_`, including
    `_skeleton`, is omitted (`REQ-DOCLI-HTML-009`). Extra
    directories that fail to load are omitted; `validate` reports that failure.
    A missing install root is an empty extra list.
  - `show` data includes `operation` (`"templates_show"`), `id`, `manifest`
    (including `id` and `version`), `theme_schema`, and `example_generate_argv`
    (`docli generate --input model.json --preview --template default --theme {"accent":"#007acc"}`).
    A selector with a path separator, an absolute path, or an existing path is a pack directory.
    Any other selector is a pack id (embedded, then `<install_root>/<id>`).
  - `validate` success data includes `operation` (`"templates_validate"`),
    `id`, `path`, and `valid` (`true`).
  - A filesystem pack whose manifest or templates do not compile is
    `DOCLI.TEMPLATE_INVALID` (kind `validation`, exit `2`). `details` is
    `{ "cause": "..." }`. `suggested_action` names `templates validate`.
    A filesystem read failure stays `DOCLI.IO` (`REQ-DOCLI-HTML-007`).
  - `cargo docli templates list --json` matches `docli templates list --json`
    stdout bytes (`cargo_docli_templates_list_matches_docli`).
  - An unknown pack id is `DOCLI.TEMPLATE_NOT_FOUND` (`REQ-DOCLI-CLI-012`).
- `REQ-DOCLI-CLI-012`: `generate` accepts `--template ID|PATH`, `--theme JSON`,
  and `--preview`.
  - `--template` selects a bundled pack id, an installed extra id under
    `share/docli/templates`, or a pack directory. Omitted means the embedded
    `default` pack. A selector with a path separator, an absolute path, or an
    existing path is a directory. Any other selector is a pack id.
  - `--theme` is a JSON object whose values are strings. Those keys override
    the pack's `theme_schema` defaults. Invalid JSON, a non-object, or a
    non-string value is `DOCLI.INPUT_INVALID`. `details` is `{ "cause" }`.
  - `--preview` writes `index.html` under a temporary directory named
    `docli-preview-{pid}-{nanos}-{seq}` (the process id, a nanosecond timestamp,
    and a per-process call counter, inside the system temp directory). Success
    `data.html_dir` and `data.preview_dir` are both that directory. This mode
    does not write `site/cli`.
  - `--preview` and `--html` together are `DOCLI.USAGE`.
  - Neither `--preview` nor `--html` resolves HTML output to `site/cli`
    (`REQ-DOCLI-HTML-006`). `data.preview_dir` is null.
  - An unknown template id is `DOCLI.TEMPLATE_NOT_FOUND` (kind `not_found`,
    exit `3`). `details` is `{ "template": "<id>" }`. A missing pack directory
    stays `DOCLI.IO` (`REQ-DOCLI-HTML-007`).
  - The embedded `default` pack with no `--theme`, written with explicit
    `--html`, matches `fixtures/contract/index.html`. Passing `--template
    default` without `--theme` matches those same bytes.

### Error code inventory (normative)

| Code | Exit | `kind` | `details` (required keys) | Covered by |
|------|------|--------|---------------------------|------------|
| `DOCLI.USAGE` | 2 | `validation` | `{ "cause" }` | `docli_usage_unknown_command_json`, `docli_usage_invalid_flag_json`, `docli_usage_show_without_paths_json`, `docli_usage_show_without_paths_human`, `docli_usage_preview_with_html_json` |
| `DOCLI.INPUT_INVALID` | 2 | `validation` | `{}` or `{ "cause" }`; committed catalog, overlay, and schema input failures use `{ "cause", "file", "key", "detail" }`, with `cause` equal to `detail`; implemented e.3b/e.8 semantic or shape errors: `{ "command_path", "kind", "message" }`; implemented e.9a strict links: `{ "unresolved_links" }` | `docli_input_invalid_parse_error_json`, `docli_input_invalid_empty_file_json`, `docli_stdin_empty_is_input_invalid`, `docli_input_invalid_human`, `docli_input_invalid_theme_json`, `docli_input_invalid_dotnet_project_stdout_json`, `docli_input_invalid_dotnet_project_exit_empty_json`, `docli_input_invalid_dotnet_project_exit_parse_json`; implemented e.3b/e.8 model shape/semantic error-contract families and e.9a strict-link error-contract family |
| `DOCLI.INPUT_NOT_FOUND` | 3 | `not_found` | `{ "path" }` | `docli_input_not_found_json`, `docli_input_not_found_human` |
| `DOCLI.OUTPUT_NOT_FOUND` | 3 | `not_found` | `{ "artifacts": [{ "path", "exists" }] }` | `docli_output_not_found_single_html_json`, `docli_output_not_found_html_and_markdown_json`, `docli_output_not_found_human` |
| `DOCLI.IO` | 4 | `dependency` | `{ "cause" }`; optional `{ "outputs_written" }` after partial write | `docli_io_generate_html_dir_not_writable_json`, `docli_io_generate_partial_write_lists_outputs_written_json`, `docli_io_show_unreadable_index_json`, `docli_io_show_unreadable_index_human`, `docli_io_dotnet_project_subprocess_failure_json`, `docli_io_dotnet_project_non_validation_exit_stays_io`, `dotnet_project_timeout_is_driven_by_controlled_wait` |
| `DOCLI.TEMPLATE_INVALID` | 2 | `validation` | `{ "cause" }` | `docli_template_invalid_validate_json`, `docli_template_invalid_validate_human` |
| `DOCLI.TEMPLATE_NOT_FOUND` | 3 | `not_found` | `{ "template" }` | `docli_template_not_found_unknown_id_json`, `docli_template_not_found_unknown_id_human`, `docli_templates_show_unknown_bundled_id_json` |
| `DOCLI.INTERNAL` | 1 | `internal` | `{ "cause" }` | `docli_internal_error_body_contract` |
| `DOCLI.DIFF_GATE_FAILED` | 2 | `validation` | `{ "summary", "report" }` | `schema_diff_breaking_and_unknown_gates` in `tests/error_contract.rs` |

Adding a new `DOCLI.*` code requires updating this table, `src/contract.rs`,
and a matching test in `tests/error_contract.rs` before merge. The project
timeout variant is additionally verified by the controlled child and clock test
`dotnet_project_timeout_is_driven_by_controlled_wait` in `src/ops.rs`; it is
not exercised through the CLI integration test because a real timeout depends on
process scheduling. Other `DOCLI.IO` scenarios retain integration coverage.

#### `REQ-DOCLI-CLI-016` — Schema completeness warnings

Successful schema generation reports actionable completeness warnings without changing
its exit status. JSON includes the complete `data.warnings` list with stable `code`,
logical `snapshot`, optional `table`, `field`, and `fix` fields. Human output
summarizes each code with its count, up to three locations, and suggested fix.
The stable codes are `DOCLI.SCHEMA.TABLE_COMMENT`, `DOCLI.SCHEMA.COLUMN_COMMENT`,
`DOCLI.SCHEMA.UNNAMED_CONSTRAINT`, `DOCLI.SCHEMA.DEFINITION`, and
`DOCLI.SCHEMA.NO_HISTORY_LABELS`. Hidden SQLite autoindexes do not produce
missing-definition warnings. Required input validation remains an error.

### 9.1 Phase E requirements

The following requirements were implemented by the named Phase E sprints. See
[the Phase E plan](plans/phase-e/README.md) for sequencing and validation.

- `REQ-DOCLI-LIB-001` (implemented, e.2): the `render` Cargo feature MUST be on by
  default, and an adapter-only `default-features = false` library MUST expose
  `schema`, `clap_model`, and `search` without pulling `include_dir`,
  `minijinja`, `sha2`, or `toml` (ADR-007).
- `REQ-DOCLI-INPUT-006` (implemented, closes e.8; contributions e.3a/e.3b): new model fields MUST default
  on deserialization and MUST be serialized by every emitter, including empty
  values, while old models without the reserved `sections` and `see_also` keys
  MUST load, validate and render, and an old model using either reserved key
  with incompatible shape or invalid content MUST fail with
  `DOCLI.INPUT_INVALID` naming that key (ADR-006).
- `REQ-DOCLI-INPUT-007` (implemented, e.3b): each command MUST accept fixed
  `sections` kinds `environment`, `exit_codes`, and `error_codes`, preserve
  unknown nested keys, and reject empty required values or duplicate names or
  codes with typed model-validation details.
- `REQ-DOCLI-RUST-003` (implemented, e.3a): `from_clap` MUST derive each visible
  argument's declared environment variable into the defining command's
  `environment` section, retaining the option reference and avoiding duplicate
  global entries.
- `REQ-DOCLI-HTML-011` (implemented, e.4): all four in-repo HTML packs (`default` and `cli-doc` embedded;
  `quarto-docs` and `fancytree-nav` disk-loaded) and Markdown MUST render nonempty fixed sections in Environment, Exit codes, Error codes
  order with escaped content, and search MUST find their names and codes.
- `REQ-DOCLI-CLI-013` (implemented, closes e.6; contribution e.5): `generate` MUST accept repeatable
  `--input` and write one flat `<slug>.html` per CLI plus an index named by
  `--index-name` and titled by `--index-title`, unless `--no-index` is set,
  while one input without new flags retains its existing output and envelope
  and invalid combinations or collisions fail before writing (ADR-008).
- `REQ-DOCLI-HTML-012` (implemented, e.6): the selected pack MUST render a
  self-contained, JavaScript-independent index of input-ordered summary cards
  containing only CLI name, version, description, top-level usage, and links
  to the page and its top-level subcommands, with a `#docli-site` block for
  `show` readback.
- `REQ-DOCLI-CLI-014` (implemented, e.7): `generate --html-file` and
  `show --html-file` MUST write and inspect the exact single-input file path,
  preserve real artifact hashes and reject conflicting options before writing.
- `REQ-DOCLI-HTML-013` (implemented, e.7): `--up-href`, `--up-label`, and
  `--no-up-link` MUST configure or remove the header link, preserve existing
  single-input defaults, use the index by default for multi-input, and reject
  conflicting flags and unsafe URL schemes.
- `REQ-DOCLI-INPUT-008` (implemented, e.8): each command MAY carry defaulted
  `see_also` entries that MUST validate mutually exclusive local/external
  targets and http(s) external URLs, preserve unknown nonreserved item keys,
  render local and external links in HTML, and render internal references as
  text and external URLs as links in Markdown.
- `REQ-DOCLI-CLI-015` (implemented, closes e.9a; contributions e.3b/e.8): `DOCLI.INPUT_INVALID` MUST
  retain the existing `{}` or `{cause}` details and human cause for parse/read
  failures, use `{command_path, kind, message}` for semantic or shape errors
  with kinds `empty_field`, `duplicate_name`, `duplicate_code`, `invalid_link`,
  and `invalid_shape`, and use `{unresolved_links}` for strict unresolved
  links, each item `{from, cli, command}` with a display-only space-joined
  source path, optional target CLI, and command-path array, with human-mode
  parse/read causes, model issue messages, and matching non-strict/strict
  unresolved-link diagnostics drawn from the same data.
- `REQ-DOCLI-HTML-014` (implemented, closes e.9b; contribution e.9a): `see_also` MUST resolve
  other-CLI targets within the current run, render unresolved targets as text
  and report them in `data.unresolved_links` only when nonempty (with no
  unresolved-link stderr when empty), fail before writes under `--strict-links`, and provide an optional input-ordered
  `--cross-links` switcher whose current CLI is marked as current.

The Phase E error variants retain the existing top-level version `"1"`
envelope, stable `kind`/`code`, actionable `suggested_action`, JSON-only stdout
in JSON mode, and the shared `ops` request/response seam for future MCP use.
`show` provides readback of written files and their hashes. The details variants
above describe distinct causes of the same input error, not separate CLI/MCP
payloads; `tests/error_contract.rs` remains the gate for each variant. This
local file renderer introduces no external service requiring a simulator.

## Phase F schema snapshot inputs

- `REQ-DOCLI-SCHEMA-001` (closes f.1): `generate` loads tbls JSON from `--schema-dir <DIR>` (`<database>/<engine>.tbls.json`) or repeatable `--schema <database>/<engine>=<FILE>`. Unknown tbls keys at every supported level are preserved. Snapshot `source` values are logical paths and contain no checkout or absolute root.
- `REQ-DOCLI-SCHEMA-002` (closes f.1): Inputs are validated against the vendored tbls v1.97.0 JSON Schema; unknown properties remain allowed. Database/engine names are 1–64 ASCII letters, digits, dot, underscore or hyphen; first and last characters are alphanumeric, `..` is forbidden, Windows device names are reserved case-insensitively, database names additionally reserve `index` and `changes`, and names are unique case-insensitively. Tables are unique per snapshot and relation targets must exist. Invalid explicit flag names return `DOCLI.USAGE`; invalid directory names and snapshot shape errors return `DOCLI.INPUT_INVALID` with `{cause,file,key,detail}`, where `file` is a forward-slash logical path relative to `--schema-dir`, `key` is a JSON Pointer, and `cause` preserves the 0.4.0 detail field. Validation completes before writes.
- `REQ-DOCLI-SCHEMA-003` (closes f.1): `--schema-membership <FILE>` is TOML with `shared = [table, ...]`, applied to each database. Every shared table exists in every engine snapshot; a bare membership name matches either an exact tbls table name or one unique schema-qualified name ending in `.<name>` (multiple matches are invalid); missing membership is `DOCLI.INPUT_INVALID` with file/key/detail. Engine-only tables remain valid.

Schema input alone does not read stdin or write a CLI page; it renders schema reference pages. With no schema flags, existing output is unchanged. Schema inputs and `--schema-dir` are mutually exclusive. Directory entries other than `*.tbls.json` are ignored and listed in the response's `ignored` field.

## Phase F schema comparison

- `REQ-DOCLI-DIFF-001` (closes f.3): `docli diff --kind schema --old <DIR> --new <DIR>` loads both directories through the f.1 schema input validator and returns a version `"1"` envelope containing a typed `DiffReport`. The report's labels are logical names and contain no filesystem roots. Changes sort by path, attribute, operation, then rule id; fields outside the documented comparison surface are ignored. Named constraints use name identity. Constraints named `-` or with an empty name are compared as multisets keyed by trimmed, uppercased type (with underscores changed to spaces) and trimmed definition, preserving internal whitespace and case. After identical pairs cancel, exactly one old and one new surplus of the same type produce one `SCHEMA.CONSTRAINT.MODIFIED` unknown change on attribute `def`; all other surplus shapes produce additions and removals. Unnamed changes use `-` as the path segment for both `-` and empty constraint names. If a schema root cannot be opened, `details.file` preserves the root path as supplied; validation errors for files inside an opened root use forward-slash paths relative to that root. Coverage: `tests/schema_diff_cli.rs::schema_diff_json_is_root_independent`.

- `REQ-DOCLI-DIFF-002` (closes f.3): The schema differ uses the sole rule table `src/diff/schema/rules.rs`. Each `Change` compatibility comes from its `RuleRow`. `--fail-on breaking` fails if breaking changes exist; `--fail-on unknown` fails if breaking or unknown changes exist. Failure uses `DOCLI.DIFF_GATE_FAILED` with `{summary,report}`. `Unknown` is never classified as compatible. A compared constraint addition, removal, or type change with no matching classified rule is reported as `SCHEMA.OTHER` with `unknown` compatibility, never dropped. Coverage: `tests/schema_diff_cli.rs::breaking_and_unknown_compatibility_gates_use_the_report_summary`.

## 10. Distribution

- `REQ-DOCLI-DIST-001`: every implementation is licensed MIT.

## 11. Requirement index

Use this table for traceability in QA findings (`source_refs` must cite ids).
Every `REQ-DOCLI-*` id in this repository is one row. The **Text** column points
to the normative section in this file (or notes **(later)** when no body exists
yet). Phase B execution sprints **b.7–b.11** landed template, CLI, and publish
bodies in sections 6, 8, and 9; the index row records ownership but is not a
substitute for those sections.

| ID | Summary | Text | ADR |
|----|---------|------|-----|
| `REQ-DOCLI-NORM-001` | CLI conforms to the vendored creating-ai-clis skill | text lands in sprint b.1 (section 9) | ADR-003 |
| `REQ-DOCLI-PRODUCT-001` | Rust library and CLI; crates.io metadata and bundled templates are publish-ready | section 3 | — |
| `REQ-DOCLI-PRODUCT-002` | `docli` and `cargo docli` perform the same operations | section 3 | ADR-001 |
| `REQ-DOCLI-PRODUCT-003` | In-process `ops`, `from_clap`, and render match the CLI | section 3 | ADR-001 |
| `REQ-DOCLI-PRODUCT-004` | Go, .NET, and Python peer implementations (later) | section 3 | — |
| `REQ-DOCLI-INPUT-001` | Command fields on the neutral model | section 4 | — |
| `REQ-DOCLI-INPUT-002` | Option fields on the neutral model | section 4 | — |
| `REQ-DOCLI-INPUT-003` | Argument fields on the neutral model | section 4 | — |
| `REQ-DOCLI-INPUT-004` | Input from a file path or stdin (`-`) | section 4 | — |
| `REQ-DOCLI-INPUT-005` | Unknown input fields are preserved | section 4 | — |
| `REQ-DOCLI-RUST-001` | `docli::from_clap` maps clap fields | section 5 | — |
| `REQ-DOCLI-RUST-002` | Clap adapter drops auto `--help`/`--version` and keeps usage paths | section 5 | — |
| `REQ-DOCLI-GO-001` | Go cobra adapter and generator (later) | section 5 | — |
| `REQ-DOCLI-NET-001` | .NET renderer stays later. Phase D does not close this id. | section 5 | — |
| `REQ-DOCLI-NET-002` | System.CommandLine tree to CliModel JSON; Rust renders | section 5 | ADR-005 |
| `REQ-DOCLI-PY-001` | Python adapter and generator (later) | section 5 | — |
| `REQ-DOCLI-SCHEMA-001` | tbls snapshot loading and unknown-key preservation | Phase F schema snapshot inputs | ADR-010 |
| `REQ-DOCLI-SCHEMA-002` | Snapshot shape and safe-name validation | Phase F schema snapshot inputs | ADR-010 |
| `REQ-DOCLI-SCHEMA-003` | Shared-table membership parity | Phase F schema snapshot inputs | ADR-010 |
| `REQ-DOCLI-SCHEMA-004` | Schema reference pages | section 6 | ADR-010 |
| `REQ-DOCLI-SCHEMA-005` | Embedded, path-independent snapshot data | section 6 | ADR-010 |
| `REQ-DOCLI-SCHEMA-006` | Schema history and badges | section 6 | ADR-011 |
| `REQ-DOCLI-SCHEMA-007` | Classified changes and links | section 6 | ADR-011 |
| `REQ-DOCLI-SCHEMA-008` | Safe embedded JSON | section 6 | ADR-012 |
| `REQ-DOCLI-DIFF-001` | Schema diff envelope and deterministic inputs | Phase F schema comparison | ADR-011 |
| `REQ-DOCLI-DIFF-002` | Rule classification and compatibility gates | Phase F schema comparison | ADR-011 |
| `REQ-DOCLI-HTML-001` | Self-contained single-file HTML with hash routes | section 6 | ADR-002 |
| `REQ-DOCLI-HTML-002` | Two-pane tree and detail layout | section 6 | ADR-002 |
| `REQ-DOCLI-HTML-003` | Indented tree, selection, and expand/collapse | section 6 | ADR-002 |
| `REQ-DOCLI-HTML-004` | Detail panel fields for arguments and options | section 6 | ADR-002 |
| `REQ-DOCLI-HTML-005` | Search keeps matching nested commands and ancestors | section 6 | ADR-002 |
| `REQ-DOCLI-HTML-006` | Default HTML directory is `site/cli`; implemented e.7 multi-input up link targets the index | section 6 | ADR-002 |
| `REQ-DOCLI-HTML-007` | Embedded `default` template pack; byte match without `--template` | section 6 | ADR-004 |
| `REQ-DOCLI-HTML-008` | `cli-doc` pack layout markers, still self-contained | section 6 | ADR-004 |
| `REQ-DOCLI-HTML-009` | `_skeleton` validates and is omitted from `templates list` | section 6 | ADR-004 |
| `REQ-DOCLI-HTML-010` | Author docs match the template pack schema | section 6 | ADR-004 |
| `REQ-DOCLI-MD-001` | Flat Markdown reference, one section per command | section 7 | — |
| `REQ-DOCLI-MD-002` | Markdown shipped with each language installer (later) | section 7 | — |
| `REQ-DOCLI-GEN-001` | Same input bytes produce the same HTML and Markdown bytes | section 8 | ADR-002 |
| `REQ-DOCLI-GEN-002` | Consumers regenerate on release; CI rejects stale output | section 8 (includes b.5 fixture-policy acceptance) | ADR-002 |
| `REQ-DOCLI-GEN-003` | Later languages match the Phase A fixture corpus (later) | section 8 | — |
| `REQ-DOCLI-CLI-001` | Global `--json`; stdout is only the envelope | section 9 | ADR-001, ADR-003 |
| `REQ-DOCLI-CLI-002` | Envelope version `"1"` with `ok`, `data`, and `error` | section 9 | ADR-003 |
| `REQ-DOCLI-CLI-003` | Actionable `error` object and stable `DOCLI.*` codes | section 9 | ADR-003 |
| `REQ-DOCLI-CLI-004` | Exit codes `0`, `2`, `3`, `4`, `1` by outcome | section 9 | ADR-003 |
| `REQ-DOCLI-CLI-005` | `generate` writes HTML under `--html` (default `site/cli`) | section 9 | ADR-001, ADR-003 |
| `REQ-DOCLI-CLI-006` | `show` readback of written artifacts | section 9 | ADR-001, ADR-003 |
| `REQ-DOCLI-CLI-007` | Human output uses only `--json` fields | section 9 | ADR-001, ADR-003 |
| `REQ-DOCLI-CLI-008` | Every stable code has `tests/error_contract.rs` coverage | text lands in sprint b.1 (section 9); test closure is sprint b.2 | ADR-003 |
| `REQ-DOCLI-CLI-009` | `--json` failures are one stdout envelope; human mode uses stderr | text lands in sprint b.1 (section 9); test closure is sprint b.2 (also cited by b.3) | ADR-003 |
| `REQ-DOCLI-CLI-010` | `cargo docli` matches `docli` exit and stdout on error scenarios | text lands in sprint b.1 (section 9); test closure is sprint b.2 | ADR-003 |
| `REQ-DOCLI-CLI-011` | `docli templates` list, show, and validate | section 9 | ADR-001 |
| `REQ-DOCLI-CLI-012` | `generate --template`, `--theme`, and `--preview` | section 9 | ADR-001 |
| `REQ-DOCLI-LIB-001` | Adapter-only library feature | §9.1 (e.2) | ADR-001, ADR-004, ADR-007 |
| `REQ-DOCLI-INPUT-006` | Model compatibility and complete emission | §9.1 (closes e.8; contributions e.3a/e.3b) | ADR-006 |
| `REQ-DOCLI-INPUT-007` | Fixed sections and validation | §9.1 (e.3b) | ADR-006 |
| `REQ-DOCLI-RUST-003` | clap environment derivation | §9.1 (e.3a) | ADR-006 |
| `REQ-DOCLI-HTML-011` | Render and search sections | §9.1 (e.4) | ADR-002, ADR-004, ADR-006 |
| `REQ-DOCLI-CLI-013` | Multi-input generation and index flags | §9.1 (closes e.6; contribution e.5) | ADR-001, ADR-008 |
| `REQ-DOCLI-HTML-012` | Static summary-card index | §9.1 (e.6) | ADR-002, ADR-004, ADR-008 |
| `REQ-DOCLI-CLI-014` | Exact HTML file path | §9.1 (e.7) | ADR-001, ADR-008 |
| `REQ-DOCLI-HTML-013` | Configurable header up link | §9.1 (e.7) | ADR-009 |
| `REQ-DOCLI-INPUT-008` | See-also model and local rendering | §9.1 (e.8) | ADR-002, ADR-006, ADR-009 |
| `REQ-DOCLI-CLI-015` | Input-invalid details variants | §9.1 (closes e.9a; contributions e.3b/e.8) | ADR-003, ADR-009 |
| `REQ-DOCLI-CLI-016` | Schema completeness warning contract | section 9 | — |
| `REQ-DOCLI-HTML-014` | Cross-CLI links and switcher | §9.1 (closes e.9b; contribution e.9a) | ADR-002, ADR-009 |
| `REQ-DOCLI-DIST-001` | MIT license | section 10 | — |
