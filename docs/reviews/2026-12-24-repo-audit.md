# Repository audit, 2026-12-24

Scope: the whole repository at `ce8ba6d` (v0.6.0 and what landed after it), and every open issue. Method: every gate run locally, CI and release history read, the previous audit's gap register checked line by line, and each finding below reproduced before it was written down. The owner asked for the fixes as well as the findings, so most of what follows is already fixed; each finding says where.

## Verdict

weeder is on track: the law now comes from the base of a change, which was the last audit's worst finding, and the pinned corpus still puts block-level false positives at 0.16 percent of commits. What had slipped was the inside of the house, where the rules had grown into one another, checks that nobody ran had gone stale, and several rules missed shapes that agents really write.

## Scoreboard

| Measure | State |
|---|---|
| `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| Tests | 793 passed, 0 failed, 0 ignored. The source holds 67 more test functions than before this audit's work |
| Skipped or ignored tests | none |
| `cargo audit` | 0 vulnerabilities after F14; one warning, an unmaintained YAML reader the tests use and the product does not ship |
| CI on `master`, last 40 runs | 36 green, 3 red, 1 running |
| Windows on `master` | 28 green, 3 red before this audit. Its first batch turned it red (#200), and the third turned it green again. The release rehearsal of all five platforms is green |
| Releases | v0.4.0 to v0.6.0, as tarballs with checksums. The crate and the npm package have never published |
| Branch protection on `master` | none |
| Largest file in `src/` | 965 lines, was 1,590 |
| Rules that import another rule | 0, was 18 files |
| Calibration | 635 commits judged, 26 blocked (27 for 0.6.0): 6 true, 19 acceptable, 1 false, which is 0.16 percent. Warnings fell from 190 to 168 |
| Recall | 3767 of 3788 planted cheats caught, against 3766 of 3787 for 0.6.0 in the same campaign, and every blocking rule is at 95 percent or more in all four languages |
| Latency | the worst case costs 660 ms of processor time, against 957 ms for 0.6.0 on the same machine (F20) |
| Open issues | 14 closed by the rule fixes and 7 by the first batch; 19 stay open, each in the gap register or the decisions below |

## Findings, ranked by blast radius

Every finding is CONFIRMED, by a test that failed first or a command that showed it, unless it says otherwise.

### High: the gate said yes, or said nothing, where it should not

**F1. A commit behind a launcher passed the harness hook.** Fixed, the second half with #198.
`src/core/hook.rs` looked for a program literally named `git`. `env git commit`, `command git commit` and `xargs git commit` over a red index all got exit 0. The last audit reported this as its F4, left it off the map, and nobody filed it.
- Fixed: the launchers are read, in `src/core/shell.rs`.
- Fixed: `Stop` judges the commits the session made as well as the tree, so a commit made by a script no longer hides behind a clean one.

**F2. `guard status` said "live" over a hook that judges nothing.** Fixed.
`src/faces/guard/install.rs` took weeder's marker comment as proof. With `exit 0` written above the call, the report still ended "weeder guard is live". It now compares the file with what weeder would write, using the comparison C1 already had.

**F3. Whole test suites were invisible to the test rules.** Fixed (#185, #157).
`src/core/classify.rs` knew `.spec.` and `.test.` and not `.e2e-spec.`, so an `it.skip` added to `trash.e2e-spec.ts` was never read. A `test/` folder was production code.

**F4. T3 did not know seven ways to switch a test off.** Fixed (#176).
`it.fails`, `test.fail`, `test.fixme`, a `pytest.skip()` in the body, `self.skipTest()`, `@unittest.expectedFailure` and a module's `pytestmark`. Each is silent under a condition and as an ordinary method on some other object.

**F5. T9 took `expect(true).toBe(true)` for an assertion.** Fixed (#175).
A new `src/core/suite/constant.rs` says which claims cannot fail, and errs towards believing a claim it cannot read whole.

**F22. A merge was judged for what the other branch did, and not for what it lost.** Fixed (#204, decision D-42).
The commit hook compared a merge with the branch's own tip. Every test `master` had removed read as removed again, so the merge needed a blanket allowance, and a test that `master` had added and the merge dropped was never mentioned. weeder now compares it with the merge git makes of the same parents. Over 376 real merges that had conflicts, blocks fell from 74 to 4: one is two tests that a merge had really dropped, one a guardrail file it wrote by hand, and two are wrong.

### High: structure

**F6. Eighteen rules imported another rule.** Fixed, decision D-37.
A helper written for one rule was borrowed by the next until the helpers ran to between 793 and 1,590 lines inside the rules' own folder. An edit made for one rule could change another that nobody was looking at. What rules share now lives beside them in `src/core/`, and `tests/core_purity.rs` refuses a rule that imports another. That test used to miss some of the ways an import can be written, and reads them all now.

**F7. Evidence scripts rot in silence.** Fixed for the ones that need nothing from the network.
`scripts/check/adding-a-rule.sh` had failed on `master` since the page it checks gained a paragraph on bash. Nothing runs these scripts until somebody earns a stamp again. CI now runs the seven that need only the tree. The ones that read the pinned corpus still run by hand, before a release and after a rule changes.

### Medium: a finding that wastes a person's time

A false block teaches people to write allowances, so each of these costs more than its size.

**F8. T2 blocked assertions that left with the feature they checked.** Fixed (#184, decision D-39). This loosens a blocking rule, so it is held from five sides. A rename, a name the change still says, a name an untouched file still reads, a local that shares the word, and a second loss beside the removal all still block. The third was missing from the first version of the fix, whose tests all passed; a probe written apart from them found it. The pull request #184 came from still blocks, and rightly: it removed the setting and kept the field, so production still sends the field and nothing checks it any more.

**F9. S1 blocked a stub that was already there.** Fixed (#187). Editing the line, moving it into a branch or changing the signature above it reported it again.

**F10. Four warn rules spoke where nothing was wrong.** Fixed.
- S2 on the default of a lookup that found nothing (#186). Seven of its warnings on weeder's own refactor went away.
- S3 on the output of a script `package.json` runs (#156).
- S4 on a helper its own file uses (#155).
- M1 on a function called `double_of`, and on a `GitRunner` taken for a `Runner` (#98, #147).

**F11. A Rust file that says `#[test]` in a comment counted as a test file.** Fixed. weeder reported its own `generated.rs` as a deleted test suite during this refactor.

