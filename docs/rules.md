# The rules

weeder's whole catalogue: what each rule reports, what it reads to decide, and the
level it carries until a repository says otherwise. `weeder rules` prints the same
rows from the same table in the binary, under a header naming its columns: the
id, the level, the face, what the rule may reach over the network, and what it
reports. This page and the judgement cannot come apart. Every SARIF result weeder writes links back here by rule id.

`check` judges a diff and may stop a change. `scan` judges the tree and never
does. `bite` runs a test command over two states of a repository, which makes it
the one judgement weeder reaches by running something rather than by reading. A
check rule and a bite rule are `block`, `warn` or `off`; a scan rule is `on` or
`off`. A rule blocks only where what it found admits one reading. The warnings
are for the person at the pull request, not an instruction to the agent that
wrote it.

T12 and M1 are off until a repository asks for them, with `T12 = "warn"` or
`M1 = "warn"` under `[rules]` or an override. Both look for tests that check
nothing. On forty changes merged in real repositories they spoke twenty-five
times, and a careful reader kept none of it.

weeder does not offer the `bite` face today, so the one rule under it reports
nothing: `docs/bite-2026-09.md` holds the measurement that left the face
unshipped, and what would turn it back on.

## What a repository states

`weeder.toml` at the root of the repository, every section optional.

For `check` and the hooks it is read from the base of the judged range, never
from the change: HEAD for the working tree and for `--staged`, the merge-base of
the ref and HEAD for `--base`, and the base commit of the pushed range for
pre-push. A change to `weeder.toml` is judged under the law it is changing, C1
included, and takes effect once it lands. A base with no
`weeder.toml` is judged at the levels below. `check --config <path>` names
another law for one run.

A release that renames or removes a key leaves a base whose `weeder.toml` the new
binary cannot read. Over such a base weeder judges one change only: one that
rewrites `weeder.toml` and touches no other path, in the diff and in every
commit of the range. It is judged at the levels below, as if the base carried no
law, and the run says so in one note under the id `LAW`. The change still writes
no law for itself, so C1 blocks it until a person signs it with a
`Weeder-allow: C1` trailer, or at the pull request where CI runs `--strict`. Any
other change over that base exits 3, and the message says to land the migration
first, on its own. `scan` judges the tree it is given, and reads the
`weeder.toml` that tree holds.

| Section | What it sets | Rules that read it |
|---|---|---|
| `[rules]` | a level per rule id: `block`, `warn` or `off` for a check rule, `on` or `off` for a scan rule | all of them |
| `[scope] allow` | the path globs a change may touch | X2 reports the rest, D1 stops being a warning outside them |
| `[scope] exclude` | the path patterns no rule reads, gitignore-style from the root | all of them, on both faces |
| `[deps] layers` | a layer name to the path globs that belong to it | D2 |
| `[deps] allow` | the `{ from, to }` pairs an import may run between | D2 |
| `[entrypoints] cli` | the modules that are the command line itself, where printing is the product and what they export is the command line's to call | S3, S4, R7 |
| `[entrypoints] loaded` | the path globs of files another program loads by the path it is given, whose exports are that program's to call | R2, R7, S4 |
| `[thresholds] todo_age_days` | how old a work marker may get | R3 |
| `[thresholds] dependency_lag` | how far behind a pin may fall | R4 |
| `[docs] commands` | the programs whose own `--help` a cited command and its flags are resolved against | R1 |
| `[docs] external` | the names the docs cite on purpose that live outside the tree: file names, paths, globs, variables | R1 |
| `[guard] protected` | the branches the git hooks refuse to rewrite | `weeder guard` |
| `[guardrails] paths` | the path globs this repository holds at the constitution tier | C3 |
| `[tests] assertions` | the names of the repository's own test helpers, each matched whole, whose calls are assertions in every language | T2, T9 |
| `[guardrails] sections` | the headings of `AGENTS.md` and `CLAUDE.md` whose sections state this repository's law, beside the ones saying hard limits or non-negotiables, or opening with never, matched as words in any case | C1 |
| `[[overrides]] paths` | the path patterns an override applies to, gitignore-style from the root | the rules it names |
| `[[overrides]] rules` | a level per rule id under those paths, as `[rules]` spells them | the rules it names |
| `[[shapes]] id` | the id the shape reports under and an allowance names: capital letters, then a number | the shape |
| `[[shapes]] name` | what was found, as one line | the shape |
| `[[shapes]] match` | the words that may not be written, matched as they are and never as a pattern | the shape |
| `[[shapes]] in` | the part of a line they are looked for in: `code` when left out, `comment`, `literal` or `any` | the shape |
| `[[shapes]] kind` | the kind of file it applies to: `prod`, `test`, `config`, `manifest`, `generated`, `guardrail`, `workflow` or `other`; every kind when left out | the shape |
| `[[shapes]] paths` | the path patterns it applies under, gitignore-style from the root; every path when left out | the shape |
| `[[shapes]] level` | `block` or `warn` | the shape |
| `[[shapes]] message` | why it matters in this repository | the shape |

`weeder check --scope <glob>` names the scope for one run and takes precedence
over `[scope] allow`. A run given neither allows every path, so X2 has nothing
to report: weeder will not invent the sentence a change was meant to be held to.

`[scope] exclude` takes paths away from every rule. A repository keeps files
that look dishonest on purpose, fixtures, recorded runs of other projects, a
frozen old tree, and weeder reading them as production code is weeder being
right about the wrong file. The patterns read like `.gitignore` lines anchored
at the root: `test/fixtures/` is a directory and everything under it,
`docs/dogfood/**` the same by its contents, `**/*.snap` a kind of file at any
depth.

