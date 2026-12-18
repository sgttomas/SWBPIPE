# Checking changes to executable product code

Use a clean checkout with history, Python 3.13, Rust 1.97.1, Node 24 and
npm. The window build uses TypeScript 5.9.3 from the product lock. Install
the shared parsers in a virtual environment. From the repository root,
before submitting a committed change run

```sh
python3 -m pip install pyyaml==6.0.3
python3 -m pip install --require-hashes -r product/checks/hygiene-requirements.txt
python3 -B -m product.checks.assurance --event local --base "$(git merge-base origin/main HEAD)" --head HEAD
```

The head must be checked out. The shared Git reader stages the product from the committed tree and
blob IDs. This includes the tests and unchanged dependencies. Git replacement
objects and local repository overrides cannot substitute different files. It does not change product files, refresh snapshots,
or write reports into the checkout.

When Rust tests run, the same export also stages the committed
`fixtures/`, `schemas/`, `validation/references/` and
`validation/evidence/` trees, the desktop bundle's `docs/THIRD_PARTY_NOTICES.md`
and Rust source files elsewhere in the repository. This preserves the
relative paths used by compile-time includes, runtime file reads and
repository-wide source inspections.
A native export rejects symbolic links and submodules anywhere in the
committed tree before filtering paths. Either could hide a directory
of Rust sources from the inspection. Staging test inputs does not add build units,
select more tests or change which lines require coverage. Window-only
assurance still stages just `product/`.

| Event | Effective comparison | Checks |
| --- | --- | --- |
| `pull_request`, `merge_group` | Unique merge base of the supplied base and head to head | Line and branch coverage, plus mutation for eligible ordinary changes |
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
`cfg(any(test, unix))` can also describe shipped code.
For a file loaded with `#[path]`, Rust looks for child modules beside
that file. An ordinary `mod name;` looks under the module's directory.
The check follows both routes when both exist. It reads outer path
attributes and inner path attributes on inline modules. It keeps
separate modules in scope when a normal route cannot be established,
including paths outside the unit, missing or ambiguous module files,
unsupported path syntax, non-regular tree entries, source inclusions,
modules inside functions and module declarations in macro tokens.
The reader checks macro calls in functions as well as at module level.
It inspects local definitions, nested tokens, attributes and derives
without expanding macros or running candidate code. Only a function
can be omitted on the strength of `#[test]` alone. On a macro call
that attribute can leave the expansion in the normal build.

The reader recognizes a limited set of standard macros and derives.
For Serde derives and JSON macros it also checks the direct dependency
and the workspace lockfile for a crates.io source. A conditional local
definition, a potentially shadowing import, an unknown expansion or
an unsupported attribute can keep all separate modules in the unit
in scope. This can include genuine test code. Declarations confined
to test functions and modules gated by `cfg(test)` do not contribute
normal routes.

Git ignore rules, hexadecimal test vectors and test checksum lists do
not supply executable product lines. The latter two are recognized as
`.hex` and `SHA256SUMS` only under the unit's `tests/` directory.
For a Python tool within a product part, require the shared history
check to prove an unchanged move. Copies, additions and edits fail as
unrecognized product source. The source hygiene and policy checks
still apply to moved tools.

For the app's HTML bootstrap the reader accepts only the document type,
UTF-8 declaration, language, structural tags and plain text. Scripts,
event handlers, links and unknown markup stop the run. A macOS icon
must contain PNG entries with matching bounds and checksums. Both
checks read the committed bytes of regular, non-executable files.

Pure type declarations, comments and compile-time
constant definitions do not execute. A static named export such as
`export {add} from "./add.js"` establishes a binding. It has no local
initializer to exercise. The workspace still resolves the module and runs
affected tests. Runtime imports, default expressions and executable
statements in the same file remain in scope. Unrecognised product source, a parse
failure, an unmeasurable changed construct or an unavailable tool fails the
check. The check reports `not-applicable` and zero counts for a diff with
no applicable sites.

The shared parser preserves the source byte offsets, including when it
retries a known grammar ambiguity. The planner maps executable tokens to
function entries, statements and conditional expressions before running
tests. Several sites on one line can need separate observations. Decisions
include implicit alternatives, short-circuit operations, iteration and
exhaustion, match and switch cases, conditional expressions and propagation
through Rust `?`. Each `?` observes its completed `Option` or `Result`
operand and retains the original propagation and error conversion. An inner
early return therefore leaves the outer operator unobserved.

