---
name: swbpipe-ci-strategy
description: The required harness check on pull requests and the full suite of main.
metadata:
  kind: instruction
  surface: reference
---
# Piping CI

For the current rebuild use the [check guide](../product/checks/README.md).
The workflow below describes the earlier product and its retired jobs. The
owner delegates revisions to CI performance only. Keep the PRD, its pin
and the affected requirements in agreement.

DEL-10-04 (`execution/PKG-10/DEL-10-04/ScopeOfWork.md`, REQ-002, REQ-012 to
REQ-014, REQ-017, REQ-019) defines what this page describes: build before the
merge, test after it. A pull request waits for the safety scans and a product
that builds. The product's test suites run on `main`.

## `harness` on a pull request

`harness` (`.github/workflows/governance-harness.yml`) is the one required
result. It starts on every pull request, draft or ready, on the merge queue's
temporary merge commit (the queue is not enabled here: GitHub offers it only to
organization-owned repositories), on every push to `main` and by dispatch. It
runs no product test suite: no Cargo tests, Vitest, Playwright, Python product
suites or numerical manifests.

The first job, `Route and document checks`, chooses the route from the complete
diff (`tools/software_workflow/documentation_ci.py plan`):

- **The document route.** A change confined to declarative specifications under
  `execution/`, to document-route Markdown (Markdown under `docs/` or at the
  repository root), or to both, whether it edits, adds, renames or removes
  them. The route is decided from paths alone: both paths of a rename count
  (`--no-renames` gives a deletion and an addition), and every side that exists
  is a regular, non-executable UTF-8 file of a document kind. The same
  job then parses each changed JSON, YAML and CSV specification, runs the
  checks the changed documents feed (`DOCUMENT_TESTS`: the content checks of
  the security policies, the plugin boundary and the local FEA handoff
  guidance), and runs the safety scans of the document route, the maintained
  boundary guard (`tools/validation/execution_boundary.py`) among them, whatever
  the change holds. No product job runs. An invalid specification fails here;
  it does not acquire product coverage. A change to `docs/PRD.md` alone takes
  this route; a change to its pin, `docs/PRD.sha256`, takes the product route.
