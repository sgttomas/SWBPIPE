# Running checks on a change

Use Python 3.13, Node 24 and Rust 1.97.1 from the repository root. Use
a clean checkout, a local Python environment and complete Git history.
Install the same check dependencies as the hosted jobs.

```sh
python3 -m pip install pytest pyyaml==6.0.3 jsonschema==4.26.0
python3 -m pip install --require-hashes -r product/checks/hygiene-requirements.txt
```

## Local feedback

Run these commands from the repository root with current local refs.
The default target is `origin/main`. Use `--base REF` to compare with a
different branch, including the parent of a stacked change. With no
changes, default focus reports that no tests ran and exits successfully.
An explicit unit or integration run still requires a change.

```sh
python3 -B -m product.checks.local
python3 -B -m product.checks.local plan --worktrees --consider DEL-10-03
python3 -B -m product.checks.local plan --against my-other-branch
python3 -B -m product.checks.local focus --unit app --unit crates/rules --target /absolute/build/folder
python3 -B -m product.checks.local safety
python3 -B -m product.checks.local integration
```

**Focus** uses the shared build graph and selector. It includes the
committed change since the merge base, both sides of renames, staged and
unstaged changes, and nonignored untracked names. The working tree is a
preview. It reads new and removed check declarations. Removing a
generator while keeping its output still fails, with the affected
output named after the preview. Commit before relying on an exact plan. Focus runs directly
touched units, matching local Python tests and selected register tests.
It keeps the register tests even when hosted verification includes them
in a larger regression suite. Python matching uses companion test files
and a few shared entry points. Integration covers the wider suite.
A change with no direct test
is reported as such. For a shared file with no direct tests, choose an
affected unit or run integration. As in the hosted workspace, only
planned units may report zero tests. A zero count supplies no evidence.
Always read what ran. In particular the numerical
comparison and external readers in the plan are integration work.

**To run what GitHub runs for named units**, repeat `--unit`. Each native
unit runs in its default build and again with its features on, with the
commands of the hosted pull request. Some test files hold tests only with a
feature on, such as `product/app/tests/rack.rs`. A plain `cargo test -p`
passes over them without a word, so it is not enough before a push. Focus
runs every command, every test program and every named unit even after a
failure, and lists all the failures at the end. The hosted job stops at the
first. Name the consumers of a changed unit too when you want their tests.

Focus builds in a folder that it discards. Use `--target` to keep the build
for the next run. The folder must be new or made this way by the same
checkout, and any other folder is refused untouched, because a folder shared between checkouts can run a program built
from the other one. Each run keeps only its third-party libraries, since a
restored file can carry an older time than the last build.

**Safety** runs every check of the hosted safety job on a clean commit, even
after one fails. Run it before each push. It reads the commands from
[the action](../../.github/actions/check-safety/action.yml) that GitHub runs,
so there is no second list, and it refuses a kind of step it cannot follow.
The scan covers every commit and message in the range. A finding there can
need a rebuilt branch once it is published. Integration includes this run.

**Plan** reports the selected units and readers, full-suite triggers,
numerical work and cost without running tests. It resolves locked
dependencies and can install them in temporary storage. A product change
alongside a structure or tooling change gets a reminder to check that the
two belong together. Keep a correction with the check proving it.

While a PR runs, compare its branch to other local refs with `--against`,
include branch worktrees and their edits with `--worktrees`, or supply
possible next deliverables with `--consider`. Repeat either named option
as needed. The comparison uses shared files, resolved build dependencies,
declared paths and transitive gating needs. A shared file, supplier or
consumer is a reason to examine the work together. The paths can be broad.
An uncommitted assignment or an owner hold may be invisible. Check the
actual needs, availability, active assignments and merge restrictions.
Detached worktrees, shared external readers and non-gating needs are
outside this comparison. The tool never declares a prerequisite
satisfied or a change cleared.

**Integration** requires a clean, committed change. It runs the local
sequence below at the pinned head in its own checkout, including selected
consumers, the native build, external readers and numerical work when
selected. Allow time for the full workspace build on the product route.
A local result grants no merge or release credit. The required hosted
verdict, reviewer comparisons and applicable installed trial still apply.

The [local profile](../../software-workflow.json) defaults to repository
safety and focus. The affected-check query still selects repository
regressions for tooling changes. Request `--check workspace` explicitly
through the registered runner for its full workspace run. Keep its JSON
output in an ignored path such as `.pytest_cache/local.json` so later
previews do not treat the report as new work.