A short circuit must both enter and bypass the right operand. A Boolean
right operand with two possible outcomes must also produce each. The
locked TypeScript checker distinguishes these from a fallback value or
a void call. An enclosing condition has its own truth decision. A catch
must be accompanied by a non-throwing execution of the try body. An
optional chain records a receiver or method only when reached. An absent
earlier link leaves later decisions unobserved. A method call retains its
receiver and evaluates the getter and arguments once in the original
order. For a default parameter, the checker compares executions of
the initializer and the function body to distinguish a supplied value.

The Rust planner parses expression arguments of known macros such as
`format!` and `vec!` as expressions at the same byte positions. It keeps
the original macro invocation when running code. This includes the
fully qualified Tauri context call without arguments and the handler
registration call with a list of Rust paths. Coverage measures the
calls. Probes on conditional statements, including the success path of
`let … else`, carry the statement's configuration guards. An interruption
uses the same guards. The reader follows nested `cfg_attr` conditions
and raw identifiers. Lint expectations stay on their original statements.
A block label belongs to the enclosing statement. Static thread cells in
`::std::thread_local!` require literal constant initializers. Other
initializers stop the run. Unexpanded macros without
a supported argument grammar fail explicitly. The probe build removes
`const` on a changed Rust function so that a runtime invocation can record
hits. A call that requires that function in a compile-time context can
prevent instrumentation. The check then fails with a const-context
diagnostic. The check leaves the evaluated constant alone. Compile-time
constants, type lengths, array repeat counts and tuple field ordinals are
outside the runtime literal population. In `[0.0; 3]` the initializer
`0.0` receives a trial and the count stays fixed.

The check resolves affected units and their consumers through Cargo and
the npm and TypeScript graphs. It runs the unmodified tests first, then
compares the same test counts with source probes in a disposable build.
Cargo uses the locked workspace. Every Cargo command of the checks
compiles with debug assertions, overflow checks and no debug information,
and the full test plan at optimisation level 2 unless the package sets
`test-optimised = false` under `[package.metadata.swbpipe]`, which pins
Cargo's ordinary level 0. These are passed as compiler flags after every
manifest, package and configured profile setting, so none of those can
change them. Other profile settings are not overridden. Compiler flags,
compiler and wrapper selections and profile settings inherited from the
environment, and compiler flags and wrappers from Cargo configuration,
are discarded, and Cargo keeps no incremental caches. The unmodified,
probe, control and mutant runs retain the same full commands. The workspace job
uses the same settings for the default and required-feature commands;
only assurance adds an all-features command. Each Cargo command is built
with `--no-run` before it runs. Node runs the emitted JavaScript through
the workspace's Node test command. The original TypeScript and mutations
are type-checked. The probe build uses TypeScript's emit-only mode so the
probes do not impose new typing or narrowing rules on product code. A probe
records its source identity, head and site. Empty, stale, incomplete and
unexpected observations fail. An uncalled changed file cannot disappear
from the denominator.

## Evidence for independent review

For the [ordinary code exception](POLICY.md) assurance uses the policy
classifier on the full committed change. The candidate head must contain
the supplied target commit. A newer target requires fresh evidence.
After TypeScript analysis each
implementation file must have coverage probes and at least one ordinary
mutation. Without these sites the usual coverage run still applies and
`ordinary_review_gate` stays null. Otherwise the job runs all applicable
mutations and reports the qualifying module and files only on success.
A failed run cannot fall back to coverage alone.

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
  In a Rust range, an upper bound can start with a dereference, a borrow
  or a unary minus. The minus receives the ordinary negation trial.
  In `rows[..*count * width]` only the second star multiplies. The
  equals sign in `..=end` belongs to the inclusive range.
- [TypeScript analysis](assurance_types.mjs) loads the locked compiler from
  the staged workspace. It uses the original types to distinguish string
  concatenation from addition. The former adds a character, the latter
  becomes subtraction. A union comparison can use a different member.
  Null checks and short-circuit conditions retain the narrowing needed by
  the guarded access. Increment and decrement use a larger step in the
  original direction to avoid reversing loop progress. For simple counter
  updates such as `while (i < n) { i += 1; }`, the operator and literal
  trials double and triple the step respectively. A constructor's required
  scalar or array property keeps the assignment with a different value.
  Module initializers can lose an object freeze, gain a member in an
  empty typed set or map, or return a different scalar from a call.
  An optional receiver can be treated as missing. For a record with a
  Boolean tag, a replacement can construct the other member of the union
  with its required fields.