- **The product route.** Every other change, Markdown anywhere else included
  (`apps/`, `core/`, `validation/`, `fixtures/`, `tools/`, `.github/` and the
  rest), which is over-inclusive on purpose, and any change whose diff cannot be
  read. A push to `main` and a dispatch have no pull-request diff and take it
  too. Four jobs run in parallel after the first:
  - `Safety scans and Python syntax` (ubuntu, the whole tree): the safety scans
    below, then a compile of every tracked Python file outside `execution/`,
    which writes no bytecode.
  - `Desktop type-check and build` (`ubuntu-24.04`): the pinned Node, Rust and
    locked dependencies and the WebAssembly engines through
    `.github/actions/setup-piping-e2e` with `build-only: 'true'` (no browser),
    then `npm run build:desktop`, which is `tsc -b && vite build`.
  - `Desktop host compile check` (`macos-26`, the product platform):
    `cargo check --locked --tests` of `apps/desktop/src-tauri`.
  - `Every crate compile check` (`macos-26`, the macOS CI runner, so
    macOS-only code is compiled too; the release floor is macOS 15 or later on
    Apple silicon, as DEL-10-04's release matrix states): `tools/ci/crate_check.py`. Every
    Cargo manifest git tracks outside `execution/`, but the desktop host's, is a
    root on every product-route run: `cargo check --locked --all-targets`
    against its own lock file, then once more with each `required-features` set
    its targets declare (`checked-cli` of `canonical_json`, `cli` of `units`).
    Nothing is selected from the diff, so no change escapes the check by reaching
    a crate in a way a selector did not foresee. The checks share one target
    directory; 56 roots, 58 commands.

  The three build jobs check out the tree without `execution/` and without
  document-route Markdown (`documentation_ci.BUILD_SPARSE_CHECKOUT`:
  `/*`, `!/execution/`, `!/docs/**/*.md`, `!/*.md`,
  `/docs/THIRD_PARTY_NOTICES.md`). The one named exception
  (`documentation_ci.BUILD_INPUT_DOCUMENTS`) is `docs/THIRD_PARTY_NOTICES.md`,
  which the desktop bundle ships under its Tauri resources configuration: it
  takes the product route and the build checkout keeps it. Other document
  inputs and `execution/` are excluded from the checkout. An excluded file
  cannot be a build input: a build that came to read such a file fails in
  the pull request that adds the reader, which changes code and so takes the
  product route. `test_documentation_ci.py` has Git apply the patterns to an
  invented tree and compares what they leave out with what the route rule
  calls document files; `test_hosted_ci_workflows.py` holds each build job to
  the patterns. A file found to need such a read is not re-included silently:
  Agent 0 decides whether it moves or is named as an exception. Nothing else
  infers what the build reads. The nightly's own jobs check out the whole tree,
  since its tests read documents; the product workflow it calls checks out
  without `execution/`, as before.

**A failing `main` comes first.** On a pull request, on either route, the last
step of the first job (`tools/ci/main_first.py`) asks GitHub one question when
it runs: how many issues labelled `nightly` are open (`main-watch.yml` opens one
when a run of `main` fails), which they are, and which labels the pull request
carries. The count is GitHub's and covers issues only, so any open issue blocks
however many there are. If any is open, the step fails unless the labels include
`repairs-main`, naming the open issues. The answer is read live, so re-running
the job (not the final `harness` job alone) after the issue is closed or the
repair is labelled takes effect without a new push. A question that fails, or an
answer that cannot be read or does not add up, fails the step as unavailable; it
is never taken for "no open issue". The job alone
holds `issues: read` and `pull-requests: read`, and the token reaches the step
only through its environment. It does not run on a push, a queue group or a
dispatch. It catches a merge made without noticing that `main` is failing; it
does not catch a pull request labelled to pass, or an issue opened after the
job last ran.

**The safety scans** (`tools/ci/repository_checks.py`), one list that the hosted
jobs and an agent's local run share:

1. the pin of the accepted product definition: the checked-out `docs/PRD.md`
   must have the SHA-256 that `docs/PRD.sha256` pins, in the line
   `shasum -a 256 docs/PRD.md` writes (so `shasum -a 256 -c docs/PRD.sha256`
   checks it too). It reads the state, not the diff, so it applies on both
   routes and for every event. A change the owner has accepted on its exact
   text updates the pin in the same pull request. It catches an accidental
   edit, not a deliberate one that updates the pin as well;
2. the deliverables check (`python3 -m tools.deliverables --project . check`,
   written to `deliverable-check.json`);
3. the boundary guard, whatever the change holds, and the structure of every
   changed specification (`documentation_ci.py documents`);
4. conflict markers, and credentials and links that escape the repository in
   what the change adds (`validate_conflict_markers.py`,
   `validate_run_record_leaks.py`);
5. private terms and junit host names (`validate_private_terms.py`). Every run
   applies the rule that needs no private list: no junit `<testsuite>` or
   `<testsuites>` `hostname` attribute with a real value in what the change
   adds. The term rules (the owner's machine names, in plain, split and escaped
   forms, in file contents, paths and commit metadata) apply only where a term
   list is given (`PRIVATE_TERMS`, `--terms-file` or `--from-host`), as on an
   agent's or the owner's own machine. No hosted workflow is given a term list,
   so a hosted run applies the junit rule alone. The full list is applied by
   the owner's release-candidate scan with `--require-terms`
   (`docs/BUILD_AND_RELEASE.md`);
6. on the product route, Python syntax.

Before a push, from a clean checkout at the repository root:

```sh
python3 tools/ci/repository_checks.py --route product --event pull_request --base origin/main --head HEAD
```

The steps run in order and the first failure ends the run. Each validates and
none refreshes an inventory, digest or declaration. The range scans never
narrow silently. A pull request's and a queue group's cover the complete diff
from the verified merge base of their base and the head; a base that names no
commit, or has no merge base, fails the run. A push's start at the commit
before it, which must name a commit. A dispatch has no base: its scans cover
`HEAD^1..HEAD`, and the log says so.
`software-workflow.json` registers the list as `repository-checks` in
`always_checks`, and the repository regressions (below) as
`repository-regressions`, selected by changes to the tools they test.

**The aggregate.** The `harness` job always runs and passes only when the first
job succeeded with a known route and every product job succeeded on the product
route, or was skipped on the document route
(`documentation_ci.require_results`). A failed, cancelled, skipped or missing
job, or an unreadable route, fails it. `harness` reuses no earlier result.

**Concurrency.** GitHub keeps at most one waiting run per concurrency group
and cancels it when another arrives. A pull request's newer head cancels its
older run (its group is its number), and a merge-queue group's runs share its
head ref. Every run of `harness` and of the product workflow that is neither
has a group of its own (its run id), and the full run and the Windows workflows
have none, so no waiting run of `main` is replaced and its verdict lost. A run
of `main` that is cancelled all the same is reported (below).

**Times.** A document-route run targets less than two minutes from the run
event to the `harness` result, queueing and setup included. A product-route
run with a warm build cache targets ten minutes; a cold run is reported and has
no target. No check fails on a time. The desktop host job restores the
main-scoped `piping-desktop-rust` cache that `shared-build-cache.yml` warms
with `cargo test --no-run`, which does not serve `cargo check` (the job
recompiles its dependencies with it restored); the crate-check job restores
and, on pushes to `main`, saves its own `crate-check-v1` cache. The desktop
build's setup action (`.github/actions/setup-piping-e2e`) caches the npm
packages (through `setup-node`), the `wasm-bindgen` CLI, the Cargo registry
with the WebAssembly target, and the exact WebAssembly outputs it built. Each
of these is saved from a pull request too, into that pull request's own cache
scope, so a re-run of a pull request restores them; the WebAssembly outputs'
key hashes `tools/software_workflow/` and `tools/ci/`, so a change there misses
main's copy.

## Other workflows and pull requests

No other workflow that runs product tests starts on a pull request. The one
exception is the annular-bend reference check
(`.github/workflows/annular-bend-reference.yml`), which runs the package's own
check, with its pinned numpy and scipy, apart from `harness` and only on the
paths its reference package's generator binds (the five paths of its
`software-workflow.json` rule). It is not optional: before merging a pull
request that touches those paths, Agent 0 reads its result, and the record of
the review names that run and its outcome.

`piping-desktop-e2e.yml` holds the product suites. Only the full run of `main`
calls it, and it can be dispatched. `retained-registration-rust.yml` is called
by the dispatched drift check (below).

## Windows

Windows is not a release platform for v1.0. The five Windows workflows are
separate from `harness`, do not start on a pull request, and run with the
scheduled full run of `main`, which calls each (`workflow_call`) and reports a
failure of any through the `nightly` issue. Each can be dispatched on a named
head, which is how a Windows change gets hosted Windows evidence before it
merges. Each covers only what it runs:

- `piping-windows-core.yml`: supplemental RT-V7 feasibility evidence on
  `windows-2025` with Rust 1.97.1 and `x86_64-pc-windows-msvc`. It runs the
  existing frame-kernel, curved-bend (including frozen formation bits),
  sparse-direct and canonical-JSON tests, then checks the product-physics
  library. It checks native x64 OS/toolchain identity and uses a runner-local
  target directory. It establishes only the named core tests and compilation:
  desktop memory controls, persistence, WebView2, native journeys, packaging
  and retained-memory qualification need their own Windows evidence. Parallels
  Windows on Arm and emulated x64 runs are labelled separately.
