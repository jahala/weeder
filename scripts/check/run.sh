#!/usr/bin/env bash
# The evidence runner `tend verify` calls: `bash scripts/check/run.sh {evidence}`.
# Maps an evidence path to the command that proves it, so a check can cite the
# real test file (stamps then key on the test's content, not on a wrapper).
set -euo pipefail
evidence="${1:?evidence path required}"
case "$evidence" in
  xtask/tests/*.rs)
    name="$(basename "$evidence" .rs)"
    exec cargo test --package xtask --test "$name" -- --nocapture
    ;;
  xtask/src/*.rs)
    # A planter's read-back is a unit test beside the planter (#151). A filter
    # that matches nothing exits 0, so a file that holds no test is refused
    # rather than read as proof.
    module="${evidence#xtask/src/}"
    module="${module%.rs}"
    module="${module%/mod}"
    module="${module//\//::}"
    listed="$(cargo test --quiet --package xtask --bin xtask -- --list "$module::")"
    grep -q ': test$' <<<"$listed" || {
      echo "run.sh: $evidence holds no test, so it proves nothing" >&2
      exit 1
    }
    exec cargo test --package xtask --bin xtask -- --nocapture "$module::"
    ;;
  tests/speed.rs)
    # The latency budget is a wall-clock claim about the binary people run, and
    # the tests that hold it are absent from a debug build. This evidence is
    # measured on the release profile or it is not measured at all.
    exec cargo test --release --test speed -- --nocapture
    ;;
  tests/*.rs)
    name="$(basename "$evidence" .rs)"
    exec cargo test --test "$name" -- --nocapture
    ;;
  *.sh)
    exec bash "$evidence"
    ;;
  *)
    echo "run.sh: no runner for evidence '$evidence' (expected tests/<name>.rs, xtask/tests/<name>.rs, a module under xtask/src with tests in it, or a .sh script)" >&2
    exit 3
    ;;
esac
