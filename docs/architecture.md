# docli Architecture

**Status**: Authoritative design baseline for this repository.  
**Applies to**: `docli` implementation, reviews, and QA.  
**Consumers**: `arch-qa` (structural rules and ADRs), `req-qa` (cross-check with
[`requirements.md`](requirements.md)).

Sprint plans under `docs/plans/` add sequencing and deliverables. When a sprint
doc conflicts with this file or `requirements.md`, treat the conflict as a
**blocking** compliance failure until resolved.

Phase E decisions below are implemented; their owning sprints are recorded in
[the Phase E plan](plans/phase-e/README.md).

## System overview

`docli` is a deterministic build tool: neutral `CliModel` JSON in, HTML and/or
Markdown bytes out. Framework adapters (Rust: `from_clap`) produce the JSON;
renderers produce bytes; `ops` writes files, hashes artifacts, and returns the
version `"1"` envelope defined in [`requirements.md`](requirements.md) section 9.

Docli.CommandLineAdapter.FromCommand produces CliModel JSON and does not call html::render or markdown::render. Rust `docli generate --dotnet-project` runs `docli-dotnet project` to obtain that JSON from an export host and then renders it; the .NET tool does not render.

```text
  CliModel JSON ──► render (html/markdown) ──► bytes
        ▲                    ▲
        │                    │
   from_clap            search_index (HTML only)
        │
   caller / fixture

  argv ──► cli (hidden) ──► ops (generate | show | templates_*) ──► Envelope<T>
                │                    │
                │                    └──► render + filesystem I/O (+ pack resolve)
                └──► stdout envelope (--json) or human lines
```

| Layer | Module(s) | Responsibility |
|-------|-----------|----------------|
| Operations API | `src/ops.rs`, `src/contract.rs` | Stable integration boundary; I/O, hashing, envelopes; Accepted (e.2): `render` feature only |
| CLI transport | `src/cli.rs` (`#[doc(hidden)]`) | clap argv → ops; not for other crates; Accepted (e.2): `render` feature only |
| Render bytes | `src/render/` | `render(model) -> String`; no I/O, no envelope; Accepted (e.2): `render` feature only |
| Template packs | `src/templates/` | Embedded `default` and `cli-doc` packs; filesystem pack resolution; MiniJinja render; Implemented (e.6): optional index template and `render_index_pack`; Accepted (e.2): `render` feature only |
| Search index | `src/search.rs` | `SearchEntry`, `search_index`, `matching_anchors` |
| Input model | `src/schema.rs` | `CliModel`, `OptionSpec`, `ArgumentSpec` |
| clap adapter | `src/clap_model.rs` | `from_clap` |
| tbls schema snapshot input | `src/schema_snapshot.rs` | `SchemaSet`, `parse_snapshot`, `check_set` |

A later MCP wrapper calls `ops` directly — `generate`, `show`, and
`templates_list` / `templates_show` / `templates_validate` (no argv re-parse,
no JSON reshaping).

## Architecture Decision Records (ADRs)

Canonical ADRs live in **this file**. Copies under `docs/plans/phase-a/` are
historical sprint artifacts; **do not** treat them as a second source of truth.