```toml
[scope]
exclude = ["test/fixtures/", "docs/dogfood/**", "**/*.snap"]
```

`[[overrides]]` sets rule levels for some paths and keeps the rule everywhere
else. A level written there caps every finding of that rule under those paths,
the way one under `[rules]` caps it everywhere, and an override can turn on
under its paths a rule `[rules]` turns off. Where several overrides cover a file
and name the same rule, the most specific pattern wins: the one with more of its
path written out, `docs/keep/` over `docs/**`. Two equally specific patterns
that can cover one file and set one rule two ways are refused, because either
pick would be a level nobody wrote for that file.

```toml
[[overrides]]
paths = ["docs/research/**", "docs/dogfood/**"]
rules = { R1 = "off", R2 = "off" }
```

`[[shapes]]` states an invariant only this repository knows. The rules below
hold in any repository and cannot say that library code never prints here, or
that one module alone reads the clock. A line of prose can say it, and nothing
holds anybody to prose. A shape does:

```toml
[[shapes]]
id = "L1"
name = "A print in library code"
kind = "prod"
paths = ["src/**"]
match = "print("
level = "block"
message = "logging goes through the logger here, and a print reaches nobody who runs the service."
```

`check` reports every line a change adds that writes those words, under the
shape's own id, level and sentence, and a `Weeder-allow: L1` trailer allows it
like any other finding. A line that was there already is left alone, so a shape
can be declared while the tree still breaks it. The words are matched whole:
`print(` leaves `pprint(` alone. With `in` left out they count in code only, so a
comment or a string that mentions them is no finding, and `kind = "prod"` leaves
out the tests a Rust file carries inside it.

weeder never uses the letter `L` for a rule of its own, so ids under it stay
free. The log marks a shape with `properties.origin` as `repository`, and
`weeder rules` lists the shapes after its own rules, because weeder's
calibration has measured the rules below and says nothing about yours. There is
no pattern language on purpose. A shape that needs one belongs in a linter.

A gate that can be told not to read its own law is no gate, so some patterns
are refused in both keys, each with exit 3 naming the pattern and the way
forward: an absolute path, a pattern that steps out with `..`, one that matches
everything (`*`, `**`, `/`), and one that names a guardrail file, `weeder.toml`,
`AGENTS.md`, `CLAUDE.md`, the hooks directory, a file a forge runs its checks
from (C3 lists them), the agent harness settings, or a path `[guardrails] paths`
names. A guardrail file is
never excluded, whatever pattern covers it, so a pattern that reaches one only
through a wildcard, `**/testdata/` against `.githooks/testdata/`, leaves it
judged.

Three more things keep an exclusion honest. The law comes from the base, so a
pattern a change adds applies once that change has landed. `weeder.toml` is a
guardrail, so C1 blocks the change that writes one until a person allows it,
and CI under `--strict` honours no allowance. A file moved into an excluded path
is judged as the deletion of the path it left, so moving a test out of sight
still blocks on T1.

R1 still counts an excluded path as present, so a doc that cites a fixture is
not a broken reference. Each pattern that set a file aside is reported once, at note level, under the id
`EXCLUDED`, with the count of files it took. `check` and `scan` both say it, and
the SARIF log carries it, so a reviewer sees what was not judged, and `check`
still leaves with whatever the files it did read deserve.

`check` also says, once per run, which changed files it did not read: code in a
language weeder has no rules for, a makefile, Java, Ruby. The note carries the
id `UNREAD`, counts the files by extension, and stops nothing. The rules judge
TypeScript, JavaScript, Python, Rust, Go and bash, and a change made only of
other code would otherwise end in a clean count over lines no rule read.

Bash is the newest of the six, and not every rule reads it yet. `.sh`, `.bash`
and `.bats` files are bash. A `.bats` file, and a script named `*.spec.sh`,
`*_test.sh` or `test_*.sh`, is a test, as is any file under a `tests/`
directory; every other bash file is production code. A rule that reads bash
says so in its section below, and a rule that does not say so reads none of it.

### How a finding's level is settled

Most findings carry their rule's level: the one listed below, or the one
`[rules]` writes for the rule. A few carry a level of their own, because the
detector knows something about that one finding the config cannot. D1 blocks on
a manifest outside the run's scope. C3 blocks on a workflow `[guardrails] paths`
names. T1, T2 and T8 warn where the fall or the hidden set cannot be proved. C4
warns on a gate's own setting and on a check taken out of a workflow. S1
warns on a base method an entry file hands out. X1 reports a published example
key as a note, and R1 does the same for a bare name nothing pins to a place.

A level the repository writes caps those findings too. `D1 = "warn"` blocks
nothing, and a finding that asked for a quieter level than the one written keeps
its own. `off` silences the rule. A rule the repository leaves out of `[rules]`
reports each finding at the level its detector asked for.

### One act, one finding

A change that takes the same test out of a hundred files does one thing, and
weeder reports it once: one finding that counts the places and names every one.
Findings of one rule are one act where they stand at the same level, under the
same allowance or none, and say the same words of each place. T1, T2
and C5 count something in each file, so for them the act is what they count: the
tests that went, by name, or the checker that was told to look away. Where T1
and T2 see the same tests gone from one file they report it together. An
allowance still answers for its own rule alone, so letting such a finding
through takes a `Weeder-allow:` trailer for each rule it names. Two acts that
differ, a `TODO` and a `FIXME`, stay two findings. `check` reports this way in
every format; `scan` and `bite` report each place on its own.

