# Solver reference data

Run from the repository root with Python 3.13.

- `python3 product/reference/check.py` checks the frozen inputs, cases,
  translator, both numerical comparisons and their negative controls. It
  needs neither the historical source tree nor the product build.
- `python3 -m product.reference.capture.counts` compares the inventory with
  section 11 and the 47 separately counted rows in the classification. Add
  `--details` for the complete request IDs in each differing population.
  A successful check means the differences match `baseline/differences.json`.
  It does not resolve them. That file gives earlier and observed counts,
  in order, with each pair counting requests and load cases.
- `python3 -m product.reference.capture` does the full historical check,
  including both entries, translation, rejection controls, exact case
  comparison and CON-01. It requires the pinned Git objects, Rust 1.97.1
  with Cargo, and Python with the historical development dependencies.
  Allow time for two release builds and the original test suites. Use
  `--candidate /path/outside/the/repository` to retain a fresh reproduction.
  No command updates the frozen baseline.

## Reading the evidence

The reference inputs are invented models from the maintained tests at
`a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1`. The captured results address
consistency under CON-01. Independent expectations have their own source
and comparison under CON-02. Use `comparison.compare_recorded` for a later
solve, `comparison.compare_expected` for an independent reference and
`comparison.compare_change` to judge a change while retaining each verdict.
Only the owner changes `comparison/owner_misses.json`.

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
request. `refusal-links.json` links five such inputs to distinct calls in
the same tests and modes that supplied typed requests. The link is checked
by independent deserialization and complete identity. J7 inputs and
outcomes, the 29 refused inputs' independent source rows and the large
constant-effort combination are preserved in `sources.jsonl.gz`.

Seven negative controls supply nonfinite numbers directly in Rust.
Their request records use `$binary64` only at the original typed fields.
The capture adapter restores the bits before historical deserialization.
Each has a typed replay for every original mode, no JSON solve input and
no published result. The original caller observation and the replay's
full diagnostics remain separate. Every representable input, refusals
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

The following have no independent request stream to record.

- The generated loads, generated loads R2 and R1 constant-effort stages of
  the reference system supply inputs for generators. Its operating reference
  and pending cases are covered by the fixture and full-system solves.
  The preload references for T4-I12 and W16 nonlinear motion use their
  corresponding packages' solves.
- T4-I6, T4-I9, mechanics, nonlinear and numerical robustness exercise
  individual parts directly.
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
