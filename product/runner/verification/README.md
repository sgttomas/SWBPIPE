# Numerical comparison

Run these commands from a clean project root. Use Python 3.13 and the same
Rust toolchain for both builds. Each command that prepares a comparison
builds in new directories. Install the source parsers and the annular
reference's pinned dependencies in the Python environment used for the checks.

```sh
python3 -m pip install --require-hashes -r product/checks/hygiene-requirements.txt
python3 -m pip install --only-binary=:all: -r product/reference/validation/references/annular_bend_elasticity/requirements.txt
```

## Measuring the certifying machinery before removal

Use a fresh directory outside the repository in `WORK` and a clean checkout.
These commands build the ordinary caller and a second caller with site
switches. Only the second reads `SWBPIPE_OFF`. The driver sets it for
each solve. To reproduce the historical measurement including the test
driver, use its own revision and instructions.

```sh
export WORK
python3 -B - <<'PYTHON'
import os
from pathlib import Path
from product.runner.verification import prepare
w = Path(os.environ["WORK"]).resolve()
prepare.compile_runner(prepare.ROOT, w / "product", jobs=3)
prepare.compile_measure(prepare.ROOT, w / "switched", jobs=3)
PYTHON
python3 -B -m product.runner.verification.measurement "$WORK/product/release" "$WORK/switched/release" "$WORK/requests.jsonl" --workers 3
python3 -B -m product.runner.verification.measurement_references "$WORK/switched/release" "$WORK/on.json" --off ""
python3 -B -m product.runner.verification.measurement_references "$WORK/switched/release" "$WORK/off.json" --off abcdegp
python3 -B -m product.runner.verification.measurement_report "$WORK/on.json" "$WORK/off.json" "$WORK/requests.jsonl"
```

The request scan first checks that each enabled result and admission reply
matches the ordinary build byte for byte, including on historical inputs.
It records differences for each step alone, the guard diagnostic alone and all five with that diagnostic.
The sparse cases in the record are compared to that record with no releases.
Dense results, undeclared cases and combinations have separate observations.
For a split run, supply `--part 0/3`, `--part 1/3` and `--part 2/3` separately
and give the last command all three files. The report rejects a missing
or duplicate request, route or mode. It requires sparse product results
for every recorded request. Repeated row identifiers are
distinguished by basis and occurrence. The paired command checks each
loss inventory against the producer and compares omitted numeric fields
separately from location predicates. It also checks each failed reference
system operand against the corresponding recorded case and subtraction.

Step (a) suppresses the combination certificate. The membrane range module
already runs only in tests. The separate diagnostic `g` suppresses the load
formation finding and its inputs at their origin. An earlier combined trial
changed published values on the three-member variant of RF-CANCEL-UDL-W1e8
with the 2e-6 N tip force (97e26f7dc8aa). This control has no independent
packet. A load finding changes the publication bound and can influence source
selection. Keep that predicate and its inputs through (a) for DEL-03-12.
Move topology's use of the guard's bodies first, before any later deletion.
Use `abcdegp` for the fully disabled comparison. The `p` switch withholds
the straight circular maximum and its station and headline. The P-15
search ranks and prunes stations using intervals even on ordinary point
coefficients. The `abcdeg` diagnostic keeps this search active to isolate
the additional coefficient bounds supplied by X-02. Its peak values,
locations and headlines remain diagnostic only. DEL-03-08 measures these
values at first availability without certification. The report requires
the same switched programs throughout, distinct ordinary programs, and
all trials in each slice. Earlier and diagnostic-only results cannot stand
in for the fully disabled comparison.
Step (b) prevents a source recovery attempt. Step (c) disables formation
checking and certified publication, including arc peaks that have no ordinary
replacement. End and station readings remain due. Step (d) disables confirmation,
and the exact gap comparison before it can change
the iteration. Step (e) provisionally tests three refusals during solution.
The original checks at `a47e75ffc9` in `core/solver/frame_kernel/src/structural.rs`
reject an absorbed positive diagonal (968), unresolved assembly amplification
(1851) and a failed intended free action (1880). This trial assigns no gate
for removal. Admission, singularity, equilibrium, the ordinary refinement
and the condition estimate stay active.