- `piping-windows-read-script.yml`: DEL-17-05's read script on `windows-11-arm`
  (ARM64) and `windows-2025` (x64), run as the exact maintained script by
  digest through `cmd /c` and Windows PowerShell 5.1, against named jobs the
  test creates and closes, with three controls that must fail. It shows the
  script's behaviour on the runner only, not any guest's.
- `piping-windows-arena-probe.yml`, `piping-windows-runner-startup-probe.yml`
  and `piping-windows-worker-fixture.yml`: the arena investigation, the
  PARTIAL startup diagnostics and the worker fixture of
  `validation/platform/`.

DEL-10-04 owns the Windows port.

## Selection in the product workflow

What follows is how `piping-desktop-e2e.yml` and its selectors
(`tools/software_workflow/hosted_ci.py`, `tools/ci/numerical_ci.py`,
`tools/ci/python_ci.py`) choose suites from a candidate diff. No pull request
runs that workflow now: the full run of `main` and a dispatch have no candidate
base and select full coverage (`hosted_ci.FULL_COVERAGE_EVENTS`). The
candidate selection stays as a local tool to find the tests that bear on a
change (`hosted_ci.py plan --event pull_request --base origin/main --head HEAD
--suite piping --output plan.json`), and its rules below still describe what a
candidate diff selects. "A PR" in this section means such a candidate diff.

On a relevant PR, desktop coverage is a production build and one Chromium
project (`chromium-desktop`) running core specs: the R2 smoke and save/reopen
journey, the rotation-glyph browser evidence (DEL-07-05:1) and the result
overlays. The selection adds a group of specs when the PR diff changes one of
the group's paths. Open, New and Replace of an edited project add
`ui-foundation`, `c3-viewport-visibility`, `gui-workflow-validation` and
`linear-authoring`. Their paths are `apps/desktop/src/features/project-storage/`
(the replace and unsaved-changes prompts and guard), `workspaceSession.ts` (the
Open, New and Replace commands), `services/projectService.ts` (the project
store they read and write), and the four specs themselves. A shared CI input, an
unmatched project input or full coverage adds every group. The core specs,
groups and paths are declared in `piping_browser_journeys` in
`tools/hosted-ci-routing.json`. The product job runs the plan's spec list, and
the plan's reasons name the path and group behind each added spec. The browser
matrix runs only by explicit workflow dispatch and in the nightly full run of
`main`.

The `piping-desktop` selection adds the full desktop Vitest suite, run in two
shards (`vitest --shard=1/2` and `2/2`) as jobs beside the product job, under
the same aggregate. It is selected
when the PR diff changes an input the suite reads or compiles into its wasm
engines:
- any shared CI input that selects the piping product;
- any project path that desktop source names, exactly or as a directory, by
  a project-relative string or a relative import;
- any other piping-selected input except Python and Rust code;
- Rust in the normal and build path dependencies of the two wasm engine crates
  that `apps/desktop/scripts/build-wasm-engine.mjs` builds, and files that
  their `src/` or `build.rs` read by `include*!` or `#[path]`.

Python- or Rust-only diffs outside those inputs do not select it. Docs that
desktop tests read select it, and with it the product job. A Markdown file that
desktop source only names, as a string outside tests, test-support and lines that
import, require, fetch, read or open it, and under no named directory, is display
text: an in-place edit of it (a regular file before and after) does not select the
suite, while adding, deleting, renaming or retyping it still does. (The edit still starts
the Python job, whose tests read every path.) The plan lists such edits as `named_document_edits`. An unreadable
source tree, crate or compile read selects the suite. The selection's reasons
are in the plan artifact. The browser reuse key includes whether the suite ran,
so a pass without it is never reused for a run that needs it. The product job
and both shards each compute and publish that key. The record is saved only
after all of them succeed, and only when every one published the same key; if a
runner image differed between them, nothing is saved. Dispatch runs the
suite.

The `piping-desktop-rust` selection runs the desktop shell crate's Cargo tests
(`apps/desktop/src-tauri`: store, command and persistence tests) in their own
job under the same aggregate: `cargo test --locked --manifest-path
apps/desktop/src-tauri/Cargo.toml` from the project, with the default test
threads. The job runs on `macos-26`, the product platform (macOS Apple Silicon),
which needs no webview packages and runs the macOS memory and worker paths the
tests cover; it builds no frontend. It restores the main-scoped
`piping-desktop-rust` dependency cache that `shared-build-cache.yml` warms with
`cargo test --no-run`. It is selected when the PR diff changes:
- any shared CI input that selects the piping product, or an unmatched input;
- any file under `apps/desktop/src-tauri/`;
- a Cargo control the job's `cargo test` reads: `.cargo/` configuration or a
  `rust-toolchain` file in the project or a directory above the crate, or a
  project-level `Cargo.toml` or `Cargo.lock` (Cargo reads configuration from its
  working directory and its ancestors; repository-root files are shared inputs);
- Rust or a `Cargo.toml` or `Cargo.lock` in a crate it compiles: its normal,
  build and dev path dependencies, and their normal and build path
  dependencies, transitively;
- any other `Cargo.toml` or `Cargo.lock` under the project, matched in any
  letter case: the shell's W-18b reach scan finds manifests by name
  case-insensitively and reads every project package's dependencies through
  `cargo metadata`, so a new or changed manifest can change its result;
- a file that the crate or those dependencies read by a literal `include*!` or
  `#[path]` in `src/` or `build.rs`, or that a declared runtime read in their
  `src/` or `build.rs` names;
- a project file or directory that the crate's Rust names by a path-like
  string literal (a format template names the directory before its first
  slot), which is how its tests read fixtures at run time.

Other Python, Rust, desktop TypeScript and docs changes do not select it. An
unreadable crate or compile read selects it, and so does a stale per-file
attestation of a source one of those crates compiles into a library or build
script (below).
Dispatch runs it. The selection's reasons are in the plan artifact.
The literal scan finds fixture paths written as one path-like string or format
template. A test that assembled a fixture path from fragments (`join` of
separate parts, `concat!`) or took it from the environment would not be found,
so such a reader should name its path as one literal.

