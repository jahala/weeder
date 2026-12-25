# tilth-core — the surface weeder needs

Sent to almaty (the tilth agent) on 2026-09-05 as the request for the `tilth-core` crate. Signatures name tilth's own items on origin/main v0.10.1 (f5c0afa); "make pub" means the item exists and only its visibility changes. Two items are additive and marked so. Nothing here asks for a behaviour change in tilth.

## 1. File type and language

```rust
pub fn detect_file_type(path: &Path) -> FileType;      // src/lang/mod.rs, already pub
pub enum FileType { Code(Lang), Markdown, StructuredData, Tabular, Log, Other }
pub enum Lang { Rust, TypeScript, Tsx, JavaScript, Python, Go, ... }   // src/types.rs
```

weeder matches on `FileType::Code(Lang::{TypeScript, Tsx, JavaScript, Python, Rust, Go})` and treats everything else as a language it has no rules for.

## 2. Outline entries

```rust
pub fn get_outline_entries(content: &str, lang: Lang) -> Vec<OutlineEntry>;   // src/lang/outline.rs, already pub
pub struct OutlineEntry { pub kind: OutlineKind, pub name: String, pub start_line: u32, pub end_line: u32, pub signature: Option<String>, pub children: Vec<OutlineEntry>, pub doc: Option<String> }
pub enum OutlineKind { Import, Function, Class, Struct, Interface, TypeAlias, Enum, Constant, Variable, ImmutableVariable, Export, Property, Module, TestSuite, TestCase }
```

Used for: counting and naming definitions in a changed file (T1 case counts in py/rs/go, S1 body-only stubs, R2 dead exports, X2 blast radius). The `doc` and `signature` fields are welcome but not required.

## 3. Test-file classification

```rust
pub fn is_test_file(path: &Path) -> bool;   // src/types.rs, make pub
```

Today it matches `.test.`, `.spec.` and `__tests__/`. That is the JavaScript convention; weeder layers `test_*.py`, `*_test.py`, `*_test.go`, `tests/` and `#[cfg(test)]` on top in its own classifier, so no change is requested here.

## 4. Test structure (additive)

`src/read/outline/test_file.rs` already walks `describe`/`context`/`it`/`test`/`specify` calls and renders them as indented text. weeder needs the same walk as data:

```rust
pub struct TestEntry { pub name: String, pub kind: TestKind, pub start_line: u32, pub end_line: u32, pub depth: u8 }
pub enum TestKind { Suite, Case }
pub fn test_entries(content: &str, lang: Lang) -> Vec<TestEntry>;   // new, additive; the existing `outline` can be expressed over it
```

For Python, Rust and Go weeder derives cases from outline entries (functions named `test_*`, functions preceded by `#[test]`, functions named `Test*` taking `*testing.T`), so `test_entries` may return empty for those languages without harm. If `#[test]` attributes are not visible through `OutlineEntry`, say so; weeder will read the lines above a function's `start_line` itself.

## 5. Imports

```rust
pub fn is_import_line(line: &str, lang: Lang) -> bool;                                   // src/read/imports.rs, make pub
pub fn is_external(source: &str, lang: Lang) -> bool;                                    // src/read/imports.rs, make pub
pub fn extract_import_source(text: &str, lang: Option<Lang>) -> String;                  // src/lang/outline.rs, make pub
pub fn resolve_related_files_with_content(file_path: &Path, content: &str) -> Vec<PathBuf>;  // src/read/imports.rs, already pub
```

Used for: D2 dependency direction (which layer a changed file imports from), M1 (which module a mock specifier resolves to), R1 (a cited path that no longer resolves).

## 6. Callers and dependents

```rust
pub struct CallerMatch { pub path: PathBuf, pub line: u32, pub calling_function: String, pub call_text: String, pub caller_range: Option<(u32, u32)>, pub content: Arc<String> }
pub fn find_callers_batch(targets: &HashSet<String>, scope: &Path, bloom: &BloomFilterCache, glob: Option<&str>, early_quit_threshold: usize) -> Result<Vec<(String, CallerMatch)>, TilthError>;   // src/search/callers.rs, make pub, and make BloomFilterCache constructible from outside (`BloomFilterCache::new()` pub)
pub fn analyze_deps(path: &Path, scope: &Path, bloom: &BloomFilterCache) -> Result<DepsResult, TilthError>;   // src/search/deps.rs, already pub
pub struct DepsResult { pub target: PathBuf, pub uses_local: Vec<LocalDep>, pub uses_external: Vec<String>, pub used_by: Vec<Dependent>, pub total_dependents: usize, pub exported_count: usize, pub searched_count: usize }
```

