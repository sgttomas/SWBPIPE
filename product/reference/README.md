# Solver reference data

Run from the repository root with Python 3.13.

- `python3 product/reference/check.py` checks the frozen inputs, cases,
  translator, both numerical comparisons and their negative controls. It
  needs neither the historical source tree nor the product build.
- `python3 -m product.reference.capture.counts` checks the current inventory
  and the differences from the historical census together. Compare the
  package and global populations with section 11 and the classification,
  including the five T4-I6 requests beside the 47 historical rows.
  Add `--details` to identify the requests in each differing population.
  `baseline/differences.json` preserves the historical and observed counts
  in that order. Each pair counts requests and load cases. A passing
  check does not change the historical evidence or decide a discrepancy.
- `python3 -m product.reference.capture` does the full historical check,
  including both entries, translation, rejection controls, exact case
  comparison and CON-01. It requires the pinned Git objects, Rust 1.97.1
  with Cargo, and Python with the historical development dependencies.
  Allow time for two release builds and the original test suites. Use
  `--candidate /path/outside/the/repository` to retain a fresh reproduction.
  No command updates the frozen baseline.

The two routine commands are declared in `swbpipe-checks.json`. The census
check needs the governing documents. The expensive historical reproduction
is separate from ordinary checks.

## Origins and coverage

`provenance/evidence.py` and `provenance/outside.py` give the seven public
data fields and the specific evidence for each source at the pinned commit.
Use `provenance.origins(call, four_span)` with a row of `calls.jsonl.gz` and
the `four_span` table of `origins.json`. Each raw input links by its
`input` hash. Every typed request and case links through `request` to all
its callers. Each source row in the J7 census and the constant-effort
combination links by its named package and source file hash. `origins.json`
pins the cited files. The full check reconstructs the six four-span inputs
directly from two fixture triples. Their simulated library records keep
the test's own review and licence fields, which grant no rights.

Mixed suites can use the same complete input for a carried reference and
for an unrelated reader test. Preserve the caller-level disposition on
each use. Only an input with no carried use is incidental. These captures
have no package models on disk. Their translations are checked in memory.
An unrecognized source stops capture.

## Reading the evidence

The reference inputs are invented models from the maintained tests at
`a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1`. The captured results address
consistency under CON-01. Independent expectations have their own source
and comparison under CON-02. Use `comparison.compare_recorded` for a later
solve, `comparison.compare_expected` for an independent reference and
`comparison.compare_change` to judge a change while retaining each verdict.
Only the owner changes `comparison/owner_misses.json`.

