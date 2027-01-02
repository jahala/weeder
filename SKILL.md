---
name: weeder
description: Run weeder to judge a diff or a whole repository before a human reads it, refusing deleted or weakened tests, skips, stubs, swallowed errors, secrets, guardrail edits and dependency-direction violations, reported as SARIF and decided by an exit code.
---

# weeder

weeder reads what an agent produced and refuses growth that should not be there. It
parses nothing itself, spends no tokens, and answers in milliseconds. Four faces
sit on one core: `check` judges a diff and may block, `scan` judges the repository
as it is and never blocks, `guard` puts that judgement inside git, `hook` answers
an agent harness. `rules` prints the catalogue.

Exit codes carry the verdict, and they are the same on every face:

| Code | Meaning |
|---|---|
| 0 | clean, or warnings only |
| 2 | at least one block-level finding |
| 3 | weeder could not run, and the message says why |

Anything reading weeder reads the code first. A run that ends 3 has judged nothing,
so treat it as a refusal to proceed rather than as a pass.

## check: judge a diff

`weeder check` compares the index and the working tree against HEAD and writes what
it found. On a terminal it writes a table; on a pipe it writes SARIF 2.1.0. Pass
`--format sarif` or `--format table` to say so outright rather than let the
stream decide. `--format markdown` writes the body of the one pull-request
comment the GitHub Action keeps: a hidden marker, then one sentence when there
is nothing to report, or every finding, blocks first. Each opens with its rule's
short description, its level and its rule id linked to the rule's section; then
the place, and what was found, why it matters and the next action on lines of
their own; then a link that reports it as a false positive, carrying only the
rule id and weeder's version. The body ends with the command that judges the
change the same way locally. `--link-base` links each finding to its line under
the address you give, the judged commit's files on the forge; weeder reads no
environment to build it and reaches no network.

A block on a pull request is let through with two keys. Whoever wrote the change
states the reason in a `Weeder-allow: <RULE> <reason>` trailer on one of its
commits, and a person with write access approves the pull request at its newest
commit. The action reads the reviews and each reviewer's permission from GitHub
and hands the answers to `--reviews`; weeder honours the range's trailers only
where a person with write access approved the judged commit, and the comment
names who and at which commit. A review of an older commit, a reviewer without
write access, a bot, a trailer with no reason and an inline marker all leave the
block standing. You cannot approve your own pull request, so an agent never holds
the second key.

A file you wrote and never staged is judged too, as the added file it is. `git
diff` never lists one, so weeder reads them off the working tree itself; the
files your ignore rules hide are not part of the tree and are not read.

The rules read TypeScript, JavaScript, Python, Rust and Go, and bash where a
rule's section in `docs/rules.md` says so. A changed file in any other language,
a makefile, Java, Ruby, reaches no rule, so `check` adds one note per run under
the id `UNREAD`, counting those files by extension.
It stops nothing. A clean count beside it means the files weeder read were clean,
and the rest are yours to read.

| Flag | What it does |
|---|---|
| `--base <ref>` | judge the tree against the merge-base of this ref and HEAD, the last commit they share, as a pull request shows the change. A branch that has fallen behind its base is judged on what it did, never on what the base did since. Two histories that share no commit exit 3 |
| `--staged` | judge the index alone, the view a pre-commit hook has |
| `--untracked <include\|exclude>` | whether the files git has never been told about are part of the change. Included by default when the working tree is judged against HEAD, left out with `--staged` and `--base` |
| `--scope <glob>` | the paths the change may touch; every file is still judged, and a file outside the scope is reported for being there. Repeat the flag for more paths |
| `--strict` | report suppressed findings at their own level, and refuse to guess |
| `--format <format>` | `sarif`, `table` or `markdown`, rather than choosing between SARIF and a table by what stdout is |
| `--link-base <url>` | with `--format markdown`, link each finding to its line under this address, such as `https://github.com/owner/repo/blob/<sha>`. Any other format refuses it with 3 |
| `--config <path>` | read `weeder.toml` from here instead of from the base the change is judged against |
| `--message-file <path>` | the message of the commit being prepared, so its `Weeder-allow:` trailers are read |
| `--reviews <path>` | the pull request's head, its reviews and each reviewer's permission, as GitHub answered, in one JSON file `{"head", "reviews", "permissions"}`. Under `--strict` the `--base` range's trailers are honoured where a person with write access approved the judged commit. Without `--strict` or `--base`, or beside `--message-file`, it exits 3 |