The reference run retains the comparison's unresolved quantities, issues,
misses and individual uses above a tenth. Its exit status concerns coverage.
Always read both inventories and the measured disagreements before considering
a removal. A failed or partial run cannot establish coverage. Keep the
pre-removal observations for the later comparisons outside Git. A value
first available later needs its own measurement and referral then.

## Restored inputs on the exact route

Use the PR base. Run in the candidate checkout with full
Git history and a new report path outside it.

```sh
python3 -B -m product.runner.verification.four_kinds --base "$BASE" --head HEAD --output "$TMPDIR/four-kinds.json"
```

This runs the direct numerical comparison and writes the detailed report.
The normal numerical selection also runs these checks on its own builds.
It retains the selected application and reader checks. Allow both
numerical builds to finish before reading a verdict.

The report’s `history.files` follows the shared condition records, inclined
supports and kernel restraint gate back to their original files. The condition
solver split off after the second move. Inspect `history.condition_split` for
that move, the extraction and the original and current statement lines in
each of `judge`, `lower` and `preview_operating_conditions`. The line count
describes what survived the edits. It is not a threshold. The rewritten
condition resolution has no history requirement.

The input list comes from the reconciled undeclared inventory. Inspect
`requests` for the original callers, both modes, standalone admission,
solve outcomes, measurement counts, retained criteria and states. A
state-only alternative or an imposed value checked for exact equality
can contribute zero numerical measurements. A solve without an expected
value provides no accuracy evidence. The five seismic condition variants
check one warning per case, the total, the first ten load and member pairs
in order and any remaining count. The Rust tests also copy a generated
weight into a case by hand and require the entered-load warning, with and
without a pressure declaration. The package perturbation uses a separate
case with an independent numerical reading.

The 26 undeclared inputs under `typed_controls` are separate. The
value entry refused them before solving. At isolation the product
typed entry already solved 21. Compare their complete replies between
builds in each mode. The other five used replay in the earlier package
check. At restoration, two still refuse, each for the reason the
original typed solver gave, and three large inclined
directions solve. Check all 16 readings on each of the three in each
mode. Match the sparse package comparison to the actual typed product
publications.

The product and comparison build use separate release directories.
`product_source.ProductBuild` checks the build root and the producer
named on each solved or refused reply. It binds the runner, value, typed,
weight, units and documents programs and checks the release libraries
before linking probes. Each probe it invokes must come from that build.
Only a measurement explicitly requests the build with switches enabled.
The application host checks the programs it starts before each request.

The warning on a gap support that stays unresolved states a few figures.
It used to print every equation. `restated.py` derives the short text from
the base's whole report without the solver and requires every other byte
to stay. Remove `restated.py` once the base prints the short text.

A solve warns of the values of an operating condition that no load case
applied. `unused_conditions.py` derives each warning from the request
without the solver and builds the whole reply it expects from the
base's reply: the warnings last among the findings, the source recovery
receipt's hashes taken again, and nothing else changed. Remove the
module once the base gives the warning.

Keep the notices in the ordinary byte comparison. Check both entries
of the 85 original and 16 short-arm overhangs against independent
statics, iteration differences and support states. Each admission
must have both groups and neither can block. The original corrections
and notice additions have ended. They allow no further changes.

### Restored controls

Two archived requests use the same V-2 propped cantilever. Request
`e5fd1709c1ab` declares the operating-minus-sustained differences.
`781982eb3184` uses ordinary subtraction and a range envelope. The latter
belongs to W16 but uses different case names. Its original hand calculation
is in `core/product_physics/tests/op1a_operand_standing.rs` at `a47e75ffc9`,
lines 374–399. Keep the original package assignments.

In each mode, `anchor_rise` checks the tip movement, prop force and anchor
moment in all three cases and both differences formed from the case rows.
Subtracting each signed difference from its operating answer in the frozen
V-2 reference must give the same sustained answer. Check the two imposed
rises exactly. Count overlapping package readings once. The ordinary
request adds no declared difference. The product publishes its two
subtractions, so compare those rows with the same signed differences.
A declared difference stays withheld and gives no credit for product
arithmetic.

