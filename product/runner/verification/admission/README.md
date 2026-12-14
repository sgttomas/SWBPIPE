# DEL-03-01 VER-014 admission comparison

Run from the repository root with Python 3.11 or later, Cargo and rustc.

```sh
python3 -m product.runner.verification.admission \
  --earlier "$EARLIER" --moved "$ISOLATED" --details
```

Use a clean separate clone of `a47e75ffc9` and an isolated candidate
without `core/` or `validation/benchmarks/`. By default each release build
uses its own temporary target. To reuse the freshly built release profiles
for these same trees, add `--earlier-bin "$OLD_TARGET/release"` and
`--moved-bin "$NEW_TARGET/release"`. Keep Cargo's `deps/` and
`.fingerprint/` alongside the binaries. Use one build of each dependency
per profile. The caller owns the provenance of supplied builds.

Exit 1 reports a failed check or setup error. By default exit 2 reports
incomplete coverage, including an unnamed stop. The full catalogue and the
list of every unwitnessed code are always reported. Each code earns
coverage only from a solve at the listed stage.

For the unchanged move, add `--transfer`. This also requires exactly the five
unwitnessed formation guards discussed below and the two missing endpoint
identities in both modes at both entries. Require the same full responses,
including empty diagnostics and check lists. Compare the unknown hanger
with an explicit guide or anchor according to the restrained degrees of
freedom, using both ordinary libraries and both entries. Check that the same
hanger definition still overrides an inconsistent family in the earlier inputs.
A new stop, a different code, a changed guide response, an altered endpoint
or sharing the case-solving library fails. A zero transfer status proves
only those comparisons. It still reports incomplete admission. Independent
source review of each guard remains mandatory. No guard earns a witness
from the source argument, and neither defect counts as a refusal by code.

`--details` prints request identity, entry, mode, outcome, row count,
ordered stage events and first witness per code. The malformed type is a
model validation control for DEL-05-01. DEL-03-14 checks admission for the
missing endpoints and checks that product input cannot select a guide
through an invalid hanger type.

## What to check independently

* The population is the entire DEL-02-01 request inventory, including every
  declaring sparse refusal. The digest binds the complete set of request IDs.
  Each ID is recomputed. The added examples in `witnesses.json` name a
  unique ID prefix and edits to that request. A null deletes a field or list
  item and a final `-` appends. The v1 self-weight model comes directly from
  the earlier invented fixture. The comparison requires each added example
  to provoke its named refusal in solve.
* `probe.rs` calls the public check on both ordinary libraries and compares
  the serialized Result containing both ordered lists or the parse refusal.
  The moved solve runs independently. In a disposable copy, `probes.py`
  wraps the solve's return from `pre_formation` and records what the
  generation call appended, before any collision scans or application.
  Compare `lib.rs:2918–2927,4652–4675` with
  `validation/model_checks.rs:96–157` in the earlier
  `core/product_physics/src/`. The instrumented copy must reproduce the
  ordinary check bytes, solve status, row count and diagnostics. The
  supplemental JSON comparisons additionally require equal full solve bytes
  from the ordinary earlier and moved libraries.
* The check generates for every case after successful formation. Solve can
  stop before a later case. Only a blocking code actually raised at the
  corresponding solve stage and present in the published refusal earns a
  witness. For example, `LOAD_INPUT_INVALID` at `lib.rs:4675` is application,
  and `EQUIVALENT_STATIC_GENERATED_ID_COLLISION` at `11352,11403` is after
  generation. Neither counts. The dense guards follow first stiffness.
  A solved request must have no blocking findings in either check list.
  In the disposable copy, skipping a generation refusal and planting a
  formation refusal on an admitted model must each fail both comparisons.
* Nonfinite controls use the archive's bit-checking `capture/typed.rs`
  in the original modes. A test-only entry exposes the moved check's
  existing body immediately after `checked_request`. It calls
  `run_pre_formation` and, where reached, `load_generation_findings`.
  The typed solve must reproduce the ordinary solve bytes on each side.
  There are no historical JSON check bytes for these requests.
* Confirm the catalogue from the two historical functions and their callees.
  `literal` locates a code definition or use, and `producers` gives the
  diagnostic constructors or forwarding sites relative to that source root.
  The executable cross-checks them against the earlier diagnostic scanner
  and the grouped rod findings at `joint.rs:435`. Follow mapped codes
  through to the published diagnostic. For example,
  `hydrostatic.rs:476–483` maps mass errors and
  `document_members.rs:870–887` filters skew findings. Ignore private
  diagnostics dropped by a caller. Scanner membership alone establishes
  neither reachability nor stage. Coverage is by code, independent of
  how many producers share it.

## Reviewing the five candidate codes without entry witnesses

Paths below refer to the earlier source root unless qualified. The value
and typed entries converge on the same formation call
(`lib.rs:2782–2810,2821–2851,2895–2927`). Lowering precedes validation.
The held-system formation rebuild (`lib.rs:3824–3856`) uses identical
materials and selected pairs. Only supports change in
`hydrostatic.rs:648–665`. Later per-case builds and direct helper tests
cannot establish a witness at the first formation.

* **NODE_INPUT_INVALID** at `lib.rs:8582`. The node constructor only rejects
  nonfinite coordinates (`core/solver/frame_kernel/src/lib.rs:442–447`).
  Before it, every component is converted to metres and conversion failures
  block at `lib.rs:3556–3557,9493–9561`. The converter rejects nonfinite
  values even for identity. All length factors are positive and at most one
  with zero offset (`core/units/src/lib.rs:13–14,491–505,1052–1085`).
  No finite input can overflow that conversion.
