# Vendored sc-error catalog inputs

These files are pinned to sc-compose 1.11.0 (`fa379cb6`), commit
`fa379cb6558ae3b0fcca889aeb3947bf9582db20` (2026-12-26):

- `catalog-1.schema.json` from `schemas/catalog-1.json`
- `catalog.sample.json` from `crates/sc-error/tests/fixtures/catalog.sample.json`
- `overlay.sample.json` from `crates/sc-error/tests/fixtures/overlay.sample.json`
- `real/*.json` from `docs/errors/*.json` (four base catalogs and the CLI
  adapter overlay)

The producer revision and source paths are pinned so schema and fixture updates
can be reviewed against the source commit.
