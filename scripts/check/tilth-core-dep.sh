#!/usr/bin/env bash
# Evidence for tilth-core.tend.html c2: weeder reads code through the crate it
# pins, and through nothing else. The manifest names one exact version on
# crates.io; the resolved graph agrees, which is what catches a patch or a path
# override wherever it was written, a `[patch]` table, a `[replace]` entry, or
# a .cargo/config.toml on this machine. Then the build runs, because a pin that
# does not compile is not a dependency.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"

registry="registry+https://github.com/rust-lang/crates.io-index"
status=0

command -v jq >/dev/null 2>&1 || { echo "jq is not on PATH" >&2; exit 3; }

# The manifest: one dependency line, and one exact version on it. A range would
# let a lock file written on another day read the same code differently.
manifest="$(grep -E '^tilth-core *=' Cargo.toml || true)"
[ -n "$manifest" ] || { echo "Cargo.toml declares no tilth-core dependency" >&2; exit 1; }
version="$(printf '%s\n' "$manifest" | sed -nE 's/^tilth-core *= *"=([0-9]+\.[0-9]+\.[0-9]+)"$/\1/p')"
[ -n "$version" ] || { echo "the tilth-core dependency is not one exact version: $manifest" >&2; exit 1; }

# No local patch: not in the manifest, and not in a cargo config beside it.
if grep -qE '^\[(patch|replace)' Cargo.toml; then
  echo "Cargo.toml carries a [patch] or [replace] table; the pin would not be what builds" >&2
  status=1
fi
# A cargo config beside the manifest is not refused for existing: `cargo xtask`
# is an alias and lives in one. What is refused is anything in such a file that
# could decide where a dependency comes from, so every table other than [alias]
# and every `paths` key is a complaint, and the resolved graph below is what
# settles the pin either way.
for config in .cargo/config.toml .cargo/config; do
  [ -f "$config" ] || continue
  stray="$(grep -E '^[[:space:]]*\[' "$config" | grep -vE '^[[:space:]]*\[alias\]' || true)"
  if [ -n "$stray" ]; then
    echo "$config carries a table other than [alias]: $(echo "$stray" | tr '\n' ' '). a cargo config beside the manifest can redirect the pin" >&2
    status=1
  fi
  if grep -qE '^[[:space:]]*paths[[:space:]]*=' "$config"; then
    echo "$config sets paths, which replaces a dependency with a directory on this machine" >&2
    status=1
  fi
done

# The resolved graph: one tilth-core, from crates.io, at that version.
resolved="$(cargo metadata --format-version 1 --locked \
  | jq -r '.packages[] | select(.name == "tilth-core") | "\(.source // "local") \(.version)"')"
expected="$registry $version"
if [ "$resolved" != "$expected" ]; then
  echo "cargo resolves tilth-core to '$resolved', not '$expected'" >&2
  status=1
fi

# Only one crate in the graph parses code, and it is that one.
parsers="$(cargo metadata --format-version 1 --locked \
  | jq -r '[.packages[] | select(.name == "tilth-core")] | length')"
[ "$parsers" = "1" ] || { echo "the graph holds $parsers copies of tilth-core" >&2; status=1; }

cargo build || status=1

[ "$status" -eq 0 ] || exit "$status"
echo "tilth-core: $version from crates.io, no patch, and weeder builds on it"
