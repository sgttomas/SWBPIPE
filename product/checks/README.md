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
