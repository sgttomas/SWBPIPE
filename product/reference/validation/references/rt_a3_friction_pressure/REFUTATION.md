# Independent refutation of the F-2b pressure and friction references

The four mechanical solutions survive refutation at `39dc4e63d15e81a21388cfa662f31536aaa4ed3e`. Coverage of the named F-2b witness is refuted. All three vacuum cases keep the rest in contact. F2B-LIFT releases it at +10 MPa. The claimed confirmation of that released shoe also depends on the source-first reading of the state law.

## Candidate bytes and independence

| File at the reviewed commit | SHA-256 |
| --- | --- |
| `README.md` | `5716e0d6e2918fb2683cff65ab0533644958d0bfce9597203c6f5e71c48bc339` |
| `generators/rt_a3_friction_pressure_reference.py` | `f88b21fba279d8b5dc47e5f2a748a385813697923abad2fce18200da2914b580` |
| `references.json` | `466bc693ef1c0e0f61c1b94fba6c1094825551a9b87363e2b3cf0a8f9d1f9133` |

I read the candidate README and JSON, frozen O-1 and one-way reference material, the DEL-04-04 support law and DEL-04-01 REQ-016 with its traceability row. I neither read nor used product code, product output or generator source. I ran the candidate generator once with `--write` in a detached checkout at the stated commit. SHA256SUMS passed before and after. The regenerated files matched the reviewed bytes.

## Independent calculation

The candidate adopts O-1’s anchored riser, quarter-circle bend of radius 0.3 m and bending flexibility factor 2, two downstream straights, terminal transfers to the wall, E = 200 GPa, ν = 3/10 and zero allowances. The rest at S bears in +Z. The added shoe acts on UX with μ = 3/10. The pressure region covers all members. The annulus with D = 1/5 m and t = 1/100 m gives A = 19π/10000 m², I = 3439π/400000000 m⁴ and bore area 81π/10000 m². The stress-free field under O-1’s pressure model is εₚ(x,z), with εₚ = (1−2ν)pAᵢ/(EA).

I transported the cut resultants backwards to the anchor and integrated beam kinematics forward. On the arc, with angle α increasing from 0 to π/2 and tangent (sin α, cos α), the internal moment is M(α) = M_end + R(1−sin α)Fₓ − R cos α F_z. I integrated dθ/ds = 2M/EI and du/ds = (εₚ + N_axial/EA)t + θ(t_z,−t_x) from the near-end pose. On the straights the moment is affine and the curvature is M/EI. At S I solved the active displacement or released force conditions and the shoe’s stick or sliding condition by determinants. Positive RY turns +Z toward +X.

My standard-library scripts ran in scratch with `python3 -I -B`. They compared rational functions of a formal π by polynomial identities. A rational interval for π from the positive-tail Bailey–Borwein–Plouffe series decided signs and rounding. Exact comparison covered all nine flexibility entries, all twelve trial combinations for each case, every published deciding row, both support forces, the anchor and every nodal displacement and rotation through the cap. The two normal-sign branches were included for each slip direction. Every strictly admissible sliding state had β = +1. All 278 leaves carrying both `exact` and `value` rounded to the published binary64. The table uses rounded display values.

The shoe-free reconstruction matched frozen O1-VAC and O1-LIFT at every published displacement and reaction. The vertical flexibility at S was (1506429π + 11461720)/(8253600000000π) m/N. Without the shoe, the vacuum case gave rest reaction 17.74743962 N. With the shoe released, F2B-LIFT matched the frozen lift field and anchor exactly.

## Case verdicts

| Case | Mechanical verdict | Independent deciding quantities |
| --- | --- | --- |
| F2B-VAC-STICK | Not refuted. At −1 MPa and Pₓ = 240 N the rest bears and the shoe sticks. | N = 99.18183742 N, T = −4.987753146 N, stick margin 24.76679808 N |
| F2B-VAC-SLIDE | Not refuted. At −1 MPa and Pₓ = 512 N the rest bears and the shoe slides +X. | N = 176.7839334 N, T = −53.03518001 N, uₓ(S) = +0.00001422264364 m |
| F2B-LIFT | Not refuted mechanically. At +10 MPa and P_z = −100 N both supports release. Confirmation is conditional. | Separation = (1528407π − 2292344)/(16507200000π) m = 0.00004838683982 m. N = T = 0. |
| F2B-VAC-SLIDE-NEG | Not refuted. At −1 MPa with zero nodal load the rest bears and the shoe slides −X. | N = 19.80637993 N, T = +5.941913978 N, uₓ(S) = −0.00001454765921 m |

Under the source-first reading each case has one strictly admissible combination, eleven inadmissible combinations and no weak combination. With both DOFs held at S and zero lateral load, the vacuum requires T₀ = 235.012246853507 N and N₀ = 99.181837415401 N. Solving the same held state after a unit change in Pₓ gives dT/dPₓ = −1 and dN/dPₓ = 0 exactly. The open interval T₀ ± μN₀ for strictly established stick is (205.257695628887, 264.766798078127) N. Both exact endpoints matched the JSON. This supports moving the stick case to 240 N. The added fourth case isolates contraction-driven negative slip at zero nodal load.

## Coverage and limits for use

The source row at `execution/PKG-04/DEL-04-01/ScopeOfWork.md:137` names “a friction support whose normal source is a one-way stop that stays active (F-2a) or lifts off under vacuum (F-2b)”. The candidate follows the original O-1 bearing sense and pressure polarity faithfully. Its positive-pressure release cannot witness the specified vacuum release.

A possible additional model for the deriver is the same O-1 line with the rest bearing in −Z, the shoe still sourced from it, and zero nodal loads. At −1 MPa the free field gives u_z(S) = −1053/95000000 m. Separation s·u_z is then strictly positive and N = T = 0. At positive pressure the free motion has the opposite sign and penetrates that stop. This suggestion supplies a direction for a new witness. The four candidate cases retain the bearing sense and values reviewed above.

DEL-04-04’s state and source rules give an inactive shoe when the rest has released. The frozen one-way README’s decided reading establishes that release first. The literal confirmation parenthesis at `execution/PKG-04/DEL-04-04/ScopeOfWork.md:32` still requires a nonzero derived normal. F2B-LIFT’s unqualified JSON standing does not follow from that sentence. Its strictly positive separation and zero shoe force hold under both readings.

All six rejected active-rest trials of F2B-LIFT label a negative signed trial reaction as N. In the stick trial sR = −891.818374 N. The physical normal in DEL-04-04 line 29 is +0 when the assumed active source fails sR > 0. The signed values and β branches are useful trial diagnostics only.

The reference uses ideal rationals for the radius, several coordinates, section dimensions, ν and μ. Values such as 3/10 cannot be entered exactly as binary64 in SI units. The near-235 N stick thresholds also contain π. The nodal loads and signed pressures of the four cases are exactly representable. The JSON field `pressure-free part` holds the *free displacement caused by pressure*, which must enter with the sign of εₚ. The calculation establishes the discrete O-1 pressure model and supplies no wall end actions, product convergence result, actual error enclosure or product tolerance.
