# Sprint e.3a acceptance evidence

Consumer: doc-lead and the independent `doc-quality` reviewer. This file gates
acceptance of the e.3a model sections and adapter emitters. The observed defect
was that models had no typed fixed sections or environment-variable adapter
output, and .NET could not preserve unknown keys in the new nested types.
Delete this file after e.3a is merged and e.10 records e.3a closure.

Commands below were rerun on merge revision
`d95a5e24e42b5861819d1383f469306522dddbd2` (with the evidence update added
afterward). The e.3a work started at
`c346713ac317ad206dc0980f1b9238d30d1afaff`; the required plain merge brought
in `origin/integrate/phase-e` at `b7beca028051b83f526b11014dcc3479fb49d044`.

| Acceptance criterion | Evidence |
| --- | --- |
| Rust model defines `Sections`, `EnvVar`, `ExitCode`, and `ErrorCodeSpec`, defaults `sections` and each new field, preserves flattened unknown keys, and exposes both builders without `render` | `cargo test --no-default-features --lib --test adapter_only` passed (10 library tests and 3 integration tests). `section_builders_work_without_render` verifies both builders; `sections_unknown_keys_round_trip` verifies section and nested item extras. |
| clap `env` feature derives environment rows for visible arguments, de-duplicates names, and emits global variables on the declaring command | `clap_environment_variables_are_emitted_at_the_defining_command` passed with duplicate and hidden variables, a global option, and a subcommand option. `inherited_global_environment_suppression_uses_argument_identity` covers local `--local` and global `--glob` sharing `TOKEN`, confirming the child does not repeat the inherited global. The tests compare models from built and unbuilt commands. |
| Pre-Phase-E models load and render with identical visible HTML and Markdown | `cargo test --test phase_e_compat pre_phase_e_model_loads_and_renders_unchanged` passed. The checked-in compatibility model is a byte-identical copy of `fixtures/contract/model.json`; the test strips only embedded `docli-data` and `docli-search` JSON bodies for the HTML comparison and compares Markdown bytes directly. |
| Missing Phase E fields default and all three section keys serialize | `cargo test --test phase_e_compat phase_e_fields_default_and_serialize` passed. |
| Nested unknown section and item keys survive Rust and .NET round trips | Rust: `sections_unknown_keys_round_trip` passed and asserts each item extra on the re-serialized JSON value. Mutations adding `skip_serializing` to each of `EnvVar.extra`, `ExitCode.extra`, and `ErrorCodeSpec.extra` each failed that test with the serialized key absent. .NET: `RoundTrip_preserves_unknown_fields` asserts unknown keys on the re-serialized JSON and round-tripped `Sections`, `EnvVar`, `ExitCode`, and `ErrorCodeSpec`; the full Release suite passed. |
| Minimal, `from_clap`, dump, and embedded model emit all three arrays | `sections_empty_keys_emit` passed; it checks a minimal model, a clap-derived model, `dump-cli-model`, and the model embedded in rendered HTML. `cargo test --test render_fixtures` also passed against the updated HTML golden. |
| .NET model and project emitters include empty arrays | `SectionsModelEmitsEmptyKeys` and `SectionsProjectEmitsEmptyKeys` passed in the .NET Release suite. .NET `FromCommand` leaves `environment` empty. |
| README field reference, compatibility policy, and changelog updated | README lists the three fixed section kinds and describes forward compatibility. The README exception now says both `sections` and `see_also` reject incompatible shape or invalid content, naming the affected key. `CHANGELOG.md` `[Unreleased]` records the feature. |
| Generated docli fixture and site are fresh and stable | `./scripts/regenerate-site-cli.sh` was run after committing `fixtures/repos/docli.json` and `site/cli/index.html`; `git diff --exit-code -- fixtures/repos/docli.json site/cli/` exited 0. The `fixtures/contract/index.html` diff changes only the embedded model JSON with the three empty arrays; `fixtures/contract/manual.md` is unchanged. |
| Shared Rust gates pass | `cargo fmt --check --all`, `cargo clippy --all-targets --all-features -- -D warnings`, and `cargo test --no-fail-fast` passed. The full Rust run reported 149 passed, 0 failed, including doc tests. The full test run used the pinned SDK path below, so the dotnet-project integration test executed rather than failing host SDK discovery. The merge also carries the deterministic timeout test from #85. |
| Adapter-only feature remains buildable and renderer-free | `cargo build --no-default-features --lib`, `cargo test --no-default-features --lib --test adapter_only`, and `RUSTDOCFLAGS="-D warnings" cargo doc --no-default-features --no-deps` passed. `cargo tree --no-default-features -e normal` had no matches for `minijinja`, `include_dir`, `sha2`, or `toml`. |
| Phase D .NET host gate passes | Installed SDK 10.0.401 under `/tmp/docli-dotnet-sdk-10.0.401` because the machine's system SDK is 10.0.100. With `DOTNET_ROOT` and `PATH` set to that temporary install: `dotnet --version` printed `10.0.401`; `dotnet test dotnet/Docli.sln -c Release` reported 50 passed, 0 failed, 0 skipped; `dotnet build dotnet/Docli.sln -c Release` succeeded with 0 warnings and 0 errors. `git status --porcelain` showed no `dotnet/**/bin` or `dotnet/**/obj` paths. |
| Whitespace gate passes | `git diff --check` exited 0. |