The check forms every declared difference in the requested order from
load-case rows, including the two declarations that request held states.
It uses the cases as solved. Only applicable V-1 and V-2 readings are
scored. The test subtraction gives no credit for product subtraction.
At `hanger_sizing/spring_preload_paths.rs`, compare O and S separately.
For request `1fa98aef724745365d395d9958cafe219b17bf1b3f6e8fdac827f6f1675e08a9`
require the named withholding of `comb:o-s-held` on each build.
No result or held derivation may take its place. The three original
targets remain in the input census and appear under `unpublished`.
They earn no measurements. Use the measured revision to inspect the
earlier derivation and standing.

The JSON identifies the 116 original support-law faults by input and
mode and checks the intact requests separately. Repeat the original
table tests and run the opt-in probe on the product route from the
project root with ordinary Rust flags.

```sh
cargo test --locked --manifest-path product/Cargo.toml -p open_pipe_stress_product_physics --lib support_law_gate_tests::table::round_two_
cargo test --locked --manifest-path product/Cargo.toml -p open_pipe_stress_product_physics --features support-law-probe --test support_law_probe
```

The probe uses the captured W16 inputs without adding a pressure
contract. It checks 49 faults on B1 and 65 on B3 in dense mode and
one altered normal on C7 in each mode. Each must produce the named
blocking diagnostic and no result rows. The probe feature stays off
in ordinary builds.

For each intact control, compare `direct_check` under the original
input with `law_check` under the translated request and the same mode.
Each uses that solve's displacements, rotations, signed reactions and
states. The package-level comparison uses sparse mode and cannot
establish a dense result.

Check the complete support state for each case in both solver modes.
`support_states` records each complete set of states, including both KD5
zero-motion requests. Each code must agree with its published label and
each checked case with its package. At a W16 contact boundary either
complete reading may be admissible. Check `weak_contacts` and the exact
prescribed motion in each mode. Preserve the established product choice
between builds except for the two B1 releases in DEL-03-13 CLM-011.

For the moving-contact repair, use the four-kinds command above with
`BASE=cbb3134ff18e10c607ad338e150a5a6a584e3605`. Use the reviewed head
and the same offline Rust toolchain for both builds. Also run both
support-law commands above and the following checks.

```sh
cargo test --offline --locked --manifest-path product/Cargo.toml -p open_pipe_stress_product_physics --test w16_imposed_motion --test support_law_gate --test ordinary_supports
cargo test --offline --locked --manifest-path product/Cargo.toml -p open_pipe_stress_nonlinear_integration --lib -- held_reaction_needs dense_and_sparse_retain end_work_uses moving_contact_preserves a_repeated_released_boundary two_span_rest work_quotient fixing_the_contact_row k1_multiply_reactions_and_reduction_match_the_dense_forms
cargo test --offline --locked --manifest-path product/Cargo.toml -p open_pipe_stress_nonlinear_integration --test s11_site_table
cargo test --offline --locked --manifest-path product/Cargo.toml -p open_pipe_stress_product_physics --test s11f_site_test
python3 -B -m unittest product.runner.verification.test_refusal_trials product.runner.verification.test_four_kinds product.runner.verification.test_preservation product.runner.verification.test_product_source
```

Check both force readers and accumulation counts. On a held end the sign
probe treats both zeros alike. The other rows must retain the ordinary
reactions bit for bit, including zero products omitted by sparse storage.

The verification binds the correction to the solver commit in Git history.
It compares the five original inputs and translated value and typed calls
in both modes. At the crossing, temporary observers repeat the two ordinary
builds' calls and must reproduce the entire value reply before their
iteration vectors and confirmation margins can be used. Check the B1
release against the formed section and the earlier released control.
Check the fourth A-1 solution against both midpoint calculations and keep
all 318 other control replies intact. The separate six-case S6 solve must
also pass in sparse mode. The support-law probe damages each S6 boundary
reaction in both modes. The constructed D1 tie still has to withhold all
results when its states continue alternating.

A-1 controls that now solve also check convergence, the imposed displacement
or rotation and the response of a cantilever loaded at midspan. Agreement
at the boundary gives no evidence of a strictly positive contact margin.

## Checking the removal of D-4

Three commands check the change that closes D-4. Use committed revisions.
`MEASURED` is the revision of the measurement on main, `BASE` still has D-4
and `HEAD` closes it. Check out `BASE` before you build for the first. It repeats
the fourteen held trials there, before anything is removed, and needs the
request files of the measurement.