Rust changes select their owning crate and transitive consumers through resolved
Cargo path dependencies, including dev, build, target and workspace dependencies.
An exact changed fixture or included source selects its actual readers and their
Cargo consumers; a fixture read does not create a supplier-crate dependency.
Literal compile reads are resolved from the source file. Dynamic runtime reads
have explicit exact-file declarations in `piping_runtime_reads` of
`tools/hosted-ci-routing.json`, bound to source anchors and source scans. Their
authored fields (each declaration, its inputs, anchors, bases, exact files, scan
rules, audits and external-read audits) are written by the change that adds or
alters a read. Their shape is checked strictly, and a semantic error selects
every crate: an unknown or misspelt key, a malformed scan rule, a scan that
finds no files, an unresolved filesystem API, an escaping path, a missing exact
input file, a runtime read with no declaration, an unused or unknown declaration
or an anchor absent from compiled source. The selector computes each scan's
current file inventory from the tree and each reader's callers from the Cargo
graph. The routing record retains its `source_trees` digests, each
declaration's `source_trees` list and each scan's existing `files` list.
Routine changes to callers and scan membership require no refreshed inventory.
One hosted-CI regression uses the retained caller list for
`rule_pack_lifecycle` as an expected subset of the selected manifests. Revisit
that expectation if a listed caller legitimately leaves the selection. A deleted path that any scan's root and rule cover, or that any
declaration lists, selects every crate, as an unknown path does.

Each declaration attests its reader's `sha256` and each anchor source's
`source_sha256`, one file each. A change to a declared reader or anchor source
updates that hash in the same pull request, after its author confirms the
declaration's inputs; until then `tests/test_ci_numerical.py` fails. On that
pull request a stale attestation adds the crates that compile the source to the
selection, with their Cargo consumers when a library or build script compiles
it, never every crate. Which crates compile a source comes from each crate's
compile graph: from the library root (a `[lib] path` or `src/lib.rs`) and the
build script (a `[package] build` path or `build.rs`) through ordinary, inline
and `#[path]` modules and `include!` of Rust. A file reached only through a
module whose `cfg` predicate is exactly `test`, or an `all(...)` with `test`
among its conjuncts, or lying under the crate's `tests/`, `benches/` or
`examples/` and reached by neither root, is compiled only into that crate's own
tests. Any other predicate (`test_support` set by a build script, a feature,
`any(...)`, `not(...)` or one that cannot be parsed) counts as a library or build
input. A module that resolves to no file makes every source of its crate count
as a library or build input. The desktop Rust tests and the desktop engine
output cache (`tools/software_workflow/wasm_cache.py`) count the declared reads
of every source the shell's path dependencies or the engine crates compile into
a library or build script, wherever it lies. A stale attestation there runs
those tests and refuses cache reuse.

A crate that names a file by a Rust string literal may pass it to a reader in a
crate it depends on, whatever that reader's declaration lists. Each literal
containing a slash is normalized (`./` and `../` resolved) against the project,
the crate and the source directory; an existing file it names under
`fixtures/`, `schemas/`, `examples/` or `validation/` selects the naming crate
with its Cargo consumers, plus every crate in the naming crate's Cargo
dependency closure that holds a runtime-read declaration, without their
consumers. A changed Rust source that names such a file adds the same declared
dependencies. The literal-coverage test in `tests/test_ci_numerical.py` checks
this for every literal in the tree. It has the limit of the literal scan above:
a path assembled from non-literal parts (`format!` too) is not seen.

Missing inputs, unresolved dependencies, unknown paths and shared execution
controls select all discovered crates. Existing numerical oracles remain
unchanged. Python coverage is gated independently.

The repository regressions are the tests of the shared tools, the routing and
the CI itself (`repository_checks.REGRESSION_TARGETS` and
`tests/test_ci_python.py`). The Python product selection leaves them out
(`python_test_reads.REPOSITORY_CHECK_TESTS`). No pull request runs them; the
full run of `main` runs them in one job (`repository_checks.py
--regressions`). The candidate planner's `hosted_ci.py repository` plan, which
once omitted the source-reachability tests for Markdown-only pull requests, is
no longer called by a workflow. The local `tools/tools-test-routing.json`
records this bounded estate.

Python-test-only edits retain their Python checks with zero Cargo crates. Python PR coverage keeps security and constraint/source-block validation, then
adds qualification, schema and canonical-JSON families when their inputs change.
Established shared test helper edits also select their direct importing tests;
an edited support module under `tests/`, such as a `tests/verifiers/` module,
selects every test importing it directly or through other test modules, read
from the tests' own imports so no non-test module names the verifiers;
and a declared byte-pinned fixture selects the tests that pin it;
full-fallback plans retain the broad Python cohort and directly edited tests.
Edited product tests are run directly; shared CI/input changes expand the selection.
Every maintained Python test, under `tests/` or beside the tool it tests
(outside the repository regressions), is also selected by the paths it reads,
derived from its own code by `tools/ci/python_test_reads.py`, in addition to any
rule above that names it. The derivation fails toward over-selection: a false
negative is the failure it exists to prevent, so wherever the code does not show
a value it keeps a superset root rather than drop the read. Its roots are:
- project paths written as literals or f-strings, or built by `/`, `joinpath`,
  `os.path.join`, `str.format` or `%`. A name resolves through its bindings in its
  own scope (a parameter or comprehension target shadows outer bindings):
  assignments, loop and `with` targets, `pytest.mark.parametrize` values,
  fixtures, defaults and the file's own call arguments. Unknown text may contain
  `/`, so a path with an unknown part becomes `<known prefix>/**/<known suffix>`,
  and one with no known part is `**`, every path;