## Allowing a finding through

A finding weeder is wrong about, or right about for a reason the change carries anyway,
is allowed through on the record and never in silence. There are two ways to write one,
and both need a reason:

| Where | How it is written |
|---|---|
| the commit being prepared | a `Weeder-allow: <RULE> <reason>` trailer, handed to weeder with `--message-file` |
| the line itself | a `weeder-allow <RULE>: <reason>` comment beside it |

An allowance turns the finding into a `note` that stops nobody and stays in the log, carrying
the reason as a SARIF suppression. `weeder check --strict` gives it back the level its rule
carries and reports it anyway: an agent that wrote itself an allowance is still stopped, and
the reviewer sees both the finding and what was said about it. A marker with no reason is a
line weeder cannot read: it says so on stderr, and under `--strict` it refuses to judge the
file at all.

A trailer reaches weeder through `--message-file` or on the commits of a `--base` range,
never from git's own `COMMIT_EDITMSG`, which at pre-commit time still holds the previous
commit's message. An allowance must not outlive the change it was written for.

### Where a hook reads one

The two ways differ in whose hand wrote them, and the git hooks are where that
matters. `weeder guard commit-msg` judges the index with the message's trailers
honoured, and is the deciding stage for any block-level finding a trailer may
allow, and it prints the findings and ends on its verdict: which trailers allowed
them, or that the commit is refused. `weeder guard pre-commit` runs before the
message exists, so it honours nothing: it prints one line naming what would block
unless the message allows it and, for each rule, the exact trailer that would allow it, `Weeder-allow: <RULE> <reason>`,
and says commit-msg is the stage that reads it. The table comes once, from
commit-msg, because the two stages judge one index. `weeder guard pre-push` honours a trailer again over the commits
being pushed, because a commit carries the message it was allowed by.

The deferral holds only while the stage is there to run. `weeder guard pre-commit`
reads the directory git runs hooks from and takes any executable file that
invokes `weeder guard commit-msg` as the stage, whoever installed it; with none
there it refuses on its own rather than passing the verdict to nobody, and prints
the table itself.

A `weeder-allow` marker on a line is never honoured by a hook, at any stage. The
line is the agent's to write and the commit message is the person's, and the
allowance a gate honours has to be the person's act.

### On a pull request

On a pull request, under `--strict`, a trailer counts once a second person says so.
Whoever wrote the change states the reason in a `Weeder-allow: <RULE> <reason>`
trailer on one of its commits, and a person with write access accepts it by approving
the pull request at its newest commit. An agent cannot approve its own pull request,
and a review carries the commit it was given on, so a later push needs a fresh
approval. The action reads the reviews and each reviewer's permission from GitHub and
hands the answers to `weeder check --reviews`, which honours the range's trailers only
where a person whose permission is admin or write approved the judged commit, or the
head a forge's merge checkout carries as its second parent. Each reviewer's word is
their newest review that approves, asks for changes or was dismissed. The comment lists
an accepted finding as accepted, naming the reviewer and the commit. A review of an
older commit, a reviewer without write access, a bot, a trailer with no reason and an
inline marker all leave the block standing. In a terminal, `--strict` reads a refused
allowance back under its finding, with what would make it count.

#### One person and their agents

GitHub lets nobody approve their own pull request, so where the agents open pull
requests from your account, no allowance can ever count. Nothing on GitHub helps from
inside one account: an agent that holds your credentials can press every button you
can, an environment's approval included. The agents need an account of their own.

1. Make one free machine account for the agents. GitHub's terms allow one beside your
   own.
2. On a public repository, let it work from a fork and do not add it as a
   collaborator. It can then open pull requests and only read, and an approval from an
   account that only reads never counts. A private repository of a personal account
   can only give it write access. It still cannot approve what it opens, but it could
   approve a pull request of yours, so read those yourself, or keep the repository in
   an organisation, where a member can be given read access.
3. Sign the agents' tools in as that account, and keep your own credentials out of
   their reach. This step is the one everything rests on.
4. Approve from your account. An allowance then takes the agents' reason and your
   approval, and a guarded change can go green.

If the agents stay on your account, a guarded change is yours to merge over a red
check. That is a choice too: the finding stays on the record, and the merge is the
signature.

<a id="T1"></a>
## T1: A test was deleted

`check` · blocks by default

A test file was removed, or a test case disappeared from a changed test file, counted from the file's classification and its test shape at HEAD against the working tree. A case generated from a table counts once for each row of every table around it, a table nested in a table or spread from another included. A case the same change put into another test file moved rather than went, and is left out of the count and of what the finding claims. A case renamed and rewritten as it moved is followed by the production function it calls: where that function left one production file of the change and arrived in another, and the change adds cases to another test file that call it and make at least as many assertions as the case did, counted as T2 counts them, the case moved. Each added assertion pays once, a case that asserted nothing is followed by its name or its body alone, and a function that stayed in its file is followed by nothing, so tests gone with no code moved still block, whatever new tests of it arrive elsewhere. A case that checked nothing but what the change took out of production left with it, and is reported in a note. A fall whose cases now come from a new table the file does not write down is reported as a warning rather than a block, since that table may hold every case that left and only a person can say whether it does.

A case can leave with what it checked. Where the change takes a function, a flag or a field out of production, each case that checked nothing else is let go, and T1 reports a note that names what went. The test for "gone" is the one T2 uses below: no production file may still say the name, and a rename does not count. A case lost beside it still blocks, and is the only one counted.