* **PRESSURE_REGION_PRESSURE_INVALID** at `pressure_runtime.rs:691`.
  The same contract selects profile validation and region normalization.
  Missing or nonfinite pressure already gives `PRESSURE_REGION_INPUT_MISSING`
  at lines 447–457. The stop at `lib.rs:3542` precedes normalization and
  nothing rewrites the pressure between the checks. Overflow converting a
  finite magnitude occurs after the guard. Revalidation at lines 743–745
  precedes the later assembly site at 826.
* **SPRING_HANGER_TYPE_INVALID** at `validation.rs:1030,1122`.
  Lines 970–1013 select the helper using exactly the trimmed token it
  accepts (`lib.rs:14440–14462`). Missing and blank tokens stop separately.
  An unrecognized nonempty type overrides the family and bypasses both
  helpers. In the `other` example a record with family `spring_hanger`
  takes the rigid support branch (`lib.rs:8915–8937,8990–9003`).
  With only UZ restrained it reproduces an explicit guide. With all six
  degrees restrained and a lateral load it reproduces an anchor. In the
  opposite direction, a recognised hanger record can override an explicit
  guide or anchor family. Test the variable and constant-effort examples
  separately. In the hanger-sizing case table, K8, K17, K18 and K19
  contain a blank, a leading U+FEFF, a lone U+FEFF or a change of case in
  the hanger type. All four produce the same response as an explicit
  guide. Compare each original input and a separate zero-pressure trial
  with the same restraints. The trial uses zero corrosion allowance and
  the equivalent isotropic basis with Poisson’s ratio 0.3. A validation
  test in DEL-05-01 must distinguish these malformed inputs from a valid
  guide. These inherited defects earn no refusal credit.
* **LOAD_STATE_MEMBER_MATERIAL_MISSING** at `lib.rs:8698`.
  Each successful iteration over the pipes inserts the pair immediately
  before appending the member. No other append exists and no pair is
  deleted. Requiring full member count and then full case count guarantees
  every queried key is present (`case_state/resolve.rs:691,1035–1036,1250–1256`,
  `lib.rs:3579–3602`). Changing either endpoint to an absent node skips the
  member at lines 933–938. The count check then blocks formation with no
  diagnostic. Temporally this is a refusal before any stiffness. At the
  named functions, solve and check both enter pre-formation and stop there,
  neither reaches generation, and there is no code to compare. The public
  check's empty lists do not reveal that stop. This inherited gap cannot be
  repaired by assigning a code in the comparison.
* **EXACT_PRESSURE_SHEAR_FACTOR_UNAVAILABLE** at `lib.rs:8739`.
  Only an exact straight member takes this branch. The current pipe's
  nominal section is inserted first or the iteration stops. The base
  material path checks each consumed pair, including request overrides
  (`pressure_material.rs:19–91`). The load-state path checks selected and
  interpolated pairs (`case_state/material.rs:113,321`). Both enforce
  finite `-1 < nu < 0.5` at `pressure_exact.rs:245–260`.
  `timoshenko_product_tests.rs:177–193` removes nu after material
  resolution in a helper test. That state cannot be supplied at the entry.

For the numerical arm of the last guard, the member uses the nominal
wall area (`lib.rs:8677,8730`). Write R for half the outside diameter,
t for the wall and r for the inner radius. The section routines in
`pressure_exact/source_geometry.rs:18–62` and `annulus_geometry.rs:24–38`
form `A = pi t (2R - t)` and `I = A (R² + r²) / 4` with scaled
mantissas. The powers of two are exact. Each product of normalized
mantissas is in range, and `2R - t` is at least R. Even allowing a
factor of two for rounding, `A < 8 R²` and `A R² / 8 < I < A R²`.
Converting I to a finite positive value requires
`2^-1076 < I < 2^1025` (`pressure_exact.rs:131–145`).
Thus `I < 8 R⁴` gives `R > 2^-270`, so R is normal. For the represented
inner radius to be strictly smaller, t must reach at least half the
spacing below R. Hence `t >= 2^-55 R` and `A > 2^-60 R²`.
Eliminating R gives `A² / 64 < I < 2^60 A²`. In particular, the
converted A is between `2^-580` and `2^530`.

In `core/solver/frame_kernel/src/shear.rs:93–134,236–251`, put
`n = 1 + nu` and let q be the rounded squared radius ratio.
Then `2^-53 <= n <= 1.5` and `0 <= q <= 1`. Completing the square
gives `c = 8(nu + 7/8)² + 7/8`. In the implemented evaluation
`(8 nu + 14) nu + 7`, the multiplication by eight is exact and
the absolute rounding error of the three remaining operations together
is below `2^-46`. Thus `0.8 < c < 17`.
The denominator `c (1 - q)² + 48 q n²` is below 256. For
`q <= 1/2` its first term exceeds 0.2 and the numerator is at most
54. Otherwise the second term exceeds `16 n²` and the numerator
`6 n² (1 + q)²` is below `32 n²`, including rounding. The numerator
is at least `6 × 2^-106` in both cases. These give the loose bounds
`2^-120 < kappa < 2^12`, so both kappa and the single product
`kappa × A` are positive and normal. This argument supplies no
additional entry witness.
