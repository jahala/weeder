#!/usr/bin/env bash
# Evidence for tilth-core.tend.html c1: the crate weeder pins is green.
# The published crate records the commit it was packaged from, so that commit is
# read out of the copy cargo builds weeder on, checked out under the temporary
# directory, and tilth's CI trio and the crate's acceptance test run there.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
repo="https://github.com/jahala/tilth"
command -v jq >/dev/null 2>&1 || { echo "jq is not on PATH" >&2; exit 3; }

manifest="$(cargo metadata --format-version 1 --locked --manifest-path "$root/Cargo.toml" \
  | jq -r '.packages[] | select(.name == "tilth-core") | .manifest_path')"
packaged="$(dirname "$manifest")/.cargo_vcs_info.json"
[ -f "$packaged" ] || { echo "the tilth-core weeder builds on names no commit: $packaged is missing" >&2; exit 3; }
want="$(jq -r '.git.sha1 // empty' "$packaged")"
[ -n "$want" ] || { echo "$packaged names no commit" >&2; exit 3; }

tree="${TMPDIR:-/tmp}/weeder-tilth-core-$want"
bash "$root/scripts/checkout-at.sh" "$repo" "$want" "$tree"
cd "$tree"
[ -f crates/tilth-core/Cargo.toml ] || { echo "crates/tilth-core/Cargo.toml missing at $want" >&2; exit 1; }
grep -q 'tilth-core' Cargo.toml || { echo "root Cargo.toml does not depend on tilth-core" >&2; exit 1; }
cargo fmt --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
cargo test -p tilth-core --test api
echo "tilth-core: $want green in $tree"
