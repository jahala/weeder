#!/usr/bin/env bash
# What a pull request changed, read from its range, for the jobs that cost most:
# whether it is code (#35), and whether it can move what weeder catches (#202).
#
# Usage: ci-changes.sh <base> <head>, run inside the repository. The script asks
# git itself, so what it reads is what git writes: `-z`, so a path with a newline
# in it is still one path, and `--no-renames`, so a file moved out of code is
# listed by the path it left as well as the one it reached (#159). The answer is
# two lines for $GITHUB_OUTPUT. A range git cannot answer for is a yes to both,
# and so is an empty one, because neither says what changed.
#
# `code=false` when every path is prose: what cannot change the release binary or
# what tests/speed.rs times, so markdown, anything under docs/ or .brand/, and
# the licence. Below fixtures/ and tests/ nothing is prose, since the suite reads
# it there. The check job still runs on prose; only the latency job skips it.
#
# `recall=false` when no path is weeder's own source, what it is built from, the
# campaign that measures it, or the corpus and the bar that campaign reads.

base="${1:?usage: ci-changes.sh <base> <head>}"
head="${2:?usage: ci-changes.sh <base> <head>}"

list="$(mktemp)"
trap 'rm -f "$list"' EXIT

if ! git diff -z --name-only --no-renames "$base...$head" >"$list" || [ ! -s "$list" ]; then
  printf 'code=true\nrecall=true\n'
  exit 0
fi

code=false
recall=false
while IFS= read -r -d '' path; do
  case "$path" in
    fixtures/* | tests/*) code=true ;;
    *.md | docs/* | .brand/* | LICENSE) ;;
    *) code=true ;;
  esac
  case "$path" in
    src/* | xtask/* | Cargo.toml | Cargo.lock) recall=true ;;
    docs/calibration/corpus*.toml | scripts/check/recall-bar.sh) recall=true ;;
  esac
done <"$list"

printf 'code=%s\nrecall=%s\n' "$code" "$recall"