```sh
export WORK
python3 -B - <<'PYTHON'
import os
from pathlib import Path
from product.runner.verification import prepare
prepare.compile_runner(prepare.ROOT, Path(os.environ["WORK"]).resolve() / "base", jobs=3)
PYTHON
python3 -B -m product.runner.verification.held "$WORK/base" "$WORK/requests.jsonl"
python3 -B -m product.runner.verification.d4_removal --measured "$MEASURED" --base "$BASE" --head "$HEAD"
python3 -B -m product.runner.verification.d4_compare --base "$BASE" --head "$HEAD"
```

`d4_removal` reads Git only. It searches every tracked file for replay code
that moved or was copied, and it fails if a new definition anywhere takes a
name that a removed file used. It does not see a side branch that removed
only named items before the measurement and kept every whole file.
`d4_compare` exports and builds each revision itself and compares every
reply of the value and typed entries byte for byte.

After removal merges, retire `d4_removal.py`, `test_d4_removal.py`, `d4_compare.py` and
the D-4 correction in `product/checks/departures.py`.

## Comparing the ordinary solver

Use two revisions with the restored input families. For the historical
isolation and transfer comparisons use the readers at those revisions.

```sh
python3 -B -m product.runner.verification.route_inventory
python3 -B -m product.runner.verification.one_route --base "$BASE" --head HEAD --output "$TMPDIR/one-route.json"
```

Keep the nominal stress, the mill-only stress and their maxima separate.
A section without a corrosion allowance cannot supply a corrosion-dependent
result.

The N05 trial verifies the actual request, source, plan and receipt
commitments in each mode. Adding a pressure declaration changes the input
and the work charged for it. The comparison requires every other field to
agree, including the publication and physical evidence digests. N06 was a
refusal at the base. Its newly available values are checked separately.

## What the change check proves

For the full-span force and moment correction, compare the original S11 typed
load and the [independent cancellation cases](engineering/README.md)
in both modes. Check all 26 undeclared typed controls, including the
five with inclined supports or imposed motion. Check the original
direct contact, annular and supplemental trials against the product.

Run `cargo test --locked --manifest-path product/Cargo.toml -p open_pipe_stress_product_physics --test uniform_joint`
for the sign and magnitude of the remaining couple in each order.
Run the kernel checks with
`cargo test --locked --manifest-path product/Cargo.toml -p open_pipe_stress_nonlinear_integration --lib straight_pipe`.
The recorded reference data do not change.

For the frozen arc, connector, seismic and report examples compare typed
and captured replies, and check changed residuals against their scales,
operation counts, allowances and targets. In the connector and seismic
examples only the named members and cases have changed values at zero
scale. Check both magnitudes together against just the absolute SI
allowance for their kind. The sliding support example keeps every
physical result. Recheck the four iteration deltas, recover its three
residual maxima from the equilibrium rows and keep the sensitive
warning, support state and confirmation. These checks supplement the
independent references and do not replace them.

```sh
python3 -B -m product.checks.change --external --group numerical \
  --event pull_request --base origin/main --head HEAD
```

The selector uses the same comparison and dependency graph as the other
external readers. The numerical comparison runs on both hosted routes and must
succeed. A change outside its inputs can select no numerical reader. A
missing declaration, a failed build or a partial comparison is an error.

The comparison resolves the merge base for a pull
request or merge group, the preceding push revision on main and the first
parent for a scheduled or dispatched run. It uses separate exports,
release targets and reader processes. Both builds run against the same
independent reference obligations. Before building, check the four
benchmark bindings against the carried manifests, resolve the normal
dependency edges and reject build scripts and extra targets. Check each
compiled library's input list against its binding and the original
reference source after compilation. Mechanics also embeds the two
README files for the benchmark and the hand calculation, and
`tp_phys_014_canonical_analytical_payload.json`. Check all three
paths and contents. Local transfer builds also check the original
bytes in the fresh historical checkout.
The candidate also runs every bound case through the public runner
and the recorded comparison. The mechanics benchmark's user-loads
helper is tested by package outside Cargo workspace membership.

