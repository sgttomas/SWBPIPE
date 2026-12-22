# Inclined restraints in mixed models

[Data provenance](../README.md#provenance) applies to every record.

This package supplies DEL-02-03 (i) and DEL-03-04 VER-003, VER-015 and
VER-017. The acting snubber is a separate comparison. Every row here uses
PRD CON-02 in full. Each model has one case, `static`, on the exact route.
In an empty directory with only `generate.py`, run
`python3 -I -B generate.py`. It uses Python's standard library, reads no
files and writes `expected.json`. All inputs are invented. The four
direction vectors in `range` repeat the original `direction_policy`
inputs from the independent `skew_restraints` generator. No results from
that package enter this calculation.

## Reading the models

Use the stated circular pipe, one straight Euler–Bernoulli member of length
L per arm, with the common fully fixed hub O at the origin. All other ends
are free except as stated. No pressure, initial strain, weight or other
loads act. Motion and support actions are vectors in model XYZ, with +Y up.
Forces in N and moments in N·m are **support on pipe** at the named node.
Negate both for pipe on support. A positive moment or rotation follows the
right-hand rule. Translations are in m, rotations in rad, rates in N/m.
Local components are dot products on the unit direction n, the normalized
projection of up across n, then their cross product. For the parallel
C arm of the mixed models use +X as the second axis. The hub uses XYZ.

Each `mixed` key names a different four-arm model. B lies on +X.
`mixed_B_applied_N` and that row's `applied_Nm` act at B. Each B support
has its input beside its result. The other arms C, D and E in `arms` are
common to every mixed model. Their listed axes are both arm directions
and contact normals. Each has the same rates, gap where applicable and
friction coefficient as its corresponding B model. Its axial tip force
opens contact, giving positive normal displacement, zero reaction and the
stated state. All variable states on B and these three arms together are
the one admitted state combination. Friction acts. All springs and hangers
act as designed. The unmarked snubber is rigid when engaged but here does
nothing. The unmarked case checks that removing it changes no tip movement.

## Derivation

For the arm pointing along X, a tip resultant Q gives displacement
`u = C Q`, where `C = diag(1/KA, 1/KB, 1/KB)`, `KA = EA/L` and
`KB = 3EI/L³`. The annulus has area `π(D²−d²)/4` and second moment
`π(D⁴−d⁴)/64`. For an arm pointing along unit a, permute the axial entry
accordingly. Bending rotation is `3(a × u)/(2L)` by integration of the
linear bending diagram. A transmitted torque adds `TL/(GJ)` about a,
with `J = 2I` and `G = E/[2(1+ν)]`. The B anchor alone receives an
applied torque. The generator checks both transverse rotations separately
by integrating the triangular moment diagram from the reaction at O.
Its area divided by EI gives −L/(2EI) times each root reaction moment.
The anchor restrains all six movements, so its direction
sets its reporting axes. Equilibrium gives the hub reaction from the
negative sum of the resultant arm loads and their moments about O.

For applied force P and reaction R use `Q = P + R`.

* A guide permits only translation along n and leaves rotations free.
  With `K = C⁻¹`, `u = n (n·P)/(n·Kn)`, hence `R = Ku − P`.
* A bilateral line stop prescribes `n·u = s` along its own direction.
  Solve `Σⱼ (nᵢ·C nⱼ) rⱼ = sᵢ − nᵢ·C P` in one or two unknowns.
  The separate reactions are `rⱼ nⱼ`. In `imposed`, s moves the inclined
  stop itself. In `prescribed`, an independent X translation at the same
  node accompanies the stationary stop.
* Write z for `n·u`. The normal force is `N = cold − k(z + clearance)`
  with absent terms zero. A gap or rest requires positive N on this
  branch. A holding shoe also applies `−kt(u − z n)`. Set
  `H = (K + kt I)⁻¹`. Projecting equilibrium gives
  `z = [n·H P + (cold − k clearance) n·H n] / [1 + (k − kt)n·H n]`.
  The script checks compression and strict stick inside the friction cone.
  The same formula with zero tangential rate gives a linear spring,
  a variable spring with cold force or a constant-effort hanger (zero k).

Each acting inclined restraint is removed and independently aligned to its
unique closest signed axis. Both paired stops are challenged individually.
Both imposed movements are separately zeroed. The generator requires a
changed translation by the CON-02 physical-effect measure, using the
original case scale including the translations of the three other arms.
For the fixed anchor, alignment changes the local moment components
while the restraint stays fixed. These variants are checks only.

## Exceptional input ranges

Each `range` row is a single +Z arm with one line stop at B. Keep the
original direction d, including subnormal components. For its stated
point load P, the scalar reaction multiplying d is `−(d·C P)/(d·C d)`.
Rational arithmetic evaluates that quotient without squaring the
direction in floating point. The inputs superpose a normal load and a
compatible load, axial in the first three examples and transverse in
the last. The generator checks that their sum and the reaction are
exactly representable and that the compatible load alone reaches O.
These checks precede formatting. The original directions and applied
forces keep binary64 precision. Ordinary-sized reactions print to 13
significant digits, so the exact X reaction in `range_max_finite` rounds
from 1023.9999999999999 N to 1024 N in the file.

The separate `overflow` model has arms B and C on +X and −X. Enter both
axial point forces at each tip individually. Each is of magnitude 2¹⁰²³ N.
Their sum at that node exceeds binary64. Two line stops along (2, ±1, 0)
constrain X and Y. Transverse equilibrium in Y requires equal multipliers.
Axial equilibrium makes each multiplier minus one quarter of the signed
axial sum. The generator checks the split in integers. Each individual
reaction and local component is finite. The axial loads oppose each
other across the model and never enter either member. The two +Z tip
forces give a nonzero bending response and equal and opposite root
moments. This is a separate formation example. Replaying the historical
tiny-load input and exercising admission belong to DEL-03-04.
