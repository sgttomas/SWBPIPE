# Exact-route references for the declared difference

Exact analytical values for the declared difference, computed
without product code: a result-state subtraction declared `operating_minus_sustained`
on the exact route ([DEL-05-02](../../../execution/PKG-05/DEL-05-02/ScopeOfWork.md)
REQ-012 and AC-003). This successor to
[`exact_difference_basis`](../exact_difference_basis/README.md) carries the
predecessor's 17 pair comparisons and adds new witnesses.

The generator uses the Python standard library only. Its inputs are the predecessor's
inputs, restated in the generator, and inputs invented here. No value comes from a
design code, catalogue or vendor.

**Status.** Candidate references for the recorded operands. Independent refutation
precedes freezing.

| File | Role |
|---|---|
| `generators/exact_difference_basis_completed_reference.py` | exact arithmetic, frame and bar solutions |
| `references.json` | the inputs, mechanical entries and cross-check counts |
| `SHA256SUMS` | hashes of this README, the generator and `references.json` |

```
python3 -I generators/exact_difference_basis_completed_reference.py          # rebuild in memory, compare byte for byte
python3 -I generators/exact_difference_basis_completed_reference.py --write  # rewrite references.json and SHA256SUMS
shasum -a 256 -c SHA256SUMS
```

**Re-freeze rule** (the predecessor's). No value changes to match a product output.
A disagreement goes back to this reference's owner and an independent refuter.

**`mechanical`.** Mechanical values are under `rows` or `values`. They are analytical
O − S unless a field names an operand or a control. Each gives `exact`, `value` and
`unit`.

- `linear_increment` gives the shared linear operator's response to the difference in
  effective excitation, including prescribed movement where applicable. F2, F2b and X4
  also give the free-strain increment itself.
- `state_difference` records a subtraction of reference states for W6, W7a, W7b, X3,
  the mixed-basis pair and W11. W7b's spring identities differ but its numerical states
  coincide.

## Exact form

Each value is a finite sum of rational multiples of integer powers of π, written as in
`3/4*pi + 1/2 + 5/7*pi^-1`. This is the predecessor's convention. Each value's `value`
is the nearest binary64, ties to even, using rational arctangent bounds on π. The
bounds are 12752·2⁻⁶⁴⁰ apart.

## The input format

Case sides contain normalized operands. Numerical values may be exact rational
strings or, where shown, rational multiples of π. The record includes bits for fields
compared by bits. A side has these fields:

- `case_id` and `ledger`;
- `primitives` (`value`, `value_bits`);
- `pressure_regions` (pipe and connector members, terminals, pressure and its bits);
- `pressure_elongation`;
- `generated` (kind, target, `extent`, `inputs`, `mass_basis`);
- `supports` (support, DOF, law, identity, participation, parameters);
- `motions` (support, DOF, field, value and its bits, authored);
- `member_states` (member, kind, operands, fit, `reference_configuration`);
- `fixed_loads`;
- `basis`, per member.

## Carried rows

The predecessor's inputs are restated in the generator. The predecessor's README gives
them under "Inputs" and "Which constraint each model uses".

- Every predecessor terminal is `transfers_to_wall`, and each anchor's six DOFs are
  rigid.
- The modulus basis of each member is `REF` (the exact basis reference to the 300 K
  point) or `HOT` (a solve temperature of 600 K, interpolated at the fraction 3/4).

**Carried mechanical values.** Each carried pair names the predecessor's values field
it reproduces (`frozen_values_field`). The carried comparison covers 1 806 analytical
W values and 531 differing analytical J values. For the ten same-pressure, same-basis
pairs it records analytical identity. The predecessor retains its rounded-operand
publication comparison.

**What the generator checks.** The generator checks case equilibrium on 66 carried
solves and difference equilibrium on 17 carried pairs. On 19 pressurized W solves with
elongation on it checks matching motions and reactions and the axial identity
N_wall = S + p·A_i. It checks three frame reactions against a flexibility calculation
for REF and HOT. With K1 and W11 the case-equilibrium count is 70. K1 brings the
wall-form comparison count to 21.

## Added rows

**Default inputs for W1 to W10, X1 to X4 and X6.** The row descriptions give any overrides.

- One straight member AB along +x, with L = 1 m and A at the origin.
- A is anchored: all six DOFs are rigid.
- Outside diameter 1/4 m, wall 1/32 m, no allowances. So r_i = 3/32 m and the wall
  area is 7π/1024 m².
- E = 2²⁰ Pa and ν = 1/4, so EA = 7168π N.

W1–W10, F1, F2, F2b, X1–X4 and X6 use axial bar models; K1 and W11 use the M1 frame. The
generator checks selected exact bar results against formulas and identities.

The mechanical result is O − S unless the row says otherwise.

| Row | S | O | Mechanical |
|---|---|---|---|
| W1 elongation added | region AB, both terminals `transfers_to_wall`, p = 1024 Pa, elongation off | the same, elongation on | `linear_increment`: Δu_B = 9/14336 m |
| W2 shared-terminal grouping | AB and BC collinear (C at x = 2 m), each with its own material record (ν_AB = −1/8, ν_BC = 1/4), elongation on; region AB with terminals A and B | that region, plus region BC with terminals B and C, at the same pressure | `linear_increment`: Δu_B = 0, Δu_C = 9/14336 m; N_mech of BC in O = 9π/2 N = ½·p·π·r_i² |
| W3 operating-only rigid motion | rigid line stop at B.UX, no motion | the same stop, B.UX moved +1/1024 m | `linear_increment`: Δu_B = 1/1024 m, N = 7π N, reaction at A −7π N |
| W4 operating-only spring base | spring K at B.UX, k = EA/L, base unmoved | the same spring, base moved +1/1024 m | `linear_increment`: Δu_B = 1/2048 m; spring force on the pipe 7π/2 N |
| W5 wind extent substitution | wind along +x, 32 Pa, shape factor 1, exposed diameter 1/4 m (q = 8 N/m), span [0, 1/2] | wind on [1/2, 1], plus nodal +3 N at A.UX and +1 N at B.UX | `linear_increment`: EA·Δu_B = 3 N·m (the nodal forces alone give 1 N·m); consistent A/B forces (3, 1) N in S and (1, 3) N for O's wind |
| W6 free DOF against one fixed at zero | B.UX free; +7π N at B | B.UX rigid, zero motion; the same load | `state_difference`: u_B(S) = 1/1024 m, u_B(O) = 0, difference −1/1024 m |
| W7a removed spring | spring K at B.UX, k = EA/L; +7π N at B | no spring | `state_difference`: u_B(S) = 1/2048 m, u_B(O) = 1/1024 m, difference +1/2048 m |
| W7b different spring at the same node | spring K1, k = EA/L; +7π N at B | spring K2, the same k; the same load | `state_difference`: 0 m; the two states are equal ³ |
| W8 two recipes, equal values | whole-span wind 0.1 Pa (its binary64), shape factor 10, D = 1/4 m | whole-span wind 1 Pa, shape factor 1 | `linear_increment`: the reference multiplication gives 1/4 N/m for both rounded intensities, so 0. The exact recipe difference at B is −2⁻⁵⁷ N |
| W9 explicit zero against default zero | line stop at B.UX with authored motion −0.0 m | the same stop, no authored motion | `linear_increment`: 0 |
| F1 terminal witness | pressurised cantilever, free-end terminal `transfers_to_wall` | the same, free end `separately_supported_or_compensated` | `linear_increment`: Δu_B = −p·A_i·L/(E·A) = −64607/81065856 m ⁴ |
| F2 fit witness | fixed-fixed bar (A anchored, rigid stop at B.UX); free-length state: datum and installation 300 K, operating 500 K, α = 2⁻¹⁶ /K, fit strain 2⁻¹⁰ | the same fixed-fixed bar and state, no fit | `linear_increment`: strain increment −8217/8388608; N = 57519π/8192 N |
| F2b installation-only variant | fixed-fixed bar; as F2's O: installation 300 K, no fit, reference identifier `RC-AB-INSTALLED-300` | the same fixed-fixed bar; installation 400 K, no fit, reference identifier `RC-AB-INSTALLED-400` | `linear_increment`: strain increment −205425/134422528; N = 1437975π/131272 N ⁵ |
| K1 different stiffness selections with equal resolved moduli | frozen M1: weight, both regions at 5.75 MPa, elongation on, ΔT on every member; basis `REF` (exact 300 K point) | the same actions; basis a solve temperature of 300 K, interpolated between 300 K and 700 K at fraction 0 | `linear_increment`: 0 on each of M1's 84 rows (common operator, equal load vectors) |
| W10 endpoint interpolation against an exact point | +1 N at B.UX; the invented material's 300 K point selected by exact point (`exact_point`, no interpolation fraction) | the same load; the same material selected by temperature at 300 K, an entered point (`temperature_interpolation`, no interpolation fraction), so E and ν are that point's own | `linear_increment`: 0; u_B = 1/(7168π) m in each operand |
| W11 equal moduli, different expansion coefficients | M1, no pressure; weight at B, ΔT = 475/2 K on every member; the invented material's 250 K point (α = 5·2⁻¹⁹ /K) | the same actions; that material's 650 K point (α = 7·2⁻¹⁹ /K), the same E, ν and G | `state_difference` on the common operator: the response to (α_O − α_S)·ΔT = 475/524288 on every member; see "W11" below |

1. The wind witnesses use an axial load idealization. Exact-route document
   reachability is unverified.
2. W6, W7a and W7b compare different model-level support definitions.
3. The specification gives no load for W7b. The common +7π N of W7a is used, and the
   difference is zero with or without it.
4. F1 uses the predecessor's section, E = 194 750 000 000 Pa, p = 5 750 000 Pa and
   L = 15/4 m. Both operands use elongation on. Their common Poisson contribution
   cancels, leaving the effect of removing the free-end cap load.
5. The specification gives F2b's value and "installation 400 K in O". The stated value
   is the increment with no fit in either operand, so that is how F2b is built. The
   secant strain of F2 is
   (1 + α·(T_op − T_inst)/(1 + α·(T_inst − T_datum)))·(1 + fit) − 1.
6. K1 uses M1 and synthetic selection records,
   including fraction 0, where W10 uses a common 1 N bar load and endpoint records
   without a fraction. K1 has zero analytical difference on the common M1 operator.
7. W11 uses two supplied material selections. Exact-route resolution of those
   selections is unverified.
8. AB and BC have distinct material records with the listed moduli. Reachability with
   the auxetic AB material has not been established. Both terminals of each region
   transfer to the wall. The specification's binary64 formation observation is outside
   the analytical comparison.
9. For successful per-member selections, the load/reference-state resolver returns
   `exact_point` with no interpolation fraction for a named point. When the normalized
   requested temperature equals a unique entered temperature, it selects that point
   alone and returns `temperature_interpolation` with no fraction. W10 uses these kinds
   and fraction fields in its reference operands. Exact-route document validation for
   W10 is unverified. (At b5569a821: `core/product_physics/src/case_state/material.rs`
   lines 264 and 270, 300 to 305, and 342 and 348.)

### W11: equal moduli, different expansion coefficients

W11 uses the predecessor's M1 geometry and section with no pressure. Both operands
carry the same actions: the weight at B and the thermal primitive ΔT = 475/2 K on every
member. They select two points of a new invented, non-standard material,
`invented_w11_equal_moduli_two_alphas`. It is not the predecessor's material and does
not use its bases.

| Point | E (Pa) | G (Pa) | ν | α (/K) |
|---|---|---|---|---|
| 250 K (S selects it, as an exact basis reference) | 187 500 000 000 | 75 000 000 000 | 1/4 | 5·2⁻¹⁹ |
| 650 K (O selects it, as an exact basis reference) | 187 500 000 000 | 75 000 000 000 | 1/4 | 7·2⁻¹⁹ |

**Mechanics.** In the reference calculation both operands share one elastic operator.
Their identical weight cancels. The direct-stiffness difference equals the response to
the uniform free strain 475/524288 on all 84 output rows. The package records it as a
`state_difference` under `rows`.

Selection of the two coefficients for the thermal primitive is an assumption of the
reference calculation. How the product's resolver records either selection is not
established here (note 7).

**Closed-form check.** Rounded to two decimals, C carries FX = −11 750.96 N,
FY = −5 473.80 N and MZ = −23 153.85 N·m. The exact values in `closed_form_check`
match the three reaction entries.

## Builder's witnesses

| Row | S | O | Mechanical |
|---|---|---|---|
| X1 same stored primitive, other ledger factor | +1024 N at B.UX, ledger factor 1 | the same primitive, ledger factor 3/2 | `linear_increment`: Δu_B = 1/(14π) m |
| X2 equal state, two reference-configuration identifiers | `constant_alpha_interval` on AB, α = 2⁻¹⁶ /K, 64 K, identifier RC-1 | the same operands, identifier RC-2 | `linear_increment`: 0, the difference of the two solved u_B (each 1/1024 m from the interval strain α·ΔT) |
| X3 W3 with only the rigid stop's identity changed | rigid line stop `line_stop:B` at B.UX, no motion | a rigid stop at B.UX with another identity, moved +1/1024 m | `state_difference`: u_B(S) = 0, u_B(O) = 1/1024 m, difference 1/1024 m |
| X4 zero-law free-length state | fixed-fixed bar; `free_length_state` on AB with a constant zero law, installation 300 K, operating 500 K, no fit | the same bar, no state | `linear_increment`: free-strain increment 0, N = 0 |
| X6 material identifiers equal as numbers | +1 N at B.UX; the shared W basis with material `01` | the same load and basis with material `1` | `linear_increment`: 0 |

## Limits

The bar witnesses are axial. K1 and W11 use the M1 frame. No certificate bound is supplied.