- a temporary or other outside directory, which mirrors the project when a test
  copies it there, keeps its known suffix (`**/core/x.rs`); a parameter whose
  caller lies outside the file contributes no root of its own, since the
  caller's argument is the read;
- directory scans (`glob`, `rglob`, `iterdir`, `os.walk`, `os.listdir`) and `git
  ls-files`, `git grep` and `git ls-tree` pathspecs, as glob patterns that also
  match files added later;
- the project modules it imports, transitively, and the non-test files it names,
  which it may load or run, together with their own reads.

A file whose directory scan or pathspec the code does not show at all declares
`CI_READS` beside it, which stands in for its scans; `tests/test_ci_python.py`
fails on such a scan without one, on an entry that stops naming a tracked path,
and on a shown scan no entry covers. The Python job checks out the whole tree
except the declarative `execution/` records, which no product test may read, so
a selected test can read every other path its code names, and a changed
`execution/` path selects no Python test. Tests that no rule names join the broad cohort. A path any test reads starts the Python job even where no path rule
routes it. Most tests read, directly or through the modules they import, a path
their code does not show (data-driven fixture lists, injected globals, subprocess
output, binary locations), so they reach every path, and every pull request now
starts the Python job. `python_ci.UNROUTED` names each test
deliberately left out, with its reason; `tests/test_ci_python.py` fails on any
other test that only its own edit would select.
The Python job retains xdist `--dist loadscope`: the current retained-precision
corpus uses parametrized items across shard classes, and the O4 envelope checks
use separate classes so these expensive modules can occupy multiple workers.
Full preview, schema and qualification suites remain available on dispatch, alongside the full Cargo suite.

Hosted Linux builds are unregistered. The retained-memory profile is registered only
for the qualification host's exact build identity, so such a build reports
`Stale` and takes the ordinary route. A macOS debug build with the same Rust
release is that identity; the retained registration drift check's Rust part relies on it. A test that depends on registration
asserts both branches: the registered facts in the registered build, and `Stale`
with the unchanged ordinary route otherwise, as `retained_facade_tests.rs`'s
`registered()` does. The hosted numerical job
runs three parallel matrix shards, with fail-fast disabled:

| Shard | Selected manifests |
|---|---|
| `physics` | `core/product_physics/Cargo.toml` |
| `reporting-runner` | `core/reporting/result_export/Cargo.toml`, `core/runner/headless/Cargo.toml` |
| `other` | Every other selected manifest, including newly discovered crates |

Each shard validates the complete candidate plan before partitioning it. Commands,
profiles and assertions are unchanged; an empty shard records successful empty
evidence without invoking Cargo. Each shard uploads its own evidence and keys
verified-result reuse by its shard identity, full selection and exact commands.
All shards restore the same main-scoped `piping-numerical` dependency cache;
the main warmer still compiles the full unsharded plan, including both physics
profiles. The aggregate requires the selected matrix to succeed; failure,
cancellation or skipping selected coverage fails the product workflow.
Execution stops at the first failing command within a shard; the other shards
continue. `--dry-run` validates and records the shard plan without executing
commands and reports `planned`, never verification success. When memory pricing is resumed (it
is suspended for v1.0, DEL-04-08, and no build is registered in v1.0), before
pushing a change to retained sources or registration-dependent tests, run the
selected numerical suite locally in the registered build and in an emulated
unregistered build (a build-identity-changing flag such as
`RUSTFLAGS=--cap-lints=warn`, in its own target directory).

The headless artifact readers (`tests/test_pressure_headless_artifacts.py`,
`tests/test_load_reference_headless_artifacts.py`) read the files that the
headless runner's Rust tests write at the tested head; without them they skip.
When the reporting-runner shard's plan selects `core/runner/headless`, a step
after its suite, in the same job, runs `pressure_export.rs`,
`load_reference_cli.rs` and the lib's `load_reference_route_tests` with the three
artifact folders set to fresh folders, reusing the suite's build. It then runs
both readers with `HEADLESS_ARTIFACTS_REQUIRED=1`, which turns a skip into a
failure, and fails unless every reader test ran and passed; its log gives the
artifact and test counts. The shard's existing selection covers the runner and
the result contract. `piping_artifact_readers` in `tools/hosted-ci-routing.json`
declares the readers and the step's inputs. A change to any input listed in the
next paragraph adds the headless crate to whatever else that path selects, so
the rule only adds to a selection. Such a change also runs the headless crate's
whole Cargo suite on that shard, an accepted cost. Every crate is selected when
the declaration is not a mapping (including null), when a declared reader,
input or producer does not resolve, when a project module the readers import
does not resolve, or when their imports cannot be derived. The production
profile's entries are held by `tests/test_ci_numerical.py`; a profile without
the section has no such rule.

The rule detects these inputs of the two readers in the complete diff:
- the readers and their local import closure, derived at selection time by
  `tools/ci/python_test_reads.py`: the project files their imports resolve to,
  and the non-test Python files they name and may load by path, transitively;
- the package `__init__.py` files those imports pass through, and those in the
  readers' directory and its ancestors, which pytest runs when it imports a test
  as part of a package, each with its own imports. An added initializer selects
  the producer through the closure, an edited one selects it, and a diff that
  deletes one selects every crate;
- the `conftest.py` files pytest loads for the readers (today only
  `tests/conftest.py`), under the same rules;
- the dependency list the step installs (`requirements-dev.txt`), declared as an
  input; `tools/software_workflow/test_headless_readers_step.py` keeps the
  declared inputs equal to the step's `pip install -r` arguments;
- the tracked resources the readers read: a non-Python path, added, edited or
  deleted, at or under a read root that the derivation gives for those files
  with a known leading directory. Examples are the schemas that
  `tests/schema_validation.py` loads into its registry and the fixtures and
  contract tables the readers name.

