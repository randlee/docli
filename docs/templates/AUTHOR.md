# Authoring docli HTML template packs

Template packs turn a **neutral [`CliModel`](../schema.md)** JSON document into one
self-contained HTML file (`index.html`). Bundled packs are embedded in the
`docli` binary (ADR-004). Custom packs can be added locally.

## Install layout

Bundled packs are compiled into the `docli` binary with `include_dir`
(ADR-004). Phase B embeds `default` and `cli-doc` from `templates/html/<id>/`.
`html::render` uses `default` when the caller does not pass `--template`.
`share/docli/templates/` holds **optional extra** packs only. It is not
required to render `default` or `cli-doc`, including after `cargo install`.

`templates/html/_skeleton/` is a starter (`REQ-DOCLI-HTML-009`). `docli
templates validate` accepts that directory. `docli templates list` does not
include an id that starts with `_`.

```text
templates/html/<id>/          # source of a bundled pack (embedded at build)
  template.toml               # manifest (required)
  page.html.j2                # shell (required)
  style.css.j2                # inlined into <style> (required)
  script.js                   # inlined into <script> (required)
  partials/                   # optional includes

templates/html/_skeleton/     # starter; not a bundled id

<install-root>/share/docli/templates/<id>/   # optional extra packs only
```

## Manifest (`template.toml`)

```toml
id = "my-brand"
name = "My product CLI reference"
version = "1"
description = "Acme Corp colors and Inter typography"
min_docli = "0.2.0"

[theme_schema]
accent = { type = "color", default = "#007acc", description = "Primary accent" }
font_body = { type = "string", default = "system-ui, sans-serif", description = "Body font family" }
font_mono = { type = "string", default = "ui-monospace, monospace", description = "Monospace font family" }
bg = { type = "color", default = "#ffffff", description = "Page background" }
fg = { type = "color", default = "#1a1a2e", description = "Primary text" }
```

`theme_schema` drives `docli templates show` and documents keys for `--theme` JSON.
Every key is an object with `type`, `default`, and `description` (sprint **b.7**).

## Render context

Templates receive (MiniJinja — Phase B **b.7**):

| Variable | Content |
|----------|---------|
| `model` | `CliModel` as JSON-serializable struct |
| `model_json` | embedded `#docli-data` string |
| `search_json` | embedded `#docli-search` string (ADR-002) |
| `theme` | merged defaults + `--theme` overrides |
| `title` | `model.name` |
| `generator` | `docli {version}` |

**Contract:** output must remain **one HTML file**, inline CSS and JS only (no
`href=` / `src=` to external `.css` or `.js`). Hash-routed command anchors must
stay compatible with `search_index` / `matching_anchors` tests unless the pack
declares a different search mode in manifest (advanced; default packs must not).

Commands can include `sections.environment`, `sections.exit_codes`, and
`sections.error_codes`. Render nonempty sections after arguments/options, in
that order, and omit empty sections. Section tables use their own
`.docli-section-table` class. On screens at or below 760px, stack each row and
label cells from their `data-label` value so labels match each section's actual
headers; keep desktop and print tables in native table layout. Use DOM text
content for model values. Markdown renderers must escape pipes, markup, and
formatting characters inside table cells.

Commands may also include a `see_also` array. Each item targets either a local
`cli`/`command` path or an external HTTP(S) `href`, with an optional `label`.
The `#docli-data` model is a render projection: it preserves the input fields
and adds one `resolved_href` string or `null` to each item. The projection
resolves same-CLI anchors and external URLs; other-CLI and missing local
targets have `null` until cross-CLI resolution lands. `resolved_href` is
reserved and must not appear in adapter or input model JSON. A library-built
model that puts it in the extension data has that extra dropped in the render
projection. `html::render` has no operation context, so projected links are
`null` there.

## Validate a pack

```bash
docli templates validate ./templates/html/my-brand --json
docli generate --input fixtures/contract/model.json --html /tmp/out \
  --template ./templates/html/my-brand --theme '{"accent":"#ff0"}' --json
```

## Agent: compare all bundled templates