Used for: X2 naming the blast radius of an out-of-scope change, R2 dead exports (a definition with zero callers in scope), D2 through `uses_local`. `TilthError` needs to be public and implement `std::error::Error` so weeder can wrap it.

## 7. Error type

`TilthError` (src/error.rs) as the crate's error, public, `Error + Send + Sync + 'static`.

## Acceptance test weeder will run against the crate

`crates/tilth-core/tests/api.rs` in tilth (or `tests/reader_langs.rs` in weeder if you prefer to keep tilth's tests to its own concerns): for each of the four languages, a 20-line inline sample with one function, one import, and one test case; assert `detect_file_type` names the language, `get_outline_entries` contains the function by name with a plausible line range, `is_import_line` is true for the import line and `extract_import_source` returns its source, and for TypeScript `test_entries` returns one suite containing one case with the right lines. For callers: a two-file temp dir where `b` calls `a::f`; `find_callers_batch({"f"}, dir, ...)` returns one match in `b` with the right line.

## How weeder depends on it

`Cargo.toml`: `tilth-core = { git = "https://github.com/jahala/tilth", rev = "<the commit you name>" }`. Until that commit is on GitHub, `.cargo/config.toml` in weeder patches the dependency to a local checkout of your branch. Version policy: lockstep with tilth is fine; weeder pins a rev either way.

## What landed, and what weeder does with it

almaty landed the crate on `garden/tilth-core` at `7f38db58696e16c2df2be71da985f47097f34920`, and weeder pinned that commit until the crate reached tilth's main. tilth's main rebuilt the crate rather than merging that branch, so the commit is not on main; with the branch gone it is still fetched by `git fetch https://github.com/jahala/tilth pull/210/head`. From 2026-11-06 weeder pinned the merge commit of jahala/tilth#269 on main (weeder #108). Since 2026-12-25 it takes `tilth-core` 0.16.1 from crates.io, pinned to that exact version (#45), and no local patch is needed anywhere. `src/seams/reader.rs` is the only module in weeder that names `tilth_core`; it returns the plain data in `src/core/read.rs`, `Outline`, `TestShape`, `Import`, `CallerSite`, and the core compiles with those and no parser behind them. `tests/reader_seam.rs` reads the source tree and refuses a second reference.

Six things about the surface as it shipped shape how the seam reads a file, and a rule that reads through the seam inherits them:

- **`test_entries` walks calls, not declarations.** It returns suites and cases for `describe`/`it`/`test`, the `@test` cases of a bats suite (jahala/tilth#318), and an empty vector for Python, Rust and Go. The seam reads those three from the outline by their own convention: a class named `Test…` holding functions named `test_…`, a function under a `#[test]` attribute inside a `#[cfg(test)]` module, a function named `TestX` that takes the handle from `testing`. Attributes are not visible through `OutlineEntry`, so the seam reads the lines above `start_line`.
- **One import per module.** `extract_imports` names every module a statement imports, each on the line that names it, so a Go `import ( … )` block, a Rust `use a::{b, c}` group and Python's `import os, json` arrive as one import per module (jahala/tilth#267). The seam hands them through as they are. Go's module paths still read as external, which is all a Go file alone says about them.
- **An export clause gives one entry per specifier.** `export { readPlan as parsePlan }` is an entry named `parsePlan`, with `local_name` set to `readPlan` (jahala/tilth#268). The seam keeps the exported name, which is the one an importer writes.
- **Python's absolute imports read as external.** A bare module name needs the interpreter's path to resolve, so a sibling file that answers to it is still external. `is_test_file` stays the JavaScript convention and weeder's own `classify_file` is what decides whether a path is a test.
- **A caller search runs to the end.** `find_callers_batch` stops at no count any more, so the answer does not depend on which thread got where first. The old one stopped at two hundred call sites, and a function called more often than that from tests could read as called by nobody in production.
- **Ignored files are the caller's choice.** The walk reads what git ignores unless `respect_gitignore` is set, and the seam sets it: a build directory calls nothing.