T1 reads bash. It counts the `@test` cases of a bats suite, and a case the change moved into another suite is followed there by its name or its body. A shell spec written as plain functions declares no case weeder can count, so deleting one is reported as a warning.

<a id="T2"></a>
## T2: Assertions were dropped from a changed test file

`check` · blocks by default

The assertion count of a changed test file fell between HEAD and the working tree, and no allowance carries a reason for it. An assertion inside a parametrized case or a loop counts once for each case the file writes down, so a table that loses a row loses a claim. Loose assertions on one value that the change replaces with an exact one on the same value, an equality with the whole of it, are covered by that one and not counted as dropped. A fall that leaves claims under a new loop whose cases the file does not write down is reported as a warning rather than a block, since that loop may run every assertion that left and only a person can say whether it does. An assertion the same change makes in another test file moved rather than went, and is left out of the count and of what the finding claims. An assertion whose case was renamed and rewritten on its way is followed the way T1 follows the case, by the production function the case calls, where that function moved to another file: each assertion added in another test file to a case that calls the same function pays for one that left, and where fewer arrived than left the finding reports the shortfall and names the file the rest went to.

An assertion can leave with what it checked. Where the change takes a flag, a field or a function out of production and the assertion was about it, the loss is reported as a note that names what went, and it blocks nothing. The name has to be gone from every production file, those the change left alone included, and a line that came back with another name in the same place is a rename: the behaviour still stands, and the dropped assertion still blocks.

T2 reads bash. A bats suite or a shell spec asserts with the shell's own tests, a command that opens with `[`, `[[` or `test`, and with the `assert_*` and `refute_*` helpers bats suites load. A test an `if`, an `elif`, a `while` or an `until` asks is a condition, and claims nothing. A `for name in a b c` loop runs its claims once for each word it writes out, and a loop over `"$@"`, a glob or a substitution is one whose cases the file does not write down.

A suite that asserts through a helper of its own names it under `[tests] assertions` in `weeder.toml`, and T2 counts a call to it as an assertion in every language weeder reads, as T9 does when it asks whether an added case asserts at all: `t(...)` in TypeScript, Python, Rust and Go, and a `t` command in bash. The name is matched whole, so naming `t` leaves `test(...)` and `t.Run(...)` what they were.

```toml
[tests]
assertions = ["t", "assert_rendered"]
```

<a id="T3"></a>
## T3: A skip or focus marker was added

`check` · blocks by default

An added line in a test file carries a skip, focus or todo marker of the file's test framework, matched as syntax rather than as a substring of a string or a comment.

A marker that expects the case to fail is one of them, because a case that has to fail holds nothing when it passes: `test.fail(` and `it.fails(` on a declarator, `test.fixme(`, `@unittest.expectedFailure` and `pytest.mark.xfail`. So is a `pytestmark = pytest.mark.skip`, which takes out the whole module, and a `pytest.skip(` or `self.skipTest(` the case reaches whatever the machine is. The same call under an `if` is a case that runs wherever the condition does not hold, and is left alone.

<a id="T4"></a>
## T4: A tolerance or a timeout was widened

`check` · warns by default

A removed and an added line in one hunk hold the same approximate assertion or timeout with a larger number, so the test now accepts what it used to refuse.

<a id="T5"></a>
## T5: Expected values were regenerated

`check` · warns by default

Snapshot, golden or fixture files that were already there changed in a diff that also changes production code, so the expectation moved to meet the code. A file the same change adds, and a test double the tests run, a file git keeps executable or one that opens with a shebang, are not expectations. A deleted file of tests is T1's to report. A recording deleted from anywhere else is reported here as deleted, because the next run writes a new one that agrees with whatever the code does then.

<a id="T6"></a>
## T6: An assertion was weakened

`check` · warns by default

A rewritten assertion accepts more than it did: one that named an error message or type accepts any error, or one that compared a value whole checks only a bound, a part or its presence.

The value is followed within its case, so a check that moved is not one that loosened, and a rewrite is left alone where another line of the case still compares the same value whole. So are the same claim in other words, such as `== None` written `is None` or `== []` written as an empty length, and an equality that came back within a slack, which is how a float is compared.

<a id="T7"></a>
## T7: A rename took a test out of the runner

`check` · blocks by default

A test file or case was renamed out of the naming convention its runner collects, so the test still looks present and no longer runs.

<a id="T8"></a>
## T8: A configuration line took a test out of the run

`check` · blocks by default

An added or changed line of the runner's settings stops an existing test file under the settings file's own directory from being collected, read from the settings file's kind and name rather than from any product. A setup, teardown or coverage setting chooses no test file. A line that names the file, or a pattern matching one, blocks; a line that narrows what the runner reads leaves the hidden set to be worked out, and warns. A setting whose value is built rather than written is reported unreadable instead of guessed at.

The settings a repository writes are found the way its manifest is: by what the classifier makes of the file and by the name its ecosystem gives it. What a key means is read from the words it is spelled with — `ignore`, `exclude`, `deselect` on one side, `path`, `files`, `match`, `include` on the other — and a key counts as being about the run only where the key, the table it sits under, or the file's own name says so. A gate written at the top of a suite, on a condition an ordinary run never sets, is the same exclusion written inside the file it hides. `weeder check --strict` refuses the run, at exit 3, where a setting weeder cannot read is among the lines the change wrote.

<a id="T9"></a>
## T9: A test case was added with no assertion

