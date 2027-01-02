# Architecture

What weeder is, what it promises, and the state of the evidence behind each promise. `AGENTS.md` holds the layout and the working rules; the map in `docs/tend/` holds the plan; `docs/decisions.md` indexes the rulings. This file holds what none of them states: the trust model, and which mechanisms are proven, assumed or open.

## 1. What weeder is

A static binary that judges what an agent produced and refuses dishonest growth: deleted or weakened tests, skips, stubs, swallowed errors, secrets, guardrail edits and dependency-direction violations. It reads git, runs no model, writes SARIF 2.1.0, and leaves with an exit code (0 clean or warnings, 2 a block, 3 could not run). Its users are maintainers reviewing agent-written changes, teams running agents on several harnesses, and the garden's own fleets through pleach.

## 2. Binding principles

1. The change being judged never supplies the law it is judged by. The configuration, the rule set and the hooks that run weeder come from a state the change did not write. *(Not yet true for the hooks: see §6, T-3.)*
2. Fail closed. Anything weeder cannot read is exit 3, never exit 0.
3. Only a finding that admits one reading blocks. `src/core/catalogue.rs` holds the level of every rule.
4. Deterministic output. The same diff, tree and config write the same bytes (`tests/determinism.rs`, `tests/sarif_order.rs`).
5. Core computes and reaches nothing. I/O lives in `src/seams/`; `src/faces/` join the two (`AGENTS.md`, enforced by D2 on weeder's own tree).

## 3. Layers

`core` (pure) ← `seams` (git, exec, fs, reader) ← `faces` (check, scan, guard, hook, bite, rules). Arrows point at what a layer may import. `weeder.toml [deps]` declares it; `tests/self_check.rs` and `tests/core_purity.rs` hold it. A rule may read any part of `core`; what two rules share lives beside the rules in `core` (a suite, a setting, a workflow), so no rule imports another. `src/cli.rs` declares the command line, and `src/main.rs` turns it into a request for one face. The details of each module are in `AGENTS.md`.

## 4. The trust model

The adversary is the agent whose change is judged. It has the same file-system and git access as the person it works for. It controls:

- every tracked and untracked file in the working tree, including `weeder.toml`, `.gitattributes` and a hooks directory kept in the tree;
- the git directory: `.git/info/attributes`, `.git/info/exclude`, `.git/config`, the `weeder-hooks` directory `guard install` writes by default, index flags such as skip-worktree;
- commit messages, including `Weeder-allow:` trailers;
- the commands it runs, in any spelling the shell accepts.

It does not control: a base commit that is already on a protected branch, and a CI runner that checks out the change fresh.

So the wall is CI running `weeder check --base <protected branch> --strict` from a clean checkout, with the law read from the base. Local hooks and harness hooks are early warning. They catch honest mistakes and cheap evasions, and they cannot stop an agent that works at defeating them. Every document that describes the local layers must say so.

## 5. Components and contracts

| Contract | Consumer | Where it is pinned |
|---|---|---|
| Exit codes 0, 2, 3 | pleach, CI, git hooks, harness hooks | `tests/check_exit.rs`, `tests/panic_hook.rs` |
| SARIF 2.1.0 log | GitHub code scanning, any reader | `docs/sarif.md`, `tests/sarif_schema.rs` |
| Rule catalogue | `weeder rules`, `docs/rules.md` | `tests/docs_rules.rs`, `tests/catalogue_matrix.rs` |
| Git hooks (`guard`) | git | `tests/guard_*.rs` |
| Harness hooks (`hook claude\|gemini\|codex`) | Claude Code, Gemini CLI, Codex | `tests/hook_*.rs` |
| Garden manifest | the plotplot umbrella | `garden.json`, `tests/garden_manifest.rs` |
| pleach smoke gate | pleach | `docs/pleach.md`, `examples/pleach/plan.json` |

## 6. Mechanisms and their risk status

| Mechanism | Status | Evidence |
|---|---|---|
| Rules detect their shapes in ts, py, rs, go | proven | `tests/catalogue_matrix.rs`: every rule fires and stays silent per language |
| Block-level false positives under 2 percent of commits | proven for 0.6.0 on the garden's own repositories | `docs/calibration-2026-09.md`, blind re-grade in `docs/calibration-audit-blind-2026-09.md`; a sealed record of 0.6.0, `docs/calibration/README.md` |
| The same in repositories no rule was tuned on | open: 2.0 percent of 800 commits, on the bar and not under it | `docs/unseen-2026-12.md` |
| Recall of every rule that can block, 95 percent or better in each language it is planted in | proven on the pinned corpus | `scripts/check/recall-bar.sh`, which CI runs on every pull request that can move it; the figures in `docs/calibration-2026-09.md` are 0.6.0's. The cases are weeder's own planter's; an outside set is issue #180 |
| Latency budget | proven in CI | `tests/speed.rs` on the release profile |
| Never panics on input | proven for the diff parser, the classifier and the syntax scan | `tests/core_hostile.rs` (proptest) |
| T-1: the law comes from a state the change did not write | proven | `check` and every hook read `weeder.toml` at the base of the range (`read_law` in `src/faces/law.rs`); `tests/check_law_source.rs` drives the CI, `--staged`, guard and harness forms. A base law this weeder cannot read judges only a change that rewrites `weeder.toml` alone, at the catalogue's levels and under C1, and every other change exits 3; `tests/law_migration.rs` drives the same forms |
| T-2: git shows weeder every changed line | proven | every diff runs with `--text`, and a file whose path says it is text is read as text whatever its bytes hold (`readable` in `src/faces/read.rs`); `tests/check_binary_blind.rs` hides a stub, a secret, a skip and a conflict marker three ways in four languages |
| T-3: the hooks that run weeder are weeder's | **open, fails open** | by default the hooks live in `weeder-hooks` in the shared git directory, outside the tree a change edits, so a diff can no longer rewrite them and land through them; a repository that passes `--hooks-dir .githooks` keeps them in the tree. Still open: any process on the machine can write the git directory or point `core.hooksPath` elsewhere. `guard status` compares each hook weeder wrote with what it would write, and says so when they differ (`tests/guard_status.rs`), so the change is seen by whoever asks and not prevented; the check in CI is the gate nobody edits from here |
| T-4: a harness hook sees every commit | **open** | `PreToolUse` finds `git` under its own name and behind the usual launchers (`env`, `command`, `sudo`, `xargs`), and a script or an alias that commits still gets past it. `Stop` judges the tree and then the commits under `HEAD` that git's reflog says the session made, so what got past is answered for when the turn ends. A commit left on a branch the session has since switched away from is not |
| `bite` proves a test fails without its change | unshipped by measurement | `docs/bite-2026-09.md` |

## 7. Deployment and install

Release tarballs for five targets, each with a SHA-256, from `.github/workflows/release.yml`. The crate and the npm wrapper have never published. Nothing in the crate stands in the way since `tilth-core` came from crates.io (issue #45), and it goes out with the next release; the npm token is still empty. Until both work, the tarball is the only install, and `garden.json`, `npm/install.js` and `examples/ci/github.yml` must not point anywhere else.

## 8. Security baseline

- git runs from argument arrays with `core.quotepath=false`, and every diff with `--text --no-ext-diff --no-textconv --no-color`.
- A secret is never echoed; X1 names the shape and the line.
- A panic is exit 3.
- `scan --refresh-snapshot` reaches the registries through curl; `scan` runs the programs `[docs] commands` names.
- Vulnerabilities are reported privately (`SECURITY.md`).

## 9. Variability

A repository adapts weeder through `weeder.toml` alone: levels per rule, levels per path (`[[overrides]]`), scope, the paths no rule reads (`[scope] exclude`), layers, guardrail paths, entry points, thresholds, and rules of its own (`[[shapes]]`). weeder's rules detect shapes and never name vendors or products; a repository's may name anything. The keys are listed in `docs/rules.md`.

## 10. Out of scope

Rules that name vendors or products. Inbound prompt-injection quarantine. Spend rules. A model in the loop. Style.