Existing rules already send the configuration, workflow and setup inputs to the
full plan, which includes the headless crate. Each of these was checked by
selecting it alone when the rule was built: both workflow files, the shared
build-cache action, the selectors and their routing (`tools/ci/numerical_ci.py`,
`tools/ci/python_test_reads.py`, `tools/software_workflow/hosted_ci.py`,
`tools/hosted-ci-routing.json`), `tools/software_workflow/result_cache.py`, the
session build helpers under `tools/runner/`, `tools/serialization/` and
`tools/units/`, and, though none is tracked today, `pytest.ini`,
`pyproject.toml`, `setup.cfg`, `tox.ini` and a root `conftest.py`.

The rule claims nothing it does not derive. A dynamic import, plugin discovery,
or a path assembled at run time whose leading directory the derivation cannot
place is not claimed as detected. A change to such an input gets only the
selection its own path has, and in the Python job the readers skip.
Change-based selection also cannot see a change to the runner image, the
installed interpreter, a package version the dependency list leaves open, or
the environment when no repository diff comes with it. Verification reuse is a
separate matter. Its key includes the runner image and the Python version, so a
change to either invalidates a reused pass, but that does not select a job the
diff did not select, and installed package versions are not in the key. This
paragraph describes what the selector detects. It does not narrow DEL-10-04
AC-003: a tracked input that the readers load and the selector misses is a gap
to repair, not an exclusion.

Failure diagnostics stay in CI artifacts. The optional macOS release sweep
remains available for release preparation.

The product workflow's result reuse applies only to a `pull_request` event,
which no longer runs it, so its reuse steps do not start; the full run of
`main` neither reuses nor records results. As built, successful numerical and
core-browser results could be reused on PRs. The key
covers every tracked file available in the sparse product checkout, the runner
image/architecture, language runtime and selected numerical command set and the plan's classification, reasons and exact manifest identity. The browser key also covers the selected Chromium project and spec list, so a pass without a group's specs is never reused for a run that selects them. Selection is recomputed before execution or reuse. This
is intentionally conservative: source, fixture, test or workflow changes rerun;
changes confined to excluded execution records can reuse a pass. Cache restore
uses an exact key only, and records are saved only after successful execution.
A hit reports the original run and commit, explicitly saying tests were not
executed again. Manual runs bypass result reuse. Missing caches run normally;
this is separate from dependency/build-output caching.

Desktop/browser jobs restore both generated WASM engines under an exact
`desktop-wasm-v1` content key, without prefix fallback. The key covers every
tracked file in the engine crates and their transitive path dependencies,
compile reads discovered by `wasm_engine_inputs`, verified source-bound read
declarations (including build-script filesystem reads), Cargo manifests/locks and
toolchain controls, desktop build scripts/helpers, npm manifests/lock,
`rustc -vV`, wasm-bindgen and Node versions, runner identity and compiler
environment. The hashed build script supplies target, features, flags and its
explicit environment settings. Cargo configuration or compiler overrides disable
reuse. Every generated JS, WASM, declaration and source stamp must be present
and match the saved content receipt; an absent/invalid receipt, key error or
incomplete restore builds normally. Before saving, recorded compile reads must
all belong to the keyed input set and the key must still match. The main-only
`shared-build-cache.yml` warmer uses the same setup action with `build-only:
true`, so other PRs can read main-scoped engine outputs without running tests
or installing browsers in the warmer.

## Retained registration drift check

**Suspended for v1.0.** Memory pricing is suspended for v1.0 (DEL-04-08,
"Memory-pricing law"): no pull request owes a drift check, no registration or
re-pinning is made at the solver freeze or on a release candidate, and no
drift-check schedule is turned on for v1.0. The workflow remains manually
dispatchable; the rules below apply when pricing is resumed.

The retained registration drift check (DEL-04-08 REQ-004) is a named selection
with its own workflow, `retained-drift-check.yml`, and is a plain red or green
run. A green run shows that no committed digest pin or reviewed input has
drifted from the registration at the checked revision (the pull request's head,
or the dispatched ref); it does not compare a premise pin's expected text with
its source, which only the pricing driver does, and it runs no four-point
pricing of any revision. The driver's premise-pin step
(`tools/retained_pricing/price.py`, after its line map) makes that comparison at
registration, and the pricing (`tools/retained_pricing/README.md`) is the D3
audit that a registration or a release candidate needs. Nor does a green run
show the running total's overflow behaviour outside a registered build: every
build checks only the spelling of its accumulation
(`b1_sp_seam_running_total_saturates_in_every_build`), and the behavioural
test, `b1_sp_seam_overflow_is_a_typed_g_b_refusal`, runs only in a registered
build.

It holds every test file under `tools/retained_pricing/tests` that runs the
pricing tool's models on the checkout's own priced source, and the
registered build's Rust tests. Those tests stop wherever the source or a
reviewed input differs from what the tool's pins and the registered profile
were reviewed against. They therefore report drift of the checked revision from
the committed registration, not a fault of the change under test.
`python_ci.retained_drift_check` lists the Python files: all but the two that
`python_ci.RETAINED_PRICING_SOURCE_INDEPENDENT` names, which read only the
tool's own files or a fixture repository, and the point-atoms generator test
(below).