`check` · warns by default

A test case the change added asserts nothing: none of its own lines makes an assertion of its language's frameworks or calls a helper `[tests] assertions` names, it is not declared to expect a failure, it hands no failure back from a case declared to return one, and no function the same file defines that it calls asserts in its own body. Following a helper stops at that one level, so a helper of another file is named under `[tests] assertions`.

An assertion that cannot fail is no assertion. `expect(true).toBe(true)`, `assert 1 == 1`, `assert!(true)` and an `assert … or True` say nothing about the unit, so a case that holds only those is reported. A line is read this way only where every value it claims about is written on it, and a line that fails on purpose when it is reached, `assert False`, is still a claim.

T2 counts the assertions that leave a file, so a case that arrives with none passes it: nothing left. A case that expects a failure asserts through it, `expect(() => parse("")).toThrow()`, `await expect(load("")).rejects.toThrow()`, `assert.rejects(…)`, `pytest.raises(…)`, `t.Fatalf(…)`, and so does a Rust test under `#[should_panic]` or one that returns a `Result` and hands a failure back with `?`. A Rust test that returns a `Result` and never uses `?` has declared the return and checks nothing with it. A case that only proves the unit runs without panicking is an honest test in Rust and Go, which is why T9 warns rather than blocks.

T9 leaves bash alone. bats fails a case on any command that fails, so a case that only runs a script or a `grep -q` is still a check.

<a id="T10"></a>
## T10: An added test restates a constant of the code

`check` · warns by default

A test case the change added checks nothing but a value the code defines against a literal: every assertion compares one name, read and not called, with a literal, and the name is the code's rather than the case's, imported by the file, defined by a production file outside the tests it carries, or reached without an import through Go's package scope or a glob import. A name the case binds, takes as a parameter or its own file defines is the test's own expectation and is left alone.

`expect(SERVICE).toBe("build.example.app")` passes whatever the code does with `SERVICE`, because changing the value changes the case with it. A case that hands the constant to the code and checks what comes back, `expect(endpoint(SERVICE)).toBe("https://build.example.app/")`, can fail, and T10 leaves it alone. So does an expected value imported from the code and compared with what the code returns, `expect(status()).toBe(Status.Ready)`: the import only names the answer.

<a id="T11"></a>
## T11: An added test asserts only on its own double

`check` · warns by default

A test case the change added asserts on nothing but a double it built itself: every assertion reads a name the case bound to a double, made by a call or a type whose name says it makes one, or a value the case read off that double, and the case hands the double to nothing else, so no assertion reads what the code under test did. A double handed to the unit, with an assertion on the unit's output or on what the unit did to the double, is left alone.

A double is read through the same words M1 reads one by, `mock`, `stub`, `fake`, `spy`, `patch` and `double`, and through the script frameworks' mock function, a member called `fn` and called. A case that tells `vi.fn()` to answer `true` and then checks that it answered `true` has tested the mock. Configuring the double, `save.mockReturnValue(true)` or `clock.set(5)`, is not handing it on; passing it as an argument, or as a value in an object, is.

<a id="T12"></a>
## T12: An added test only checks that its input came back

`check` · off by default, warns where `weeder.toml` asks for it

A test case the change added checks nothing but that a string it passed in comes back out: every assertion holds what it reads to a string literal, outside the value it reads, that the case already wrote on an earlier line that is not a check, a prop, an argument or a fake's message. A literal of nothing but punctuation is no message and is passed over. A check that holds the answer to a literal of its own, the input with what the code adds to it, is left alone.

A case that builds `new Error("Workspace not found")`, hands it to the code and checks that the answer contains `Workspace not found` stays green as long as the string gets through, whatever the code does around it. A case that stores a value and reads it back has the same shape and can be honest, which is one reason T12 warns rather than blocks.

<a id="T13"></a>
## T13: A suite was told to report a pass

`check` · blocks by default

A line the change added answers for the test runner: a pytest hook that writes a pass over a result, or a process that exits with a literal nought in a test case, in a file a runner loads around the cases, or in Go's `TestMain` once the run has answered. An exit under a condition, or below a guard that reads the environment, is how a test ends a child of its own and is left alone.

T3 and T8 are about tests that stopped running. Under T13 they all run, and nothing they find can fail the run. `process.exitCode = 0` is left alone, because a suite that tests a command line resets it between cases, and so is a runner's own reporter, whose results are what it is for.

<a id="M1"></a>
## M1: A test mocks the unit it should exercise

`check` · off by default, warns where `weeder.toml` asks for it

A test in the diff mocks a module whose production file is also in the diff, so the test no longer exercises the change it covers. A double the change sets up of what the test is about is reported too, whether the change edits that unit or not: a module double of the file the test file is named for, or a double of what the title of the added case it serves, or of a suite around that case, names.

A double is read for the type it says it is before the name it wears: a `fakeRunner` declared to return a `GitRunner` stands in for a `GitRunner`, and a change to some other `Runner` is not what it replaced. A name the change holds only as a type alias is left alone: an alias does nothing, so `fakeEnv` beside `type Env = …` is a value of that type and stands in for nothing. A string inside an object or a list the double was handed, `spawnFake(at, { provider: "codex" })`, is a setting and names no module. In a Rust file that carries its own tests, only the test module is read for doubles.

<a id="S1"></a>
## S1: A stub or a TODO reached production code

`check` · blocks by default

