# weeder, the judge of the diff

weeder is a static binary that reads what an agent produced and refuses dishonest growth: deleted or weakened tests, skips, stubs, swallowed errors, secrets, guardrail edits, dependency-direction violations. Milliseconds, zero tokens, every finding as SARIF 2.1.0. Three faces on one core: `weeder check` judges a diff and may block; `weeder scan` judges the tree and never blocks; `weeder guard` is the law in git through hooks. `weeder bite` proves a test fails without its change. Agents produce; weeder decides.

The map in `docs/tend/` is the plan and the proof. Read the project loop (`docs/tend/weeder.tend.html`) and then the loop you are working. Two documents govern from outside this repository and are read-only here: the garden's law, and the build brief weeder was commissioned under. Neither is in this tree; ask the owner for them. Where they disagree, the loop beats the brief and the law beats both.

## Layout

```
src/core/      pure: parse_diff → Hunks · classify_file → kind + lang · change (a changed file with both sides read) · tree (the repository a scan rule reads) · syntax (code vs comment vs literal, per line) · rules/check/<id>.rs and rules/scan/<id>.rs → Vec<Detection>, which the rule's `DETECTORS` entry names and settles into a Finding (a rule too long for one file is a folder, c4/ and r1/, whose mod.rs is the detector) · suite/ (how a test suite reads: cases, claims, markers, what each is about), collection/ (what a runner collects), settings/ (what a settings file states, one reader per format), names, block, release, program (the files a repository runs as programs), shape (the rules a repository declares for itself): what more than one rule reads, kept out of the rules so that none imports another · sarif::render → Log · table (the same findings for a terminal) · catalogue (rule ids, defaults, descriptions) · config · suppress · help (a command's own --help, parsed) · registry (manifest pins, the committed snapshot, lag)
src/seams/     I/O behind small functions, injected by faces: git/ (run starts it; diff, object, list, history, worktree and setting each ask one kind of question), exec (a command with a timeout), fs, reader (tilth-core: language detection, outlines, test shape, imports, callers)
src/faces/     the CLI subcommands: check/, scan, guard/, bite, hook, rules · law (the weeder.toml in force, and why not) · read (a changed file, both sides read)
src/cli.rs     the command line as clap declares it; src/main.rs turns it into a request for one face and prints the answer
tests/         integration tests that drive the real `weeder` binary on real git repositories in temp dirs (assert_cmd + tempfile); tests/common/ holds the fixture harness
fixtures/adversarial/<RULE>/<lang>/{fire,silent}/{before,after}/   one minimal repo history per rule per language: `before/` is committed as HEAD, `after/` is the working tree; a file `after/.weeder-commit` carries the commit message (for trailers) and is never copied. A scan rule judges one state, so its fixture carries `before/` alone and the tree is left as `before/` committed it
schemas/       vendored official schemas (sarif-schema-2.1.0.json)
xtask/         weeder's own measurements, the bench and never the product, a workspace member so they judge with the core the binary ships: `cargo xtask calibrate` writes docs/calibration-2026-09.md, `cargo xtask suppressions` counts the allowances each repository wrote, `cargo xtask mutate` is the recall campaign that plants one anti-pattern per case in real commits of the same corpus and writes the recall section of the same file. It reads every tree back after it writes into it, with its own scanner and never with weeder's: a case whose shape is not there afterwards is unplantable, counted per rule and language beside the misses, and charged to neither column
scripts/check/ evidence scripts a loop cites; run.sh is the runner tend verify uses, and scripts/corpus-scratch.sh fetches the calibration corpus at its pins so the evidence reads the same history the measurement did. scripts/umbrella-brand.sh fetches the umbrella at the version `.brand/products/weeder/petalsrc.example` names, so the brand and garden-fit checks are held to the umbrella's own files rather than to a copy of them kept here. scripts/checkout-at.sh is how every such checkout is kept under the temporary directory: whole at its commit, or fetched again
scripts/audit/ the re-grades, run by code rather than typed: blind-run.sh hands one case packet to one fresh auditor session, sighted-run.sh hands the report itself, and each writes its own `docs/calibration-audit*.md` from the answers. Redoing the ledger moves the sample both draw, so both are re-run when it is
scripts/proof/ evidence that starts a real agent session and writes what happened into docs/proof-2026-09.md
docs/          sarif.md · pleach.md · tend2-seam.md · calibration-2026-09.md · proof-2026-09.md · dogfood.md · dogfood/<loop>.md · ideas/ (free-standing ideas, not yet a loop) · tend/ (the map) · calibration/ (corpus.toml pins every repository the calibration judges by source and full sha, corpus-go.toml pins the Go history the recall campaign adds to it, corpus-rs.toml a Rust crate with integration targets the same way, judgements.toml classifies each block, first-run.toml is what the first run refused and is history rather than output)
examples/      pleach/plan.json · ci/github.yml (the workflow a repository copies; it runs action.yml by the tag of this version)
action.yml     the GitHub Action: installs the release garden.json names at the action's ref after checking its SHA-256, judges the pull request with `weeder check --format markdown`, writes the job summary and keeps one comment, and leaves the job to weeder's exit code
garden.json    the manifest the umbrella reads (F1); schemas/garden.schema.json is its vendored, flagged schema
SKILL.md       the whole binary in one file for an agent; its body must name every subcommand and flag `weeder --help` prints
.brand/products/weeder/   identity, colours (three measured accent candidates, flagged), voice, the mark in paper and soil-night
.github/workflows/      ci.yml (fmt, clippy and test on every pull request, and the suite again on the release profile for the latency budget on every one that changes more than prose, and the recall campaign on every one that can move what weeder catches, as `scripts/ci-changes.sh` decides) · windows.yml (the same suite on windows-latest on every push to master, never on a pull request or a timer, so Windows never holds a merge up; a failure opens or updates one issue labelled `windows`) · comment.yml (action.yml run by the tree of every pull request, `uses: ./`, with a weeder built from that tree: one leg that may write the comment and one with `pull-requests: read` that stands in for a fork) · release.yml (version check, the Windows gate that refuses a tagged commit windows.yml has not passed, platform matrix and the release page, which is the install; crates.io and npm only when the workflow is dispatched on a tag with `publish` set; dispatched on a branch it is a rehearsal that builds and packages every platform and publishes nothing)
npm/           the wrapper: install.js fetches the release binary, run.js proxies to it
LICENSE        MIT, naming the owner, flagged until confirmed · README.md carries the garden footer
```