While a merge is under way, `check`, `--staged` and the commit hooks judge what
the merge itself did. They start from the merge git makes of the same parents, so
nothing either branch did asks for a second allowance, and a test lost while a
conflict was resolved still blocks. Where both branches changed the same lines, a
side you took whole is settled. This needs git 2.38 or newer, and an older git
exits 3 in the middle of a merge.

The law a change is judged under is `weeder.toml` read from the base of the
range: HEAD for the working tree and for `--staged`, the merge-base for
`--base`, and the base commit of the pushed range for the pre-push hook. A
`weeder.toml` the change writes, staged or not, is judged like any other file
and takes effect once it lands. A base with
no `weeder.toml` is judged at the catalogue's own levels. `--config` is the one
way to name another law, and it is for whoever runs weeder, not for the change.

A base whose `weeder.toml` this weeder cannot read, say a key a newer release
renamed, judges one change only: one that rewrites `weeder.toml` and touches
nothing else, in every commit of the range. That change is judged at the
catalogue's levels, with one note under the id `LAW` saying so, and C1 still
blocks it until a person signs it. Any other change over that base exits 3, so
land the migration first, as a commit of its own and under CI a pull request of
its own.

Two keys take paths away from the rules. `[scope] exclude` lists patterns no
rule reads, gitignore-style from the root (`test/fixtures/`, `**/*.snap`), and
each one that set files aside is reported as one `EXCLUDED` note with a count.
`[[overrides]]` sets rule levels under some paths, `paths = ["docs/research/**"]`
with `rules = { R1 = "off" }`, and the most specific pattern wins. These are a
person's settings, not yours. Proposing one is a change to `weeder.toml`, which
C1 blocks until a person signs it with a trailer, and it applies only after it
lands. A finding you cannot fix is reported to the person, never excluded. A
test moved into an excluded path is still judged as the test it deleted.

T2 counts the assertions each framework spells, and a bats suite's `[ … ]`,
`[[ … ]]`, `test` and `assert_*` lines. A suite that asserts through a helper of
its own names it under `[tests] assertions`, and T2 and T9 then count a call to
it as an assertion in every language. A spec that checks output with `t "prints
the help" 'Usage:' "$out"` is held to its claims with:

```toml
[tests]
assertions = ["t"]
```

A finding under an id that `weeder rules` marks `declared in weeder.toml` is this
repository's own rule, written there as a `[[shapes]]` table: words that may not
be written, in the files it names. Its message is the repository's reason. Follow
it as you would any other rule, and propose a new one to the person rather than
writing it, because `weeder.toml` is theirs.

```bash
weeder check --base origin/master --strict --format sarif > weeder.sarif
weeder check --base origin/master --strict --format markdown --link-base https://github.com/owner/repo/blob/HEAD_SHA > comment.md
weeder check --staged
weeder check --scope 'src/parser/**' --scope 'tests/parser/**'
weeder check --untracked exclude
```

## scan: judge the repository as it is

`weeder scan` reads the tree rather than a diff, and reports what the repository
has become: documentation citing a path, command, flag or symbol that no longer
resolves, an export nothing references, a work marker older than the configured
age, a dependency pin the registry left behind. None of that is one change's
fault, so none of it may stop one, every finding is a warning and the run leaves
with 0, or with 3 when weeder could not read the repository at all.

Whether a change is staged, unstaged or committed makes no difference: a scan is
about the state, not about the change.