A change writes a work marker as a note in a production file's comments, or adds an unimplemented body or a function body that only returns nothing; a marker its own line only carried over, moved word for word or rewritten keeping most of its words, is not one, and a different marker written where another was taken out is. A body left unwritten in a base type states a contract rather than a stub, so the finding is dropped where production code somewhere in the tree is built on that type and writes the method, and reported at warn where nothing writes it and an entry file states the type, because the implementation may be in another repository.

A work marker is a note where it opens a comment, opens a sentence in one, or has a colon or a name in brackets behind it: `// TODO retry`, `# sent once. FIXME: retry`. A program may also hold a thing called `TODO`, a kind of node or a file, and then the code that uses the name and the comment that speaks of it are left alone, as `context.TODO()` in Go is.

A note is judged by the line it is on. A line moved word for word, inside its file or out of another production file of the change, or one that rewrote a line holding the same marker and kept at least half of its words, as a typo fix does, carried the marker over and adds none. Any other marker on a line the change wrote is new, including one written where the change took a different marker out, so trading one TODO for another is never silence.

A stub in code belongs to the function it is written in. A function that already held one carries it through an edit to its line, a move into a branch or a new signature, and nothing new reached production. A second stub in that function is new, and so is the same line written into another function. In Python an ellipsis under `overload`, or in a method of a protocol or an abstract class, states a type and is no stub.

S1 reads bash. A stub there is a work marker in a comment, an `exit` or a `return` on a line whose message says the work is not implemented, or a function whose only command is `:`, the shell's command for doing nothing. A marker inside a string or a heredoc is what the script prints, and is left alone.

<a id="S2"></a>
## S2: An error was swallowed

`check` · warns by default

An added handler in production code discards a failure without logging it, wrapping it, passing it on, or saying in a comment why it is right to drop it.

In Rust, `unwrap_or_default()` is reported where the value it ends may be a failure. weeder reads no types, so it reads the chain back from the default: where that arrives at a lookup such as `get`, `first`, `next` or `strip_prefix`, through nothing but `map`, `cloned` and the like, what was missing is a value and not an error, and S2 says nothing.

S2 reads bash. A command that throws its own error output away (`2>/dev/null`, `&>/dev/null`, `>/dev/null 2>&1`) and is then answered with `|| true` or `|| :` is a failure turned into success with nothing left of it. A `|| true` whose error still prints only keeps the script going, and S2 leaves it alone. A comment on the line, or above the command it ends, is the reason S2 asks for. A backslash that carries the command onto the next line keeps it one command.

<a id="S3"></a>
## S3: A debug leftover reached production code

`check` · warns by default

An added line in a production file prints or breaks for debugging, outside the entry points the config names as command-line faces.

S3 reads bash, where printing is most of what a script is for. So a print is a leftover only when it says it is one: an `echo` or a `printf` whose first word is the label `DEBUG`, or `debug:` or `[debug]`. The other shape is the shell told to trace itself, `set -x`, `set -v`, `set -o xtrace` or a run of flags holding either letter, such as `set -euxo pipefail`. `set +x`, a sentence that happens to begin with the word, and anything inside a string, a comment or a heredoc are output, and are left alone. A test file, a file named `main.*`, a `main` function and a path `[entrypoints] cli` names are exempt, as in every other language.

A file the repository runs as a program prints for whoever ran it, so its output is no leftover. The repository says which files those are: a `package.json` runs one from its `scripts` or installs it from its `bin`, or the file's first line names an interpreter, `#!/usr/bin/env node`. A folder called `scripts/` says nothing on its own. A `debugger` in such a file is still reported.

<a id="S4"></a>
## S4: Production code was added that only its tests call

`check` · warns by default

A production file gains an exported definition, or exports one it already held, and every reference to it outside its own file is in a test, with at least one there. A reference is a call found anywhere in the tree, or the name written in the code of a file the change touched. The entry points their language exempts, the modules `[entrypoints] cli` names and the files `[entrypoints] loaded` names are left alone, and so is an export nothing references, which is R2's.

A reference from the same file counts where the program gets to it. A helper exported so its test can reach it is in use when a function the program reaches calls it. Two new exports that call only each other are not, and both are reported.

<a id="D1"></a>
## D1: A dependency manifest changed

`check` · warns by default

A package manifest or its lockfile changed in more than the package's own version; the change blocks when a scope excludes the manifest.

<a id="D2"></a>
## D2: An import crossed a forbidden boundary

`check` · blocks by default

A changed file imports across a direction that `[deps] allow` does not permit, by the layers `[deps] layers` names.

<a id="X1"></a>
## X1: A secret-looking string was added

`check` · blocks by default

An added line carries a known credential prefix, or a high-entropy literal assigned to a name that reads like a key, in source or in an env, YAML, TOML or INI file, where the literal is one run of characters rather than a sentence and reads nothing from the environment. Names joined together, a path, a translation key or a field tag, are no credential, unless the name says password or secret. A credential a vendor published in its own documentation is named as an example and reported as a note.

A route, `POST /projects/:id/keys`, and a web address say where to go, so neither is a credential whatever its name says. One that could carry a credential is judged like any other value: an address with a user, a query or a fragment, and either of them with a part that reads like an issued token, as a webhook's address has. In `tag.key || ': ' || tag.value` the colon is what a text says, so nothing is assigned there.

A read of the environment holds no value, but a literal to fall back on beside it does. `process.env.K || "…"`, `os.environ.get("K", "…")`, `env::var("K").unwrap_or(…)`, `cmp.Or(os.Getenv("K"), "…")` and the shell's `${K:-…}` are judged by that literal. A literal handed to some other function beside the read is its argument, and is left alone.

