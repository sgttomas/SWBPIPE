# F-2b: a friction shoe on a one-way rest under pressure, on the exact route

Invented exact references for a friction shoe whose normal is derived from a
one-way rest, on a pressurized line through a realized bend. The model is
RT-A3's O-1 (`validation/references/rt_a3_nonlinear`), unchanged, with a
friction shoe added on UX at the rest's node S. Pressure growth or vacuum
moves S through the riser and the bend, which changes the rest's reaction and
so the shoe's normal, and drives the shoe's slip. One case, F2B-VAC-LIFT,
reverses the rest's bearing sense so that the vacuum lifts S off it: F-2b's
lift-off under vacuum.

Governing text:
- `execution/PKG-04/DEL-04-04/ScopeOfWork.md`: state names, the state-switched
  test, the friction law, the friction normal source, the admissibility
  confirmation (REQ-013).
- `execution/PKG-04/DEL-04-01/ScopeOfWork.md` REQ-016, whose evidence row
  named F-2b ("a friction support whose normal source is a one-way stop that
  ... lifts off under vacuum") as a reference not yet frozen when this package
  was derived; the row now names this package for it.

**Status: candidate frozen references, derived by their author.** The first
four cases survived an independent refutation (no mechanical solution
refuted). F2B-VAC-LIFT and the relabelling of rejected trials (below) were
added after it in answer to its findings and survived a bounded refutation
(no value refuted). No product comparison has been made. Self-consistency establishes
no product conformance, acceptance or release.

**Refutation records.** They sit beside this README, outside `SHA256SUMS`:
`REFUTATION.md`, the first independent refutation of the first four cases,
which examined this package at commit `9a162b5486` of this package's branch
(`39dc4e63d1` on the deriving branch, the same bytes); and
`REFUTATION_ADDITION.md`, the bounded refutation of F2B-VAC-LIFT and of the
relabelling in all three packages, which examined them at `88e20844de`
(`5df5db49a7` there). The digests they cite are of those revisions. A later
commit (`e3333d55e5`) aligned the status and the labels text of the three
packages and changed no value, so this package's `SHA256SUMS` now differs from
the digests they cite; the commits named hold the bytes each record examined.

## Independence

`generators/rt_a3_friction_pressure_reference.py` uses only the Python
standard library. It reads, imports and runs no product code, product output,
fixture or schema, and reads no file but the ones it writes. Its author read
no product code: the inputs were the two scopes above and, for form and
constants only, the frozen packages `kd5_nonlinear`, `friction_one_way_normal`,
`rt_a3_nonlinear` and `w16_nonlinear_motion`. The O-1 values it reproduces are
copied from `rt_a3_nonlinear/README.md`; the generator does not read that
file.

There are no product request documents here. The consumer tests' author
writes them.

**Number form.** Every value is exact in Q(π): a quotient of polynomials in π
with rational coefficients, printed with integer coefficients, for example
`(457423200*pi)/(6884145*pi + 50927087)`. π is transcendental, so a nonzero
such quotient is nonzero at π, and each sign is decided by a rational
enclosure of π 10⁻¹⁰⁰ wide (Machin's formula with alternating-series
remainders). `value` is the binary64 nearest, emitted only when both ends of
the enclosure round to the same double.

## Model (O-1 with a shoe)

Planar, X–Z, Z up. Every out-of-plane displacement and reaction is exactly 0.

| Item | Value |
|---|---|
| Nodes | A(0,0), B1(0,1), B2(0.3,1.3), S(1.3,1.3), C(1.8,1.3) (x, z in m) |
| Members | riser A→B1; realized 90° bend B1→B2, center (0.3, 1), R = 0.3 m, k = 2; run B2→S; run S→C to the cap |
| Anchor | A, all DOF |
| `rest S` | one-way at S on UZ, bearing on a positive reaction (s = +1); in F2B-VAC-LIFT only, bearing on a negative reaction (s = −1) |
| `shoe S` (added) | friction at S on UX, μ = 3/10, normal source `rest S` |
| Pressure | one region over every member, `transfers_to_wall` at A and C |
| Section | D = 0.2 m, t = 0.01 m, zero allowances: A_n = 19π/10⁴ m², I = 3439π/(4·10⁸) m⁴, A_i = 81π/10⁴ m² |
| Material | E = 2·10¹¹ Pa, ν = 3/10 |
| Shear model | Euler–Bernoulli straights; the arc Euler–Bernoulli with k on bending only (axial unmodified, no shear) |
| Loads | Nodal forces at S only: Px, and Pz = −W |

**Pressure.** With both terminals transferring to the wall, the caps and the
bend's wall load are self-equilibrated on the closed line, and pressure acts
on the pipe only through the axial eigenstrain
ε_p = (1 − 2ν)·p·A_i/(E·A_n) in every member, straight or curved (81/950000
at 10 MPa; −81/9500000 at −1 MPa). Its stress-free field is the homothetic
expansion about the anchor, u_free(P) = ε_p·(P − A), with no rotation: this is
O-1's design (its README, "O-1: design, formulation relied on"). At S,
u_free = ε_p·(1.3, 1.3).

## Two formulations

- **A, the force method.** The 3×3 flexibility at S of the line rooted at A,
  for (Fx, Fz, My), by unit-load integrals along the riser, the arc and the
  run, integrated generically: polynomials on straights, and Wallis integrals
  of cos^a·sin^b over the quarter circle on the arc. Then
  u(S) = u_free(S) + f·(P + R), with the rest's and the shoe's forces as
  redundants; rotation at S is free.
- **B, direct stiffness.** A planar frame over A, B1, B2, S and C: standard
  Euler–Bernoulli straight elements, and an arc element whose stiffness is the
  inverse of the arc's closed-form cantilever flexibility, written out by hand
  and mapped by equilibrium. Pressure enters as the eigenstrain's equivalent
  nodal loads Σ K_e·u_free,e. Each state is a prescribed value or a coupled
  sliding force; exact Gauss–Jordan elimination over Q(π).

Checks between them: A equals B at S (UX, UZ, RY and both support forces) for
every combination; B's anchor reaction equals global balance; every other
residual of B is zero; B's flexibility-to-stiffness map reproduces the standard
straight element; the arc's stiffness is symmetric and annihilates the three
rigid modes; the hand closed form of the arc flexibility equals A's generic
integration (with the riser removed).

**O-1 reproduced.** The generator asserts, against `rt_a3_nonlinear`'s
printed values: f_SS (A's vertical flexibility at S) =
(1506429π + 11461720)/(8253600000000π) m/N; O1-LIFT's u_Z(S) =
509469/5502400000 − 286543/(2063400000π) m; O1-VAC's rest reaction
91484640π/(1506429π + 11461720) N (17.7474 N), each with no shoe; and the free
pressure lift ε_p(h + R) = 1053/9500000 m.

**Enumeration.** Rest active or inactive, times shoe inactive, stick, and
slide in either sense d with either sign β of the derived normal, as
`rt_a3_nonlinear`'s formulation B enumerates derived normals: twelve
combinations. A sliding force is −d·μ·β·R_rest, coupled exactly.

**The strict law** (DEL-04-04; DEL-04-01 REQ-016):

| State | Established when |
|---|---|
| rest active | u_z(S) = 0 and contact s·R > 0 |
| rest inactive | R = 0 and separation s·u_z(S) > 0 |
| shoe stick | the rest is active, u_x(S) = 0 and μN − \|T\| > 0, N = s·R |
| shoe slide d, β | the rest is active, T = −d·μ·β·R_rest, β·R_rest > 0 and d·u_x(S) > 0 |
| shoe inactive | the rest is established released, and T = 0 |

The rest is established first and the shoe is read from it. With s = +1,
β = −1 is never admissible: it needs R_rest < 0, which contradicts an active
rest. Two predicates, written separately, agree on every combination.

**Rejected trials.** DEL-04-04 gives the physical normal N = s·R while the
source is active and s·R > 0, and +0 otherwise. A trial that assumes the rest
active, where the solve gives s·R ≤ 0, is rejected at the rest; its row reports
the signed value as `signed trial source reaction s*R_source (not > 0, so the
physical N is +0)`, and a stick trial's margin with it as `signed trial stick
margin mu*(s*R_source) - |T| (the physical N is +0)`, not as N or as the stick margin. The values are
the trials' own; no admitted value depends on them.

## Cases

| Case | p (Pa) | Px (N) | Pz (N) | States (rest / shoe) | N (N) | T (N) | Deciding margins |
|---|---|---|---|---|---|---|---|
| F2B-VAC-STICK | −10⁶ | 240 | 0 | active / stick | 99.1818 | −4.9878 | contact 99.1818 N; stick margin 24.7668 N |
| F2B-VAC-SLIDE | −10⁶ | 512 | 0 | active / slide+ (β = +1) | (1563343200π + 10891115520)/(8180145π + 63690113) = 176.7839 | −μN = −53.0352 | contact 176.7839 N; slip u_x(S) = 1.4223e-5 m |
| F2B-LIFT | 10⁷ | 0 | −100 | inactive / inactive | 0 | 0 | separation (1528407π − 2292344)/(16507200000π) = 4.8387e-5 m |
| F2B-VAC-SLIDE-NEG | −10⁶ | 0 | 0 | active / slide− (β = +1) | 457423200π/(6884145π + 50927087) = 19.8064 | +μN = 5.9419 | contact 19.8064 N; slip −u_x(S) = 1.4548e-5 m |
| F2B-VAC-LIFT (rest s = −1) | −10⁶ | 0 | 0 | inactive / inactive | 0 | 0 | separation s·u_z(S) = 1053/95000000 m (1.1084e-5) |

The exact forms of every value are in `references.json`.

**Why the stick case needs a lateral load near 235 N.** Under vacuum the line
contracts toward the anchor: S would move by ε_p·1.3 = −1.108e-5 m in X and
the same in Z. Held in both by a sticking shoe and the rest, S's supports carry
T = 235.012 N and N = 99.182 N with no lateral load, and |T| > μN. In the
stick state a lateral load Px goes wholly into T (dT/dPx = −1, dN/dPx = 0,
asserted), so the shoe sticks exactly for Px in the open interval
(205.258, 264.767) N, whose exact ends are in `references.json` under
`thresholds`. F2B-VAC-STICK's Px = 240 N lies inside it; F2B-VAC-SLIDE's
512 N lies above it; below it the vacuum's contraction alone slides the shoe
−X, which F2B-VAC-SLIDE-NEG shows at Px = 0.

**The sliding normal differs from the rest-only one.** With no shoe, O1-VAC's
rest carries 17.747 N. With the shoe sliding −X it carries 19.806 N, and with
the shoe sliding +X under 512 N, 176.784 N: the friction force and the lateral
load press S onto the rest through the line's X–Z coupling.

**F2B-LIFT** equals O1-LIFT in every vertical value, asserted; the inactive
shoe restrains nothing, and u_x(S) is the free expansion ε_p·1.3 plus the
weight's coupling, asserted.

**F2B-VAC-LIFT: lift-off under vacuum.** O-1's rest bears upward, so vacuum,
which draws S down, presses S onto it, and only pressure growth lifts it. To
lift a rest under vacuum the rest must bear the other way: here it bears on a
negative reaction (s = −1), a stop above the pipe, with the shoe still taking
its normal from it, and there is no nodal load. At −1 MPa the line contracts
toward the anchor and S moves by the free field alone,
u(S) = ε_p·(1.3, 1.3) = (−1053/95000000, −1053/95000000) m with no rotation,
both asserted; the separation s·u_z(S) = 1053/95000000 m is strictly positive,
N = T = 0, the anchor carries nothing, and the shoe is inactive. Every one of
the six trials with the rest active is rejected at the rest (s·R from −16.08
to −99.18 N), and the five other released trials at the shoe. At positive
pressure the same stop would be pressed, not lifted.

## Departures from the brief

The brief named "O1-VAC with a small lateral load: rest active, shoe
sticking". With these constants no small lateral load sticks: the vacuum's
contraction alone needs 235 N of shoe force against μN = 29.75 N. The stick
case therefore uses a lateral load (240 N) that nearly balances the
contraction, and the sliding case a larger one (512 N). F2B-VAC-SLIDE-NEG, the
small-load case, was added beyond the brief's three, because it shows the
pressure alone driving the slip.

The brief's cases follow O-1's bearing sense, under which the rest lifts only
under pressure growth (F2B-LIFT). DEL-04-01 names F-2b as a one-way stop that
lifts off under vacuum; F2B-VAC-LIFT, added after the refutation, covers that
by reversing the rest's bearing sense, as stated above.

## What each record holds

`references.json` has, per case: the inputs (p, ε_p, Px, Pz, μ) and primitive
loads; the rest's bearing sense s; the states and β; `assertion` and standing; the deciding quantities
with their sides; N and T; the displacement and rotation of every node; the
anchor's reaction (support-on-pipe, from global balance, the pressure loads
being self-equilibrated) and both supports' signed reactions; u_free(S); and
`enumeration`, all twelve combinations with verdict and deciding quantities.

## What is not established

- **No product comparison.** DEL-04-01 REQ-016 states that today a case whose
  sticking or sliding friction support takes its normal from a support that
  is not a base restraint is not established, with the reason
  `friction normal source is not a base restraint`. These references give
  the exact outcome a confirmation would be judged against, not the product's
  present standing, and no expected product standing is asserted.
- **The released cases' standing** (F2B-LIFT and F2B-VAC-LIFT) rests on
  `friction_one_way_normal`'s decided reading of DEL-04-04's state-law
  parenthesis: the source's release is established first, by strict
  separation, and a friction support whose source is established released is
  inactive. Under the literal text of DEL-04-04's admissibility confirmation
  ("a friction normal derived from a reaction, which must be established as
  nonzero") a zero derived normal is not established and these cases would be
  unconfirmed. The separation and the zero shoe force are the same under both.
- **The pressure formulation** relied on is O-1's: pressure as the uniform
  eigenstrain ε_p, whose stress-free field is the homothetic expansion. Both
  formulations share that reading, and the arc's flexibility definition
  (k on bending, axial unmodified, no shear) from T4-I7 as `rt_a3_nonlinear`
  relies on it. Wall end actions and the wall force N_w are not published.
- **With friction**, a strictly admissible state is one admissible state; the
  enumeration shows it is the only one for these loads.
- No near-threshold or boundary case is given in this set.

## Reproduce

```sh
python3 -I -B generators/rt_a3_friction_pressure_reference.py            # check frozen bytes
python3 -I -B generators/rt_a3_friction_pressure_reference.py --summary  # cases and margins
python3 -I -B generators/rt_a3_friction_pressure_reference.py --write    # rewrite on purpose
shasum -a 256 -c SHA256SUMS
```

A run takes about ten seconds. `SHA256SUMS` covers this README, the generator
and `references.json`. Resolve a disagreement against the mechanics above;
never by matching a product output.