Hosted checks split the work between three Apple silicon runners. The
comparison job builds both clean revisions, performs the comparisons
including transfer checks, and runs the isolated reader when selected.
Each application job builds a fresh public runner and application for
one of those revisions. It compares every worker reply with the local
direct call and repeats the recorded and independent checks. This keeps
the two desktop builds and their live worker processes off the machine
running the clean comparison. A local invocation runs all selected
observations together.

The hosted verdict requires four matching outputs in two pairs. Each
pair binds the side, base and head revisions and a SHA-256 digest of
that side's complete independent report and recorded counts. The clean
comparison provides both expected digests. A revision before application
transfer must be identified as such by both jobs for that side. When both
sides have an application, their side-specific digests must be distinct.
Only a pull request or merge group may report an unselected comparison.
All three jobs must say so for the same revisions. Full runs require it.
Missing outputs, mismatches and any failed job block both hosted verdicts.
Only those short outputs travel between jobs.

The maintained robustness generator reads the same frozen inputs for
every observer. Run it once per job in a fresh directory while building
the runners. Check its complete output before starting the observations.
Each observer takes a private copy and checks every generated file and
both hashes for each of the twelve large models again. It then runs
its own kernel probes, cases, controls and comparisons. No result or
compiled product is shared. A separate invocation starts afresh.

On the desktop path run the direct entry alongside its matching worker
request. The recorded cases still use two ordinary hosts and the typed
entry keeps its own host. Always join the direct result for that same
request and mode, including when the worker fails. Compare the original
bytes or complete response envelope before returning a worker answer.
If a host fails, keep the first observation error and attach any cleanup
failures with the build, host slot and revision. Each host's stderr is
forwarded in full at shutdown. The last 512 bytes also accompany a host
failure. A simultaneous direct error contributes up to 256 bytes of
detail to leave room for the native error in the job's log tail.
After a broken pipe, timeout or premature end of output, no further
request advances that host's revision. Cleanup waits for its exit status.

For each observer's recorded replay, check every request and case before
starting the first solve. Keep the ordered request IDs and a digest of
each complete case in order. On the second read check each group
against that index before submitting it. At most one group per worker is
in flight. A split group, changed case, changed order or missing input
fails the comparison. Both reads use the same observer's fresh export.
Each request is still solved once per entry. The historical comparisons
retain their lookup by request ID because they follow the wire order.

When the result reader, its kind declarations, its library entry, its
crate manifest, the project store sources or manifest, session recording,
the native publication comparison, archived page or array
replay, the observer, the numerical replay or comparison driver or the
reference suite's dispatch or probe scheduling code changes,
a third export repeats both comparisons. The path selection lives in
`product/checks/result_selection.py`. It queries the Git diff and sends
only the decision to the numerical comparison. At most two release builds run
at once. The base and head runners use separate exports and targets.
While the generator runs, each runner build uses half the remaining
processor count after allowing one for generation, rounded down with
a minimum of one Cargo job. An explicit `CARGO_BUILD_JOBS` still takes
precedence. This scheduling applies only to the initial pair of runners.
Once both runners and the generated inputs are verified, each required
application builds in its own target. A completed build must succeed
before its slot can pass to the isolated reader. A failed build stops
the schedule. Work already running is joined before cleanup.

Each observation starts in a fresh interpreter when its own binaries
are ready. The comparison binds the binaries by revision, regardless
of completion order. Each worker executable must be inside its own
release directory. The base and head cannot share an application
or a comparison binary.

In the isolated result reader and the application comparisons, the
complete component, load, hanger and fitting populations can have two
value commands in flight. Each command still starts a new process.
The application uses its two ordinary hosts and a separate pool for
their direct calls. Responses are checked and recorded in input order.
If a comparison stops early, it waits for any outstanding command
before leaving that population. A caller requesting one sample runs
only that sample. Historical two-build comparisons remain sequential.

The parent waits for every required report and compares the
reader's report against the clean head. Only this
disposable build observes the final typed publication of each solve. It
keeps the original rows as a test oracle, builds the binary holding and
reads every page and every array for a case or combination. It compares
identities, source links, metadata, positions and numeric bits against the
producer. The numerical comparisons receive the values read back from the
arrays, or the pages for rows without a case. Each recorded request must
reach the observer exactly once. The independent run must observe at least
as many solves as distinct requests. Some inputs run in both modes.
The independent reference readings and raw responses
must agree with the uninstrumented head. Repeated reads in these comparisons
do not measure production storage or memory use.