- A TypeScript nullish choice normally tries logical OR, grouped to
  keep a surrounding chain legal. When OR would keep the same present
  values, the trial evaluates the left operand once but supplies
  `undefined` to the choice, forcing its fallback. A generic argument
  preserves the context for literal tags and callback parameters. The
  compiler checks each object type, intersection of object types, literal
  or template literal for whether it admits zero, empty text, false or
  zero BigInt. For example, `{}` can accept all four but `object` does
  not. The trial also forces the fallback for booleans defaulting to
  false and strings defaulting to empty text. A trial still has to
  compile and fail a test.
- A strict TypeScript equality or inequality can narrow a two-member union
  by a required property with distinct string tags. The same rule covers
  `typeof` on a simple identifier whose type is exactly `string | number`.
  It makes no inference about `typeof` on objects or null. When the compiler
  confirms a narrowed use of the same variable, an unchanged type predicate
  around the comparison must first compile and pass the same tests.
  Separate trials invert the operator and substitute the other literal,
  each at its own source position. In these disposable mutants the
  predicate deliberately misclassifies the runtime value while preserving
  the original static narrowing. TypeScript trusts the declared predicate.
  Compilation therefore gives no assurance of type soundness for the
  mutant. Each trial reads the tag once. The original source and coverage
  build use no such predicate.
- A neighbouring function's replacement cannot displace a changed function's
  own trial. Where ordinary sites are absent, the check uses a constant
  of the declared or inferred return type when supported. If a proposed
  replacement already matches the expression, it looks for a different
  value such as `Some(Default::default())` for a primitive option returning
  `None`. For Rust vectors of scalar values or strings the trial appends
  a default element. For results with one of these success types it
  substitutes a successful default value. The check records interruption
  trials separately when a value replacement
  is unavailable. Rust and TypeScript expression interruptions retain
  the original expression for type inference. In TypeScript a fresh
  single-element array supplies a true condition at runtime. A single
  statement under a conditional or loop gets its own block. This lets
  the compiler check the original branch and narrow values after guards
  even though the interruption always throws first. Calls that catch the
  exception and still pass cannot establish detection. A panic or throw establishes execution
  only. It cannot show that a caller checked the returned value.
- When all changed executable sites in a TypeScript file are imports
  and no other mutation applies, exercise each changed named function
  binding. Changing the module path selects all such bindings in the
  declaration. The trial keeps the real import under a fresh local name
  and supplies a hoisted function with the same parameter and return
  types. First run a control forwarding every argument to the original.
  The full tests must still pass with the same counts. For example, a
  test observing function identity can reject the forwarding control.
  A failed control earns no detection.

  The mutation returns a simple replacement value or omits the action
  for a void call. Single literal returns, null, undefined, records
  with only required single-valued fields and types with no supported
  replacement get an interruption only. This
  requires one call signature without type parameters, an explicit
  receiver, a type predicate, constructors, index signatures or extra
  properties. A simple type or namespace sharing the function name
  keeps its type bindings. Constructors, generic classes, enums and
  records with symbol keys cannot be replaced by plain object literals.

  A trial of one function cannot supply evidence for a neighbouring
  default import, constant or other unsupported runtime binding.
  Every selected runtime binding in every changed declaration must
  qualify. Otherwise this fallback supplies no evidence, the ordinary
  review gate remains unavailable and a full mutation run fails.
  The normal compile and test verdicts apply to every trial.
- A mutation must cause a real test failure. Every survivor fails the run,
  including a suspected equivalent. A compiler rejection or timeout after
  selection is a check failure. A failing child test with its reported
  parent failure counts as a detection. Process exits and Rust doctest
  compilation failures cannot earn detection credit. A failing Cargo
  target that reports the desktop's elevated memory pressure refusal at
  command admission, in the queue or in a worker outcome also stops the
  check. This includes the cause of a refused request to grow a worker's
  memory grant. The host may have refused a solve independently of the
  change. The checker stops before crediting a detection or remembering
  the failed target. Ignore build warnings and earlier completed targets.
  In the desktop's equality checks the left operand is the observed
  value. If the right operand specifies elevated pressure, a difference
  in the level or grant is still a test failure. When the test expects
  a refused job, its explanatory message alone is no evidence of host
  pressure. Check each failure separately. A job state or a wait timeout
  alone cannot identify the cause.
