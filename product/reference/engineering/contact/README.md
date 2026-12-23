# Contact, case choices and support axes

[Data provenance](../README.md#provenance) applies to every record.

This package covers DEL-02-03 (a), (b), (g) and (h). To reproduce it, copy
only [generate.py](generate.py) to an empty directory and run
`python3 -I -B generate.py` there. The generator uses the Python standard
library, reads no input files and writes [expected.json](expected.json).
Compare the files byte for byte. All models are invented. The calculations
start from geometry, properties, choices and applied loads in the script.
They use no previous case as an initial state.

## Reading the data

Take model inputs from the common `beam`, `contact` and `P_m` fields and
`models[model]`. Compare to `cases[model][case]`. The static, small-displacement
Euler–Bernoulli members have circular annular sections and identical length L.
Use the exact route with zero pressure, no weight, no thermal change and only
the listed point loads and couples. Forces and displacements in inputs and
sums are in model XYZ. Units are m, N, N·m and Pa. The Poisson ratio defines
the shear modulus for torsion. Contact stiffnesses are in N/m.

Every support row identifies one action **on the pipe** at the named node.
Positive force acts along the named axis, positive moment by the right-hand
rule. Reverse both vectors for the load on the support. Magnitudes are
Euclidean norms and do not change on reversal. `couple_Nm` is the free couple
at that support. `about_P_Nm` includes its force moment about P as well.
The model and local components describe the same action and count once.
Movement is translation in XYZ. The single `states` mapping in each case
is the whole admitted combination of final states. Compare the configuration
separately from contact. All solved values and states use PRD CON-02 in full.
The script rounds output to 13 significant digits and removes roundoff below
1e−10 at theoretical zeros. This formatting gives no comparison tolerance.

## Inclined contact and gap

The `inclined` and `gap` models have six straight arms from C to clamps
at C + Ld for each listed Cartesian unit direction d. Their common hub
rotates by zero under a force at C. Opposite arms cancel the moments from
a translation. For any Cartesian translation, two arms stretch and four
bend with both ends held against rotation. Thus the hub resists displacement
u with −Hu, where

    A = π (OD² − bore²) / 4
    I = π (OD⁴ − bore⁴) / 64
    H = 2 EA/L + 4 (12 EI/L³)

G in `gap` is a one-sided stop at C with the stated clearance g. In
`inclined`, shoe S at C comprises rest N with g = 0 and friction T taking
its normal load from N. Both rows use the same shoe frame. The direction
n is (2,3,6)/7, pointing out of the surface. For applied load F, write
f = F·n and v = F − fn. A compressive normal reaction of magnitude R gives
Hu·n = f + R and R = k max(0, −u·n − g), hence

    R = k max(0, −f − Hg) / (H + k)

Here k is the common normal and tangent stiffness. The tangent trial force
is −kv/(H+k) by equilibrium in the plane. With friction enabled and contact
present it acts elastically up to μR, then slides at that limit in the same
direction. On lift it vanishes. Solve u by dividing the applied force plus
the reactions by H. The generator substitutes u back into both contact laws.

The local load inputs to `inclined` are (−14000,6000,−8000) N for `slide`,
(−10500,−500,600) N for `hold` and (6000,2000,3000) N for `lift`.
`force_N` gives their XYZ equivalents. For each of G, N and T the script
checks a change of at least 100 times the original CON-02 allowance on a
force component when the bearing is aligned with the unique nearest axis
+Z, keeping the XYZ load fixed. The sliding case also compares against
clipping each of the two trial components independently to ±μR.
`contact(force, direction, gap, split)` computes the controls directly.
Use direction Z for the aligned control or the model direction with
`split=True` for the separate limits. Only the physical cases are targets.

## Confined friction and overrides

In `confined`, two cantilevers from the same fixed root extend to A and B.
Each tip has a bilateral stop along Z, a compliant rest along +Y and friction
along X supplied by that rest. The stop carries the entire Z load even when
it is nonzero. The only possible motion within the contact plane is along X.
These axis restraints have no entered local direction and use XYZ as their
recorded axes. IDs prefix each tip by N, T and Z respectively for the rest,
friction and stop.

The Y stiffness is 3EI/L³, giving the same normal calculation as above with
zero clearance and this stiffness in place of H. The X stiffness is EA/L.
Use that stiffness in the friction trial and clip the scalar to ±μR when
enabled. Each tip movement follows by dividing each net force component by
its corresponding stiffness, with Z movement exactly zero.

`on`, `off` and `override` use identical loads. Only TA changes from the
case choice in `override`. The script detects applying the override to both
or neither support, omitting the switch at each tip and dropping the normal
reaction. In `lift` the Y load at A reverses with friction enabled. Compare
`disabled in contact` as two facts, friction disabled and contact present.
DEL-03-03 leaves its display label open. Both lift and disabled contact
give zero tangential force at A. Only the latter retains the normal force.

## Directed frames and balance

The other models have a cantilever from fixed A to B along X. The `tip`
case applies F and a free couple M at B. The direction belongs to a rigid
line stop at B, except in `directed-anchor` where it belongs to the clamp
at A and there is no stop. Use the latter when directed anchors become
available. Undirected clamps use XYZ.

Normalize the direction to e1. Project signed up perpendicular to e1 and
normalize to e2. For parallel or antiparallel up take the first positive
Cartesian axis perpendicular to up, testing both X and Y fallback. Then
e3 = e1 × e2. The skew cases check this construction separately against
e1 = n, e2 = (−6,40,−18)/(7√40) and e3 = (−6,0,2)/√40 for +Y up.
Reversing up negates e2 and e3. Take the three dot products in that order
and reconstruct the model vector by summing the three basis multiples.

Let D be the diagonal tip flexibility (L/EA, L³/3EI, L³/3EI). The free
translation is w = DF + L²(M × X)/(2EI). The line stop reaction
B = −e1 (e1·w)/(e1·D e1) cancels its component along e1. For a free tip,
B = 0. Root force Q = −F − B and root couple (L X) × Q − M follow from
statics. Translate each free couple to P by adding (position − P) × force.
Compare both sums to the applied force and translated couple, equal in
magnitude and opposite in sense. The skew checks reject transposed axes,
a missing force arm, reversed sign and double counting. No support total
includes either representation twice.