- **Pull requests and the merge queue** leave the drift check out
  (`python_ci.drift_check_deferred`) unless the change touches a
  `python_ci.RETAINED_PRICING_REGISTRATION` path:
  - `tools/retained_pricing/`;
  - `tools/repository_history.py`, which the tool imports;
  - `core/product_physics/src/retained_memory.rs`, which holds the generated
    profile block and `REGISTERED_PROFILES`;
  - `core/product_physics/build.rs` and `src/build_identity.rs`, which compute
    the build identity and the reviewed-input record a profile is matched
    against;
  - `core/product_physics/tests/retained_memory_challenge.rs`, whose bounds are
    the generated profile's values;
  - `.github/workflows/retained-registration-rust.yml`, which runs the
    registered build's tests.

  A directory entry matches every path under it, and a file entry only its
  exact name, as the `retained-pricing-tool-tests` rule in
  `software-workflow.json` does. A candidate whose complete diff is unavailable
  (the plan has no base and no paths) counts as touching one: the selection
  fails closed to both parts. An empty diff changes nothing and runs neither.
  The planner's tests (`tools/software_workflow/test_hosted_ci.py`) hold that
  the two parts are selected together or left out together.
  In the candidate selection such a change selects both parts of the drift
  check: every drift-check Python file in the Python shards, and the registered
  build's Rust tests (`retained-registration-rust.yml`, called by the product
  workflow when the selection's `retained_registration` output is `true`, its
  success then required by the aggregate). No pull request runs the product
  workflow, so a pull request that touches a registration path has the drift
  check dispatched on its reviewed head (`retained-drift-check.yml`; DEL-04-08
  AC-004). That run's record names the commit checked and the result of each
  part, the four Python shards and the Rust job. The source-independent tool tests,
  `tests/test_retained_pricing_tool.py` and the Rust tests of the `Stale`
  fallback stay where their reads and rules select them. While the solver core
  carries changes not yet registered, a pull request that touches a
  registration path fails the drift check until the re-registration lands.
- **The point-atoms generator test**
  (`tools/retained_pricing/tests/test_point_atoms_block.py`) runs the
  generator's `--point-atoms` on trees it writes for itself. It reads no priced
  source, so it is not part of the drift check, and its reads select it.
- **Every other selection leaves it out**, including the nightly full run, so
  drift does not fail it.
- **The drift check workflow** runs by `workflow_dispatch` on any ref. It has
  no schedule: until the solver freeze, `main` is expected to fail it, so a
  daily run would spend a macOS runner to report what is already known. The
  schedule is turned on with the freeze's registration. The workflow adds no
  required check, writes nothing and opens no issue. It has two parts:
  - the Python selection, in four shards;
  - `retained-registration-rust.yml`, which runs `core/product_physics`'s
    library tests and `tests/retained_precision_admission.rs` on macOS with
    Rust 1.97.1 (the registered build identity), with
    `OPS_RETAINED_DRIFT_CHECK` set (below), `--no-fail-fast` so that every test
    binary runs, and `CARGO_TERM_COLOR=never`.
- **Re-registration and re-pinning** are done when the solver core is frozen
  before a release candidate, and again on the candidate's exact revision when
  any priced source or reviewed input differs from the last revision actually
  priced. A priced source is any file the pricing tool reads, pins or
  inventories when it prices; its driver, domain model and rules name them, and
  no single list in the repository is the whole of them. Where it cannot be
  shown from the tool itself that no such file differs, the candidate's exact
  revision is priced. Whether a drift check is green never decides it: a green
  drift check prices nothing.
- **Locally**, run `python3 tools/ci/python_ci.py --drift-check`
  (`--dry-run` lists the files; `--shard-index` and `--shard-count` take one
  shard), or the registered `retained-drift-check` check, within the host's
  job wrapper. On the registration host, the Rust part is
  `OPS_RETAINED_DRIFT_CHECK=1 cargo test --locked --no-fail-fast
  --manifest-path core/product_physics/Cargo.toml --lib --test
  retained_precision_admission`, also within the wrapper. The registered
  `retained-pricing-tool-tests` check runs the whole tool test directory and is
  selected by the same registration paths.

The Rust tests that depend on registration branch on
`retained_facade_tests::registered()`. It holds only for the registered
identity with its reviewed inputs and reader layouts (`retained_profile()`),
not for the identity alone. Without the drift check's switch, a change to a reviewed input,
such as a result schema or fixture the registered profile digests, makes the
registered identity read `Stale`. Those tests then assert the `Stale` branch,
with the unchanged ordinary route, on the registration host as on any other
build. The reviewed-input record is not moved per pull request: moving it would
declare the profile registered against inputs no registration has examined.
`reviewed_inputs_bind_the_lock_and_the_reader_statics` follows the same rule:
- On every host, it checks that its copy of the record encodes to the
  registered profile's, and that build.rs's digests match the files' bytes.
- Where an input has moved from the record, it asserts that the registered
  binding fails and that the build reads `Stale`. Under the drift check it
  fails.

With `OPS_RETAINED_DRIFT_CHECK` set, `registered()` requires the registered
identity and its registration, so the drift check fails where the registration
has drifted instead of passing as `Stale`.