The solver's public input checks validate each request. For admitted
requests, the comparison submits the original bytes to its reference
worker. While that solve runs, the application test saves the translated
solver records to a temporary model file and opens it in a fresh session
at the request's revision. The project store shares the UTF-8 reader,
atomic writer, directory sync and file hash between the two formats.
Each format applies its own opening checks to the bytes before writing.
The `compare-translations` development dependency reads solver inputs with
MOD-02's solver-facing types. The window reads and writes editable models
using MOD-02's record validator.

The comparison requires an empty result history, identical canonical
bytes and hashes, and a new child solve from the reopened input. JSON
number spelling can change during canonicalisation. Omitted fields,
signed zero and the original material data must survive the round trip.
The comparison client calls the installed `solve` command with just the
mode and expected revision. It checks progress, outcome, worker identity,
status, revision and result ownership before discarding the preview.
Only the test binary can open this read-only form. The ordinary window
still opens editable records and gets its input from their projection.
The comparison gives no evidence that a person can edit a translated
solver input in the window.

Each test worker reply identifies the route taken separately from the
result bytes. The observer counts both ordinary hosts immediately after
the recorded replay. All 1,839 recorded requests covering 2,155 cases
must use a native session. A base with the model store alone must reopen
each input. A base before native observation may lack route tags and
receives no session credit.

The head and any base with the project observer must also record each
native solve against the same translated state, save one project, close
it and reopen it. The comparison checks the history and every IF-04 page
against the original solve, state, revision and row order. Only the rows
from those pages supply CON-01 values and nonlinear support states.
The separate publication supplies the producer, exact case list, recovery
method and stress station evidence. These check the route, case membership
and locations. They supply no compared value or support state. A withheld
combination remains in the history alongside the solved cases. CON-01
still compares load cases alone.

Supplemental calls keep their own entries and counts. This project
comparison does not establish VER-016 coverage for the independent
expected values, including quantities and locations outside the stored rows.

The independent S6 check takes its values from a project file too. In the
changed version, the application solves each of its 64 requests, records it,
saves the project, reopens it and reads the values back. The comparison
requires one matching receipt for each request. The other independent
checks still read the open session's results.

Some supplemental trials deliberately omit required fields. When the
public input check returns an error, send the original bytes through
the worker and require that exact error from both workers. That route
cannot publish results. An admitted input that fails to open in the
session fails the comparison.

When the application uses binary result transport, the test host starts
the comparison worker and the application worker before waiting for
either answer on each regular request. The test-only comparison worker
retains the earlier full publication. The production executable receives
the same request and mode. Its result pages and arrays must reproduce
every original result byte in order, and its model identifier, status,
diagnostics and any refusal must agree. Only the test host inserts the
verified rows into the original envelope to run the existing comparisons.
The earlier typed entry remains separate for requests the public entry
refuses.

For the first transfer the base has empty solver units. Only then can
the first complete product build at `4fb5dfe376` serve as the other build.
That commit must be in the change. The local comparison below ties that
build and the candidate separately to the stopped line. The hosted job
cannot establish that link.

When the model records leave case solving and D-1 closes, compare the
two actual product revisions just as strictly. Run every representable
request through both value entries, including refusals. Compare the
check and solve bytes, the nonfinite typed controls on their original
bits and the actual held-solve traces in both modes. Compare the
pressure-free requests in dense mode as well. For the bound cases the
runner's results must match the value entry before comparison with the
recorded answers. To repeat the complete check on a later revision, use
the commit just before extraction as the base.

```sh
python3 -B -m product.runner.verification.numerical --extraction \
  --base 42e0bd9970aa6f8a10626aef10148bbedf56371f --head HEAD
```

See [the model guide](../../crates/model-records/MODEL.md) for the
editable entry and projections. The original profile notes and Python
adapter remain byte-identical to their sources.

At the introduction of the engineering encoding, the same checks run
on both fresh builds. The earlier scientific reader and its receipts
remain comparison evidence. The engineering reader compares canonical
bytes and hashes on the shared domain and preserves the sign of zero on
the six requests the earlier reader refused. At the comparison entry an
integral combination factor re-enters as a binary64 value. Only the
transient JSON transport can differ in spelling. Re-encoding it must
yield identical stored bytes. Every admission and solve response must
match the original, including the exact refusal on a large factor.

