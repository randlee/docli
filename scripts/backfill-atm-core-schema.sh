#!/usr/bin/env bash
# Generate historical SQLite schemas by running each release's own constructor.
set -euo pipefail

if (( $# < 3 )); then
  echo "Usage: $0 <atm-core-repo> <out-dir> <tag>..." >&2
  exit 2
fi
repo="$(cd "$1" && pwd -P)"
mkdir -p "$2"
out="$(cd "$2" && pwd -P)"
shift 2
script_dir="$(cd "$(dirname "$0")" && pwd -P)"
tbls_bin="${TBLS_BIN:-tbls}"
expected_version="1.97.0" # sc-runtime template/tools/tbls.toml
actual_version="$("$tbls_bin" version)"
if [[ "$actual_version" != "$expected_version" ]]; then
  echo "tbls version mismatch: expected $expected_version, got $actual_version" >&2
  exit 1
fi
scratch="$(mktemp -d "${TMPDIR:-/tmp}/docli-atm-schema.XXXXXXXX")"
checkout="$scratch/checkout"
cleanup() {
  if [[ -e "$checkout/.git" ]]; then
    git -C "$repo" worktree remove --force "$checkout" || return 1
  fi
  rm -rf "$scratch"
}
trap cleanup EXIT
for tag in "$@"; do
  case "$tag" in
    # v1.2.0: crates/atm-rusqlite/src/boundary_assembly.rs:73
    v1.2.0) crate=atm-rusqlite; type=atm_rusqlite::SqliteBoundaryAssembly ;;
    # v1.2.2: crates/atm-storage-rusqlite/src/lib.rs:442
    v1.2.2) crate=atm-storage-rusqlite; type=atm_storage_rusqlite::SqliteStorageBackend ;;
    # v1.4.2: crates/atm-storage-rusqlite/src/lib.rs:695
    v1.4.2) crate=atm-storage-rusqlite; type=atm_storage_rusqlite::SqliteStorageBackend ;;
    # v1.5.0: crates/atm-storage-rusqlite/src/lib.rs:758
    v1.5.0) crate=atm-storage-rusqlite; type=atm_storage_rusqlite::SqliteStorageBackend ;;
    # v1.6.0: crates/atm-storage-rusqlite/src/lib.rs:788
    v1.6.0) crate=atm-storage-rusqlite; type=atm_storage_rusqlite::SqliteStorageBackend ;;
    # v1.7.0: crates/atm-storage-rusqlite/src/lib.rs:496
    v1.7.0) crate=atm-storage-rusqlite; type=atm_storage_rusqlite::SqliteStorageBackend ;;
    # v1.7.2: crates/atm-storage-rusqlite/src/lib.rs:497
    v1.7.2) crate=atm-storage-rusqlite; type=atm_storage_rusqlite::SqliteStorageBackend ;;
    *) echo "Unsupported atm-core tag: $tag" >&2; exit 2 ;;
  esac
  git -C "$repo" worktree add --detach "$checkout" "$tag"
  mkdir -p "$checkout/crates/$crate/examples"
  cat > "$checkout/crates/$crate/examples/docli_schema_backfill.rs" <<DRIVER
fn main() {
    $type::new("mail.db").expect("initialize atm-core schema");
}
DRIVER
  echo "Generating $tag" >&2
  (cd "$scratch" && CARGO_TARGET_DIR="$scratch/target" cargo run --locked --manifest-path "$checkout/crates/$crate/Cargo.toml" --example docli_schema_backfill)
  mkdir -p "$out/$tag/mail"
  (cd "$scratch" && "$tbls_bin" out --sort --config "$script_dir/tbls-atm-core.yml") > "$scratch/snapshot.json"
  mv "$scratch/snapshot.json" "$out/$tag/mail/sqlite.tbls.json"
  git -C "$repo" worktree remove --force "$checkout"
  rm -f "$scratch/mail.db" "$scratch/mail.db-shm" "$scratch/mail.db-wal"
done
