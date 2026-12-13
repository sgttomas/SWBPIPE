# Running checks on a change

Use Python 3.13, Node 24 and Rust 1.97.1 from the repository root. Use
a clean checkout, a local Python environment and complete Git history.
Install the same check dependencies as the hosted jobs.

```sh
python3 -m pip install pytest pyyaml==6.0.3 jsonschema==4.26.0
python3 -m pip install --require-hashes -r product/checks/hygiene-requirements.txt
```

On a committed branch, run the following from the repository root on
Apple silicon. The planner prints the selected route and changed paths.
Use the same base and head for the plan and the checks. Local assurance
includes mutation testing and takes the merge base explicitly.

```sh
(
  set -eu
  git fetch origin main
  base=$(git merge-base origin/main HEAD)
  python3 -B -m product.checks.safeguards --event local --base "$base" --head HEAD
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
  python3 -B -m product.checks.assurance --event local --base "$base" --head HEAD
  if [ "$route" = product ]; then
    python3 tools/ci/crate_check.py --run --event pull_request --base origin/main --head HEAD
  fi
  python3 -m product.checks.change --external --event pull_request --base origin/main --head HEAD
)
```

Omit the event, base and head on the workspace and external reader
commands to run their full suites. The workspace job builds everything and
tests the affected units. A part's consumers include its indirect consumers.
The application client and native crate are one part. Only a planned unit
can report zero tests. Rust tests use the standard libtest output. Window
tests use `node:test` and run the emitted JS.

When the results unit is built and selected, the workspace and assurance
commands supply its retained hash test with the JSON and JSONL files
walked at `a47e75ffc9`. The original tree determines names and order.
Each file must have one location in the checked commit, with the original
bytes and mode. The check looks at its original path, its corresponding
reference path and the mapped paths in the moved crates and runner.
It stops on a missing, ambiguous or changed input.

The runners set `T4_S6_HASH_CORPUS_ROOT` for the results package's test
command and check the temporary files before and after it. They discard
any inherited value. Running Cargo directly with no override walks the
current directories and can exercise a different set of files.

The reader job runs on both routes. It also runs the repository regressions
when the checks change. A unit change runs the live workspace audit. Unit
manifest and TypeScript configuration changes also run the workspace
discovery and lock trials. A structure change or an unclassified location
selects all suites. Scheduled runs and pushes to main always run all suites.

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
The checker compares that set with the workspace declarations and checks
the linter's response for each file. This is a source inventory. The
finished application still needs a comparison with its packaged files.
The repository check does not run on a person's exports.

## Hosted checks and local drill

The required `harness` checks the exact head. Both routes require the
route decision, the safety job and the readers. Only the workspace job
is skipped on the document route. A cancelled, failed or missing job
cannot count as a pass. The safety job checks path ownership, reports
each review trigger with its path and reason, checks step warrants and
source hygiene, and runs the repository scans. An empty trigger list alone cannot
qualify a change for the [ordinary code exception](POLICY.md).