Discover ids, then preview each (user opens paths):

```bash
docli templates list --json
MODEL=path/to/cli-model.json

docli generate --json --input "$MODEL" --preview --template default \
  --theme '{"accent":"#007acc","font_body":"system-ui"}'

docli generate --json --input "$MODEL" --preview --template cli-doc \
  --theme '{"accent":"#d73a49","font_body":"Monaco"}'

docli generate --json --input "$MODEL" --preview --template default \
  --theme '{"accent":"#059669","font_body":"Inter"}'
```

Read `data.preview_dir` and `outputs[0].path` from each envelope; return those paths
to the user. Do not discard `--json` stdout on failure — parse `error.code` and
`suggested_action`.

## cli-doc style reference

The **`cli-doc`** pack reimplements layout cues from
[spirali/cli_doc](https://github.com/spirali/cli_doc) (two columns, card options,
search navigation). docli still consumes **CliModel JSON**, not `--help` scraping.

## Publishing a custom pack

1. Copy `templates/html/_skeleton/` (Phase B **b.10**) to your repo or site repo.
2. Set `id` to a name that does not start with `_`, then edit `theme_schema` and CSS variables in `style.css.j2`.
3. Run `docli templates validate` before committing.
4. Point `docli generate --template /path/to/pack` at CI or local preview.

Custom packs are **not** part of the embedded `default` or `cli-doc` render.
Optional extras live under `<install-root>/share/docli/templates/` (ADR-004).
`docli templates list` (Phase B **b.8**) reports bundled ids and those extras.


### Index template context (`index.html.j2`)

A pack may supply `index.html.j2`; when absent, the embedded default index is
used. `templates validate` compiles the optional template. In this file, its
`site` context contains `title`, `index`, and ordered `pages`. Each page has
`name`, `file`, `version`, `description`, `usage`, and `subcommands` with `name`
and `anchor`.
The `site_json` value is safe embedded JSON containing only the index name and
page names, filenames, versions and descriptions. Render it in
`<script id="docli-site" type="application/json">{{ site_json }}</script>`
so `show` can locate the pages. Link cards and subcommands separately to avoid
nested anchors. `style` contains the selected pack's rendered theme stylesheet.
The `_skeleton` pack demonstrates the template.

### Page template context (`page.html.j2`)

The name `site` has a separate meaning in `page.html.j2`. With
`generate --cross-links` and multiple inputs, this page-template context has
only ordered `pages`, each containing `name`, `file`, and `current`. Without
that flag, no page-template site data is supplied. Render the current page as
text and the other pages as links; the four bundled packs use
`<nav class="docli-clis" aria-label="Other CLIs">`. This switcher is
independent of the index-template context above and of the configurable up link.

Each shipped app script mirrors the Rust ASCII slug and collision rules; the
render-gated Node VM tests execute each script with the documented DOM stub and
compare its observable command anchors to the Rust search index. Fancytree's
vendored bundle is not executed by that harness; its application suffix is
checked separately. The stub models only the APIs listed in `tests/js/dom-stub.js`.


Multi-input pages reserve pack-owned DOM ids when assigning command anchors.
The `single-script.js` companion preserves the e.5 single-input script bytes;
pack authors who provide one should keep its behavior in step with `script.js`.
Without the optional companion, the pack's `script.js` is used for single inputs.
For multi-input pages the renderer sets `globalThis.__docliReserveAnchors` to
`true` before the app script runs; the shipped scripts reserve pack-owned ids
only when that value is true. In single-input pages it is unset, so custom packs
can use the same app script without a companion.


### Header up link

The `up` page context is `None` when suppressed, or an object with `href`,
`label`, and `explicit`. `ops::generate` validates the target; direct `render_pack` callers must
validate their own link targets. Templates must still HTML-escape both values. Render it as an `<a class="crumb">`.
`multi_input` indicates a multi-page run. The default and cli-doc packs retain
their implicit single-page crumb; quarto-docs and fancytree-nav render the
crumb when `up.explicit` or `multi_input` is true, beside their breadcrumbs.
The `_skeleton` pack demonstrates conditional rendering.