The build does not bind the profile to the source: the build identity and
reviewed inputs (`core/product_physics/src/build_identity.rs`,
`retained_memory.rs`'s `REGISTERED_PROFILES`) name the toolchain, target,
profile, package version, lock file, schemas and fixtures, not the priced
source. A change confined to priced source can therefore leave a matching debug
build reporting `Registered` against the old coefficients, if its reviewed
inputs and reader layouts still match. At this revision a reviewed input
differs, so that build reports `Stale`. Hosted Linux and release builds report
`Stale` and take the ordinary route. No local debug run of a revision that has
drifted is cited as retained-route evidence.

## Known costs

- **Runs on heads that never merge.** Superseded pushes use runner minutes
  until `cancel-in-progress` stops them. The practice that answers it takes one
  push per merged change as its target: run the safety scans and what the
  change bears on locally, then push the head meant to merge.
- **A failure is found after the merge.** A test a change breaks fails on
  `main`, in the next full run, rather than on its pull request. The `nightly`
  issue and the rule that a failing `main` comes first (AGENTS.md, "Standing
  Git grant") answer it.

## Nightly full run

`main` does not require an up-to-date branch, so two pull requests that each
pass alone can break it together, and no pull request runs the product's tests.
`nightly-full-ci.yml` is the full suite of `main` (DEL-10-04 REQ-002). It runs
every night at 09:00 UTC (`0 9 * * *`), whatever ran before, and by manual
`workflow_dispatch`. Its
jobs:

- `Full suite of main`: the product workflow, `piping-desktop-e2e.yml`. Its
  events have no candidate base, so the planner gives them full coverage
  (`hosted_ci.FULL_COVERAGE_EVENTS`); it never computes a diff range from them
  and never falls back to `HEAD^1`. That is the broad browser matrix, the
  production-dist browser specs (below), the core
  browser journey with every spec group, both desktop behaviour shards with the
  native-smoke tooling's node tests, the desktop Rust tests, all three numerical
  Cargo shards with the headless artifact readers, and all four Python shards,
  without the retained registration drift check, which has its own workflow
  (above);
- `Repository regressions`: the tool, routing and CI self-tests (above);
- the five Windows workflows (above);
- `Full run verdict`, which always runs last with read permission only and
  fails the run unless every job of the run, required by name
  (`nightly_report.FULL_RUN_JOBS`: the suite, the regressions and the five
  Windows workflows), succeeded. A skipped or missing result is not a pass.

The product workflow's aggregate requires the broad browser matrix to have
succeeded on these events, so a skipped matrix cannot leave the suite green.
The run does not reuse or record verified results.

The production-dist job, `Production-dist browser specs (built application)`,
runs on the same events and is required in the same way. The setup action
builds the three engines, or restores them from cache and verifies them, and
`npm run build:desktop` builds the application. The job then runs Playwright
with `apps/desktop/playwright.dist.config.ts` and `--forbid-only` against the
built application served by `vite preview`, for four specs:
`report-package-dist`, `toolkit-batch-dist`, `wasm-engine-dist` and
`result-compatibility-dist`. With `--forbid-only`, a test focused with `.only`
fails the run rather than dropping the others from the report. Playwright stops
a run that finds no test at all, but not one in which a single named file
matches none, so a check in the same step reads Playwright's JSON report and
fails the job unless each of the four files has tests in it, every reported
test passed and none was skipped, and no other file is in it. The fifth spec,
`ui-foundation-dist`, is not run: 23 of its 49 tests were left behind by
interface changes of 21 November 2026 and are being repaired, so a green run
does not cover it.

Every scheduled run runs every job, whatever ran before; a dispatch does the
same. With no skip, the verdict never has to tell a skipped suite from a passed
one: a skipped job is not a pass. The workflow has no concurrency group, so no
waiting run is replaced.

What the nightly does not carry runs for the release candidate or when an
identified need calls for it: the native smoke and the release-candidate
sweep. Memory pricing and the retained registration drift check are suspended
for v1.0 (DEL-04-08).

The run adds no GitHub required check. Its check names (`Full suite of
main / …`, `Repository regressions`, the Windows jobs,
`Full run verdict`) cannot be taken for the required `harness` context.

## Reporting a run of `main` that did not pass

The report is made outside the workflows it reports on, by
`.github/workflows/main-watch.yml`, which reconciles rather than reacts. It
runs when a run of `governance-harness` or `nightly-full-ci` completes (a
`workflow_run` event, from a run of `main`) and every hour at minute 23. It
has no other trigger: a `workflow_run` or scheduled workflow runs the file and
code of the default branch, while a dispatch could run another ref with this
job's permission. So no reported run's code holds `issues: write`, which this
job alone has.

Each run (`tools/software_workflow/nightly_report.py reconcile`) does not report
the run that woke it. It lists every completed run of the two watched
workflows on `main` created within the window, with the earlier attempts of any
run that was re-run, and reports each attempt that was started by a push, the
schedule or a dispatch, belongs to this repository, and concluded anything but
success, unless a `nightly` issue or one of its comments already carries that
attempt's marker (`<!-- nightly-run <run id>/<attempt> -->`). So reporting is
idempotent: it does not matter which run of the observer does it, how often it
runs, or whether GitHub delivered the event of the run reported. A run cancelled
before it started, which may raise no `workflow_run` event of its own, is
reported by the next hourly run at the latest. The observer has one
concurrency group without cancelling the running one: a waiting run that
GitHub replaces loses nothing, because the run that goes ahead reports
everything outstanding.

- **The window** starts 30 days ago, since GitHub lets a run be re-run up to 30
  days after it began, or when `main-watch.yml` was created, whichever is later:
  runs that finished before the observer existed were reported, or not, by what
  came before it.
- **Where a report goes.** A failure goes to its commit's open `nightly` issue
  as a comment, or opens one. Where every issue of that commit is closed, an
  attempt that finished before the latest closure is left alone, since that
  matter was closed, and one that finished after it opens a new issue. A closed
  issue is never reopened.
- **What fails the observer.** A history or issue list it cannot read in full
  fails it, with no write, rather than risk a repeat; the next run retries.
- **Testing.** A pull request cannot exercise the observer: it takes effect once
  it is on `main`. Its logic is tested with invented histories
  (`test_nightly_report.py`).

The issue names:

- the commit;
- the merged pull request, when the commit is a PR merge;
- the trigger and the run URL;
- each job that did not succeed, with its elapsed time.

A job that a test failed in is named with its failed step. A job stopped by
its time limit is named as timed out, and a cancelled job as cancelled, each
with "no step failed", so triage can tell a stopped run from a broken test.
GitHub gives a timed-out job the conclusion `cancelled`; the report reads the
job's annotation to tell the two apart, and says so when it cannot. Where the
run's jobs could be listed and none ran, the report says so; where they could
not be listed, it says that instead.

A failing `main` comes first
([AGENTS.md, Standing Git grant](../AGENTS.md#standing-git-grant)): before
merging or arming, Agent 0 reads the open `nightly` issues and the latest runs
of `main`, and has a failure repaired or the change that caused it reverted
before merging anything else. The PR that repairs it may merge. Agent 0 acts on
a failed run it sees itself and does not wait for the issue.

The product, desktop behaviour, desktop Rust and browser-matrix jobs have a
90-minute limit, and the production-dist job a 45-minute one. The limit is an
execution allowance, not a performance bound.