Dependency direction is weeder's own doctrine and its D2 rule enforces it on itself: `core` imports nothing from `seams` or `faces`; `seams` may import `core` types; `faces` import both. Core does no I/O and never panics on input; failure lives in the return type.

## Engineering rules

- The failing test is the spec. Every rule lands as a failing fixture first, in every listed language (TypeScript/JavaScript, Python, Rust, Go, and bash for the rules `BASH_RULES` in `tests/catalogue_matrix.rs` names), then the detector. A test that cannot fail is not a test.
- Nothing mocked. Tests build a real git repo in a temp dir from the fixture, run the built binary, parse its SARIF. No in-process shortcuts for the faces.
- No stubs, TODOs, placeholders, fallbacks, or "phase two" comments in committed code. weeder refuses them in other people's diffs; it does not carry them.
- Rules detect shapes, never vendor or product names.
- Failure in return types: error enums written by hand, each implementing `std::error::Error`, no `unwrap`/`expect` outside tests unless the invariant is stated in a comment beside it.
- Delete with `trash`, never `rm`. Never `git reset`. Never touch the git stash. Push branches and open pull requests; plotplot, the umbrella, reviews and merges. Tag and publish a new version once its release evidence is on master: the owner's ruling of 2026-11-11 gives that to plotplot and weeder, and keeps a first launch his. Never force-push.
- Voice in every user-facing string: calm, precise, literate, a little wit. Sentence case. Product names lowercase (`weeder`, `tilth`, `pleach`). No exclamation marks. A finding states what was found, why it matters, and the next action, in that order. Never: supercharge, unlock, 10x, magic, synergy, revolutionary, game-changing, cutting-edge, seamless, effortless, next-gen, AI-powered.
- Exit codes: 0 clean or warnings only · 2 at least one block-level result · 3 weeder could not run (fail closed; the message says why). `scan` exits 0 or 3 only. A panic is exit 3 too: `main.rs` installs a hook that turns any panic into one line naming it as weeder's bug. The hook is a last resort and never a licence, core still returns its failures, and a panic the hook catches is a bug to fix.
- The same diff, tree and config write the same bytes, in any locale, time zone or process. `sarif::render` sorts results by file, line, rule id and message before it builds the log; nothing in `src/core/` iterates a hash container into output, and the ones that exist say so beside themselves; weeder writes no timestamp. `tests/determinism.rs` and `tests/sarif_order.rs` hold this up.
- The git seam reads a diff, a file at a ref and a commit message as lossy text: a repository with one latin-1 file in it must still be judged, and a rule matches ascii shapes, which a replacement character cannot hide. Every other question weeder asks git has a sha, a ref or a setting for an answer, and those are read strictly.
- Only unambiguous rules block by default: T1, T2, T3, T7, T8, T13, S1, X1, C1, C4 (on a check step or a check script made unable to fail; a loosened gate setting and a check step taken out warn), G1, G3 (on a NUL; its other control characters warn) and B1, and D2 and X2 where `[deps]` or a scope configures them. `src/core/catalogue.rs` is the source of truth and `docs/rules.md` is tested against it. Everything else warns, and warnings are for the human at the pull request, not for the agent.
- Five platforms, and Windows is one of them. A line that reaches for a platform-only module of the standard library sits behind `cfg(unix)` with a `cfg(windows)` twin under the same name or a comment beside the gate saying what Windows has instead; `scripts/check/platform-gates.sh` reads every such line and refuses the ones nobody answered for. `is_executable` and `make_executable` are the two with a meaning on both rather than an absence on one: git checks the execute bit before it runs a hook on unix, and on Windows it takes `X_OK` out of its `access` call, so a hook file that is there is one git runs and there is no mode to write. The compile can only be proven on a runner, because every grammar's build script wants the platform's own C compiler, so `windows.yml` runs the suite on `windows-latest` after every push to master, a failure opens or updates one issue labelled `windows` to fix after the fact (the owner's ruling of 2026-11-06), and `scripts/check/windows-ci.sh` reads that job out of master's newest run. `.gitattributes` turns every line-ending conversion off, because weeder judges bytes and Git for Windows is installed with `core.autocrlf` on.
- One mebibyte is where a file stops being code weeder reads: `core::change::READABLE`. Above it a side is weighed and its lines are read, and the parser is asked nothing, because outlining a blob costs more than every rule in a run together and G2 already reports the file itself. Both faces obey it, and `tests/rule_g2.rs` holds the other half: a credential planted past the cap is still found, so the cap is a cost declined and not a place to hide in.
- A file is read once. The face scans each side into a `syntax::Mask` on the way in and every rule reads that one scan, the way it already reads the outline the face made; a rule that scans a file of its own is the bug the latency budget caught. The scan keeps the runs of code, comment and literal a line is made of rather than a kind per character, so it weighs about what the file does, and a view of a line that is all one kind is the line itself rather than a copy of it.
- Both sides of every changed file are read in one question to git. `git::files_at_ref` and `git::files_in_index` list what the ref or the index holds and hand the objects to a single `cat-file --batch`; a `git show` per file costs a process per file, and starting a process is most of what reading a small one costs. The listings are how a path with anything in it, a newline included, still names its own object.
- A worker's dogfood notes on tend, pleach and umbel are kept out of the tree, and `.gitignore` names where they go: one file per loop, never one shared file, because two writers on one file conflict at every landing. Those notes are a letter to the maintainers of three other tools, carrying their unreleased paths and their versions, and they are not weeder's to publish.
- Most corpus-backed evidence runs in no routine: of `scripts/check/`, CI runs the scripts that need nothing but the tree, which `ci.yml` lists, and `recall-bar.sh --public` on a pull request that can move recall (#202), over every source but the one `corpus.toml` marks private, which no runner has a key to. `calibrate.sh`, the other `recall*.sh`, `corpus-pinned.sh`, `suppression-rate.sh`, `audit-transcript.sh` and `packet-cache-free.sh` each need the corpus fetched at its pins. A generated file can therefore sit in the tree disagreeing with the code that writes it, and one did: the recall section said 2762 caught where the campaign produces 2761. Run the corpus set before any release and after anything that touches a rule, a generator or the corpus, and remember that the audits are anchored to those files by hash: correcting a measurement moves the seeded sample and can cost fresh auditor sessions.
- The suppression tokens are `Weeder-allow:` in a commit message and `weeder-allow <RULE>:` on a line, and the gate reads those and nothing else. They carried the tool's older name until 2026-09-08 because the finding messages that teach them were sealed into the blind audit's case packets, and the rename cost what that seal was worth: forty fresh auditor sessions, blind and sighted, on regenerated packets. It cost that once. The seal now covers the judged content alone, the rule ids, each finding's level, path and line, and the hunks, so a message's wording can be improved without buying forty more. `cargo xtask suppressions` counts both spellings when it reads a history, because a history read is not the gate; honouring both in the gate would be the shim weeder does not ship. The reason is written beside the parser in `src/core/suppress.rs`; do not tidy it.
- `plans/` and the commit subjects are evidence, not clutter. `scripts/check/bite-kill.sh` counts the nodes out of `plans/*.plan.json` and the landings out of `git log --all`, and holds `docs/bite-2026-09.md` to both, so that no prose can move the number that keeps `bite` unshipped. Ignoring the plans, rewriting a `pleach: <id> verified|quarantined` subject, or deleting a branch that carries one, breaks a shipped claim; `quarantine/calibration-audit` holds a landing no other branch has. Re-run the check after any of it, and regenerate the report's rows when a node lands again.
- Actions build, test and publish weeder and do nothing else, within GitHub's terms and no more than the project needs: no timer, a job limit of an hour or less on every job, and a run replaced by a newer push is stopped. `tests/workflows.rs` holds every workflow and the example to that.
- A helper's worktree under `.claude/worktrees/` goes when its branch merges: the step that reports the merge runs `bash scripts/worktrees-prune.sh`, which removes every one that is clean and landed (`--mine` once your own helpers have reported, because their locks name your session), and `scripts/check/worktrees.sh` fails while one is left (#133).
- A worker that is genuinely blocked writes `BLOCKED.md` at the repository root, and the file is not ignored, so it reaches the quarantine branch and the conductor can read why.

## Toolchain

```
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
cargo xtask mutate                             # the recall campaign, on the calibration corpus
bash scripts/check/run.sh tests/<name>.rs     # one evidence file, the way the verifier runs it
tend next docs/tend                           # where things stand
```

`rust-toolchain.toml` names the one Rust that this Mac and every workflow use,
so a new clippy arrives as a pull request instead of as a red master (#165).
Dependabot proposes the bump; the lints it brings are fixed in that same pull
request. `tests/workflows.rs` refuses a workflow that names a Rust of its own,
and an action whose comment is not the exact release it pins (#154).

The dev profile is optimised because the suites spend their time running weeder
and not compiling it; `Cargo.toml` says what each half costs.

`cargo xtask mutate` reads the corpus calibration judges,
`docs/calibration/corpus.toml`, and walks the window that ends at each entry's
pinned tip, so a commit pushed to a source after the pin plants no case and
moves no number. The garden five write no Go between them, so
`docs/calibration/corpus-go.toml` pins two Go projects the same way, and their
Rust holds no integration target, so `docs/calibration/corpus-rs.toml` pins a
crate that has them; the campaign reads all three files; `--corpus <path>` reads another instead, which is how
the suites measure a history they built themselves. Every source is fetched at
its pin into `weeder-recall-corpus` under the temporary directory, or wherever
`WEEDER_RECALL_CACHE` names, and is only ever read from.

`tilth-core` is a git dependency on `https://github.com/jahala/tilth`, pinned by rev to the commit the tilth agent landed (the tilth-core loop names it). Nothing weeder is built from points at a path on this machine; the worktree at `.context/tilth-core` exists only so the evidence script can run the crate's own suite.

<!-- tend:begin -->
## tend — this project plans on loops

- Orient first: `tend next docs/tend` (or the `loop_next` MCP tool) — next up, running now, needs-you, gone stale.
- Nothing gets built that is not a loop first: shape the goal and its checks on the map before any code.
- Only `tend verify` writes a pass. Never hand-flip a checkbox — a naked [x] renders claimed, not proven.
- Done is what the checks say: a loop is done when every check on it carries a verified pass, and not one commit sooner.
- Record decisions, scope-outs and dead ends in the loop's `## Tried` — append-only memory for whoever comes next.
- The map holds bets, not maybes: ideas attached to a loop park in its `## Tried`; free-standing ideas park in `docs/ideas/`; shaping is the only transition onto the map.
- The by-laws are `docs/tend/practices.md` — the lessons this repository earned, carried into every work order. A line enters it by citing the `## Tried` entries that paid for it.
<!-- tend:end -->
