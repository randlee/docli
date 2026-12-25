#!/usr/bin/env bash
# Capture docli's clap tree and render site/cli/index.html for GitHub Pages.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

cargo build --release --bin docli --bin dump-cli-model

target_dir="${CARGO_TARGET_DIR:-$ROOT/target}"
if [[ "$target_dir" != /* ]]; then
  target_dir="$ROOT/$target_dir"
fi

mkdir -p fixtures/repos site/cli
model_tmp="$(mktemp "$ROOT/fixtures/repos/docli.json.XXXXXX")"
trap 'rm -f "$model_tmp"' EXIT
"$target_dir/release/dump-cli-model" > "$model_tmp"
test -s "$model_tmp"
mv "$model_tmp" fixtures/repos/docli.json
"$target_dir/release/docli" generate \
  --input fixtures/repos/docli.json \
  --html site/cli \
  --json >/dev/null

test -f site/cli/index.html
echo "Wrote fixtures/repos/docli.json and site/cli/index.html"
