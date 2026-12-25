#!/usr/bin/env bash
# Evidence for unseen c1: the reading of eight repositories no rule was tuned on
# is what weeder says about them, and every number in the report follows.
#
# The report names the weeder it measured. Rules change, so today's weeder
# blocks other commits, and a report held to it would go stale at the next fix.
# This script builds the weeder the report names, judges the pinned commits with
# it, and refuses the report where a block has no judgement, a judgement has no
# block, or a table says anything else than the two together.
#
# The corpus is held to the draw's own terms: eight repositories, two for each
# language, every one a public source at a full sha.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"

report="docs/unseen-2026-12.md"
corpus="docs/calibration/corpus-unseen.toml"
ledger="docs/calibration/judgements-unseen.toml"

for file in "$report" "$corpus" "$ledger"; do
  [ -f "$file" ] || { echo "$file is missing" >&2; exit 1; }
done
command -v python3 >/dev/null 2>&1 || { echo "python3 is not on PATH" >&2; exit 3; }

measured="$(sed -nE 's/^- weeder was at commit `([0-9a-f]{40})`.*/\1/p' "$report")"
[ -n "$measured" ] || { echo "$report names no commit of weeder, so nothing can take the reading again" >&2; exit 1; }

scratch="$(mktemp -d)"
trap 'command -v trash >/dev/null 2>&1 && trash "$scratch"' EXIT

git clone --quiet --no-checkout "$(git rev-parse --path-format=absolute --git-common-dir)" "$scratch/weeder"
git -C "$scratch/weeder" -c advice.detachedHead=false checkout --quiet "$measured"
CARGO_TARGET_DIR="$scratch/target" cargo build --quiet --package xtask --manifest-path "$scratch/weeder/Cargo.toml"

# One run per repository, four at a time: most of a run is git handing over
# trees, and one after another they take most of an hour.
: > "$scratch/none.toml"
sed -nE 's/^name = "(.*)"$/\1/p' "$corpus" > "$scratch/names"
xargs -P 4 -I {} "$scratch/target/debug/xtask" calibrate \
  --corpus "$root/$corpus" --judgements "$root/$ledger" --first-run "$scratch/none.toml" \
  --limit 100 --only {} --out "$scratch/{}.md" --findings "$scratch/{}.json" \
  < "$scratch/names" > "$scratch/log" 2>&1 || { cat "$scratch/log" >&2; exit 1; }

python3 - "$report" "$corpus" "$ledger" "$scratch" <<'PY'
import collections, json, pathlib, re, sys

report, corpus, ledger = (pathlib.Path(path).read_text(encoding="utf-8") for path in sys.argv[1:4])
scratch = pathlib.Path(sys.argv[4])
complaints = []

LANGUAGES = ["TypeScript", "Python", "Rust", "Go"]
drawn, language = {}, None
for line in corpus.splitlines():
    if line[2:] in LANGUAGES:
        language = line[2:]
    elif found := re.fullmatch(r'name = "(.+)"', line):
        name = found[1]
        drawn[name] = [language]
    elif found := re.fullmatch(r'(source|tip) = "(.+)"', line):
        drawn[name].append(found[2])
for name, entry in drawn.items():
    if len(entry) != 3 or not entry[1].startswith("https://") or not re.fullmatch(r"[0-9a-f]{40}", entry[2]):
        complaints.append(f"{name} is not pinned by language, public source and full sha: {entry}")
if collections.Counter(entry[0] for entry in drawn.values()) != {one: 2 for one in LANGUAGES}:
    complaints.append(f"the corpus is not two repositories for each of {LANGUAGES}")

# The ledger, read as the flat list it is: a commit, then any rule of it that
# has an answer of its own.
classes, rules, commit, own = {}, {}, None, None
for line in ledger.splitlines():
    if line == "[[commit]]":
        commit, own = {}, None
    elif found := re.fullmatch(r"\[commit\.rules\.(\w+)\]", line):
        own = found[1]
    elif found := re.fullmatch(r'(repo|sha|classification) = "(.+)"', line):
        if own:
            rules[(commit["repo"], commit["sha"], own)] = found[2]
        else:
            commit[found[1]] = found[2]
            if found[1] == "classification":
                classes[(commit["repo"], commit["sha"])] = found[2]

COLUMNS = ["true-positive", "acceptable", "false-positive"]
per_repo, per_rule, blocks = {}, collections.defaultdict(collections.Counter), set()
for name in drawn:
    (measured,) = json.loads((scratch / f"{name}.json").read_text(encoding="utf-8"))
    tally = collections.Counter()
    for block in measured["blocked"]:
        key = (name, block["sha"])
        blocks.add(key)
        if key not in classes:
            complaints.append(f"{name} {block['sha'][:10]} is blocked and nobody has classed it")
            continue
        tally[classes[key]] += 1
        for rule in block["rules"]:
            per_rule[rule][rules.get((*key, rule), classes[key])] += 1
    per_repo[name] = [measured["judged"], len(measured["blocked"])] + [tally[one] for one in COLUMNS]
for name, sha in sorted(set(classes) - blocks):
    complaints.append(f"{name} {sha[:10]} is classed and weeder did not block it")

wanted = [f"| {name} | {drawn[name][0]} | " + " | ".join(map(str, row)) + " |" for name, row in per_repo.items()]
total = [sum(column) for column in zip(*per_repo.values())]
wanted.append("| **all** | | " + " | ".join(map(str, total)) + " |")
wanted += [
    f"| {rule} | {sum(tally.values())} | " + " | ".join(str(tally[one]) for one in COLUMNS) + " |"
    for rule, tally in per_rule.items()
]
written = [line for line in report.splitlines() if re.match(r"\| (?!repository|rule )", line)]
for line in sorted(set(wanted) - set(written)):
    complaints.append(f"the report does not carry this row: {line}")
for line in sorted(set(written) - set(wanted)):
    complaints.append(f"the report carries a row nothing measured: {line}")

judged, blocked, false = total[0], total[1], total[4]
headline = f"weeder wrongly blocked {false} of {judged} commits, {100 * false / judged:.1f} in every hundred."
if headline not in report:
    complaints.append(f"the first sentence is not the result: {headline}")

for complaint in complaints:
    print(complaint, file=sys.stderr)
if complaints:
    raise SystemExit(1)
print(f"{len(drawn)} repositories, {judged} commits judged, {blocked} blocked, {false} of them wrongly, and every one classed")
PY
