# Adding a language

weeder reads TypeScript, JavaScript, Python, Rust, Go and Bash. This page is the list of what another one touches, in the order to do it. `tests/language_gates.rs` holds the table of gates to the source.

Decide first how much of the language weeder will read. The first four are read by every rule. Bash joins one rule at a time: `BASH_RULES` in `tests/catalogue_matrix.rs` names the rules that answer for it, each with its fixtures.

## 1. Name it

1. Add the variant to `Lang` in `src/core/classify.rs`, and its extensions to the table in the same file.
2. Map the grammar to it in `language` in `src/seams/reader.rs`. A language tilth has no grammar for has no outline, no test shape and no imports, so only the rules that read lines can judge it.

## 2. Let the compiler find the vocabulary

Every `match` on `Lang` names each variant, so the build now fails wherever a rule needs the language's own words: its comments and literals in `src/core/syntax.rs`, its assertions and doubles in `src/core/suite/vocab.rs`, its skip markers in `src/core/suite/marker.rs`, its empty bodies in `src/core/block.rs`. Answer each with the language's real vocabulary, or with the empty table where no rule reads it yet. Never add a wildcard arm: it would hide the next language from this step.

## 3. Read every gate

A gate asks whether a file is in a language weeder reads at all. The compiler says nothing here, and each one starts answering yes for the new language at once, for rules that block among them. Read each and decide.

| Gate | Count | What a new language switches on |
|---|---|---|
| `src/core/classify.rs` | 2 | its files are production code, which every rule on production lines then judges; and a file with a NUL in it is read as text |
| `src/core/tree.rs` | 1 | `weeder scan` reads its files as code: R1 stops counting a word that only a comment says |
| `src/core/rules/check/s4.rs` | 1 | S4 counts its files as callers of an export |
| `src/core/rules/check/t7.rs` | 1 | T7 judges a rename out of its test names |
| `src/core/rules/check/x1.rs` | 1 | X1 reads its assignments for credentials, and X1 blocks |
| `src/faces/scan.rs` | 1 | the scan parses its files for an outline |
| `src/seams/reader.rs` | 1 | its files leave the UNREAD note, so a clean run now claims to have judged them |

## 4. Prove it

1. Write the fixtures first: `fixtures/adversarial/<RULE>/<lang>/`, firing and silent, for each rule that reads it, and name them in `tests/catalogue_matrix.rs`.
2. Add what the new language looks like when nothing is wrong: X1 blocks, so give it a silent fixture of ordinary code before anything else.
3. Add it to the languages in `garden.json`, which `tests/garden_manifest.rs` holds to `Lang`, to the opening of `src/core/unread.rs`, and to `tests/check_unread.rs`.
4. Give the blocking rules' messages a case in `tests/rule_messages.rs`.
5. Add its planters under `xtask/src/mutate/inject/` and a pinned history to `docs/calibration/`, then run the corpus set. Until that has run, how often a rule is wrong in the language is not known, and `docs/rules.md` has to say so.
