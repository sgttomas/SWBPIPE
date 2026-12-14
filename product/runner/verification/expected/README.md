# Independent solver comparison

Run from the candidate repository root with Python 3.13 and the annular reference dependencies in the parent README. Inspect the inventory independently of any candidate output before measuring.

```sh
python3 -B -m product.runner.verification.expected --inventory
python3 -B -m unittest product.runner.verification.expected.test_annular \
  product.runner.verification.expected.test_supplemental \
  product.runner.verification.expected.test_expected \
  product.runner.verification.expected.test_formation \
  product.runner.verification.expected.test_current
```

## Current build

Run from the current checkout. Set `CURRENT_BIN` to its freshly built release directory with the runner, the matching `value`, `typed` and `weight` executables, and the Cargo dependency artifacts and fingerprints.

```sh
python3 -B -m product.runner.verification.expected --current . --current-bin "$CURRENT_BIN"
```

This mode calls `compare_expected` on each current observation. It needs no previous solver, Git history or owner list. It never uses historical result values to stand in for an observation. The independent reference data, request inventory and original caller identities remain required. It uses the current case-solving test sources and fixtures for the elbow and cancellation bindings. It checks simultaneous support states where the reference supplies them. When a reference supplies none, observed states are listed separately without a claim of parity.

The JSON report includes the current result identity, SI unit, expected value, observed value, exact binary64 representation, criterion and comparator error for each measured miss. The error uses the comparator’s decimal convention. For preservation, each missed quantity must also identify its original published source or sources, units and numeric representations before conversion. A missing original cannot establish exactness. Unpublished quantities and incomplete coverage are reported separately. This mode cannot classify a discrepancy as inherited or apply a decision about an earlier miss. Each invocation measures the current solver afresh. Exit 0 requires a complete passing run, 1 reports unmet comparisons, and 2 indicates incomplete coverage or unavailable analysis. A focused `--only` subset is incomplete by design.

## Local paired check

Use the shared verification builds. Set `EARLIER` to the clean historical clone at `a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1`. Set `MOVED` to the corresponding isolated export of the candidate with neither `core/` nor `validation/benchmarks/`. Keep the carried files under `product/reference/`. Use independent, fresh target directories and the project's pinned Rust toolchain. `EARLIER_BIN` and `MOVED_BIN` point to their respective release directories. Each must retain the Cargo dependency artifacts and fingerprints, the headless runner and its matching `value`, `typed` and `weight` verification executables. The command assumes the caller has built each from its stated revision. Do not reuse a target directory across revisions.

```sh
python3 -B -m product.runner.verification.expected \
  --earlier "$EARLIER" --earlier-bin "$EARLIER_BIN" \
  --moved "$MOVED" --moved-bin "$MOVED_BIN"
```

Standard output is one JSON document. Progress goes to standard error. Exit 0 means the selected obligations all ran and passed the change comparison. Exit 1 reports failed comparisons or required but unpublished quantities. Exit 2 reports incomplete coverage or unavailable analysis. Adding `--only robustness` or another family from `--help` permits focused diagnostics. A partial run cannot return an overall pass. Neither mode saves results in the checkout.

## Reading the comparison

Every numerical observation must identify its original publications.
An unchanged scalar carries its own value and unit. A converted reading
retains the original signed binary64 word, or the exact integer for a
count. A derived reading retains the contributing rows separately, even
if their sum or magnitude is unchanged. The paired reader checks these
sources directly. The two independent processes compare the same group
digests at transfer. The digests include the SI readings as well.
The tests exercise adjacent numbers that round to the same SI value
through the readers themselves.