The same job checks the original D-1 inventory and the recorded exact
renames. A Rust source search reads the committed blobs, comparing
named fields with their types, positional tuple fields in order and enum
variants. It ignores type names, named-field order and visibility. It
checks the model inputs against case solving, the other product crates,
the application core and the runner. The search cannot establish semantic equivalence after arbitrary
rewrites or macro expansion. Independent review covers those cases.
The workspace also checks the compiler inputs for all three detached
D-9 tests. To run just the source and history check on the extraction
commit, use `python3 -B -m product.runner.verification.record_move`.

Historical model identifiers and published schema references keep their
original spelling. The original model schema is a
[comparison fixture](../../crates/model-records/tests/fixtures/preview-model.schema.json).
The unchanged unit and load-reference schemas and the current field
catalogue live in [model records](../../crates/model-records/schemas). The Python
reader of unit dimensions moved to [schema_vocabulary.py](schema_vocabulary.py).

The input census hashes reference, request, entry, case and combination
identities and expected quantity descriptions from the carried packages.
It contains no computed answers. A common omission must fail even when
both builds use the same reader. For each group, compare which criteria
were exercised and the complete support state. A remaining numerical miss
must have the same identity and identical published units and original
values, including the sign of binary64 zero. Check each contributing
publication before SI conversion and the resulting SI quantity. A
conversion can round two adjacent published values to the same number.
A smaller error alone earns no exception. At the initial
transfer and the record move the complete miss sets must agree. The ordinary comparator still
reports each unmet value. The change check counts the recorded
comparison, preservation of the independent observations and the
headless cantilever trial separately.

For both moves compare the passing observations too. Each
reader keeps the source identity, original unit and signed number before
conversion, taking a magnitude or combining contributions. A one-bit
change still fails when the two original values convert to the same SI
number. Missing evidence fails even when both builds omit it. The two
processes also compare digests of the complete solved responses and the
direct benchmark observations, including the repeatability-only portal.
This gives the portal no independent accuracy credit.

For later work the reference system's EQ-3 and EQ-4 check algebra
on the solved operands of each build. Hold the cases to their records
and check all intermediate signed differences first. Only that calculation
can acquire a new numerical target from changed operands. The rule, row
identities, ordered cases and factors stay fixed. Every fixed reference
keeps its expected value and every remaining miss still requires exact
preservation.

Direct inputs that cannot form a result have no measured error. Keep them
separate. Require the same input, expected quantities, attempted entries
and refusal details on both sides. DEL-03-13 rechecked the 201 original
robustness inputs and 12 additional generated inputs. DEL-03-02 examines
all 15 unresolved inputs and the near-semicircle input before removal.
Each record names the correction separately.
DEL-03-02 corrects the eleven RF-RANGE inputs before the number gate
goes. DEL-03-15 rechecks their 863 quantities and completes the four
large systems and the bend, another 606 quantities. DEL-03-09 checks
the short spans and the bend at the public entry. Measure each newly
available quantity and review the changed input census. An error on a
new quantity cannot be inherited.

## Local transfer evidence

Run `python3 -B -m product.runner.verification.history --patches` in a
full clone at the exact candidate head. It enumerates the original files
from Git, names every file left at the old location, follows each exact
rename and prints the later source edits for independent examination.
The units entry `core/units/_run_records/TASK_RUN_2026-06-12_0136.md`
is a historical run record. It stays unchanged at its earlier path
because it is neither solver code nor an input the build consumes.
Review every hunk and every exclusion against the original and the
scope. The history check rejects an intervening stand-in even if it was
removed before the actual move. It also compares each original diagnostic
function and test in the two destination modules and prints the eight
relocated symbols with their old and new line numbers. Run the four
relocated tests and the independent mechanics fixture against those
modules.

```sh
cargo test --locked --manifest-path product/Cargo.toml -p open_pipe_stress_primitive_loads --lib load_diagnostics::tests
cargo test --locked --manifest-path product/Cargo.toml -p open_pipe_stress_mechanics_benchmarks --lib tp_phys_002_integrated_fixture_solves_recovers_and_maps_diagnostics
```