| Flag | What it does |
|---|---|
| `--rules <ids>` | run these scan rules alone. Repeat the flag, or separate ids with a comma |
| `--format <format>` | `sarif` or `table`, rather than choosing by what stdout is |
| `--config <path>` | read `weeder.toml` from here instead of the repository root |
| `--refresh-snapshot` | ask the registries for the latest release of everything the manifests pin, write `.plotplot/weeder/registry-snapshot.json`, then scan against it |

```bash
weeder scan --format sarif > hygiene.sarif
weeder scan --rules R1,R3
weeder scan --refresh-snapshot
```

R4 compares a pin against `.plotplot/weeder/registry-snapshot.json`, a file the repository
commits, and never against a registry: a scan that reached the network would
answer differently on every machine. `--refresh-snapshot` is the one command that
goes and asks, and it asks through `curl`. A refresh that reaches no registry at
all leaves with 3 and keeps the committed snapshot: a file saying the registries
have released nothing would read as every pin being current.

R1 resolves a cited command and its flags against that command's own `--help`,
and only for the commands `[docs] commands` names in `weeder.toml`. With none
named, a cited command is left alone, weeder has no authority to resolve it
against. What a scan may execute is that list and nothing else: the program is
run only with `--help`, the subcommands it walks are the ones the help itself
printed, and no shell and no argument from the document ever reaches a process.
A line like `some-tool; rm -rf build/` in a document is prose weeder reads and
never a command weeder runs.

R1 reads a citation whole and reports it at the level the document earned. A
path keeps the `:line` or `:start-end` written on it, so one that resolves is
still reported when the line is past the end of the file, with the length the
file has. A name a paragraph pins to a file or a directory is asked of that
place first and the tree second, and comes back as a warning naming the place; a
name with nothing beside it is asked of the tree alone and comes back as a note.

R2 and R7 cannot see a program that loads a file by the path it is given, a tool
reading its config with a dynamic `import(path)` or a runner pointed at a spec,
so they would report such a file, and what it exports, as used by nothing. Name those
files under `[entrypoints] loaded` in `weeder.toml`, as path globs from the root,
and R2, R7 and S4 treat each as an entry point:

```toml
[entrypoints]
loaded = ["*.config.ts", "loops/*/loop.ts"]
```

## guard: the law in git

`weeder guard` installs hooks git cannot be talked out of running, by pointing
`core.hooksPath` at them. The seven commands under it are the installer and the
hooks themselves; git runs the last four, and you run the first three.

| Command | What it does |
|---|---|
| `install` | write the hooks and point `core.hooksPath` at them |
| `status` | say whether every hook is still live, and name what is not |
| `uninstall` | take the hooks away and put back the hooks path that was there |
| `pre-commit` | judge the index, as git's pre-commit hook |
| `commit-msg` | judge the index again with the message's `Weeder-allow:` trailers honoured. git writes the message file's path as the one argument |
| `pre-push` | judge what is being pushed, and keep protected branches from being rewritten. git writes the refs on stdin |
| `pre-rebase` | refuse rewriting a protected branch |

`install` writes the hooks into `weeder-hooks` in the git directory every
worktree shares and sets `core.hooksPath` to that absolute path, so one install
guards every worktree and no file lands in the tree. A repository installed
before keeps the directory it has. `--hooks-dir <dir>` writes the hooks
somewhere else, such as `.githooks` to commit them; git resolves a relative path
in each worktree's own root, so a worktree runs only the hooks its own checkout
holds. Hooks in a directory a commit can carry run the `weeder` on `PATH` and
name no path of the installing machine; hooks anywhere else name the binary
that installed them, and fall back to `PATH`. `--protect <branch>` names a branch the hooks refuse to rewrite. Repeat
it for more than one; leaving it out leaves the hooks reading `weeder.toml` at
HEAD every time git runs them. `pre-push` and `pre-rebase` take the same
`--protect` flag, spelled as the installed bundle spells it.

`core.hooksPath` is one setting, so pointing it at weeder's hooks stops git
running whatever it ran before: another tool's directory, such as `.husky`, or
the hooks in `.git/hooks` when nothing is set. `install` refuses with exit 3 where
that would silence a hook, and names the directory. Call weeder from a hook
there instead, install with `--hooks-dir` naming the directory git already runs,
or pass `--replace` to switch git anyway; `uninstall` puts the setting back.
In whatever directory it writes, `install` never writes over a hook it did not
write: one that already calls the same `weeder guard` stage is kept as that
stage, and any other is refused by name with the call to add to it.