- For a Rust mutant the first targets are whole targets in its unit
  and that unit's direct and indirect Cargo consumers, up to 20 seconds
  of unmodified test time per unit. Cargo runs the changed integration
  targets in this group first, then all other quick targets.
  A package normally built at level 2 can also declare default integration
  tests it supports at level 0. For example, the results package sets
  `ordinary-rebuild = ["reading"]` under `[package.metadata.swbpipe]`.
  A test that depends on optimisation for its stack or running time should
  keep the original profile. Unless every changed target in the quick
  group is named, the checker uses only its configured commands.

  For a declared group the checker first builds and runs the exact level 0
  command on unmodified source. It must pass with the same target names,
  passing counts and inherited exclusions for those targets. A passing
  run longer than 20 seconds or half the mutant time limit leaves the
  original order alone. Otherwise each mutation can try that group
  at level 0 before paying for optimisation. A pass continues to the
  original level 2 group. A reported test failure detects that mutation.
  A failed control, failed build, timeout or invalid report at either
  level fails the check. The remaining quick targets follow. After
  these it can try one extra integration target per unit before the
  full plan. Among changed targets outside the quick group that passed
  tests within 20 seconds in the clean default build, it tries the last
  to detect a fault in the same source file during this comparison.
  Each group starts with the mutated unit. A previous
  failure can change the order but never supplies a verdict.
  Those targets run with default features.

  An interruption in a private error path may reach only an inline test.
  If the owning library ran tests but fell outside its quick group, run
  the package's complete default command after its changed quick targets,
  before rebuilding consumers. This moves one required command forward.
  It keeps its configured profile, full result checks and time limits.
  If it passes, continue through the consumers and every remaining
  command. Ordinary mutations keep their order.

  A Rust file can contain code enabled only by a feature. When an
  all-features target detects a mutation, the next mutation of the same
  file can try that target in the same package and profile after the
  default shortcuts. The default tests keep priority because they may
  catch a fault that hangs the feature test. A pass discards the hint
  and continues to the full plan.

  The candidates are the package's library tests and changed integration
  tests that ran in its clean all-features command. The checker takes
  the quickest whole targets with passing tests, up to 20 seconds in
  total per changed package. Before mutating anything it runs each
  separately on unchanged code with all features. The target name,
  passing count and registered exclusions must match. A target taking
  over 20 seconds or half the mutation ceiling in either measurement
  is ineligible. A clean command failure stops the check.

  The remaining full plan starts with the mutated unit's all-features
  command when it has one. It retains
  every selected command, including tests that read another unit's source
  as data. Only a reported test failure can stop the search early.
  Only the whole plan can leave a survivor.
- The Node reporter can supply counts by file from the same successful
  clean run. For a changed TypeScript file such as `src/fee.ts`, the
  checker can first run `dist/src/fee.test.js` and tests like
  `dist/src/fee.limit.test.js` in the same unit. It uses only literal
  paths to files that passed tests in that run. It also checks the
  exact group separately on unchanged code. File membership and counts
  must agree. The group must run within 20 seconds and half the mutant
  ceiling. The mutation still gets the normal TypeScript build.
  A valid test failure can stop the search. A pass continues into
  every original command until a test fails or the whole plan finishes.

Within one invocation the two languages share a 300-minute command budget. Each build,
including a mutant's rebuild, and each test command, including a mutant's,
has a 30-minute ceiling. When mutation runs, a command whose unmodified
run takes more than half the mutant ceiling fails before any mutant, so
a timeout is never a detection. Exhaustion fails the run. No subset can
stand for the whole change. The limits apply to cold builds too. The
hosted assurance job allows 330 minutes per runner.

Local checks run the complete comparison in one invocation. Pull requests
and merge groups use a single hosted job (`whole`). On a push to main,
schedule or dispatch, four isolated runners each enumerate the complete
change, run the unmodified tests and controls, and check all lines and
branches. After language-specific refinement, the first runner takes
the first mutation and every fourth one thereafter. The other three
start at the second, third and fourth mutations. Each mutation still
runs alone. A runner with no assigned sites must still finish its
controls and report its assignment.

The hosted command's `--part` names its assignment. Its JSON includes
`total_sites` across all assignments and the counts and results for its
own part. Only after successful execution does it publish the ordered
result fingerprint, the plan for every part and the coverage fingerprint.
The final verdict requires every part to agree on the comparison, mode,
coverage and plan. It checks the counts of ordinary mutations and
interruptions separately and matches each ordered result to its
assignment. A missing or failed part fails the comparison.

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
