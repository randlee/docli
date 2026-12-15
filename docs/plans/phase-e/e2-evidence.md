# Sprint e.2 acceptance evidence

Consumer: doc-lead and the independent `doc-quality` reviewer. This file gates
acceptance of the e.2 adapter-only/render feature boundary. The observed defect
was that renderer dependencies and modules were unconditional, preventing
model-only adapters from using `sc-docli` without the rendering stack. Delete
this file after e.2 is merged and e.10 records e.2 closure.

| Acceptance criterion | Evidence |
| --- | --- |
| Adapter-only library builds | `cargo build --no-default-features --lib` passed. |
| Adapter-only normal dependency tree omits all four renderer dependencies | `cargo tree --no-default-features -e normal` followed by `rg 'minijinja|include_dir|sha2|toml'` found no matches. |
| Adapter-only JSON round-trip passes | `cargo test --no-default-features --lib --test adapter_only` passed (1 test). |
| Default test cases are retained | `cargo test --all-targets -- --list`: 136 on parent `81541c94f20cf0b5d9a3fe6399bbb9e63012ce7f`, 137 on this branch (one added). `cargo test --no-fail-fast` ran all targets; the only failure was `generate_dotnet_project_writes_sample_html_when_tool_is_available`, because `global.json` requests SDK 10.0.401 and this host has 10.0.100. All remaining tests and doc tests passed. |
| Default install provides both user commands | `cargo install --path . --root <scratch>` succeeded; the install bin directory contained `cargo-docli`, `docli`, and `dump-cli-model`. |
| Cargo package still includes template packs | `cargo package --list` listed templates under `templates/html/default/` and `templates/html/cli-doc/`. |
| CI exercises no-default-features on all requested operating systems | `.github/workflows/ci.yml`, `adapter-only` matrix: Ubuntu, Windows, macOS; runs the no-default library build and adapter-only test. It does not install Node or call Node. Existing all-target CI job remains. |
| Future e.6/e.8/e.9a renderer tests stay excluded from no-default library tests | Those six named future tests do not exist at e.2. The adapter-only check runs with `--no-default-features`; future test gating remains to be verified when those tests are introduced. |
| README adapter dependency and compatibility policy documented | README “Language adapters” section has the `0.3` `default-features = false` dependency and documents the same-`0.x`-or-later rule plus the e.3b/e.8 `DOCLI.INPUT_INVALID` exceptions. |
| Unreleased changelog describes the feature | `CHANGELOG.md` `[Unreleased]` entry records the default-on feature and adapter-only use. |

Additional sprint gates passed: `cargo fmt --check --all`,
`cargo clippy --all-targets --all-features -- -D warnings`,
`RUSTDOCFLAGS="-D warnings" cargo doc --no-default-features --no-deps`, and
`git diff --check`. No items moved from `schema`, `clap_model`, or `search`;
those modules already depend only on the model/adapter surface.