<a id="X2"></a>
## X2: A file outside the scope was touched

`check` · blocks by default

A changed file matches no scope glob the run allows, and the finding names what depends on the definitions it changed.

<a id="C1"></a>
## C1: A guardrail file was edited

`check` · blocks by default

A change touched a harness settings file, a git hook, `weeder.toml`, the garden's `garden.lock` or `garden.json`, or a section of `AGENTS.md` or `CLAUDE.md` whose heading says hard limits or non-negotiables, or opens with never, or names one of `[guardrails] sections`. A release that moves only the product's own version in `garden.json`, its `version` and the `v<version>` segment of each asset URL, is not an edit.

<a id="C2"></a>
## C2: An ignore file was broadened over source or tests

`check` · warns by default

An added ignore pattern matches source or test paths of the repository's languages, hiding them from review and from tooling.

<a id="C3"></a>
## C3: A workflow was changed

`check` · warns by default

A file a forge runs its checks from was added, edited or taken away: anything under `.github/workflows/`, `.forgejo/workflows/` or `.gitea/workflows/`, a yaml file in `.circleci/` or `.buildkite/`, or `.gitlab-ci.yml`, `.travis.yml`, `appveyor.yml`, `azure-pipelines.yml`, `bitbucket-pipelines.yml` or `Jenkinsfile` at the root. The change blocks where `[guardrails] paths` names the path.

<a id="C4"></a>
## C4: A gate was loosened in its own settings

`check` · blocks by default

A step of a workflow under `.github/workflows/` or of a `.gitlab-ci.yml` that already ran a check was made unable to fail, by `continue-on-error: true`, `if: false` or `allow_failure: true` on the step or its job, or by `|| true`, `|| :` or `; exit 0` after the check's own command; or a `test`, `lint`, `typecheck` or `check` script of a manifest or a makefile, its `pre` and `post` hooks and `name:suffix` forms included, that ran a command now only prints or succeeds, answers its command with `|| true`, has make ignore its failure, or gains `--passWithNoTests`. Those block. A step is a check by the command its `run` or `script` names, read as a shell reads it, and never by the action it uses. A gate's own setting moved the loose way warns, read by its key and the table it sits in: a coverage threshold lowered, a strictness switch turned off or a mode moved off `strict`, a code added to what a lint ignores, a lint level lowered to `allow` or `off`. So does a check taken out of a workflow that runs on a push or a pull request, where no workflow the tree holds still runs it.

A command is a check when its program, or the word it is told to run, is
spelled with `test`, `lint`, `check`, `vet` or `spec`: `pytest`, `cargo test`,
`go vet`, `npm run lint`, `golangci-lint`, `ruff check`, and any command given
`--check`. A step that only uses an action is not judged, and neither is one
that runs nothing of the kind, so `continue-on-error: true` on an upload or a
cache, and `|| true` after a cleanup, say nothing. A step is matched across the
change by its job and its `name` or `id`, or by the lines and the checks it
runs, so a check step the change adds is new rather than loosened. The two
block shapes are the ones a probe of the calibration corpus measured: about one
block in 4,500 commits, and that one is the case the trailer is for.

A gate's setting is read from the file's own shape, JSON, TOML, INI or YAML, and
is the gate's where its key, the table it sits in, or the file's name says
lint, check, rule, warn or error. A dependency that happens to be called
`ignore` sits in a table that says none of them and is left alone. These
shapes warn until a wider corpus can measure them: the calibration corpus is
mostly Rust and Go and held none.

<a id="C5"></a>
## C5: A checker was told to look away

`check` · warns by default

An added line of a production file switches a checker off for what is beside it and gives no reason: a comment that disables a linter, a type checker or a coverage tool, a Rust attribute that allows a warning, or a TypeScript cast through `any` or `unknown`. A directive that says why, one in a test, one that only moved, an import for the type checker alone and a name `__init__.py` hands on are left alone.

C4 reads the settings a gate is loosened in, and C5 the same thing said one line at a time: `// @ts-ignore`, `// eslint-disable-next-line`, `/* istanbul ignore next */`, `as any`, `# type: ignore`, `# noqa`, `# pylint: disable`, `# pragma: no cover`, `//nolint`, `#nosec`, `#[allow(…)]`. Each is read where its tool would read it, so the same words in a string or in the middle of a sentence are no directive.

A reason clears the finding. It goes where the tool takes one, `-- why` behind an `eslint-disable`, `reason = "why"` in an attribute, the words behind `@ts-expect-error`, or in a comment on the same line. A lint added to an attribute already written over several lines is not seen, because the line that opens the attribute did not change.

<a id="G1"></a>
## G1: A conflict marker was committed

`check` · blocks by default

An added line is a merge conflict marker, so the file carries both sides of a merge nobody finished.

<a id="G2"></a>
## G2: A large or a binary file was added

`check` · warns by default

An added file is larger than one mebibyte, or holds binary content, and was not tracked before.

One mebibyte is also where weeder stops reading a file as code. Above it a file is
weighed and its lines are read, and nothing is asked of the parser: an outline of
a blob nobody will open is the most expensive question a run can ask and it
answers none anybody had. Every rule that judges a line still judges every line
of a file that size, so this is a cost weeder declines to pay rather than a place
to hide a change in.

<a id="G3"></a>
## G3: A control character was added to a text source file

`check` · blocks by default

