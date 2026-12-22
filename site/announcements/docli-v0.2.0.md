# docli v0.2.0 — Published as sc-docli

**Released:** October 14, 2026 · **Install:** `cargo install sc-docli` (Rust/crates.io), `brew install randlee/tap/docli` (macOS), `scoop install randlee/docli` (Windows), `winget install randlee.docli`, or the signed [release archives](https://github.com/randlee/docli/releases/tag/v0.2.0)

[Changelog](https://github.com/randlee/docli/blob/main/CHANGELOG.md) · [Release notes](https://github.com/randlee/docli/releases/tag/v0.2.0)

---

## Installer

**As someone installing docli, I want one predictable package name, so that `cargo install` works on the first try.**

docli is published on crates.io as **`sc-docli`** — the `docli` crate name is owned
by another project, and this release settles on the qualified id rather than
renaming the product.

The CLI is unchanged: the binaries are still `docli` and `cargo-docli`. GitHub
Release archives keep the **`docli`** product prefix; only the crates.io package id
is `sc-docli`. If you need a fixed binary, pin the version explicitly:
`cargo install sc-docli --version 0.2.0`.