Choose two new directories outside the repository. The first comparison
uses the first product build. The second uses the checked-out commit.

```sh
python3 -B -m product.runner.verification.prepare "$FIRST" --first-product
python3 -B -m product.runner.verification.prepare "$CANDIDATE"
for root in "$FIRST" "$CANDIDATE"; do
  python3 -B -m product.runner.verification.expected \
    --earlier "$root/earlier" --moved "$root/moved" \
    --earlier-bin "$root/earlier-build/release" --moved-bin "$root/moved-build/release"
done
```

Keep and inspect each exit status and report independently. The
[expectation reader](expected/README.md) reports the raw comparison,
including every miss and every unavailable quantity. Its
`measured_misses_identical` field describes the observed values only.
Neither it nor the hosted result establishes engineering accuracy.

Run the following comparisons at the candidate, one at a time. Keep
the original clone clean and both build directories intact.

```sh
for check in replay admission; do
  python3 -B -m "product.runner.verification.$check" \
    --earlier "$CANDIDATE/earlier" --moved "$CANDIDATE/moved" \
    --earlier-bin "$CANDIDATE/earlier-build/release" --moved-bin "$CANDIDATE/moved-build/release"
done
for check in hints pressure; do
  python3 -B -m "product.runner.verification.$check" \
    --earlier "$CANDIDATE/earlier" --moved "$CANDIDATE/moved"
done
```

Use `--transfer` on the admission command for the separate unchanged-move
check, and keep the default coverage report. An unchanged gap earns no
credit toward complete admission.

The local replay checks publication for every finite request in each
solver mode. It records the mode and the source and document identities
for every case that the earlier numerical-use gate alone held back.
The summary gives the original sparse totals and separate counts prefixed
with `dense_`. A refusal specific to the source must remain a refusal.

The same replay enumerates the unit catalogue of each compiled build.
For all 78 units at `a47e75ffc9` it checks the identity, dimension,
SI target and every conversion bit for eight inputs in each direction,
including both signs of zero.

Replay checks result bytes, the case inventory, the held solve and
publication. It also sends all 195 calls refused before typed capture
through admission and solve in their original modes. The transfer job
checks the same calls. Both builds must give the original refusal on
each call. A separate typed test cannot replace it. Later changes use
the checks assigned to the parser and the affected calculations.

For the two recorded source-recovery requests, replay and the initial
transfer job compare both entries in both modes. The typed trial
shows what the ordinary calculation gives before the rewrite. Its
misses are listed separately from the public comparison. It does not
disable all the remaining certifying contributions. DEL-03-02 must
repeat the measurement with them disabled before removing anything.

[Admission](admission/README.md) observes where the solve
stops. A named refusal, an unexercised guard and a stop with no code
remain distinct. Hints and pressure test ordering, work limits, fallback
and the direction of calls across the kernel boundary.

## Headless straight-pipe trial

Run `python3 -B -m product.runner.verification.straight` for this trial
alone. The numerical job also runs it on its candidate build. Each trial
starts with invented properties, enters two nodes, one straight member
and an anchor, then a case with an explicit empty pressure-region list
and a force at its tip. The input passes through the model validator,
canonical storage, reopening, the in-process solve and the command-line
runner. No window, operations, project file or assistant is exercised.

The member runs 2 m along +X. Its outside diameter is 0.2 m, wall
thickness 0.01 m, corrosion allowance zero and elastic modulus 200 GPa.
The transverse tip loads are +1000 N in Y and −400 N in Z. For each
transverse component F, the displacement in metres is F L³/(3 E I),
where I = π (D⁴ − (D − 2t)⁴)/64. The anchor acts on the pipe with
−F and the negative of the moment of the applied force about the anchor.
The trial also reverses the Y load. Each run checks global signed
components in both modes against those hand values through the common
comparison, using SI, US customary and mixed inputs. A reversed sign or
an answer from before the change must fail.

The separate hanger controls require an entered choice for each hanger
and case. A missing setting or an offer alone cannot produce an answer.
An explicit choice to act as designed uses the existing hanger law.
The straight input refuses locked and omitted hangers by name until
DEL-03-03 can apply their behaviour. These controls earn no additional
cantilever measurements.
