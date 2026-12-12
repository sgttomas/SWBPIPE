# Friction support whose normal is a lift-off support's reaction

Lift-off twins of three cases of `validation/references/friction_one_way_normal`:
STICK, SLIDE-POS-B and LIFT-0. The rest at S is a **lift-off** support
(contact on a positive reaction) instead of a one-way support, and the friction
shoe at S takes its normal from it.

DEL-04-04 gives a one-way and a lift-off support the same state, the same
state-switched test and the same role as a friction normal source ("a one-way
or lift-off support named on its own translational degree of freedom (N = s·R
while that support is active and s·R > 0, its bearing sense s, else +0)"). The
twins' values are therefore identical to the one-way cases' by construction.
The generator solves both models and asserts that identity, record for
record, and also asserts the exact values the one-way package's README prints.

Governing text:
- `execution/PKG-04/DEL-04-04/ScopeOfWork.md`: state names, the state-switched
  test, the friction law, the friction normal source, the admissibility
  confirmation (REQ-013).
- `execution/PKG-04/DEL-04-01/ScopeOfWork.md` REQ-016.

**Status: candidate frozen references, derived by their author.** They
survived an independent refutation (no mechanical solution refuted); the
relabelling of rejected trials below, made after it in answer to its
findings, survived a bounded refutation and changes no value. No product comparison has been made. Self-consistency establishes
no product conformance, acceptance or release.

**Refutation records.** Both sit outside `SHA256SUMS`. `REFUTATION.md`, beside
this README, is the first independent refutation; it examined this package at
commit `9a162b5486` of this package's branch (`39dc4e63d1` on the deriving
branch, the same bytes). `../rt_a3_friction_pressure/REFUTATION_ADDITION.md`,
in the pressure package, is the bounded refutation of the relabelling in all
three packages; it examined this one at `88e20844de` (`5df5db49a7` there). The
digests they cite are of those revisions. A later commit (`e3333d55e5`)
aligned the status and the labels text of the three packages and changed no
value, so this package's `SHA256SUMS` now differs from the digests they cite;
the commits named hold the bytes each record examined.

## Independence

`generators/friction_lift_off_normal_reference.py` uses only the Python
standard library. It reads, imports and runs no product code, product output,
fixture or schema, and reads no file but the ones it writes. Its author read no
product code: the inputs were the two scopes above and, for form and constants
only, the frozen packages `kd5_nonlinear`, `friction_one_way_normal`,
`rt_a3_nonlinear` and `w16_nonlinear_motion`. The printed values it asserts
are copied from `friction_one_way_normal/README.md`; the generator does not
read that file.

There are no product request documents here. The consumer tests' author
writes them.

## Model and constants (friction_one_way_normal's)

| Item | Value |
|---|---|
| Nodes | A(0,0,0), B(0,0,3), S(2,0,3) m |
| Members | `riser` A→B (h = 3 m), `run` B→S (a = 2 m) |
| Anchor | A, all six DOF |
| Lift-off support | `rest S`: at S on UZ, contact on a positive reaction (s = +1); ground at u_z = 0 |
| Friction support | `shoe S`: at S on UX, μ = 3/8, normal source `rest S` |
| Section | Annulus D = 1/4 m, t = 1/64 m, zero allowances: A = 15π/4096 m², I = 1695π/67108864 m⁴, J = 2I |
| Material | E = 2·10¹¹ Pa, ν = 1/4 (nothing twists) |
| Shear model | `euler_bernoulli` |
| Loads | Gx at B; Px, Pz at S; nodal forces only |

