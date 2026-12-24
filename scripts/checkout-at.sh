#!/usr/bin/env bash
# A checkout of one repository at one commit, kept in a cache folder, whole or
# absent and never half of one (#162).
#
#   bash scripts/checkout-at.sh <repository> <commit> <folder>
#
# The caches weeder's evidence reads sit under the temporary directory, and two
# things leave a folder there that looks like a checkout and is not one: a clone
# cut short, and the system's cleaner, which deletes the files nobody read for a
# few days and leaves the directories. So a folder is used only where git
# answers that it is a repository of its own, at the commit asked for, with
# every tracked file as that commit holds it. Anything else is moved to the
# trash and fetched again. A clone is made beside the folder and renamed into
# place once it is whole, so a run that dies leaves nothing the next one trusts.
#
# WEEDER_TRASH_INTO names a folder to move a damaged checkout into instead of
# the trash, as in worktrees-prune.sh.
set -euo pipefail

source_url="${1:?the repository to fetch}"
commit="${2:?the full commit to check out}"
folder="${3:?the folder to keep it in}"

whole() {
  [ -d "$folder" ] || return 1
  # A folder with no repository of its own answers for whatever repository it
  # sits inside, so the top level git names has to be this folder.
  local top
  top="$(git -C "$folder" rev-parse --show-toplevel 2>/dev/null)" || return 1
  [ "$(cd "$top" && pwd -P)" = "$(cd "$folder" && pwd -P)" ] || return 1
  [ "$(git -C "$folder" rev-parse HEAD 2>/dev/null)" = "$commit" ] || return 1
  local changed
  changed="$(git -C "$folder" status --porcelain --untracked-files=no 2>/dev/null)" || return 1
  [ -z "$changed" ]
}

if whole; then
  exit 0
fi

if [ -e "$folder" ]; then
  echo "$folder is not a whole checkout of $commit, so it is set aside and fetched again" >&2
  if [ -n "${WEEDER_TRASH_INTO:-}" ]; then
    mv "$folder" "$WEEDER_TRASH_INTO/"
  elif command -v trash >/dev/null 2>&1; then
    trash "$folder"
  else
    echo "trash is not on PATH; nothing here deletes with rm. move $folder away and run this again" >&2
    exit 3
  fi
fi

mkdir -p "$(dirname "$folder")"
# This run's own scratch, removed by this run whatever happens to it.
partial="$(mktemp -d "$folder.partial.XXXXXX")"
trap '[ ! -d "$partial" ] || rm -r -f -- "$partial"' EXIT
# The evidence reads bytes, so the files are kept as the commit holds them
# whatever this machine's git does with line endings.
git clone -q --no-checkout -c core.autocrlf=false "$source_url" "$partial"
git -C "$partial" -c advice.detachedHead=false checkout -q "$commit"
mv "$partial" "$folder"
whole || {
  echo "$source_url gave no whole checkout of $commit at $folder" >&2
  exit 3
}
