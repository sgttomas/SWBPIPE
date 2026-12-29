# Supports that move, spring or lie exactly on a boundary

Exact expected values for the ordinary solve of nonlinear supports, moving
supports and inclined supports. `motion.json` holds 31 models with 94 load
cases. `skew.json` holds 25 cases, 22 with inclined supports and three with
the matching supports along an axis. Every solved result takes PRD CON-02.
A third file, `skew_bounds.json`, gives five cases for checking the bounds
on individual results at the original dimensions. No file states a tolerance.
The files also give the entered movements,
the section properties, and two deliberately wrong friction forces for `a3`
that a test must tell from the right one.

Run `python3 -I -B product/reference/supports/generate.py` to reproduce all
three files. Add `--write` to write them. `support-references` in
[swbpipe-checks.json](swbpipe-checks.json) runs the generator alone in an
empty folder and shows that each safeguard below can fail.

## How the values are formed

`generate.py` runs three frozen generators. It records the SHA-256 of each
and stops if one differs. They and this script use Python's standard library
and read no product code or product result.

| Frozen generator | Supplies |
| --- | --- |
| [w16_nl_reference.py](../validation/references/w16_nonlinear_motion/generators/w16_nl_reference.py) | the 31 models of `motion.json`, solved in exact fractions in every combination of support states |
| [w16_nl_preload_reference.py](../validation/references/w16_nonlinear_motion_preload/generators/w16_nl_preload_reference.py) | the cold load of the hanger in `c1_hanger` |
| [skew_reference.py](../validation/references/skew_restraints/generators/skew_reference.py) | the 25 cases of `skew.json` and five cases of `skew_bounds.json` |

For `motion.json` and `skew.json` the pipe section changes from 0.206 m by 0.011 m to 0.213 m by
0.0287 m. Loads that a model derives from the section follow it. The area,
second moment and torsion constant come from pi and the two dimensions in
exact fractions. Each is rounded once to binary64.

The motion and preload generators also work each benchmark by hand formula,
such as `R = P - 3EI d / L^3` for a cantilever whose rest drops by d. All 157
of these checks must agree each time the script runs, or it writes nothing.

## Bounds at the original dimensions

The five cases in `skew_bounds.json` keep the original loads and the
0.206 m diameter and 0.011 m wall. The generator rounds each binary64
operation for the area `π t (D − t)`, second moment `A (ro² + ri²) / 4`
and torsion constant `2 I`. It hands those three values to the frozen
rational solver. The exact fractions for the translations at B and the
global and along-direction forces of the six inclined supports let
`the_products_k_d5_bounds_contain_the_exact_references` test whether each
value lies within its own published or recovery bound in each mode.

The separate `s_k1_product_cases_match_references_in_both_modes` still
checks the product against the original independent values in
[references.json](../validation/references/skew_restraints/references.json)
at the original CON-02 limits. The bound check on the 0.213 m section
uses `skew.json` and the single rounding of each property described above.

## Why a second section

The frozen sets are calculated from rounded section properties that the
earlier pressure-free route forms. The ordinary route rounds them
differently. On the original section the ordinary second moment and torsion
constant each differ by one unit in the last place. The area agrees with
the original value when each operation is rounded, and differs by one
unit in the last place when rounded once.

The motion cases need a second section to preserve their exact ties. Fifteen cases put a
support exactly on its boundary, and their loads are small multiples of the
second moment. For the frozen section that value fills all 53 bits, so a tie
load needs more digits than binary64 has and the case is no longer a tie.
For the new section it fills 46 bits and every tie load is exact.

## Reading the values

The [motion](../validation/references/w16_nonlinear_motion/README.md),
[preload](../validation/references/w16_nonlinear_motion_preload/README.md) and
[inclined support](../validation/references/skew_restraints/README.md) guides
describe the models, load cases, theory and hand formulas. Their dimensions
and digits belong to the frozen section.

