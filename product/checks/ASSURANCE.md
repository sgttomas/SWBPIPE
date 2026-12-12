# Checking changes to executable product code

Use a clean checkout with history, Python 3.13, Rust 1.97.1, Node 24 and
npm. The window build uses TypeScript 5.9.3 from the product lock. Install
the shared parsers in a virtual environment. From the repository root,
before submitting a committed change run

```sh
python3 -m pip install --require-hashes -r product/checks/hygiene-requirements.txt
python3 -B -m product.checks.assurance --event local --base "$(git merge-base origin/main HEAD)" --head HEAD
```

The head must be checked out. The command works on committed bytes in a
temporary directory. It does not change product files, refresh snapshots,
or write reports into the checkout.

| Event | Effective comparison | Checks |
| --- | --- | --- |
| `pull_request`, `merge_group` | Unique merge base of the supplied base and head to head | Line and branch coverage |
| `local`, `push` | Exact supplied commits, including the whole push from its previous tip | Coverage and mutation |
| `schedule`, `workflow_dispatch` | Supplied base or first parent to head | Coverage and mutation |

## What is measured

The shared change reader supplies one-based line numbers in the new source.
The comparison for a destination uses the entire file unless the shared
history check establishes an exact, unique relocation from the historical
source before any edits. The JSON `lineage` field gives the baseline,
paths and changed line counts for those relocations. Copies and ordinary
moves receive the full check. A missing history needed to prove a comparison
stops the command.

Product locations and active departures come from the committed product
structure. Generated program code in a part counts. The reference data,
checks, documentation and reference runner are outside the product.
Cargo integration tests under a unit's `tests/`, inline Rust test items
and modules marked with `#[test]` or `#[cfg(test)]`, and the window's Node
test paths are tests. Pure type declarations, comments and compile-time
constant definitions do not execute. Unrecognised product source, a parse
failure, an unmeasurable changed construct or an unavailable tool fails the
check. The check reports `not-applicable` and zero counts for a diff with
no applicable sites.

The parser inventories changed executable lines, function entries, statement
and expression sites and outcomes before running tests. A single line can
require several observations. The check requires both outcomes of a changed
condition, including implicit alternatives, short-circuit decisions and
loop tests. It measures match and switch arms, conditional expressions and
propagation through Rust `?`. The limited syntax support rejects, among
others, unexpanded item macros, chained Rust pattern conditions, switch
fallthrough and default-argument decisions. Add support and a regression
before relying on a newly encountered construct.

The check resolves affected units and their consumers through Cargo and
the npm and TypeScript graphs. It runs the unmodified tests first, then
compares the same test counts with source probes in a disposable build.
Cargo uses the locked workspace. Node runs the emitted JavaScript through
the workspace's Node test command. The original TypeScript and mutations
are type-checked. The probe build uses TypeScript's emit-only mode so the
probes do not impose new typing or narrowing rules on product code. A probe
records its source identity, head and site. Empty, stale, incomplete and
unexpected observations fail. An uncalled changed file cannot disappear
from the denominator.

## Mutation results

Each eligible changed occurrence is tested on its own against the original
source. The command alters arithmetic and bitwise operators, swaps strict
and inclusive comparisons, inverts equality and Boolean choices, removes
negation, changes compound assignments and updates, and omits standalone
assignments. It replaces numeric literals with zero or one, preserving
numeric kinds and suffixes, flips Boolean literals and changes simple string
values. The exact substitution table is in
[assurance_source.py](assurance_source.py).

If a file offers no such occurrence, the check prefers a constant return
where the declared type supports it. It reports remaining interruption
trials separately. A panic or throw can establish execution, but cannot
establish that a test checked a returned value. A surviving trial fails.
A build error, timeout, absent test outcome, or interruption of the command
cannot count as detection. The native command budget is 20 minutes, with
at most 180 seconds per build or control and 90 seconds per mutant test
command. Exhaustion fails the run. No subset of mutation sites can stand
for the whole change.

The JSON result includes effective revisions, mode, coverage sites, counts
and per-mutation location, change and verdict. Locations use a one-based
line and UTF-8 byte column. Nonzero exit means a check failed or could not
finish. Read the named missing site or survivor on standard error. Add a
test that distinguishes the behaviour, or investigate the reported tool or
measurement failure.

## Exercising the checker

```sh
python3 -B -m pytest -q product/checks/test_assurance.py
python3 -B -m product.checks.test_assurance_trials
```

The second command exports only the workspace skeleton at
`17a512f77c61319cc9ba611a4dcde509c9678da4` and reads its location record
through the product structure reader. Keep that commit available. It runs
real Cargo and Node controls in temporary Git history, including an omitted
equality assertion and an exercised but unchecked result. For both languages
it separately requires rejection of a failed clean test, a zero-test run,
an invalid string-subtraction mutant and a missing or empty mutation
report. Each must fail for the expected reason. The six counts
are the independently detected line, branch and mutation failures in the
two languages. Nothing planted for these trials ships in a product unit.