Safety and reader jobs fetch full history and file contents during
checkout. Policy, hygiene and assurance run with `GIT_NO_LAZY_FETCH=1`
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
python3 -B -m pytest -q tools/software_workflow/test_hosted_ci_workflows.py::test_safety_and_assurance_environment
```

The change check uses the merge base for pull requests and
merge groups. A push to main uses its complete before-to-after range.
Dispatches and schedules compare to the first parent. Coverage includes
changed lines and branches. Mutation runs locally before a pull request,
on each push to main, on dispatch and on schedule. The hosted `readers` job
also runs mutation for ordinary candidates with applicable sites in every
changed implementation file. A failed run of main
goes to the existing nightly reporter. The main-first check blocks other
pull requests while its issue is open. Follow the standing disarm rule.

The external reader command also runs the selected gate trials. When the
whole regression suite is selected, pytest checks that it collected every
gate target. One successful run covers both. A narrower workspace audit or
document change still runs the separate trial suite when gate inputs change.
Both paths check every trial selector and run the Rust and TypeScript
coverage and mutation controls. The full fallback for unclassified paths
includes those controls too.

To exercise just the complete drill locally, run

```sh
python3 -B -m product.checks.gate_trials
```

On a candidate, gate inputs include the checkers, workflow and tool
configuration (including Cargo, Clippy and ESLint settings), the
structure, the policy trial's scope and needs, and
reader declarations. Full runs exercise the trials inside the regression
suite and run the paired controls separately. The trials compare passing
and adverse changes through real checks, including each review
trigger, a two-commit push and the loss of individual protections.
The separate fixture client enters a signed tip force, saves, reopens
and reads the value back. The parent checks the exit, terminal result,
the exact commit, a fresh invocation ID carried through the save and
reopen, and the deterministic signed value. Replaying an observation
from the same commit also fails. This tests the evidence
contract only. Real window and solver behavior still require their own
runners. Trial artifacts stay in disposable directories.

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
  selection do not depend on that list.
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

D-8 requires the Rust 1.97.1 toolchain and its matching `rustc-dev` component
on Apple silicon. The hosted product job installs the component when it
runs the synthetic trials or examines a live joint unit. To run the trials
alone with that component present, use

```sh
python3 -m product.checks.joint_fixtures -v
```

Only the direct compilation of the checker uses the compiler-private API
opt-in, scoped to the checker crate. The wrapper reads typed calls in the
joint unit and follows concrete generic instantiations in its consumers.
It checks the source part a consumer actually calls in the joint unit,
including functions taken as values. Library callbacks, implicit drops
and trait implementations are attributed to the originating call site.
The check examines conversions to function pointers and trait objects
before they erase the concrete type. It conservatively checks the
implementations exposed for dynamic dispatch, even if only one method
will run. An inert function item without such a conversion adds no call.
A local closure can dispatch a borrowed callback if all uses of the
closure are direct calls with concrete targets. An erased public callback
without that proof fails. A consumer-owned callback needs permission
from the part that invokes it, even when passed through a generic.

For a Rust thread-local key, the check follows the accessor generated
by `thread_local!` as well as the code that initializes or uses the value.
It identifies the standard library's `LocalKey` methods through rustc,
follows the receiver across those methods and resolves the stored function
pointer from the key constant. The recorded caller still needs permission
to reach the accessor's source. Naming a key also uses its accessor
for the ownership check, even if the caller only passes or returns a
reference. This includes joint code and consumers importing joint
keys. A thread-exit destructor is checked even when the standard
library closure keeps the stored type only in its generic arguments.
This includes a consumer's local wrapper around a joint value that
has a destructor.

For a generic function compiled in another crate, the checker can
recover a direct borrow of the key constant from the compiler's
intermediate representation. The receiver must have a single assignment
to that borrow, even when evaluating another argument crosses several
basic blocks. An unplaced receiver in the joint unit fails.

The checker uses the resolved trait implementation when examining
a returned key. It checks associated types on opaque results, such as
an iterator's item type. Within the joint unit a library conversion
or downcast that recovers a key from an erased input is unplaced.
The check can reject a key passed through an alias,
pointer, container, helper or returned value when it cannot identify
the accessor.

Cargo builds in fresh target directories. The check reconciles compiler
reports with the targets and assigned source files. Rust also records
files embedded as data by `include_str!` and `include_bytes!` in its
source map. Resolving imports and expanding formatting macros can
load a supplier's source snippet even when there is no warning.
At the end of macro expansion the wrapper discounts one matching
text read per imported snippet that rustc confirms it loaded.
Later diagnostic reads do not affect that decision. A data read alone
cannot satisfy a source assignment. If the same file is parsed as code,
it still needs an owner and its calls are checked.

An unplaced call, missing compiler report or
unsupported conditional fails the check. The fixtures cover normal and
test builds and the operation-count feature of the retained code.
The joint unit, its root choice and its source assignments first
arrive at DEL-03-01.