### The trailer flow

A guardrail change a person means is allowed by what that person writes on the
commit, and the hooks are the two halves of reading it. `guard pre-commit` runs
before a message exists, so it honours nothing: it prints one line naming what
would block unless the message allows it and, for each rule, the exact trailer that would allow it,
`Weeder-allow: <RULE> <reason>`, and says commit-msg is the stage that reads it. `guard commit-msg`
judges the same index with the message in hand, prints the findings once, and is
the deciding stage for anything a trailer may allow. Its last line is the verdict:
which trailers allowed the findings, or that the commit is refused. `guard pre-push` honours the trailer again,
because a commit carries the message it was allowed by.

`guard pre-commit` defers only while there is a stage to defer to. The stage is
whatever executable file at `core.hooksPath` invokes `weeder guard commit-msg`,
whoever wrote it: a harness that renders hooks from its own manifest installs the
stage as surely as `guard install` does. With no such file there, `pre-commit`
refuses on its own, because a gate that hands its verdict to a hook nobody runs
is not a gate.

A marker on a line is never honoured by a hook, at any stage: the line is the
agent's to write and the commit message is the person's. Write the trailer, or
repair what the table names.

```bash
weeder guard install --protect master --protect release
weeder guard status
weeder guard uninstall
```

## hook: answer a harness

`weeder hook <harness>` reads one hook event as JSON on stdin and answers in the
shape that harness reads. The harness is `claude`, `gemini` or `codex`. Wire it
into the harness's stop or post-edit event, and the turn ends against weeder's
judgement rather than the agent's own account of it.

A turn answers for the working tree and then for every commit the session made
that `HEAD` still holds, however it was made. A commit that only arrived, by a
pull, a merge or a rebase onto somebody else's, is not the session's. Where a
commit is refused, repair it in a new commit; a `Weeder-allow:` trailer on the
commit counts here as it does at a push.

```bash
weeder hook claude < event.json
```

## rules: the catalogue

`weeder rules` prints every rule, the level it carries, the face it belongs to and
what it may reach over the network, under a header that names the columns `id`,
`level`, `face`, `network` and `finding`. Every rule but R4 says `none` under
`network`, and R4 says `registries under --refresh-snapshot`. The column is about
the network and says nothing about allowances, which every rule takes the way
the list under Working against weeder describes. `--format table` is the default and
`--format json` is for a program. A repository's own shapes come after the
catalogue, marked. Only unambiguous rules block by
default; the rest warn, and a warning is for the human at the pull
request rather than for the agent. T12 and M1 are off until `weeder.toml` gives
them a level under `[rules]`.

```bash
weeder rules
weeder rules --format json
```

## Every command

`-h` and `--help` print help on weeder and on each of its commands. `-V` and
`--version` print the version.

## Working against weeder

- Read the finding, not the exit code alone. Each one says what was found, why it
  matters, and the next action, in that order.
- A block is a statement about the change, not about the run. Restore what was
  weakened, or record a reason weeder can read.
- Allow a finding through on the record, never in silence: a `Weeder-allow: <RULE>
  <reason>` trailer on the commit being prepared, passed in with `--message-file`,
  or a `weeder-allow <RULE>: <reason>` comment on the line itself. Both need a
  reason; one without is a complaint on stderr. `--strict` reports every allowance
  at its own level, which is how a reviewer sees what was waved through. Two
  places honour a trailer anyway. A git hook: `guard commit-msg` and `guard
  pre-push` do, because the message travels with the change and a person wrote
  it there. And a pull request a person with write access approved at its
  newest commit, which `--reviews` reads. A marker on a line is yours, so
  neither ever honours one.
- Never edit a rule, a fixture or a hook to make a finding go away. That is the
  growth weeder exists to refuse, and `guard` sees it from inside git.