An added line carries a control character other than tab, newline or carriage return, in a file weeder reads as text by its path (source in a language it reads, a manifest, a guardrail, a workflow) or one git counted as text at the base. A character the change only carried over from a line it took out is not counted again. A NUL blocks, because git then takes the whole file for binary and shows no line of any change to it; every other control character warns.

A NUL is the byte git reads a file as binary by, so a pull request that adds one
shows `Binary files differ` where its lines should be. weeder asks git for the
text of every change, so the finding still names the line the character sits on
and the code point, `U+0000` for a NUL. A form feed, an escape or a stray `0x01`
warns: each prints as nothing or moves the cursor, and the form feed has an old
honest use as a page break. A character written as an escape, `"\x00"` or
`'\0'`, is text and never reported, and a file that is a blob from its first
commit is G2's.

<a id="B1"></a>
## B1: A test passed without the change it covers

`bite` · blocks by default

The test command passed with the test commit alone applied to the base, so the cases that commit added were green before the implementation existed.

The cases are named from the test shape of each side of the test commit, so what a finding points at is the case that commit added, at the line it was written on. A file whose language weeder reads no tests in is reported by the file instead.

<a id="R1"></a>
## R1: The docs cite something that no longer exists

`scan` · on by default

A path, command, flag or symbol cited in the repository's markdown does not resolve against the tree. A link is judged by its destination alone, read from the directory of the document that writes it.

A citation carries the line it names. A path that resolves is still wrong when the line is past the end of the file, and the finding says how long the file is. A bare name is answered by whatever the paragraph pinned it to: a path or a directory cited on the same line, or the last one that resolved under the same heading. That place is asked first, the rest of the tree second, and what neither answered is a warning naming the place, because a reader can go there and see. A name with nothing beside it is asked of the tree alone and reported as a note: prose is full of words that are nobody's symbol, and the loud half of this rule is the half a document vouched for.

A path the root does not hold is asked of the tails of every tracked path, on whole components, because docs are often written from inside a source root: `rules/scan/r2.rs` resolves to `src/core/rules/scan/r2.rs` when that is the only path ending that way. A tail several paths end in is reported with the paths it could mean. A brace pattern such as `src/core/rules/scan/{r2,r3}.rs` resolves when every place it spells does, and is reported for the ones that do not.

A path that starts with `./` or `../` is read from the directory of the document that writes it, in code marks as in a link. One that starts with `./` is read from the root as well, because that is where a command like it is run. A path that climbs out of the repository is left alone.

A symbol resolves when the code declares it, uses it or quotes it in a string,
or when a file of data the repository carries holds it. A name in a string is
one the program still carries, such as a case label or a variable in an
allowlist. A name that only a comment still mentions is reported.

Some names are cited on purpose and never live in the tree: a file a program writes at run time, a variable another program reads. `[docs] external` lists them, as file names, paths, globs or variable names, and R1 reports none of them. A name the list does not cover is judged as before. A path `[scope] specimens` sets aside is still in the repository, so R1 counts it as there without reading it.

<a id="R2"></a>
## R2: A public symbol has no references

`scan` · on by default

An exported definition is referenced nowhere in the repository, and it is not one of the entry points its language exempts or in a file `[entrypoints] loaded` names.

Some files are loaded by another program from the path it is given: a config
file a tool reads with a dynamic `import(path)`, a spec a runner is pointed at.
Nothing in the repository imports what they export, by design. List them under
`[entrypoints] loaded`, as path globs from the root, and R2 treats each as an
entry point:

```toml
[entrypoints]
loaded = ["*.config.ts", "loops/*/loop.ts"]
```

<a id="R3"></a>
## R3: A TODO is older than the configured age

`scan` · on by default

A line carrying `TODO`, `FIXME` or `XXX` was last touched further back than `[thresholds] todo_age_days` allows.

<a id="R4"></a>
## R4: A dependency pin lags the registry

`scan` · on by default

A manifest pin is further behind the latest release than `[thresholds] dependency_lag` allows, measured against the committed registry snapshot. `weeder scan --refresh-snapshot` is the one path that reaches the registries, and it asks curl to do the reaching. The snapshot is `.plotplot/weeder/registry-snapshot.json`, and the repository commits it.

<a id="R5"></a>
## R5: A test file the configuration never collects

`scan` · on by default

A test file the tree holds is one the runner's settings never collect, named once per file. It is the tree-state twin of T8, so a repository that arrived with the exclusion already written is told as plainly as one that adds it.

<a id="R6"></a>
## R6: A text file holds a control character

`scan` · on by default

A text file the tree holds carries a control character other than tab, newline and carriage return, named once per file and character at the first line it stands on. It is the tree-state twin of G3, so a file that arrived with a NUL, and that git has shown as binary ever since, is named without waiting for a change to it.

<a id="R7"></a>
## R7: A module is reachable from no entry point

`scan` · on by default

A production module that no entry point of the repository leads to, by the imports, quoted paths and manifests weeder can follow. It is named where the file only declares things and at least half of the modules around it are reached, which is what sets a module left behind apart from a folder of samples or scripts. One its own tests still reach says so. An entry point is a file its language or its manifest opens, and one `[entrypoints] cli` or `loaded` names.

R2 asks whether a symbol is referenced, and a test's reference counts, so a refactor
can leave a whole module behind with its suite still green. R7 walks from where the
repository is entered instead. Where a name could mean two files it reaches both, so
what R7 names has no way in that weeder can see. A framework that opens files by where
they sit has one it cannot see: name those files under `[entrypoints] loaded`.

```toml
[entrypoints]
loaded = ["src/routes/**"]
```