* `population.py` fixes the archive identities and direct selectors. Duplicate, omitted, replaced and reassigned inputs are errors. The inventory distinguishes original caller affiliations, direct fixtures, generated RF models, historical parity coverage, typed and dense alternatives, and controls with no applicable independent answer. Family-specific population checks use the frozen reference files, selectors and required counts before considering the comparison result. The historical capture contains calls with no carried use. The obligation here covers carried solves and the five direct benchmarks. The broader check of all entries and refusals belongs to the separate parity and admission runs.
* `binding.py` checks the normalized quantity, SI unit and request, case or combination identity. Each reader extracts values from the selected result basis before invoking the project comparator. Use the per-reading reference when checking a complete state tuple with its own loads. `criteria` lists the retired certified bounds and standing clauses, keyed to the governing classification. Prescribed inputs, unsolved quantities, stress locations and supplied-case arithmetic retain their own applicable criteria. The exact no-accuracy passage is carried with each affected case.
* `cases` identifies groups. Measurements count evaluated limits. Both ends of a range, multiple readings or modes, and lower and upper oracle neighbors can give multiple checks. A state-only group or an exact predicate need not yield a numerical tolerance. `misses` preserves earlier and moved values, exact rational errors and allowances, and the comparison's owner disposition. `unpublished` preserves requested quantities for which a case could not produce an observation. Null responsibility identifies an unresolved assignment. `omitted_fields`, `issues` and `coverage_gaps` are separate from numerical disagreement. An exception in one family leaves it incomplete and allows other families to run.
* `details` preserves per-family scope, adverse cases, unscored variants, named controls, direct entry refusals and reference-only arithmetic. A passed whole-suite comparison cannot replace the independent criteria. A repeatability-only result is never credited with independent accuracy. The seven packages without a historical capture remain separately named. Their first available operands and the work that first provides a product combination are distinct.

## Direct entries and observations

The reference system has sixteen EQ-3 differences and two EQ-4
combinations. Each build must first pass the recorded numerical
comparison for all 35 contributing load cases. Check the three signed
directional differences against their cases before using them in the
absolute sum or square root of the sum of squares. Compute the expected
combination from those inputs using the independent reader. Check each
magnitude against its component rows and retain the reference's own
criterion. These checks establish how given results are combined.
The underlying solutions have their own comparisons.

The report separates the evaluated targets and allowances (`compared`),
the formation rule, the ordered signed operands and the observed
answers. All four must match at transfer. On later changes a recomputed
target can differ only on changed, independently checked operands.
Changing a static expectation or any rule still fails.

The robustness reader regenerates inputs in temporary storage and checks both input hashes for the twelve generated models. It joins all ten files by source, selector, identifier and model identity. It exercises the original adapter before invoking a separate directional-spring binding on the cases that adapter rejects. The binding uses the kernel spring blocks and reaction functions. The parity subset, ledger controls and independent R1 comparisons are distinct. Only declared mechanism refusals are credited. A range flag, conditioning refusal or earlier unresolved list grants no accuracy exception.

The curved-element reader checks stiffness matrices, translations, rigid motions, equivalent loads and direct displacement witnesses. It runs the retained seeded Rust checks on both builds and separately binds the five undeclared requests. Suite probes use the actual mechanics and nonlinear fixtures, plus the stress counterparts available outside the runner. The supplied force constants and two private interpolation examples are reference-side checks. They do not constitute additional published solver values.

The nonlinear motion reader observes the existing displacement and member recovery sites in a temporary copy of each selected build’s case-solving sources. It checks their serialized public replies against each uninstrumented binary before using those readings. All other observers use the release dependency directories. Missing probes, missing source bindings and failed compilations cannot supply credit. The earlier source, carried reference inputs and owner list are read only.

## Contact inputs with no captured request

The lift-off, gap and pressure-shoe packages provide their own models.
Build the loads, support laws, sections and geometry directly from those
inputs. Use the two existing modes and run the undeclared pressure route
only for the two families without pressure. Check the public value and
runner entries against one another before comparing to the independent
readings. Count each model, route and mode once. These 66 groups are
separate from the captured request count.

The pressure reference explicitly gives zero for out-of-plane components.
At the gap boundary use the complete weak alternatives with their own
deciding quantities. Retain each near-boundary observation with the
reference's original standing. The observed cases and the weak boundary
provide no claim that the solver established a state. In each group test
a wrong state, a missing result and a changed value separately.

There are 19 distinct contact inputs and 672 quantities when selecting
one complete reading per case. The two weak alternatives at
`G2-M-TOUCH-BOUNDARY` share 28 common values and the force at T.
The open margin at M and the contact force at M are distinct, giving
673 case and quantity keys across both alternatives.
The modes and applicable routes yield 2,238 observations. Of these,
392 belong to eight runs labeled observed and four with no established
boundary state. They remain visible with the original status and give
no credit for establishing a state.