The [reference system specification](fixtures/reference_system/SPECIFICATION.md#8-load-cases-combinations-and-analyses)
and [run sheet](fixtures/reference_system/RUN_SHEET.md#step-combinations)
describe the earlier solver. Keep their original inputs and instructions
for reproduction. Since DEL-03-13, the exact route can take temperature,
added weight and wind exposure from conditions. It also solves the cases
of a declared operating-minus-sustained difference. The [comparison](../runner/verification/README.md#restored-inputs-on-the-exact-route)
subtracts the case readings. DEL-04-01 owns formation in the product.

`archive.inventory()` yields one row per complete typed input. Its key is
SHA-256 of sorted compact UTF-8 JSON. Each row has the package names,
source classification (`origin`), value-entry outcome and either a solved
group or a reason for no record, or both for G4 and undeclared solves.
`archive.recorded_cases()` yields consecutive load cases per bound request.
Each case preserves the original route, publication statement and reciprocal
condition estimate. See `records/kinds.py` for classification. A value's id
is a JSON tuple with quantity, original unit, entity, location, component,
axes, section where applicable and row id. Values use SI with the original
number also retained when conversion was necessary.

The gzip streams under `baseline/` contain one JSON object per line.
`archive.attempts()` joins the deduplicated inputs, calls and requests.
A raw refusal has a source, entry, mode, full input, error and no typed
request. `refusal-links.json` links such inputs to distinct calls in
the same tests and modes that supplied typed requests. The link is checked
by historical deserialization and complete identity. The S11 RF-CANCEL
controls have separate identities from the declared J7 requests. J7 inputs and
outcomes, the 29 refused inputs' independent source rows and the large
constant-effort combination are preserved in `sources.jsonl.gz`.

Seven negative controls supply nonfinite numbers directly in Rust.
Their request records use `$binary64` only at the original typed fields.
The capture adapter restores the bits before historical deserialization.
Each has a typed replay for every original mode, no JSON solve input and
no published result. Original calls and replays each supply their complete diagnostics and row
counts. They must agree and publish no results. Every representable input, refusals
included, goes through the translator.

`entries.json` names differences between sparse value and typed entries.
Pairs give the value entry first. The lists under `rows` identify rows
unique to each entry. `values` identifies common rows whose values differ.
The two J7 skew cases have extra typed rows and changed values, with
no lost engineering quantities or changed support states. Four additional
declaring candidates solve only through the typed entry. Their original
value-entry refusals remain unrecorded.

## Population

`capture/suites.py` and `capture/python_suites.py` name the suites.
`capture/groups.py` identifies carried inputs among mixed test binaries,
using the actual source of each model. Committed fixtures are read through
the earlier request type after the tests' format conversions. Their edits
are G2. Models built by tests without committed models are G3. A declared
form built from an undeclared committed model, including an edit, is G4.
A request shared by packages has one identity and all package names.

Other inputs are accounted for as follows.

- The generated loads, generated loads R2 and R1 constant-effort stages of
  the reference system supply inputs for generators. Its operating reference
  and pending cases are covered by the fixture and full-system solves.
  The preload references for T4-I12 and W16 nonlinear motion use their
  corresponding packages' solves.
- T4-I6, T4-I9, mechanics, nonlinear and numerical robustness exercise
  individual parts directly. T4-I6 also has five undeclared request-level
  elbow models in `formation_check_runtime.rs`. All 45 displacement and
  rotation expectations link to the independent element data. These solves
  carry under CON-02 only.
- The tests never solved requests for `annular_bend_elasticity`,
  `exact_difference_basis`, `exact_difference_basis_completed`,
  `friction_lift_off_normal`, `kd5_gap`, `rt_a3_friction_pressure` or
  `snubber_static`. They retain their own inputs and independent values.

The earlier census supplied counts, without a per-request ID list. The
I7 inventory includes the two L-line authoring variants in addition to the
committed form. The evidence cannot establish precisely which two identities
account for the net increase. The W15C convention test contributes the two
frozen R/O cases. W16 combinations include the connector, arc, load-state
and joint controls. The two-case MO-F input has both W16 and T4-U5B links
and counts once overall. The undeclared four-case operating-condition input
similarly has two links. CE2 and the RT-A4 overflowing-magnitude control
each lose a two-case publication on the value entry. The pressure-free
O13 P1 solve is also refused there.


The capture counts the two-case J3-3 connector edit under T4-U5A and the
renamed W11 connector edits under T4-I7. B1's two comparisons with T4-U4A
and the S11 and P1 uses of T3 references declare no pressure treatment.
The request retains the prescribed friction-normal parameter. Its echo in
a solver row is excluded from the physical record and the force scale.
A derived normal is a result and stays in both.

## Carried expected values

The independent packages, fixtures and benchmarks retain the relative
paths of their inputs below this directory. Their source is the same
pinned revision as the historical capture. Embedded model identifiers,
historical notes and test metadata remain evidence about that source.
Resolve historical links outside the carried tree from each file's former
location at `a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1`. For example,
remove the `product/reference/` prefix before following a relative link
to the earlier solver or its execution records.
The test-only private visibility of the invented hanger catalogue stays
in effect. See `carriage/catalogue.py` for the source of that particular
fixture.

For exact local regeneration use CPython 3.13 on macOS on Apple silicon.
Both hosted reader jobs use `macos-26` ARM64. The system math library
affects the chord selected by T4-I9's seeded near-π search and the labelled
binary64 emulations in T4-I6. A different library can change their last
bits or select a different chord. The checks retain the original inputs,
calculations and exact comparisons. This environment is specific to
reproducing historical references. It places no constraint on product use.

- `python3 -B -m product.reference.generators` reproduces the 59 carried
  packages and the reference-system source. The annular generator uses the
  NumPy and SciPy versions in its own requirements file. The numerical
  checks are independent of product code. The T4-I6 physical checks include
  the additional matrix and displacement rows in both revisions. Ten
  supplementary RV131 cross-check ratios (seven curved-element and three
  skew comparisons) have no available generator. They remain archived.
  The two reports in `t4_i6/kd5_models/`, `kd5_models.stdout.txt` and
  `kd5_models_comparison.json`, record an additional comparison with the
  frozen displacements and historical frame emulations. Its V1 and D1
  dependencies (`probe_d5_check.py` and `curved_ef.py`) are absent. The
  checks verify both reports against Git and each other. They do not
  regenerate that comparison. The physical displacements are independently
  calculated with `curved_ref.py`. The archived emulations, K2 and M31B0
  diagnostics add no product guard or accuracy requirement.
- `python3 -B -m product.reference.frozen.verify` checks unmarked snubber
  cases, the large-factor constant-effort combination and the J7 source
  mapping. See [uses of the frozen sources](frozen/README.md).
- `python3 -B product/reference/direct/inventory.py` lists fixture/entry
  associations. These include different entries for the same fixture.
  In numerical robustness the direct population is 201 embedded inputs and
  12 generated identities. Historical parity tests cover only a subset.
  Portal sway is a repeatability check. The TP-PHYS hand sources govern the
  values they derive independently. The 015 note covers blocking diagnostics
  only and supplies no expectation for the total number of diagnostics.
- `python3 -B -m product.reference.criteria.effects` computes the response
  changes and allowances for the credits in [criteria](criteria/README.md).
- `python3 -B -m product.reference.carriage.tests carriage.test_history
  carriage.test_manifests carriage.test_bench carriage.test_support
  carriage.test_witness` checks the move, dependencies and manifest
  revisions against Git. The witness validator needs `jsonschema`. The
  graph supplies the expectations. The invented response envelope is the
  transport specimen to which it compares them.

Run `python3 -B -m product.reference.translator <empty-directory>` to
generate package models. Each line contains an `id` for the captured
request and its complete translated `input`. Shared IDs occur once per
consuming package. The generated tree and both witness renderings have
independent declarations in `swbpipe-checks.json`. Only the historical
fixture generator reads the archived self-weight capture.

The translator preserves the request vocabulary used by the moved solver,
including deliberately malformed models. A combination factor is a
binary64 real even when the canonical spelling has no decimal point.
Other integers, including opaque data printed by earlier diagnostics,
retain their type. The numerical comparison checks the translator against
the model reader on the actual stored text. Only the validated engineering
entry can open editable data.

For the reference system, use `translator.weight.materialize` with the
product generator before solving. The plan names the original selection,
gravity and case. It also identifies the single negative control where
the component used at solve was absent during weight generation. Restore
each source link with its generated primitive. There is no fallback to
stored forces or moments. `python3 -B -m product.reference.translator.historical`
checks exact reconstruction of the captured requests using the old
generator in a temporary build. This extra comparison measures preservation
only. The moved product must also generate and solve these cases.
