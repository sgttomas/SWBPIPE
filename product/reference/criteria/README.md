# Criteria for carried references

## Named sets (DEL-02-02 OUT-005)

[CON-02](../../../docs/PRD.md#6-conditions-on-how-it-is-built) governs **every solved value**.
Keep each reference's own criterion for the location of a stress maximum.
For quantities formed without solving and combinations formed from supplied
values, keep the stated criterion and use CON-02 where none is given.
Preserve each explicit exception to accuracy only where it applies. Check
support states together against a reading admitted by the reference.
Independent bounds on reference arithmetic, such as the bounds on π or
`t4_u4b`'s verification of its own maxima, remain part of the derivation.

The population is every row marked as carrying in the
[classification](../../../execution/_Decomposition/ReferenceClassification.csv),
including benchmarks, hand calculations and the reference system. The four
sets and five clauses marked DL-50 there are confirmed below. Package paths
start at [validation/references](../validation/references). Rust source
citations identify the comparisons at `a47e75ffc9` under `core/product_physics/`.

### Where the product supplied the error bound

The group check used the product's bound B on the difference of the group
norm and the reference norm, allowing one last-place unit for rounding the
published norm. The signed slot check used the corresponding support force or
moment bound on the signed component. Both checks give way to CON-02.

| Set | Rows and source |
| --- | --- |
| `kd5_nonlinear` | Every certified member and support group in `strict_states[].groups` and each nonlinear slot in `signed` with a `slot`, including rotational slots. See `reference.py` and `src/kd5_nonlinear_tests.rs` lines 133–220. Weak cases without certified rows had no such check. |
| `kd5_nonlinear_preload` | The same groups and slots in the law, plain spring twin and preload oracles. The signed `hanger_force` also used B. The separately applied cold load keeps its exact check. See README “Files” and `src/kd5_nonlinear_tests.rs` lines 62–89 and 221–232. |
| `w16_nonlinear_motion` | Certified member and support groups and signed nonlinear slots, including the A-3 friction force. The separate displacement, relative motion and gap reaction tolerances also give way to CON-02. Prescribed degrees of freedom keep bit equality. The confirmation, weak-case and gap standing assertions fall away. See README “Product binding and criterion” and `src/w16_nonlinear_motion_tests.rs` lines 236–401 and 421–436. |
| `w16_nonlinear_motion_preload` | The `references.json` criterion applies to the member and support groups of `c1_hanger`. Its three cases have no nonlinear slot. Solved displacements and the hanger force difference also take CON-02. The applied cold load keeps exact equality. See README “Method and results” and `src/w16_nonlinear_motion_tests.rs` lines 19–22 and 1083–1115. |

### Clauses that fall away

| Set | Clause and source |
| --- | --- |
| `t4_u4a` | The linear cases' required K-D5 passed status and step 6's ball enclosure of tangent-axis coefficients in certified arc recovery (README, steps 2 and 6). |
| `w16_timoshenko_partial_wind` | The requirement to pass the numerical checks, K-D5 M3 judging and coverage, including its stress maximum enclosure (README “Conventions and criterion” and `tests/w16_timoshenko_partial_wind.rs` lines 12–20 and 366–516). |
| `skew_restraints` | The extra containment check on B's translations, each skewed support's global force components and along-direction reaction (`src/skew_tests.rs` lines 246–325). The separate value comparison in `tests/skew_restraints_references.rs` used its own tolerance. Both yield to CON-02 for solved values. |
| `friction_one_way_normal` | The product's certified standing relative to the exact margins, including the two boundary witnesses and four lifted cases (README “What is asserted about standing”). The reference keeps the physical readings of the state pairs. |
| `rt_a3_nonlinear` | The unqualified label for the five gap cases, the sensitive label and reason for the two F1-P0 cases, and the requirement that K-D5 confirmation run elsewhere. The README “Expected standing” leaves that last outcome to the product. |

The following additional clauses and limits also apply.

- `t4_i8`, `rebuilt_reference_cases.json`, `sp1_pair_scope`. Equality of
  standing and formation-guard verdicts on pressure twins falls away.
  `t4_i7`'s valued cases also had a passed-status assertion in
  `tests/t4_u2_pressure_references.rs` lines 203–335.
- `rt_a3_s6`, README “Cases”, `c1_gap` and `src/rt_a3_s6_tests.rs`
  lines 181–190 and 490–505. Drop the gap's unqualified label, K-D5
  confirmation and passed-status checks for LS-1 and C-1. Keep physical
  state and response expectations.
- `w15_rigid_scaling`, README “Product binding and criterion”. Drop the
  requirement for unchanged K-D5 standing. Keep its explicit absence of
  an accuracy assertion on the nine precision cases identified by
  `tests/w15_rigid_scaling_benchmarks.rs` lines 38–52.
- `t4_i12`, `u3_reference_cases.json` lines 7689 and 23616–23630. The
  internal re-formation bound for the connector matrix and the K-D5
  demotion control test the excluded machinery. The ordinary unsolved
  array comparisons keep their own criteria (README “How the tests compare”).
- In `tests/` the comparison code also checks certified source formation
  or numerical standing for `w16_exact_equivalent_static` (`checks_passed`),
  `seismic_component_weight` (lines 202–205) and `w16_exact_combinations`
  (lines 298 and 413–420) in their respective Rust files. The reference
  system's weight check (`reference_system_generated_weight_standing.rs`)
  and the support overlays in `fixtures/reference_system/SPECIFICATION.md`
  lines 665–683 also refer to that standing. These labels and certified
  ledger checks have no role in judging solved values.
- Four other earlier test files assert standing or certificate details
  outside the carried files. See `tests/hydrostatic_test_case.rs` lines
  1111–1116 and 1157 (passed status), `tests/rt_a3_constant_effort_references.rs`
  line 1169 (certified route), `tests/rt_a4_combinations.rs` line 1392
  (combination certificate) and `tests/w16_imposed_motion.rs` line 531
  (unqualified recovery basis). Those assertions supply no accuracy
  criterion. Keep all physical values, support-state checks and applicable refusals.
- The strict margins in `kd5_gap`, `friction_lift_off_normal`,
  `rt_a3_friction_pressure` and `shared_dof_supports` describe reference
  readings. No product confirmation is required. The classification already
  excludes `t4_i6`'s guard hooks, `t4_i9`'s certificate pins and `t4_o13`'s
  guard verdict. Keep the first two sets' criteria on unsolved quantities.

## Physical effects (DEL-02-02 OUT-006)

Run `python3 -m product.reference.criteria.effects` from the repository root.
The table it computes from the carried `references.json` files names every
credit, case and response with both SI values, the absolute change, the
CON-02 allowance and their ratio. The check calls the shared
`compare_expected` with the reference case's own scale. It substitutes the
response with the effect omitted and requires a change of at least 100
allowances, before display rounding. No product solve enters the comparison.

These are the effects considered. Each package's README and case inputs
establish the controls below.

- `rt_g5_s2_conditions`, “Mechanics” (DEL-03-13). In `restrained_thermal`
  and `free_expansion`, omitting the condition's temperature difference makes
  both EAαΔT and αΔTL zero. In `added_weight_cantilever` and `wind_cantilever`
  the root reaction is −qL. Without the added weight, or without exposing
  the pipe to the specified wind, the corresponding line load vanishes.
  The latter compares physical loads and makes no assumption about admission
  of an empty exposure list.
- `w9_benchmarks`, “Cases”. Removing the temperature rise (A) or anchor
  settlement (C) makes the compatibility right hand side zero. Removing
  metal weight (B) makes wL/2 zero.
- `w15_component_weight`. With gravity along −Y, removing the centre of
  gravity's Z offset removes the only source of anchor torsion.
- `w15_rigid_scaling`. W15-R compares the quarter-stiffness valve with
  the same cantilever at unit scale. W15-P has axial strain proportional
  to pressure, so omitting pressure elongation leaves zero tip motion.
- `w15c_eccentric_reducer`. P0 centres the same axial load, eliminating
  the P times offset moment in P.
- `w16_exact_equivalent_static`. Each cantilever carries only seismic
  loading or only wind. With that intensity removed the root force is zero.
- `w16_timoshenko_partial_wind`. One control removes the exposure restriction
  by applying the same intensity over the full span. The short member's
  Euler–Bernoulli twin removes transverse shear deformation at fixed exposure.
- `w16_imposed_motion`. The thermal-only case removes the nozzle movement
  of the heated frame.
- `w16_nonlinear_motion_preload`. In `preload.c1_hanger.load:AXIAL.changed`,
  `stiffness_only` removes the cold load at unchanged spring rate and base
  motion. Both solutions have only axial force. Every nonzero force is in
  the changed rows. The signed UX reaction changes by half the cold load.

These credits show sensitivity only. Candidate references keep their
conditions on reliance, including separate refutation where the authors of
`rt_g5_s2_conditions` and `w16_timoshenko_partial_wind` require it.