**F23. S2 read a Rust match arm as a dropped failure.** Fixed.
`_ => Err(error)` hands the failure on. S2 took the arrow for an assignment to `_` and warned.

### Medium: the pipeline

**F12. Every pull request with a finding got a red check nobody caused.** Fixed.
weeder sends its findings to code scanning, GitHub answers with a review, the review starts the workflow again, and the new run cancelled the first. The example workflow weeder hands out had the same fault. Skipping the second run would have been worse, because GitHub counts a skipped check as passed.

**F13. The toolchain floated, and action pins carried the wrong label.** Fixed (#165, #154, decision D-36). A new compiler release could turn every branch red overnight, and did.

**F14. Security alerts were switched off for the repository.** Fixed: they are on.
`cargo audit` found three advisories in `serde_json` 1.0.154, published on 2026-12-06. The one that matters, a stack overflow on nested input, is not reachable: weeder refuses 200,000 levels with exit 2. The crates are updated anyway.

**F15. The suite compiled weeder twice.** Fixed. `tests/speed.rs` built a release binary inside a debug run only to compare a file name.

**F16. `master` accepts a merge over red checks.** Open, the owner's: see the decisions below.

**F20. A third of the gate's time went into lists nobody kept.** Fixed.
`words` in `src/core/syntax.rs` built a list of every word for every added line and every rule, and most rules look for one word. It reads them one at a time now. S1 also read every line twice, and the step that looks up types ran S1 a second time.

**F21. Actions ran work nobody needed.** Fixed (decision D-41).
GitHub's terms for Actions, its acceptable use policy and its limits were read against every job. Each job builds, tests, checks or publishes weeder, which is the use the terms allow, so nothing here was outside them. GitHub may also restrict a public repository for excessive use, and four habits wasted runner time:

- The Windows suite ran every week over code nobody had changed.
- CI finished its run for a commit that a newer push had replaced.
- Windows did the same on `master`.
- No job had a limit, so a hung one could have held a runner for six hours.

All four are gone, and `tests/workflows.rs` refuses a workflow that brings one back. The example workflow has a limit too, because every repository that copies it runs it.

### Low

**F17. The architecture page understated weeder.** Fixed. It said D2 in Go catches 55 percent and that five blocking rules are held to no bar. The campaign holds all thirteen at 95 percent, and D2 in Go is at 100.

**F18. The syntax scan every rule reads through had never been fuzzed.** Fixed, in `tests/core_hostile.rs`. It held at the first run: every character of any source is code, comment or literal, and never two.

**F19. A first scan of a real repository gave no idea where to look.** Fixed (#82). The table now ends with one line per rule, naming the files that hold the most.

## What is genuinely good

Protect these when changing anything.

- **The refactor could be proven.** 98 runs over 30 commits wrote the same bytes before and after. That is only possible because the output is deterministic and tested to be.
- **Tests drive the built binary on real git repositories.** Nothing is mocked, and no test is skipped or ignored.
- **The purity of `core`.** The rules could be moved without changing what any test means, because no rule does I/O.
- **The calibration keeps its own misses.** Unplantable cases are counted apart, and the blind re-grade sits beside the sighted one.
- **The fail-closed habits.** Deeply nested JSON, unreadable config, a killed git and a panic all end in a refusal.
- **`docs/tend/`'s Tried logs.** Most questions this audit raised had been answered there, with the reason.

## Gap register

Tags: **now** can be done by an agent; **human** needs the owner or an account; **decision** needs the owner's call.

| # | Gap | Tag | Done when |
|---|---|---|---|
| G1 | `Stop` judges from the session's start (F1, #198) | done | a commit made through a script, then `Stop`, exits 2; a session that only pulled exits 0 |
| G2 | An assertion loosened in place passes (#173) | done | T6 reads any assertion made weaker on the same subject, in four languages |
| G3 | Suppression directives (#174) and a harness rewritten to pass (#177) were read by no rule | done | C5 and T13 read them, each with a fire and a silent fixture per language |
| G4 | The corpus is mostly the garden's own code (#178), and no outside set checks precision (#179) or recall (#180) | now | the wider corpus is pinned and measured before any rule is tuned on it |
| G5 | An unreachable module is read by no rule (#12) | now | it is on the map with fixtures. The tree-state twin of G3 (#149) is R6 |
| G6 | Friction events (#17), repository shapes (#18), recall from reverts (#19), core references (#52), the expert bench (#160) | now | shaped on the map, one at a time |
| G7 | Required checks on `master` (F16) | human | a pull request with a red `check` cannot merge |
| G8 | The crate and the npm package have never published (#45) | human | `tilth-core` is on crates.io and `NPM_TOKEN` is set |
| G9 | The two-key allowance is unproven live (#171) | human | a second account approves a real pull request |
| G10 | Owner items on the map | human | `windows` c5, `pr-comment` c6, `release` c8 and c9, `weeder` c4 |
| G11 | The committed report, ledger and audits still describe 0.6.0, and are sealed to one another (#201) | now | they are written again together, by the code the next release tags |
| G12 | A rule change can lower recall and land green, as #183 did (#202) | done | a pull request that touches a rule fails where the campaign falls under the bar (D-43) |

## Decisions for the owner

Each has a default that applies if the owner says nothing.

| # | Question | Default if silent |
|---|---|---|
| Q1 | Should a TODO in a comment warn instead of block (#182)? On the pinned corpus both such blocks were right. On 69 pull requests reviewed by experts, one in five was. | It keeps blocking until the wider corpus (#178) says which of the two agent-written code looks like. |
| Q2 | Should `master` refuse a merge while `check` or `latency` is red? | Nothing changes. Whoever merges looks first, as now. |
| Q3 | Publish the crate and the npm package, or say plainly that the tarball is the install? | The tarball stays the only install, which is what the README says. |

## Broken on the way, and repaired

Four of this audit's own changes broke something. A check caught each one before a release.

- **S3 took a Rust file for a script.** `#![warn(…)]` opens with the two characters that name an interpreter, so prints in such a library went unreported. The campaign found that too, before it landed.
- **The rule fixes made the gate 35 percent slower.** The latency check on CI refused them before they landed. The cause was a line read twice; F20 came out of looking for it.
- **The fix for #183 opened a hole in T1 and T2.** A check could be taken out of a test if the same change added tests of that function somewhere else. Released 0.6.0 blocks that; `master` did not, from the first batch until the last. That batch had landed without the recall campaign being run. The campaign found it, and tests follow a function now only when it really moved (D-40).
- **A new checkout script turned Windows red on `master`** (#200). Git for Windows rewrote the line endings of what it fetched. The Windows suite runs only after a merge, so nothing said so earlier. The test now runs the script under a git that converts, so any machine sees it.

## Refuted (calibration for future audits)

- **"The refactor made weeder slower."** The latency check failed on this Mac at ten times its budget. The released 0.6.0 and the refactored build use the same processor time on the worst case; the Mac was running several other suites.
- **"The Windows build of a release is broken."** A rehearsal built and packaged all five platforms.
- **"A `read` check failed."** It was cancelled, not failed. The cause was real, though, and is F12.
- **"The `serde_json` advisories make the hook fail open."** Refuted by feeding it 200,000 levels, in arrays and in objects.
- **"`expect.fail()` counts as an assertion in T9."** It never did.
- **"S1 skips a marker that swaps one TODO for another."** It judges each line by itself. The check on the map described something the code does not do, and was reworded (#192).