Units are N, N m, m and rad in model axes XYZ. In `motion.json` each request
has its complete model under `document`, and each case has these fields. A
pair of numbers is the lower and upper binary64 neighbour of the exact value,
equal when the value is itself binary64.

- `strict_states` gives the one admitted combination of support states, with
  `displacements` for each node as UX, UY, UZ, RX, RY, RZ. `signed` gives each
  support's force and moment on the pipe in the same order, and `groups` gives
  unsigned member and support magnitudes. `members` gives the signed forces
  of each pipe in its own axes, as axial force, shear Y, shear Z, torsion,
  bending Y and bending Z. At an end the node acts on the pipe. At a station
  the part toward end j acts on the part toward end i. Moments follow the
  right-hand rule.
- `base_prescribed`, `ground_motion` and `spring_ground` give the movements
  entered for a rigid support, a nonlinear support and a spring.
- `weak_states` lists both admitted states of a tie. `tie` gives the
  displacements, member forces and each support's own force and moment. The
  script stops unless they are the same in both states.

`applied_force` of `c1_hanger` gives its cold load along X.

In `skew.json` each case gives its load at B and, under `supports_at_B`, the
direction or axis, stiffness and movement of each support there. `spec`
describes the rest of the model, which all 25 share. An exact fraction stands
beside each binary64 value.

## The inclined cases that the product refuses

One test reads all 25 cases. Sixteen solve and must match. Nine are refused,
and the test requires the named refusal and no results.

| Cases | Refusal | What they are for |
| --- | --- | --- |
| `P_R4_redundant` | `SUPPORT_CONSTRAINT_REDUNDANT` | The stop adds nothing to two supports that already hold the node. The refusal is the expected answer. |
| `P_K2_two_stops_3d`, `P_K2_orthogonal_pair`, `P_K2_near_parallel`, `P_K2_parallel` | `SUPPORT_SKEW_STOPS_PER_NODE_UNSUPPORTED` | Two inclined stops at one node, which DEL-03-04 will solve. The parallel pair stays redundant. |
| `P_K3_moving_guide_plus_stop` | `SUPPORT_SKEW_NODE_PRESCRIBED_MOTION_UNSUPPORTED` | A guide that moves at a stop's node, also for DEL-03-04. |
| `P_K3_stop_ground_meaning_A`, `P_K3_stop_ground_meaning_B`, `P_K3_A_ground_x_with_ux_held` | `IMPOSED_DISPLACEMENT_SKEW_SUPPORT_UNSUPPORTED` | An inclined stop that itself moves, also for DEL-03-04. Its movement is given for the direction as entered. |

## The fifteen ties

`a1 BOUNDARY`, `a1 ROT-BOUNDARY`, `a2 BOUNDARY`, `a2_translated BOUNDARY`,
`b1 BOUNDARY`, `b1_translated BOUNDARY`, `b2 EQUAL`, `b2_positive EQUAL`,
`b2_translated EQUAL`, `b3 BOUNDARY`, `b3_explicit BOUNDARY`,
`b3_px BOUNDARY`, `b3_translated BOUNDARY`, `d1 BOUNDARY` and
`d1_translated BOUNDARY`.

Each tie is solved in both solver modes. Issue #962 records that seven of
these 30 solves stop without a result: `a1` twice, `b1`, `b3_translated` in
both modes, `d1` and `d1_translated`. The test accepts the named refusal from
those seven only. The other 23 must solve and match. A refusal does not meet
CON-02, and these cases do not show that the solver solves every tie.

## Provenance

| Field | Value |
| --- | --- |
| source_name | SWBPIPE invented engineering examples |
| source_location | product/reference/supports/generate.py and the three frozen generators above |
| source_license | MIT |
| contributor | SWBPIPE project |
| contributor_certification | Original invented inputs and independent mechanics, with no data copied from protected sources |
| redistribution_status | public_permissive |
| review_status | pending |