## QA re-review fixes

| Finding | Fix and evidence |
| --- | --- |
| B1: Windows normalized compatibility fixture line endings | Added `.gitattributes` rule `fixtures/compat/* text eol=lf`. The independent recheck reported all 8 CI jobs green at `d1d109f`; the new revision carries the same rule. |
| B2: .NET partial section defaults | `Sections`, `EnvVar`, `ExitCode`, and `ErrorCodeSpec` use null-normalizing JSON constructors. The .NET `Partial_sections_round_trip_with_normalized_defaults` test covers an empty sections object, an omitted array, and an env item containing only its name. `Partial_dotnet_sections_output_is_accepted_by_docli_generate` passes serialized .NET JSON with those partial values to Rust `docli generate`; the full .NET suite passed (52 tests). |
| B3: nested global environment variable placement | The clap adapter emits the global env var on the command where it is declared and suppresses inherited copies below it. `global_environment_variable_is_emitted_on_its_declaring_command_only` covers `app > remote(--token, global, env TOKEN) > add`. Replacing the declaration check with unconditional global suppression made the test fail. The sprint plan now documents the declaring-command rule. |
| I1: item extras must be checked on output | Rust and .NET tests compare item extras from the serialized JSON value. Mutations skipping serialization for each Rust item extra failed `sections_unknown_keys_round_trip`. |
| I2: nullable option keys must remain present | `nullable_section_options_are_serialized_as_null` checks `option` and `exit_code` exist and are null for partial items. Adding `skip_serializing_if = "Option::is_none"` to either Rust field made the test fail. |
| I3: `hide_env(true)` names must not publish | `clap_environment_variables_are_emitted_at_the_defining_command` includes a hidden environment name and asserts it is absent. Removing the `is_hide_env_set()` filter made the test fail. |
| m1: positional env option naming | `positional_environment_option_uses_the_argument_name` checks the argument name; mutating the fallback to `WRONG` made the test fail. |
| m2: environment sort order | `environment_rows_are_sorted_by_name` supplies args in reverse name order; removing the sort made the test fail. |
| B4: required .NET exit-code value must not default to success | `ExitCode` now takes `int? code` and throws `JsonException` when it is absent or null. `Missing_exit_code_value_is_rejected` checks the supplied `sections.exit_codes` input. Audited all `[SetsRequiredMembers]` constructors: remaining required string parameters are explicitly null-checked, and no other required non-nullable member silently defaults. `dotnet test dotnet/Docli.sln -c Release` passed 53/53 on this revision. |
| m3: inherited-global suppression uses argument and environment identity | The suppression set now records `(arg id, env name)` independently of the row de-duplication insert. Tests cover root globals, three-level inheritance, sibling commands, local `--local` plus global `--glob` sharing `TOKEN`, and subcommand redeclarations with a changed environment name or a newly added environment name. |
| m4: stale global placement wording | The acceptance criterion above now says global variables are emitted on the declaring command. |
| B5: subcommand global redeclarations must retain their own environment rows | `redeclared_global_environment_uses_the_subcommand_environment_name` covers root `ROOT_TOKEN` and child `REMOTE_TOKEN` on the same global arg ID. `redeclared_global_without_parent_env_emits_child_environment` covers a parent global without an env and a child declaration with `REMOTE_TOKEN`. Both rows that are locally declared are emitted. |

No model changes were made outside the three specified section arrays and the
clap-derived environment rows. Section presentation and semantic validation
remain owned by e.4 and e.3b respectively.
