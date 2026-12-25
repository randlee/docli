# Schema input fixtures

`widgets/` is copied from sc-runtime `develop` at `465fb7125d63a6925ce4dd1ab5dc40b1dd14a5b5`, from `template/schema/widgets/{sqlite,postgres,mysql}.tbls.json` and `template/crates/schema/membership.toml`.

`spec/tbls.schema.json_schema.json` comes from k1LoW/tbls tag `v1.97.0` (`spec/tbls.schema.json_schema.json`). SHA-256 of the unmodified upstream file: `7252b2dc900cb428eb7580453b7a81fc84ec114d0d94fbb69072e624a07457ae`. The vendored file removes every `additionalProperties: false` so forward-compatible tbls keys are preserved; it retains the upstream `DriverMeta.properties.dict.additionalProperties: {"type":"string"}` constraint.
