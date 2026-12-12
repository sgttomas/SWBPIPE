# Checking changes to executable product code

Use a clean checkout with history, Python 3.13, Rust 1.97.1, Node 24 and
npm. The window build uses TypeScript 5.9.3 from the product lock. Install
the shared parsers in a virtual environment. From the repository root,
before submitting a committed change run

```sh
python3 -m pip install --require-hashes -r product/checks/hygiene-requirements.txt
python3 -B -m product.checks.assurance --event local --base "$(git merge-base origin/main HEAD)" --head HEAD
```

The head must be checked out. The shared Git reader stages the product from the committed tree and
blob IDs. This includes the tests and unchanged dependencies. Git replacement
objects and local repository overrides cannot substitute different files. It does not change product files, refresh snapshots,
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
and modules requiring a test build, and the window's Node test paths are
tests. Rust module declarations determine whether a separate file requires
a test build. A shared file reachable in a normal build stays in scope.
For example, `cfg(all(test, not(miri)))` requires a test build, while
`cfg(any(test, unix))` can also describe shipped code. Pure type declarations, comments and compile-time
constant definitions do not execute. Unrecognised product source, a parse
failure, an unmeasurable changed construct or an unavailable tool fails the
check. The check reports `not-applicable` and zero counts for a diff with
no applicable sites.

The shared parser preserves the source byte offsets, including when it
retries a known grammar ambiguity. The planner maps executable tokens to
function entries, statements and conditional expressions before running
tests. Several sites on one line can need separate observations. Decisions
include implicit alternatives, short-circuit operations, iteration and
exhaustion, match and switch cases, conditional expressions and propagation
through Rust `?`. For Boolean short circuits, require the outcomes of the
right operand when it runs, as well as the left decision. A TypeScript
catch must be accompanied by a non-throwing execution of the try body. An optional chain must reach a link for that link's
outcome to count. For a default parameter, the checker compares executions of
the initializer and the function body to distinguish a supplied value.

The Rust planner parses expression arguments of known macros such as
`format!` and `vec!` as expressions at the same byte positions. It keeps
the original macro invocation when running code. Unexpanded macros without
a supported argument grammar fail explicitly. The probe build removes
`const` on a changed Rust function so that a runtime invocation can record
hits. A call that requires that function in a compile-time context can
prevent instrumentation. The check then fails. Compile-time constants, type
lengths and tuple field ordinals are outside the runtime literal population.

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

The check determines eligible replacements before running any mutation.
It tests each occurrence individually, starting from the original bytes.

- [Source analysis](assurance_source.py) locates arithmetic and bitwise
  operations, strict and inclusive comparisons, equality, Boolean choices,
  negation, compound updates and standalone assignments. Numeric substitutions
  preserve suffixes and use zero or one, with a distinct nonzero value for
  literal divisors. Multiplication by zero uses addition to avoid introducing
  a constant zero divisor. Boolean and simple string values receive alternate
  values. Pattern literals, type operands and field indices are excluded.
- [TypeScript analysis](assurance_types.mjs) loads the locked compiler from
  the staged workspace. It uses the original types to distinguish string
  concatenation from addition. The former adds a character, the latter
  becomes subtraction. A union comparison can use a different member.
  Null checks and short-circuit conditions retain the narrowing needed by
  the guarded access. Increment and decrement use a larger step in the
  original direction to avoid reversing loop progress. A constructor's
  required scalar property assignment keeps the assignment and replaces
  the value. A module's frozen object can be tested by removing the freeze
  instead of throwing during module load.
- A neighbouring function's replacement cannot displace a changed function's
  own trial. Where ordinary sites are absent, the check uses a constant
  of the declared or inferred return type when supported. It records
  interruption trials separately. A panic or throw establishes execution
  only. It cannot show that a caller checked the returned value.
- A mutation must cause a real test failure. Every survivor fails the run,
  including a suspected equivalent. A compiler rejection or timeout after
  selection is a check failure. A failing child test with its reported
  parent failure counts as a detection. Process exits and Rust doctest
  compilation failures cannot earn detection credit.

The two languages share a 20-minute command budget, with ceilings of 180
seconds per build or control and 90 seconds per mutant test command.
Exhaustion fails the run. No subset can stand for the whole change. The
limits apply to cold builds too.

The JSON result includes effective revisions, mode, coverage sites, counts
and per-mutation location, change and verdict. Locations use a one-based
line and UTF-8 byte column. Nonzero exit means a check failed or could not
finish. Read the named missing site or survivor on standard error. Add a
test that distinguishes the behaviour, or investigate the reported tool or
measurement failure.

## Exercising the checker

```sh
python3 -B -m pytest -q product/checks/test_assurance*.py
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
