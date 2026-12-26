# Supports that move, spring or lie exactly on a boundary

Exact expected values for the ordinary solve of nonlinear supports, moving
supports and inclined supports. `motion.json` holds 31 models with 94 load
cases. `skew.json` holds 25 cases with inclined supports. Every value is a
solved result and takes PRD CON-02. Neither file states a tolerance.

Run `python3 -I -B product/reference/supports/generate.py` to reproduce both
files. Add `--write` to write them. `support-references` in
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
| [skew_reference.py](../validation/references/skew_restraints/generators/skew_reference.py) | the 25 cases of `skew.json` |

Only the pipe section changes, from 0.206 m by 0.011 m to 0.213 m by
0.0287 m. Loads that a model derives from the section follow it. The area,
second moment and torsion constant come from pi and the two dimensions in
exact fractions. Each is rounded once to binary64.

The motion and preload generators also work each benchmark by hand formula,
such as `R = P - 3EI d / L^3` for a cantilever whose rest drops by d. All 157
of these checks must agree each time the script runs, or it writes nothing.

## Why a second section

The frozen sets are calculated from rounded section properties that the
earlier pressure-free route forms. The ordinary route rounds them
differently, by one to three units in the last place, so it cannot match
those sets to the last digit.

Recalculating them on the same section does not work. Fifteen cases put a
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
  unsigned member and support magnitudes. Moments follow the right-hand rule.
- `base_prescribed`, `ground_motion` and `spring_ground` give the movements
  entered for a rigid support, a nonlinear support and a spring.
- `weak_states` lists both admitted states of a tie. `tie` gives the
  displacements and support reactions, which are the same in both.

`applied_force` and `support_force` of `c1_hanger` give its cold load and its
total force along X.

## The fifteen ties

`a1 BOUNDARY`, `a1 ROT-BOUNDARY`, `a2 BOUNDARY`, `a2_translated BOUNDARY`,
`b1 BOUNDARY`, `b1_translated BOUNDARY`, `b2 EQUAL`, `b2_positive EQUAL`,
`b2_translated EQUAL`, `b3 BOUNDARY`, `b3_explicit BOUNDARY`,
`b3_px BOUNDARY`, `b3_translated BOUNDARY`, `d1 BOUNDARY` and
`d1_translated BOUNDARY`.

Issue #962 records that the solver does not converge on some of them. Their
test therefore accepts that named refusal with no results. These cases do not
show that the solver solves a tie.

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
