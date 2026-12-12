# Running checks on a change

Use Python 3.13, Node 24 and Rust 1.97.1 from the repository root. On a
committed branch the two commands used by the product and reader jobs are

```sh
python3 tools/ci/crate_check.py --run --event pull_request --base origin/main --head HEAD
python3 -m product.checks.change --external --event pull_request --base origin/main --head HEAD
```

Omit the event, base and head for the full run. The comparison uses the
entire diff from the merge base. The workspace job builds everything and
tests the affected units. A part's consumers include its indirect consumers.
The application client and native crate are one part. Only a planned unit
can report zero tests. Rust tests use the standard libtest output. Window
tests use `node:test` and run the emitted JS.

The reader job runs on both routes. It also runs the repository regressions
when the checks change. A unit change runs the live workspace audit. Unit
manifest and TypeScript configuration changes also run the workspace
discovery and lock trials. A structure change or an unclassified location
selects all suites. Scheduled runs
and pushes to main always run all suites.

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
Cargo builds in fresh target directories. The check reconciles compiler
reports with the targets and assigned source files. An unplaced call,
missing compiler report or unsupported conditional fails the check. The
fixtures cover normal and test builds and the operation-count feature of
the retained code. The joint unit, its root choice and its source
assignments first arrive at DEL-03-01.