## Operating and sustained operands

For each of the 17 original frame pairs, run the two cases from their
own inputs in sparse and dense modes. Use the reference's reading W.
Compute global end actions on the reference's effective-force basis by
removing the signed wall contribution along the member axis. Recover the
mechanical axial term from the published wall force, effective force and
specified Poisson ratio. Keep the original published components in the
comparison. Count all 3,612 components in each mode. Verify the repeated
mechanical readings in the successor against the original by key.

For each mode, separately check 1,994 test-side differences and magnitudes.
For a magnitude, subtract the signed components first and take their
Euclidean norm. The six undeclared
subtractions and the withheld hypothetical pair stay distinct from
the ten declared examples. DEL-04-01 must exercise the actual product
subtraction for eligible combinations of solved cases of one model,
including the displacement difference on W8. Keep the exact wind
recipe and EA scaling separate from that published difference.

## Original annular frames

Read only the 34 public frame documents listed by the annular reference.
Check their original bytes and all 68 load cases. Run the unmodified
models with Euler–Bernoulli legs. Separately set the Timoshenko shear
model. Compare both modes through the value entry and the runner.
Check the route, mode, support, global axes, component and unit. Require
identical admission and solve bytes during transfer.

For each case, calculate all twelve support reaction components with the
reference's independent `frame_solver.py` using the thin arc and the same
leg theory. Report the 3,264 comparisons under `details.annular` with the
largest fraction of the agreement allowance for each run. These new
calculations are supplemental. They leave the stored elasticity figures,
captured requests and count of carried expected values unchanged.

## Additional public trials

The numerical reader runs these under `details.supplemental`. Each build
uses the same 832 combinations of trial name, mode and request. Check
the input identities even when both builds would omit the same trial.
At transfer require identical replies, including checks and diagnostics.
Keep these trials outside the captured population and its measured misses.

* Apply the reference generator to all 150 L frames. Both entries refuse
  the incomplete documents. Supply the missing fields and select
  Timoshenko legs, checking that the earlier fields, values and lists
  survive intact. Compare 3,600 anchor reactions per mode with the thin
  arc calculation on the original physical inputs.
* Separately call the element with the two factors, using the original
  coordinates as binary64 values. Of 250 isolated inputs, 50 have a
  negative span margin even though their computed chord rounds to the
  diameter. Keep the refusals. Compare both matrices for the other 200
  and for the three quarter-circle controls. Exercise the quarter-circle
  closed form and the 25 stored radial figures. These checks distinguish
  the thin model from the reference's elasticity calculation.
* With each snubber installed, require the admission finding and blocking
  refusal for each device. The 120 runs identify 192 devices. Only the
  24 separate controls with the devices removed can already solve. Check
  their support states and all 1,584 values. The static entry with
  snubbers present remains DEL-03-05's.
* Build the 16 added cases and five builder witnesses of
  `exact_difference_basis_completed`. Preserve member materials, pressure
  terminals, signed motions, support identities and source factors.
  Keep W6, W7a, W7b, X3 and X6 as separate model trials. Per mode check
  116 readings from operands, four from the inputs and four from
  alternative trials. The X4 strain follows from the inputs before any
  solve. Preserve K1's original endpoint refusal and both
  X4 standalone refusals. Label the K1 member selections and X4 companion
  trials separately. Calculate the F2, F2b and X4 free strains from their
  inputs and compare the axial actions independently. The F2 fit strain
  stays outside the first release.
* In W5 and W8 retain the published millimetre values before converting
  each to metres. Report the signed displacement difference separately
  from its product with EA. W5 also runs the nodal forces alone. In W8
  both intensities round to 0.25 N/m. The exact recipes give a difference
  of −2⁻⁵⁷ N in the consistent force at B. The one-bit difference in
  published displacements leaves the scaled test-side response short
  of the zero expectation. Report that miss with its source bits. A new
  or changed miss fails the change comparison. No test calculation
  establishes product subtraction.