| ID | Title | Status |
|----|-------|--------|
| [ADR-001](#adr-001--operations-are-the-library-boundary) | Operations are the library boundary | Accepted |
| [ADR-002](#adr-002--search-index-is-embedded-json) | Search index is embedded JSON | Accepted |
| [ADR-003](#adr-003--cli-contract-is-ai-first-normative) | CLI contract is AI-first normative | Accepted |
| [ADR-004](#adr-004--bundled-template-packs-are-embedded) | Bundled template packs are embedded | Accepted |
| [ADR-005](#adr-005--net-emits-climodel-json-rust-renders-html) | .NET emits CliModel JSON; Rust renders HTML | Accepted |
| [ADR-006](#adr-006--model-additions-are-backward-readable-and-forward-complete) | Model additions are backward-readable and forward-complete | Accepted (e.3a–e.8) |
| [ADR-007](#adr-007--renderer-is-an-optional-default-on-cargo-feature) | Renderer is an optional, default-on cargo feature | Accepted (e.2) |
| [ADR-008](#adr-008--a-multi-input-run-writes-a-flat-site) | A multi-input run writes a flat site | Accepted (e.5–e.7) |
| [ADR-009](#adr-009--cross-link-resolution) | Cross-link resolution | Accepted (e.7–e.9b) |
| [ADR-010](#adr-010--documentation-inputs-are-committed-snapshots) | Documentation inputs are committed snapshots | Accepted (f.1) |
| [ADR-011](#adr-011--schema-change-reports-are-typed-and-rule-classified) | Schema change reports are typed and rule-classified | Accepted (f.3) |
| [ADR-012](#adr-012--generated-reference-subtrees-share-building-blocks) | Shared reference-page building blocks | Accepted (f.2a) |

### ADR-010 — Documentation inputs are committed snapshots

**Status**: Accepted (f.1)
**Requirements**: `REQ-DOCLI-SCHEMA-001`, `REQ-DOCLI-SCHEMA-002`, `REQ-DOCLI-SCHEMA-003`

Docli consumes committed files produced by the consumer. For database schema documentation, tbls JSON is the single schema interchange format; no second schema format is planned. Producers own database creation, migration execution, tbls invocation and drift checks. Docli does not connect to a database, run migrations, invoke tbls or parse source code. Snapshot shape is checked with the vendored tbls JSON Schema, with `additionalProperties: false` removed so forward-compatible keys are preserved. Schema snapshot parsing and validation are adapter-side data logic and compile without `render`; filesystem reads stay in `ops`.

**Consequences**

- Schema names and unknown JSON values are preserved by the typed snapshot model.
- `InputError` is the shared file/key/detail error shape for committed catalog and schema inputs.
- f.1 records tbls v1.97.0 and the SHA-256 of the upstream schema in its fixture source note.

### ADR-001 — Operations are the library boundary

**Status**: Accepted  
**Requirements**: `REQ-DOCLI-PRODUCT-003`, `REQ-DOCLI-CLI-001`–`007`, `REQ-DOCLI-CLI-011`, `REQ-DOCLI-CLI-012`; implemented `REQ-DOCLI-LIB-001`, `REQ-DOCLI-CLI-013`, `REQ-DOCLI-CLI-014`

**Decision**

- `ops::generate`, `ops::show`, `ops::templates_list`, `ops::templates_show`,
  and `ops::templates_validate` are the **stable Rust API**. Request and
  response structs live in `src/ops.rs`.
- `docli` and `cargo-docli` binaries convert argv through `docli::cli`
  (`#[doc(hidden)]`): that module prints the envelope and calls `ops`. **`cli`
  is not a supported integration surface** for other crates.
- A later MCP wrapper calls `ops` directly. It does not re-parse CLI flags or
  reshape response JSON. The CLI envelope is `serde_json` of the same
  `Envelope<T>` the library returns. Error `code`, `details` shape, and
  `suggested_action` match `REQ-DOCLI-CLI-003`. MCP callers surface `ok: false`
  without flattening or dropping fields.
- `pub mod render` stays public. `html::render` and `markdown::render` remain
  `pub fn render(model: &CliModel) -> String`. That is a **second stable API**:
  document bytes only — no file writes, hashes, or envelopes. Callers needing
  paths, hashes, and errors use `ops`. `ops` calls render.
- **Amended by ADR-004:** `html::render` still takes only `&CliModel` and
  still returns `String`. The HTML body is the embedded `default` pack, not
  an inline string in `src/render/html.rs`. **Implemented ADR-007 amendment (e.2):**
  the operations and render boundaries are available only with `render`, which
  is enabled by default; adapter-only builds retain schema, clap adapter, and search.

**Consequences**

- Tests and integrators prefer `ops` or render functions, not `cli`.
- HTML body may evolve; render signatures stay stable unless a new ADR says otherwise.

### ADR-002 — Search index is embedded JSON

**Status**: Accepted  
**Requirements**: `REQ-DOCLI-HTML-005`, `REQ-DOCLI-GEN-001`; implemented `REQ-DOCLI-HTML-011`, `REQ-DOCLI-HTML-012`, `REQ-DOCLI-HTML-014`, `REQ-DOCLI-INPUT-008`

**Decision**

- The CLI page keeps `<script id="docli-data" type="application/json">` as the full
  `CliModel`. **Implemented (e.8, ADR-009):** that tag additionally carries a
  per-entry `resolved_href` render projection for nonempty `see_also`. Tree
  building and the detail panel read only that tag. With empty `see_also`, the
  projection adds no bytes beyond the separately intended empty model keys.
- Search is a second tag, `<script id="docli-search" type="application/json">`,
  holding `SearchEntry` values from `search_index`. The page **must not** rebuild
  the index from `docli-data` alone. Rust tests lock `matching_anchors` without a
  browser; embedded JSON is part of the HTML byte lock under `fixtures/contract/`.
- `SearchEntry`, `search_index`, and `matching_anchors` live in `src/search.rs`
  and are re-exported from `src/lib.rs`. The default HTML pack (ADR-004) calls
  `search_index` in `src/templates/mod.rs` (`render_pack`) and embeds the
  result in `#docli-search`. `src/render/html.rs` delegates to that pack and
  **must not** define `SearchEntry`.
- **Implemented (e.6):** an index page instead embeds only `#docli-site` with
  `{index, pages: [{name, file, version, description}]}`. It does not require
  the CLI page tags; its content and links work without JavaScript.
- Later language implementations that match `fixtures/contract/index.html` emit
  the same `docli-search` JSON for the same model (no client-side substitute
  schema).

**Consequences**

- Search behavior changes require updating `search.rs`, fixture bytes, and tests.

### ADR-003 — CLI contract is AI-first normative

**Status**: Accepted  
**Requirements**: `REQ-DOCLI-NORM-001`, `REQ-DOCLI-CLI-001`–`010`; implemented `REQ-DOCLI-CLI-015`

**Decision**

- The `docli` / `cargo docli` machine contract version is the string `"1"`.
  Every success and failure envelope includes `ok`, `data`, and `error`.
  Success sets `ok` true, `data` to the response object, and `error` null.
  Failure sets `ok` false, `data` null, and `error` to the error object
  (`REQ-DOCLI-CLI-002`). `data` and `error` are always present.
- `error.kind` maps to process exit the way sprint b.2 and
  `REQ-DOCLI-CLI-004` specify: `validation` exits `2`, `not_found` exits `3`,
  `dependency` exits `4`, and `internal` exits `1`. `--help` and `--version`
  stay human-readable and exit `0`.
- That machine contract is normatively defined by the mandatory
  **creating-ai-clis** skill (`.claude/skills/creating-ai-clis/`).
- `docs/requirements.md` section 9 assigns stable `REQ-DOCLI-CLI-*` ids to that
  contract for `req-qa` traceability. Implementations **must** keep `--json`
  envelopes, typed actionable errors, and `generate` / `show` readback aligned
  with the skill’s `core-contract.md` and `error-contracts.md`.

**Consequences**

- **Implemented (e.3b–e.9a):** the section 9 `DOCLI.INPUT_INVALID` details
  variants distinguish existing parse/read causes, structured model issues,
  and strict unresolved links. Each `unresolved_links` item is
  `{from, cli, command}`: `from` is a display-only space-joined command path,
  `cli` is the target CLI name or null, and `command` is a path array. A
  success includes `data.unresolved_links` only when nonempty and emits no
  unresolved-link stderr when empty. Human mode prints the existing cause for
  parse/read failures, the model issue message for semantic/shape failures, and
  the same unresolved-link diagnostic for non-strict success and strict
  failure; JSON mode keeps diagnostics in the envelope. These remain within
  the version `"1"` envelope and carry actionable errors; `ops` provides the
  same request/result seam to CLI and future MCP callers without reshaping.
- CLI changes require skill conformance, not only ad hoc clap behavior.
- Wrapper scripts and tests that invoke `docli --json` must surface envelope
  errors (`code`, `message`, `suggested_action`), not discard stdout.
- Kind-to-exit drift is an ADR-003 failure even when the process still exits
  non-zero. `tests/error_contract.rs` is the gate (see Error contract
  verification).

### ADR-004 — Bundled template packs are embedded

**Status**: Accepted

**Requirements**: `REQ-DOCLI-HTML-007`, `REQ-DOCLI-HTML-008`, `REQ-DOCLI-HTML-009`, `REQ-DOCLI-HTML-010`; implemented `REQ-DOCLI-LIB-001`, `REQ-DOCLI-HTML-011`, `REQ-DOCLI-HTML-012`

**Amends**: ADR-001

**Decision**

- “Bundled” means the embedded `default` and `cli-doc` packs. They are compiled into the binary
  with `include_dir`; `cargo install` renders them from embedded bytes without
  reading their directories. The other two in-repo packs, `quarto-docs` and
  `fancytree-nav`, are loaded from disk, not embedded. Each of the four in-repo
  pack directories contains `template.toml`, `page.html.j2`, `style.css.j2`,
  and `script.js`; `fancytree-nav` additionally contains `docli-app.js`,
  `build-script.sh`, and vendored dependencies.
- **Implemented (e.6):** `index.html.j2` is optional for a pack; it ships in
  all four in-repo directories and is embedded for `default` and `cli-doc`.
  Validation compiles it when present, and a pack without it falls
  back to the embedded default template.
- **Implemented 0.3 API:** e.5 replaces the single input with
  `GenerateRequest.inputs`; e.6 introduces render context for `render_pack`
  and introduces `render_index_pack`; e.7 extends the request inputs and
  render context. `ops` retains ownership of output writes and envelopes;
  rendering returns strings only. The template-pack layer above records the
  index-rendering entry point.
- `templates/html/_skeleton/` is an author starter. It is not a bundled id.
  `templates validate` accepts that directory. `templates list` omits pack ids
  that start with `_` (`REQ-DOCLI-HTML-009`).
- `share/docli/templates` holds **optional extra** packs only. It is not the
  source of `default` or `cli-doc`.
- `html::render(&CliModel) -> String` renders the embedded `default` pack with
  the theme defaults in that pack's `theme_schema`. It does not take a template
  id or a theme override.
- Only `ops::generate` applies a caller-selected template, theme, or preview
  directory, and only `ops::generate` returns the version `"1"` envelope for
  that choice (`REQ-DOCLI-CLI-012`). `html::render` still takes only `&CliModel`.
  `docli templates` lists, shows, and validates packs (`REQ-DOCLI-CLI-011`).
- Failures while rendering an embedded pack (`default` or `cli-doc`) are
  `DOCLI.INTERNAL`.
  A filesystem read of a pack directory is `DOCLI.IO`. The embedded pack does
  not perform that read. A filesystem pack whose manifest or templates do not
  compile is `DOCLI.TEMPLATE_INVALID`. An unknown bundled id, and a pack id
  that is not installed under `share/docli/templates`, is
  `DOCLI.TEMPLATE_NOT_FOUND`.
- The default page root element carries `id="docli-default-pack"`. That marker
  is written only in `templates/html/default/page.html.j2`.
- The `cli-doc` page includes `data-layout="two-column"` and
  `class="option-card"`. Those markers are not in the `default` pack. The page
  still embeds `#docli-data` and `#docli-search` (`REQ-DOCLI-HTML-008`).
- CLI pages embed `#docli-data` and `#docli-search`, with search JSON from
  `search_index`; implemented e.6 index pages use `#docli-site` instead and implemented
  e.8 CLI data includes the ADR-002 resolved-link projection.

**Consequences**

- `src/render/html.rs` does not contain the Phase A CSS or JavaScript bodies.
- `html::render` of `fixtures/contract/model.json` matches
  `fixtures/contract/index.html`, including the pack marker. Implemented e.3a/e.8
  fixture changes add only new empty model keys; an empty `see_also` adds no
  projection-only change.
- MiniJinja is the pack renderer. Phase B does not add Askama.

### ADR-005 — .NET emits CliModel JSON; Rust renders HTML

**Status**: Accepted
**Requirements**: REQ-DOCLI-NET-002, which uses REQ-DOCLI-INPUT-001 through REQ-DOCLI-INPUT-005. Does not close REQ-DOCLI-NET-001, REQ-DOCLI-PRODUCT-004, or REQ-DOCLI-GEN-003.

**Decision**

- Phase D .NET code writes CliModel JSON. It does not render HTML or Markdown and does not port the template engine.
- The Rust binary remains the HTML and Markdown renderer. `docli generate --input <json>` writes HTML. `docli generate --dotnet-project <csproj>` obtains JSON by running `docli-dotnet project` and then uses that same renderer. `--markdown` stays on that command. There is no .NET renderer.
- The dotnet global tool command name is `docli-dotnet`. `docli-dotnet model` emits JSON for the tool's own tree. `docli-dotnet project` is an allowed JSON-only export-host command: it runs the .NET project named by `--project` and writes that host's CliModel JSON. It does not implement `generate` or `show`, it does not render HTML or Markdown, and it does not walk a third-party app without an export host. `FromCommand` is how a host app emits its own tree. The Rust `docli` binary is the user-facing doc product for `generate` and `show`. This ADR is the only normative pin. Only Docli.csproj (dotnet/src/Docli/Docli.csproj) repeats the System.CommandLine package version. Every project file under dotnet/ repeats the TFM. A pin change edits the ADR first.
- JSON object keys are the snake_case field names in `src/schema.rs`. Unknown keys are preserved. Same JSON means that schema field set and those snake_case names. It does not mean byte-identical output with `from_clap` for an arbitrary tree. This phase does not add a live clap dump harness.
- **Implemented (e.3a/e.8):** new section and see-also item types preserve
  unknown nested keys via flattened Rust maps and .NET `JsonExtensionData`;
  Rust and .NET round-trip tests cover unknown keys in each nested
  section and see-also type. The reserved `resolved_href` input key is
  rejected under ADR-009.
- C# types and the serializer are sprint d.2. `Docli.CommandLineAdapter.FromCommand` and its mapping are sprint d.3 (the only signature source). Tool argv is sprint d.4. The sample proof is sprint d.5.
- Package System.CommandLine version 2.0.12 (stable 2.0 line, not a 3.0 preview). TFM net10.0.

**Alternatives**

- Phase D initially shipped the global tool as `docli`, which collided on PATH with the Rust binary. The tool is now `docli-dotnet` (`ToolCommandName` and root `Command` name).

**Consequences**

- HTML bytes for adapter JSON come from the Rust `docli generate` path (ADR-001, ADR-004).
- Rust render, `docli generate --input`, and `docli generate --dotnet-project` failures stay on the section 9 `DOCLI.*` contract (ADR-003). Export stdout that is empty, not UTF-8, or not CliModel JSON is `DOCLI.INPUT_INVALID`. A `docli-dotnet project` exit 2 whose stderr reports an empty or invalid JSON export is also `DOCLI.INPUT_INVALID`. A missing `docli-dotnet`, a failure to start `docli-dotnet` or `dotnet`, a child that exceeds the project deadline, or any other non-zero `docli-dotnet project` exit is `DOCLI.IO`. This ADR adds no codes.
- Dotnet adapter and tool human stderr and exit semantics are closed in sprint d.4 (`docs/plans/phase-d/d4-dotnet-tool-json.md`). The dotnet tool is not the Rust version `"1"` envelope.
- An exception from `DefaultValueFactory` propagates unchanged from `FromCommand`, per sprint d.3 (`docs/plans/phase-d/d3-commandline-walker.md`).
- This phase's tests and proofs invoke the built DLL or a local tool path, not a global install. `REQ-DOCLI-PRODUCT-004` stays later and must document NuGet install alongside `cargo install sc-docli`.
- A .NET renderer, a template-engine port, Go, Python, and MCP need a later ADR.

### ADR-006 — Model additions are backward-readable and forward-complete

**Status**: Accepted (e.3a–e.8)
**Requirements**: `REQ-DOCLI-INPUT-006`, `REQ-DOCLI-INPUT-007`, `REQ-DOCLI-INPUT-008`, `REQ-DOCLI-RUST-003`, `REQ-DOCLI-HTML-011`

Every Phase E model field uses `#[serde(default)]` and none uses
`skip_serializing_if`. Every emitter (`from_clap`, `dump-cli-model`, the .NET
serializer, `docli-dotnet model` and `docli-dotnet project`) writes every new
key, including empty values, and adapters fill derivable fields. The model JSON
embedded in `#docli-data` consequently gains those keys; the resolved-link
projection of ADR-002/009 is rendering data, not an adapter model output.

Old models without the reserved `sections` or `see_also` keys load, validate
and render without regeneration. The operator-approved exception rejects a
pre-Phase-E model that already used either key with an incompatible shape or
invalid content as `DOCLI.INPUT_INVALID`, naming the key; no tolerant
deserializer silently coerces or discards it. Semantic validation applies only
to the new fields and their items, not pre-existing model fields. Rust and
.NET preserve other unknown fields, including unknown nested item keys.

### ADR-007 — Renderer is an optional, default-on cargo feature

**Status**: Accepted (e.2)
**Requirements**: `REQ-DOCLI-LIB-001`

`default = ["render"]`; adapter-only consumers select
`default-features = false`. Without `render`, the library exposes `schema`,
`clap_model`, `search`, `schema_snapshot`, `input_error`, and `diff`, including `from_clap`; `cli`, `contract`, `ops`,
`render`, `templates`, and the `docli`, `cargo-docli`, `dump-cli-model`
binaries require `render`. `gen-fixtures` also requires `render`. The
renderer-only dependencies `include_dir`, `minijinja`, `sha2`, and `toml`
are absent from the adapter-only normal dependency tree. This amends ADR-001:
the operations and render APIs exist only with the feature. The default
feature keeps existing installation behavior.

### ADR-008 — A multi-input run writes a flat site

**Status**: Accepted (e.5–e.7)
**Requirements**: `REQ-DOCLI-CLI-013`, `REQ-DOCLI-HTML-012`, `REQ-DOCLI-CLI-014`

One input retains `<html>/index.html` and writes no separate index. Two or
more inputs write `<html>/<slug>.html` per CLI, plus the index at
`<html>/index.html` or `--index-name`, unless `--no-index` is set. Generated
inter-page links use bare relative filenames. An index is rendered with the
selected pack's optional `index.html.j2`; an absent template falls back to
the embedded default pack. Slug collisions and invalid names fail before
writing. The 0.3 API changes and their sprint ownership are recorded in
ADR-004; `ops` owns writes and envelopes, and render functions return strings
only (ADR-001/004).

### ADR-009 — Cross-link resolution

**Status**: Accepted (e.7–e.9b)
**Requirements**: `REQ-DOCLI-INPUT-008`, `REQ-DOCLI-HTML-013`, `REQ-DOCLI-HTML-014`, `REQ-DOCLI-CLI-015`

`ops` resolves targets by exact case-sensitive root model name and shared
anchors, passing results to the pack render context. Unresolved targets render
as text and are reported; `--strict-links` rejects them before writes.
External `see_also` URLs use http(s). Header up links accept relative
references, http(s), or mailto and reject ASCII controls and other schemes.

A typed serialize-only projection in render-gated `src/templates`, built by
`render_pack`, adds `resolved_href` after the typed fields and before the
flattened sorted extras of each see-also entry. It preserves the existing JSON
field order and original model fields. The detail panel reads only
`#docli-data`. Input carrying reserved `resolved_href` is rejected as
`DOCLI.INPUT_INVALID`; the projection also drops an `extra["resolved_href"]`
on library-built models so no duplicate key is emitted. `html::render` uses a
default `RenderContext` and emits null resolved hrefs, intentionally differing
from the `ops` path with resolution.

### ADR-011 — Schema change reports are typed and rule-classified

**Status:** Accepted (f.3).

Schema diffs use kind-neutral `DiffReport` and `Change` types. One closed
`RuleRow` table per differ owns rule IDs and compatibility. The matcher names
rows directly, does not infer renames, and never reports `Unknown` as
compatible. Change fields are private so callers cannot invent compatibility.

### ADR-012 — Generated reference subtrees share building blocks

**Status:** Accepted (f.2a).

CLI pages and generated reference subtrees share the page slug and collision
allocator, HTML escaping, and the fallible JSON-in-script serializer. The latter
escapes `<`, `>`, `&`, U+2028 and U+2029 without changing JSON values.
Reference pages share base styling in `render/reference_style.rs`, with
subtree-specific additions. The error subtree reserves its index and Windows
device names and retains its 0.4.0 filename fallback. Operations own writes;
renderers return content and report serialization failures.

## Architectural rules (`arch-qa`)

These rules implement the ADRs above. **Severity: BLOCKING** unless noted.

| Rule | ADR | Check |
|------|-----|--------|
| **ARCH-RULE-001** | ADR-001 | No crate may document or export `docli::cli` as integration API; external callers use `ops` or `render`. |
| **ARCH-RULE-002** | ADR-001 | `src/render/**` must not write files, compute sha256 for artifacts, or construct `Envelope`. |
| **ARCH-RULE-003** | ADR-001 | `src/cli.rs` must delegate to `ops`; no duplicated generate/show/templates logic in binaries. |
| **ARCH-RULE-004** | ADR-001 | `Envelope`, `ErrorBody`, and exit codes live in `src/contract.rs`; ops returns envelopes CLI serializes verbatim. |
| **ARCH-RULE-005** | ADR-002 | `SearchEntry`, `search_index`, `matching_anchors` are defined only in `src/search.rs`. |
| **ARCH-RULE-006** | ADR-002 | CLI pages embed `docli-data` and `docli-search`; search JSON comes from `search_index(model)` and the detail panel reads only `docli-data`. Implemented e.6 index pages instead embed `docli-site`; implemented e.8 CLI data includes the resolved-link projection. `html.rs` must not redefine search types. |
| **ARCH-RULE-007** | ADR-003 | CLI envelope and error shape changes require `REQ-DOCLI-CLI-*` and creating-ai-clis alignment. |
| **ARCH-RULE-008** | ADR-001 | Widening `cli` visibility or moving argv parsing into `ops` requires a new ADR and requirements update. |
| **ARCH-RULE-009** | ADR-004 | `default` and `cli-doc` are embedded with `include_dir`; `quarto-docs` and `fancytree-nav` are loaded from disk. `html::render` takes `&CliModel` only and uses the embedded `default` pack. Implemented e.6 `render_pack` accepts explicit context and `render_index_pack` renders an index; both return strings only. `ops` owns resolution, writes and envelopes. `src/render/**` does not select a caller template or return an envelope. |
| **ARCH-RULE-010** | ADR-005 | The `dotnet/` tree may serialize `CliModel` JSON and walk `System.CommandLine`. It must not render HTML or Markdown, embed template packs, or define a second renderer. HTML bytes for that JSON come from the Rust `docli generate` path. arch-qa runs the three ARCH-RULE-010 gate commands listed directly under this table. |
| **ARCH-RULE-011** | ADR-007 | Accepted e.2/f.1/f.3: `src/schema.rs`, `src/clap_model.rs`, `src/search.rs`, `src/schema_snapshot.rs`, `src/input_error.rs`, and `src/diff/` compile without `render` and do not import `cli`, `contract`, `ops`, `render`, or `templates`; gate `cargo build --no-default-features --lib`. |
| **ARCH-RULE-012** | ADR-008 | Implemented e.5/e.6: Rust and `.j2` derive page filenames and anchors through crate-private `search::slug`, `anchor_for_path`, `unique_anchor`; `.j2` templates must not compute anchors independently; JS mirrors in all four in-repo packs (`default/script.js`, `cli-doc/script.js`, `quarto-docs/script.js`, `fancytree-nav/docli-app.js`, and generated `fancytree-nav/script.js`) must match Rust. e.6 owns the parity gate; e.9a extends it. |
| **ARCH-RULE-013** | ADR-011 | A schema `Change` gets compatibility only from its `RuleRow`; fields stay private and schema matcher references named constants in the sole schema rule table. |

### Implemented ARCH-RULE-012 parity gate (e.6)

`javascript_anchor_parity` must run the unmodified scripts for the four in-repo
packs: `default`, `cli-doc`, `quarto-docs`, and fancytree `docli-app.js`,
using Node 22's built-in `vm` and `tests/js/dom-stub.js`. It must compare
observable generated anchor IDs and hrefs against the authoritative Rust
helpers using shared cases including Unicode, punctuation, nested paths, and
collisions. Fresh VM contexts must reset state; queued hashchange events must
be drained explicitly without sleeps. No npm, jsdom, lockfile, network fetch,
or hooks into the IIFEs are allowed.

The fancytree app must receive stub jQuery/fancytree; `build-script.sh` must
rebuild the shipped bundle from `docli-app.js`, and a separate byte test must
check the bundle ends with that app source. e.6 owns the stub's exhaustive
exported supported API list and self-test; e.8/e.9a extend both when
needed. Unsupported operations must throw. The stub models a browser but does
not prove browser rendering. CI must pin Node 22 via `actions/setup-node` on
the three-OS test matrix. Missing Node must fail the test; render-gated
parity/panel tests must not run in adapter-only builds. e.4 layout checks
inspect static CSS and DOM structure, not automated viewport rendering.

The e.6 gates are `cargo test --lib javascript_anchor_parity` and
`cargo test --lib index_anchors_match_search_helpers`; e.9a adds
`cargo test --lib cross_links_match_search_helpers`. The stub self-test must
check its exported surface and execute each app script with controlled inputs.
See the e.6 sprint for harness and CI ownership.

### ARCH-RULE-010 gate

```text
rg -n 'html::render|markdown::render|MiniJinja|\.j2|<!DOCTYPE|<html|CLI Reference|Scriban|Fluid|Razor' dotnet/src dotnet/samples
find dotnet -type d -name templates -print
rg -n 'Include=.*\.(html|md)' dotnet/src dotnet/samples -g '*.csproj'
```

**Evaluation (arch-qa)**

1. Read this file (ADRs + table above).
2. Read `authoritative_sprint_doc` when provided.
3. Inspect `review_targets` against the implemented rules and the planned rule for the sprint under review.
4. Emit findings with `rule`: `ARCH-RULE-00N`, `adr`: `ADR-00N`, file, line,
   remediation.

Relaxing an ADR or ARCH-RULE requires an updated ADR in this file, matching
`REQ-*` changes in `requirements.md`, and explicit approval — not “tests pass”
alone.

## Error contract verification

CLI error shape is part of the architecture boundary (ADR-001, ADR-003).
`tests/error_contract.rs` is the merge gate for every `DOCLI.*` code listed in
`requirements.md` §9. `req-qa` treats a new or changed error code without a
matching test as **Blocking**. The project timeout variant is covered by the
controlled child and clock unit test in `src/ops.rs`, since a real CLI timeout
would depend on process scheduling; other `DOCLI.IO` scenarios retain CLI
integration coverage. Embedded default-pack failures reuse
`DOCLI.INTERNAL`. Filesystem pack reads reuse `DOCLI.IO`. Invalid filesystem
pack content is `DOCLI.TEMPLATE_INVALID` (`REQ-DOCLI-CLI-011`). Unknown template
ids are `DOCLI.TEMPLATE_NOT_FOUND` (`REQ-DOCLI-CLI-012`). Implemented e.3b/e.8
semantic and shape failures additionally exercise `{command_path, kind,
message}` and reserved-key cases in `tests/error_contract.rs`; e.9a exercises `{unresolved_links}`, non-strict success reporting, omission when
empty, and matching human diagnostics. Existing parse/read cause and stderr
assertions remain unchanged.