EI = 82763671875π/16384 N·m² and EA = 732421875π N. Both formulations work
with the π-free parts A/π and I/π: reactions are exact rationals and every
displacement, rotation and flexibility is printed as an exact rational divided
by π. `value` is the binary64 nearest, decided by a rational enclosure of π
(Machin's formula with alternating-series remainders).

## Two formulations

- **A, the force method.** The flexibility on (B_x, S_x, S_z) of the frame
  rooted at A, by unit-load integrals written out by hand:
  f(Bx,Bx) = f(Bx,Sx) = h³/(3EI); f(Bx,Sz) = f(Sx,Sz) = −a h²/(2EI);
  f(Sx,Sx) = h³/(3EI) + a/EA; f(Sz,Sz) = (a³/3 + a²h)/EI + h/EA. The
  generator asserts f_xx, f_xz and f_zz at S against the values the one-way
  README prints.
- **B, direct stiffness.** 12×12 Euler–Bernoulli frame elements in exact
  rationals, assembled; each state a prescribed value or a coupled sliding
  force T = −d·μ·s·R_rest; exact Gauss–Jordan elimination.

A and B agree exactly at every support DOF of every one of the eight
combinations (lift-off active or inactive; shoe inactive, stick, slide+ or
slide−). B's unit-load responses equal A's flexibilities.

**The strict law** (DEL-04-04; DEL-04-01 REQ-016):

| State | Established when |
|---|---|
| lift-off active | u_z(S) = 0 and contact s·R > 0 |
| lift-off inactive | R = 0 and separation s·u_z(S) > 0 |
| shoe stick | the rest is active, u_x(S) = 0 and μN − \|T\| > 0, N = s·R |
| shoe slide d | the rest is active, T = −d·μ·N and d·u_x(S) > 0 |
| shoe inactive | the rest is established released, and T = 0 |

The rest is established first and the shoe is read from it, as the one-way
package's decided reading provides. Two predicates, written separately, agree
on every combination.

**Rejected trials.** DEL-04-04 gives the physical normal N = s·R while the
source is active and s·R > 0, and +0 otherwise. A trial that assumes the rest
active, where the solve gives s·R ≤ 0, is rejected at the rest; its row reports
the signed value as `signed trial source reaction s*R_source (not > 0, so the
physical N is +0)`, and a stick trial's margin with it as `signed trial stick
margin mu*(s*R_source) - |T| (the physical N is +0)`, not as N or as the stick margin. The values are
the trials' own; no admitted value depends on them. (The one-way package's records are not changed; the identity
check compares this generator's own one-way and lift-off records.)

## Cases

| Case | Loads (N) | States (lift-off / shoe) | N (N) | T (N) | Deciding margin |
|---|---|---|---|---|---|
| STICK-LIFT-OFF | Gx 2000; Pz −10000 | active / stick | 207018674458000/20691869929 (10004.83) | −41220587520000/20691869929 (−1992.12) | μN − \|T\| = 36411415401750/20691869929 (1759.70) |
| SLIDE-POS-B-LIFT-OFF | Gx 8000; Pz −10000 | active / slide+ | 10758074000/887801 (12117.66) | −4034277750/887801 = −μN | slip u_x(S) = 464735333836/(195940455078125π) m (7.550e-4) |
| LIFT-0-LIFT-OFF | Pz +2000 | inactive / inactive | 0 | 0 | separation 11550608/(1986328125π) m (1.851e-3) |

In each case exactly one of the eight combinations is strictly admissible,
and no combination is weakly admissible. In LIFT-0 the free cantilever's
displacement at S is asserted against the closed form u = f·P.

**Identity.** For each case the generator builds the whole record (states,
deciding quantities, every displacement and rotation, every reaction, and the
enumeration of the eight combinations) for the lift-off model and for the
one-way model, and asserts the two records equal. It asserts N and T of STICK
and SLIDE-POS-B, and u_x(S) of SLIDE-POS-B, against the one-way README's
printed exact values.

## What each record holds

`references.json` has, per case: `twin of`, the inputs and primitive loads,
N and T, the states, `assertion`, the standing, the deciding quantities with
their sides, every nodal displacement and rotation, the anchor's reaction and
each nonlinear support's signed reaction, and `enumeration`.

## What is not established

- **No product comparison.** DEL-04-01 REQ-016 states that a case whose
  sticking or sliding friction support takes its normal from a support that
  is not a base restraint is not established today
  (`friction normal source is not a base restraint`), and it lists a lift-off
  support and a lift-off normal source among the confirmations not yet built.
  These references give the exact outcome a confirmation would be judged
  against, not the product's present standing.
- **LIFT-0's standing** rests on the one-way package's decided reading of the
  state-law parenthesis (a friction support whose source is established as
  released is inactive). Under the literal reading of today's text named
  there, a zero derived normal is not established as nonzero and LIFT-0 would
  be unconfirmed. The twin inherits that reading unchanged.
- **With friction**, a strictly admissible state is one admissible state; the
  enumeration shows it is the only one for these loads.
- The one-way package's other cases, boundary witnesses, near-threshold pairs
  and negative controls are not twinned here.

## Reproduce

```sh
python3 -I -B generators/friction_lift_off_normal_reference.py            # check frozen bytes
python3 -I -B generators/friction_lift_off_normal_reference.py --summary  # cases and margins
python3 -I -B generators/friction_lift_off_normal_reference.py --write    # rewrite on purpose
shasum -a 256 -c SHA256SUMS
```

`SHA256SUMS` covers this README, the generator and `references.json`.
Resolve a disagreement against the mechanics above; never by matching a
product output.