**Costs.** Each plan displays the applicable budget and, where measured,
the median for the same numerical selection. Run
`python3 -B -m product.checks.local costs --refresh` for a read-only
sample of the latest 12 completed PR runs and their earlier attempts.
Use existing read access via `GH_TOKEN` for Actions logs. Only the timing
summary is cached. Set `SWBPIPE_REFRESH_TIMES=1` to refresh automatically
when the sample is missing or a day old. Otherwise the estimates use the
local cache. Use `--history DIRECTORY` to read the saved attempts described
in [Time and cost](#time-and-cost). Failures, missing data, cancellations
and the earlier assurance job are excluded from the automatic estimate.
A historical median is a guide, not a duration guarantee. Surface budget
overruns to the owner under the standing rule.

**Scratch.** Each run has a private temporary directory under
`~/.cache/swbpipe-checks` or `SWBPIPE_CHECK_CACHE` outside the checkout.
Use `--log /absolute/new/file` for a private console log that survives
cleanup. Use a fresh path outside the checkout. Keep any app or other
output needed by a later trial outside scratch as well. Local temporary
files, compiler targets and the integration checkout are discarded after
success, failure, a terminal hang-up or an ordinary interruption.
A concurrent or abruptly killed trial may leave an owner marker. After
a forced kill the worker can outlive the parent. Check both the parent
PID and worker process group, open files, unique work and evidence
references before reclaiming anything. A later run does
not remove another run's files.

## Individual integration commands

On a committed branch, run the following from the repository root on
Apple silicon. The planner prints the selected route and changed paths.
Use the same base and head for the plan and the checks. Use a full checkout.
Every pull request also needs [independent review](POLICY.md).

```sh
(
  set -eu
  git fetch origin main
  base=$(git merge-base origin/main HEAD)
  python3 -B -m product.checks.safeguards --event local --base "$base" --head HEAD
  python3 -B -m product.checks.inherited --head HEAD
  plan=$(mktemp)
  trap 'rm -f "$plan"' EXIT
  python3 tools/software_workflow/documentation_ci.py plan --event pull_request --base origin/main --head HEAD --output "$plan"
  route=$(python3 -c 'import json, sys; print(json.load(sys.stdin)["mode"])' < "$plan")
  if [ "$route" = documentation ]; then
    python3 tools/software_workflow/documentation_ci.py verify --plan "$plan"
  fi
  python3 -B -m product.checks.warrants
  python3 -B -m product.checks.policy --event pull_request --base origin/main --head HEAD
  python3 -B -m product.checks.hygiene --event pull_request --base origin/main --head HEAD
  python3 tools/ci/repository_checks.py --route "$route" --event pull_request --base origin/main --head HEAD
  python3 -B -S -m product.checks.native_build --head "$(git rev-parse HEAD)"
  if [ "$route" = product ]; then
    python3 tools/ci/crate_check.py --run --event pull_request --base origin/main --head HEAD
  fi
  python3 -m product.checks.change --external --event pull_request --base origin/main --head HEAD
)
```

Omit the event, base and head on the workspace and external reader
commands to run their full suites. The local workspace command builds
every unit and tests the selected units in order. External checks follow
the full graph even when the PR defers indirect-only package suites.
The application client and native crate are one part. Only a planned unit
can report zero tests. Rust tests use the standard libtest output. Window
tests use `node:test` and run the emitted JS.

An ignored Rust test passes nothing. A run admits one only as an inherited
exclusion in `inherited-ignored.json`, reported by its registered harness
with its registered reason. A complete package run reports every one.
A focused run or a run stopped by a failing test reports the exclusions
of every harness it launched. Each row names a test ignored at `a47e75ffc9`.
The original file and test identify the attributes at that revision.
While its unit is planned, the original declaration must be unchanged.
Once the unit is built, the moved file must hold the same `#[test]`,
attribute and signature lines in the same package-relative harness. No
other ignore attribute may appear in the product. A change that removes
such a test removes its row and is reviewed as a check change.

A native test can depend on another package's data without linking its
code. The planner selects the package that reads a changed file through
`include_str!` or `include_bytes!`, including tests in nested packages and
feature builds. Runner tests can also compile a file through `include!` or
a module path. If the affected source can reach a runner build outside its
tests without a known dependency edge, the planner selects the full suite.
An unresolved data include also requires the full plan unless the reader
already runs. Test-only data dependencies do not propagate to a reader's
dependents. These rules grant no permission to compile foreign source.

The kernel tests scan the case-solving source tree at run time. The results
tests inspect Rust sources across the repository and read models from the
historical hash inputs. Their selection follows the same directory limits
and the same original and moved locations as those tests. Register a new
cross-package run-time read in `native_readers.py` with a test of a change
to that input alone. A separate build unit of a numerical part also needs
its own input pattern in the numerical comparison, including the self-weight
plan while it is part of loads under D-5.

When the results unit is built and selected, the workspace command
supplies its retained hash test with the JSON and JSONL files
walked at `a47e75ffc9`. The original tree determines names and order.
Each file must have one location in the checked commit, with the original
bytes and mode. The check looks at its original path, its corresponding
reference path and the mapped paths in the moved crates and runner.
It stops on a missing, ambiguous or changed input.

The runners set `T4_S6_HASH_CORPUS_ROOT` for the results package's test
command and check the temporary files before and after it. They discard
any inherited value. Running Cargo directly with no override walks the
current directories and can exercise a different set of files.

Each numerical job installs the annular reference's pinned dependencies
for the independent frame calculation. Use the same environment locally.

```sh
python3 -m pip install --only-binary=:all: -r product/reference/validation/references/annular_bend_elasticity/requirements.txt
```

Except for verified documents without consumers, both reader groups make the same selection on both routes. On the change
check (`governance-harness.yml`), a Linux job (`Reader and numerical selection`,
running `product.checks.change --plan`) resolves the diff, workspace graphs and
declarations first so Mac runners only start for declaration parts with selected
checks and for the numerical group when `numerical-comparison` is selected.
The planner records explicit confirmation steps for every unselected declaration
part and for an unselected numerical comparison so `main_evidence.py`,
`main-watch.yml` and the local cost tools distinguish planned skips from failures.
The numerical group executes the registered `numerical-comparison` with the
event, base and head used for selection. Its three hosted jobs run in parallel,
each with the same 75-minute limit. The comparison job runs the clean pair and
the isolated result reader when selected. The base and head jobs each repeat
their side through the application where it has landed. Both the pull request
and nightly verdicts require the application reports to match their own clean
reports. Pull requests, merge groups and pushes to main skip the numerical jobs
when the planner and `readers` both confirm no comparison was selected. All
selected jobs and the planner must agree on that selection and the comparison
pair. A push uses the explicit before commit, even across several commits.
Dispatches and scheduled runs require the full selection.
The ordinary group executes all other selected readers. Both groups
must pass. Local runs include both groups unless
`--group numerical` or `--group readers` is specified. The solver move
registers the numerical command in the runner. Once the kernel or case solving is populated,
selection rejects a missing declaration, a replaced command or omitted
inputs. Cover the built numerical parts, the runner, reference data,
fixtures, classification and Cargo workspace files. Until registration,
the plan names the missing comparison. Each numerical job reports when
there is no comparison to run. Neither case proves numerical agreement.

For a pull request or merge group, the reader receives the resolved
merge base. A push uses its before commit. A scheduled or manual run
uses the first parent when no base was supplied. The local full run
also resolves that parent before dispatch. In all cases the head must
be checked out. The runner handles the initial empty solver base
under section 15. The earlier source stays out of the hosted comparison.

The ordinary group also runs the repository regressions
when the checks change. A unit change runs the live workspace audit. Unit
manifest and TypeScript configuration changes also run the workspace
discovery and lock trials. Changes to the tables of the structure record,
workspace manifests, locks, shared fixtures and unclassified locations select
all suites. The declared readers and the units take only the tables of its
section 13. If every row there is the same in the base and the change, only
other text differs, and it selects the repository regressions alone, which
read that text. A record that cannot be read or parsed on either side selects
all suites or fails the job. The
checksum in `docs/PRD.sha256` is read by the safety job of every run and by
the regressions, so it selects those.
A registered comparison never narrows that selection. The numerical
command uses the installed interpreter without a reader-specific
requirements file. Changes to the decomposition, objectives, earlier-version
account, scope ledger, scopes or needs select the matching register checks unless the
full regression suite already includes them. Scheduled and manual full runs always run all suites.

When needed, the hosted ordinary group divides the selected work among five parallel
jobs. Each has a 75-minute limit. The original regression job keeps its
name and runs the selected repository, register and gate tests. Four new
jobs run the declared checks. The reference job takes declarations
under `product/reference/`. The panels job exercises panel additions,
commands and surfaces. The window job takes the other window declarations,
the real-window runner and the presentation comparison. The native job
takes every remaining declaration, including any new one. Each job runs
its declarations in order. No job repeats another job's commands.

The checks of one job take one Cargo folder in turn, named to them by
`SWBPIPE_LIBRARIES`. When a check takes the folder, everything goes except the
files that Cargo built from a locked third-party package. Those libraries then
compile once and not once per check. A check therefore compiles all product code from its own export and can
never run a program that another check built or altered. A check run by itself
uses a private folder.

Each selected reader job writes its own result only after it succeeds. On the
change check, `readers` (`checks`) always runs on macOS and independently
cross-checks the Ubuntu planner's revision pair, numerical selection and full
assignment fingerprint; `declarations` starts only the matrix parts with
selected checks (or skips when all four are empty), and `numerical` starts only
when selected. Except on a push to `main` that rests on an earlier run, `harness`
requires the planner, `readers`, every selected declaration part and (when
selected) all three numerical jobs to match the same assignment fingerprint and
revision pair; an unexplained skip or missing result fails the run. The nightly
full run runs all five ordinary reader jobs and all three numerical jobs
unconditionally.

Locally, `--group readers` runs the whole ordinary selection. When
the full regression suite and readers are both selected they run
alongside one another. Both must succeed. A local command that also includes the
numerical comparison keeps the original serial order.

## Before publishing commits

From a clean checkout with complete history, run the publication check
above before each push. Repeat it after any commit or merge. The base
must be a known published ancestor of the head. Use the branch point
with `origin/main` to check the entire proposal, including intermediate
versions that disappeared before the final diff. No Git hook is installed.

The command reads Git objects. It checks messages, changed paths for
sensitive names and changed file versions across all parent histories.
Merge resolutions are checked where they differ from every parent.
When a branch incorporates the published base, the check also compares
paths changed on that base with the merge result. Taking an older
parent's copy can restore a file or line that the base had removed.
The comparison still needs a unique merge base for a pull request or
merge group. Inside that history an earlier merge can share several
best common ancestors with the published base. For each ancestor, the
check includes paths changed since every fork it shares with each
parent of that earlier merge. It traces moves on both sides, including
those already in published history. It matches blob identities across
each commit so an overwrite or a swap also carries the original path.
Choosing one unchanged name after competing moves preserves the move.
Keeping both names creates a copy.
An exact move preserves existing text, but moving material into published
text such as guides, examples, packs or templates triggers a new scan.
For carried source entering the compiled product, the original path and
bytes must match both the frozen source and the base. Copies are new
inputs. Every move still gets path, credential and supplied private
fingerprint checks. Missing history or an unreadable required input
stops the check.

The same command runs in the shared safety action with the hosted event
and revisions. Both modes use the Rust 1.97.1 toolchain to build the
standalone linter offline in a temporary directory. They check protected
content indicators, private origins, evaluation and comparison language,
public performance and agreement claims, compliance claims and credential
patterns. The history check applies the credential patterns even to
values containing example or test labels. It rejects environment files
and key stores even if a later commit deletes them. It examines raw bytes, including
link targets and binary blobs. It does not unpack archives.

Exit 0 means no finding, 1 means a refusal and 2 means the check was
unavailable. The JSON report identifies the commit, location, line and
kind without excerpts. A redacted file number is the one-based file
version in the traversal, including earlier commits. Commit messages
have their own line numbers.

Private origin checks recognize explicit classifications and provenance
fields. File layout alone cannot establish origin. For additional
local exact matching, add `--private-digests` to the local command and
supply one SHA-256 digest per line on standard input from outside Git.
Keep the list local. Missing or malformed requested input fails the check.
The host does not receive that list. Unlabelled or altered files and
unfamiliar wording may evade detection. Independent review and the
owner's sign-off remain necessary.

The linter accounts for every tracked product input, including guide and
theory text, outside the separate checks, runner and reference trees.
The checker compares that set with the workspace declarations. It reads
each blob and verifies the linter response. Only on PRs, merge groups and
pushes with identical Git product trees can it omit the repeated lint of
unchanged files. The introduced-history check still examines every commit,
message and changed version. A manual or scheduled run lints all inputs.
This is a source inventory. The
finished application still needs a comparison with its packaged files.
The repository check does not run on a person's exports.

## Hosted checks and local drill

The required `harness` checks the exact head. Both routes require the
route decision and the safety job. A registered text document, including
the repository licence, can finish here if every changed path is in the
documents group in `outside.json` and no native package, declaration,
gate or register test consumes it. Before resolving Cargo, check native
data includes and manifest-relative paths built with `concat!` in all
tracked packages. A matching reader or unresolved include restores the
product route. Workspace checkouts omit registered documents so an
undeclared runtime read cannot rely on their presence. Keep the checkout
patterns of both workflows aligned with `outside.json`. A document that
the build or its tests need belongs in `BUILD_INPUT_DOCUMENTS` and in both
checkouts. Register its consumers as well. The verdict
repeats that decision on the exact diff and
attempt. All product jobs and the reader planner must show as skipped.
The document route otherwise skips only the three workspace jobs. Both
reader groups and the native build check then apply as usual. A push to `main` can also
[rest on an earlier run](#a-push-to-main-that-repeats-a-passed-run). A cancelled, failed or
missing required job cannot count as a pass. The safety job checks path ownership, reports
each review trigger with its path and reason, checks step warrants and
source hygiene, checks inherited exclusions against their sources on
every head, and runs the repository scans. The [review report](POLICY.md) never grants an exception.

On a document change the boundary guard still checks file kinds, modes,
headers, links and specification contents. It can omit the Python analysis
when Git proves that the entire Python input set is unchanged, including
entry points identified by their interpreter. The timing report records
document-only service and wait separately from the product medians.

For a product change every unit builds. On ordinary source-only pull
requests the workspace runs the changed units, direct dependents and native
data readers. Indirect-only package tests can first fail in the full run.
They also run on ordinary pushes without prior evidence. Gate inputs,
unknowns, changed feature mentions and build configuration keep the
broader selection. External readers and numerical checks always use the
full affected graph. `DIRECT_PULL_REQUEST_SUITES` in `tools/ci/crate_check.py`
restores the old selection when false.

The primary worker keeps up to 1 GiB of its own eligible test executables
if it can reserve 4 GiB of free space. Cargo rechecks freshness. No other
checkout or independent check uses these programs. The clean window build
starts without emitted files or build metadata. The window asset scan
reuses empty decode results by file content within the current process
and reads the current supplier inventory each time.

The workspace action restores Cargo archives and npm package downloads
under a key for the platform, toolchain and both product locks. Only a
successful planner or primary workspace job on a push or schedule on main
can populate the cache. A miss uses the ordinary locked build. Remove the
restore and save steps together to turn it off. Change the key version to
discard an old generation. No compiled product, credential or verdict is
part of this cache.

For a product change the primary Mac starts alongside a Linux job that
resolves the workspace plan. Each independently uses the same locked
dependencies, change selector and feature sets. When the selection includes
case solving and at least 20 other native test commands, a second Mac takes
all case-solving profiles and all selected Node commands. The primary Mac runs
the remaining native tests. Otherwise it runs the entire selection alone.
The primary Mac builds every unit and checks compiler inputs for both.
The second compiles the window and runs its tests. Nightly and manual full
runs use both Macs.

A pull request runs the whole case-solving and solver-kernel suites once, in
the default build. It then repeats, with their test features on, only the
targets named in `feature_tests.py`, among them the case-solving examples. The
application ships the default build. The check asks Cargo and fails if the
application turns a test feature on.

This gives something up. A fault that shows only with a test feature on, in a
test outside those targets, is found by the nightly run and not in the pull
request. The check that no detached test reaches the compiler with all features
on moves to the nightly run with it, for the targets of these two suites that
are not repeated. Merge groups, pushes to `main` that run their jobs, and full
runs keep both passes.

No test loses its only run. The check asks Cargo for the targets of each suite.
If the ordinary run does not test one and the repeat does not name it, such as
a new benchmark, that suite runs in full.

`feature-mentions.json` records what each test feature turns on. It also records
every line that mentions one in the two suites and their consumers, with the
item it bears on and the line after it. If a pull request adds, removes, moves
or changes any of these, or changes the record, each of the two suites that the
change selects runs in full. The record itself selects neither. Until it
matches again, the same holds for every later pull request. To update it,
review each new mention. Add the target to `feature_tests.py` if it tests what
the feature adds. Then write the record again.

```sh
python3 -B -m product.checks.feature_tests > product/checks/feature-mentions.json
```

The planner and workers must agree on the event, comparison base, target,
head, run, attempt and complete assignment. Each Mac reports its part only
after the normal verdict parser confirms every assigned command in order.
The final job checks both parts against the plan, including the explicit
decision to use a single Mac. Rerun the whole workflow when fresh evidence
is needed. Results from different attempts cannot be combined.

### A push to main that repeats a passed run

A pull request run tests the pull request's head, not a merge of it. When
`main` takes that head by a merge that adds nothing, on the same base, the push
would repeat the same checks on the same content. The route job then skips the
Mac jobs. The full pass of the two suites with their test features on is then
left to the nightly run. The route job requires all of the following from `main_evidence.py`.

- The push adds one two-parent merge to the previous tip. A PR labelled
  `repairs-main` requires fresh work. Normally the merge tree equals the
  tree of the second parent, which contains the first.
- That second parent has exactly one run of `governance-harness.yml`, for a
  pull request into `main` in this repository. The run completed and passed.
- One attempt ran every job of the route. Rerunning only failed jobs does not
  qualify. GitHub gives the carried-over jobs the new attempt number, so the
  check compares their start times.
- The run judged the exact PR and head. Its target is the first parent
  unless the advanced-base case below applies. The checkout step of
  `harness` records all three in its name.
- That pull request comes from this repository and was merged by the pushed
  commit. Where the run itself names a pull request, it is the same one.

If main advanced, the old target must belong to its history and both
targets must give one identical comparison base against the PR head. The
PR must change only regular application or crate Rust source and tests or
window source. Intervening changes must meet the same rule or consist
entirely of registered documents. In the latter case, verify the same
document change against both parents and repeat the consumer check on the
merged tree. A new reader in the PR requires fresh jobs. The entire raw
change onto the new tip must equal the PR change, including file identities and modes. Manifest,
control, generated, reference and unknown paths prevent use of this case.
This accepts a risk of discovering an interaction at the next full run.
The report identifies this case expressly. Rerun the entire push workflow
for fresh verification of the merge.

Any doubt runs every job, and the route job's log gives the reason. Every
Linux job the route requires still runs. `harness` compares the recorded commits and tree with Git
again and prints a notice naming the run it relied on, and the
Mac jobs show as skipped. A green `main` with that notice is no evidence that
they ran on that commit. Rerun the whole workflow to run everything there. The
nightly never skips.

Safety, all readers and the native build fetch full history and file contents
during checkout. Policy, hygiene and the native check run with `GIT_NO_LAZY_FETCH=1`
so missing comparison inputs fail the check. For a local offline run,
make the required Git objects available before starting analysis. The
route classifier and isolated workspace keep their narrower checkouts.

Before the route plan or check reports print paths, the jobs check changed
names for credential patterns, including both sides of a rename. A match
stops the job without printing the path. The changed-blob scan also covers
binary data and link targets. It rejects
environment settings (`.env` and `.env.*` except the exact file
`.env.example`), private key stores, escaping links and detected
credential patterns regardless of extension. It also rejects executable
or library signatures for ELF, Mach-O, PE and WebAssembly. The ordinary
and thin ar signatures used by static libraries are blocked regardless
of suffix or member type. Ordinary images and compressed data can pass.
This candidate scan complements the publication history check above.

Give each workflow step, reusable job and composite action step a single
line immediately above the dash or job-level `uses`, at the same indent.
Cite the governing constraint, requirement, acceptance check, interface
or fixed defect and describe what the command protects. For example,

```yaml
# Warrant: CON-04: Reject changed bindings that differ from generator output.
- name: Compare generated files
  run: python3 -m product.checks.change --external
```

The parser checks placement and form. Reviewers check the meaning against
the command. A missing warrant fails the parser. A separate test removes
each safety and reader step in turn and checks that its absence is caught.
When adding a step, include an assertion for its required behavior in
`require_protections` and run the removal test.

```sh
python3 -B -m pytest -q tools/software_workflow/test_hosted_ci_workflows.py::test_safety_and_native_build_environment
```

The change check uses the merge base for pull requests and
merge groups. A push to main uses its complete before-to-after range.
A scheduled or manual full run uses the first parent when no base is
given. The document route checks both revisions in Git even where the
routing job checks out only tools. A missing or ambiguous comparison
cannot yield a passing verdict.

The external reader command also runs the selected gate trials. When the
whole regression suite is selected, pytest checks that it collected every
gate target. One successful run covers both. A narrower workspace audit or
document change still runs the separate trial suite when gate inputs change.
The full fallback for unclassified paths includes the trials too.

To exercise just the complete drill locally, run

```sh
python3 -B -m product.checks.gate_trials
```

On a candidate, gate inputs include the checkers, workflow and tool
configuration (including Cargo, Clippy and ESLint settings), the
structure, the policy trial's scope and needs, and
reader declarations. Full runs exercise the trials inside the regression
suite. The trials compare passing
and adverse changes through real checks, including each review
trigger, a two-commit push and the loss of individual protections.
The separate fixture client enters a signed tip force, saves, reopens
and reads the value back. The parent checks the exit, terminal result,
the exact commit, a fresh invocation ID carried through the save and
reopen, and the deterministic signed value. Replaying an observation
from the same commit also fails. This tests the evidence
contract only. Real window and solver behavior still require their own
runners. Trial artifacts stay in disposable directories.

## Recovering evidence on main

The default-branch watcher reports unsuccessful attempts as `nightly`
issues. It can read Actions and write issues. It cannot rerun Actions or
approve a merge. Inspect the failed job and its logs before deciding what
is missing. A timeout never proves a test passed or failed. Keep a real
failure separate from an incomplete attempt on the same commit.

* For a failed test or suspected regression, disarm every armed PR
  and investigate. Only the labelled repair or revert can proceed.
* A time limit or cancellation alone in an extra full run opens an
  issue. The main-first check recognizes the unedited report from
  GitHub Actions. A second failure in the same job, unreadable or
  possibly truncated annotations, an unexplained skip or an unreadable
  issue list keeps the block. Check the logs for signs of a regression
  even when the report shows only a timeout.
* When mandatory evidence is missing, the live check initially admits
  only a labelled repair or revert. Agent 0 disarms pending merges and
  reruns the original workflow once at the same commit. A separate manual
  dispatch has a new run ID and cannot count as the retry. Keep the first
  outcome visible. Check what actually completed before closing the
  incident. If recovery needs a fix, compare the repaired head and cover
  the missed work, including any required comparison ranges. Leave other
  exposed changes blocked.
* If a second interruption leaves a provably limited gap, Agent 0
  identifies the affected inputs and consumers and checks the proposed
  change against them. After the reporter records the matching retry,
  Agent 0 records the assessment in a fresh, unedited comment on the
  issue using the already authorized repository owner account. GitHub
  verifies the account. Agent 0 remains responsible for the judgment.
  The first line is `Unaffected BASE_SHA HEAD_SHA` with the
  full target tip and PR head. Explain the disjoint work on following lines.
  The check requires that decision to be the latest comment, with the
  matching retry still visible among the last ten. A later comment,
  a different revision or another blocker prevents reuse. If the account
  or retry cannot be verified, keep the block until recovery. Rerun the
  PR check and confirm its decision for the same pair. Check the incident
  again at merge. A later comment does not rerun the check on an armed
  or queued PR. This assessment does not authorize affected work,
  satisfy a missing test, lift a hold or replace Agent 0’s live check of
  every open issue and recent run. When in doubt block all.

## Time and cost

For each attempt save the Actions run JSON as `run.json`, its complete
job listing as `jobs.json` and the numerical comparison job log as
`JOB_ID.log` in a private directory outside the checkout. Use the
attempt-specific endpoints and the same attempt’s job ID. The selection
comes from the logged comparison command or its explicit unselected
message. Never classify by job name or elapsed time. Use one directory
per attempt and give the reporting command the full measurement window.

```sh
python3 -B -m product.checks.timing "$window"/*
```

The report lists retries, failures, missing observations and exclusions.
Job and attempt times use seconds. Each successful product attempt
contributes to the median in minutes for its selection. The active path
adds routing, the longest required chain and the final verdict. On the
product route the second Mac waits for workspace selection, so those two
durations add. Compare that sum with the primary Mac and the other parallel
jobs. Elapsed time includes scheduling. The difference estimates waiting, while the
sum of job durations measures runner use.
Review the window at phase close and the individual attempt as soon as
a budget is exceeded. Follow the escalation rule in [AGENTS.md](../../AGENTS.md).
No target changes a verdict or a job timeout.

## External tests and generators

A tracked `swbpipe-checks.json` anywhere under `product/` declares readers.
For example, two independent checks could share a declaration like this.

```json
{
  "checks": [
    {
      "id": "examples.open",
      "argv": ["python3", "product/checks/examples/open.py"],
      "inputs": [
        "product/checks/examples/**", "product/docs/user-guide/**",
        "product/crates/model-records/**", "product/crates/project-store/**"
      ]
    },
    {
      "id": "tool-schemas.tools",
      "argv": ["python3", "product/checks/example-generator.py", "{output}"],
      "inputs": ["product/checks/example-generator.py", "product/crates/model-records/**"],
      "output": "product/crates/assistant-tools/generated"
    }
  ]
}
```

- Use a unique stable ID. The names in `selection.KINDS` and their dotted
  suffixes identify the scope's kinds in the report. Discovery and test
  selection do not depend on that list. The report also recognises the
  application core's `native-client` generator under `capability-client`.
  Once the project store and native session are built, the numerical
  comparison covers `reopen`. Its declaration must include both units.
  The report identifies the shared command when selected. It never adds
  a second comparison. Availability is checked against all declarations,
  including checks that the current change does not select. Publication
  safeguards belong to the hosted safety job on both routes.
- Commands run from the repository root without a shell. Include the reader,
  its helpers and every file it reads in `inputs`. Patterns use repository
  paths with `/`, `*` for one component and `**` for recursive matching.
  The declaration itself and the generated output directory are implicit.
  For a Python command with pinned dependencies, set `requirements` to the
  repository path of its requirements file under `product/`. That file also
  selects the check. The runner installs it into a temporary environment.
- A test must exit successfully with a standard passing unittest summary
  on stderr or a final JSON line on stdout such as
  `{"passed":48,"failed":0,"skipped":0}`. Counts must be integers and at
  least one test must pass. A missing, contradictory or skipped result fails.
  Reserve JSON lines and test result prefixes such as `OK`, `FAILED` and
  `Error` for the result. Use plain text for earlier diagnostics.
- A generator receives the empty directory in place of `{output}`. It runs
  in a disposable copy of tracked `product/` files without its previous
  outputs. It must reproduce every relative path and byte in its declared
  directory. Each generated tree has one producer. An unclaimed file in a
  `generated/` directory fails. Frozen results are inputs. Generator checks
  never refresh those results.

## Build order

The workspace command checks the Rust and window graphs against section 13
of the [product structure](../../execution/PRODUCT_STRUCTURE.md). The
product job reads the record at the checked-out revision even when the
specifications are omitted from the checkout. It compares live paths
with the merge base for a pull request or merge group, the previous
revision for a push and the first parent for a full local or nightly run.
Use the candidate commands above to check the entire branch.

Cargo metadata includes build, test and feature dependencies. The window
graph combines the projects and the TypeScript resolver's source edges.
It includes test imports and statically resolvable relative and package
imports, including immutable Node loader bindings and the helpers they
reach. This covers CommonJS and ES module re-exports of Node loaders,
literal calls through `module.require` and `require.call`, and inline
handlers of a literal dynamic import. Its entry points are the project
sources and Node test files.
Unreachable scripts, mutable aliases, runtime-computed names and custom
loaders need separate examination.

D-8 closed before use. Loads can use the kernel. The kernel cannot
depend on loads or on model records. Each Cargo unit has one owner.
The separate self-weight unit remains subject to D-5. A closed departure
cannot be made live again.

For a shared Rust file, list its path as usual and also name its items in
`shared` (section 13). The check parses definitions and pairs of arguments
giving a diagnostic code and a literal `"warning"` or `"info"` severity.
It checks the named file while live and searches the whole crate on removal.
A definition imported from another part is a use. Whole-file coverage
follows renames Git detects in the crate. A named item may move into
a file the same record covers in full. Independent review checks
the classification and completeness of the list and follows changes of name,
indirection or macro generation. The entire file still triggers review.

D-1 closed when the model inputs moved to model records. The
[numerical job](../runner/verification/README.md) also checks the
original definitions by their fields and types and compares both
solver entries during extraction. D-4 closed with the removal of the
pressure-free test route. The P-35a readers remain. D-9 names each detached
test separately. The workspace rejects a detached file in a declared
target or source module even when the feature is off. It checks the
compiler input lists as well. Before feature-enabled tests run, the
workspace job checks the builds for detached files
pulled in by macros.

The [unit vocabulary reader](../runner/verification/schema_vocabulary.py)
now reads the [unit schema](../crates/model-records/schemas/units.schema.json).
The comparison with the units crate's dimension names runs in model
records, so a change on either side selects it. Units has no dependency
on model records.

In the workspace job Cargo metadata bounds each native target to its
package. Product crates under `crates/` cannot supply procedural macros
or custom build commands. The application can use its own
build script, but cannot be a procedural macro. The non-product runner
keeps its build scripts. Only the application may embed its own generated
assets from the build output directory Cargo reports for that package.
The allowance excludes Rust source and files from other packages. Tracked
links under native roots are refused, including directory links. The locked workspace build
uses a fresh target directory. Compare its normal library and binary
artifacts with rustc dependency files, including embedded files. A
missing inventory or a production read from another product root fails.
Stage the desktop’s built web assets inside its app package before
embedding them. The check does not grant a reverse dependency on a
window source tree or another package’s output.

The reader jobs also check explicit Rust source inclusion in native
parts with the existing parser, including test files and inactive branches.
Use file-level literal module paths to Rust source files with the `.rs`
extension. Keep directory overrides off inline modules. Native product parts may not splice
source with `include!`. Keep shared test code in the reference tree or
under `tests/support/` of a declared dependency. Tests can read source as
data, including the inspections required by DL-56. The workspace job
checks each test executable’s own compiler input record. A foreign source
file needs a direct literal `include_str!` or `include_bytes!` in that
target’s own source, unless it is declared test support or reference code.
A dependency file alone cannot distinguish simultaneous use as code and
data. The syntax check independently rejects indirect module attributes
and macro-selected source inclusion, even in inactive branches.

These checks cover the resolved graph, explicit source paths and the
production targets built by the workspace command. They do not infer
who calls a callback or prove the meaning of an operation. Check the
actual X-02 and pressure-wrapper sites and their negative controls under
DEL-03-01/VER-007. Check the mapped functions and four tests by symbol,
hunk and behaviour at that move. Other feature combinations or generated
code still need examination when introduced.

To exercise the build boundaries in disposable workspaces, run

```sh
python3 -B -m pytest -q product/checks/test_order.py product/checks/test_departures.py product/checks/test_rust_inputs.py
```
