# Stress parts, common stations and envelopes

[Data provenance](../README.md#provenance) applies to every record.

DEL-02-04 (d), and the stress quantities of (e) and (f). Two invented
single-member cantilevers give statically determinate cuts. The line has
two pressure cases, a pressure-free companion and an interior force.
The bend has a rotating section frame under a fixed tip couple.

Copy only `generate.py` to an empty directory outside the repository and run
`python3 -I -B generate.py` there. It reads no files, uses only the Python
standard library and writes `expected.json`. Compare that file byte for byte
with this set's file. Numbers are printed to 13 significant digits. The
inputs at the top of the script and the calculations below suffice to
reproduce them. All numerical comparisons use PRD CON-02. No existing
recorded value is released by these examples.

## How to read a row

The JSON names the cases and their loads, the combinations and their
factors, and the envelopes and their operands. Each table belongs to one of
these names. The `bend` case alone uses the quarter bend. Each member starts
at the fixed end i at the origin and ends at the free end j. Use linear
small-displacement Euler–Bernoulli bending, flexibility factor one and the
given material. There is no self-weight, imposed movement or thermal load.
Distances in `places_m` run along the centreline from i. At the force,
`before` means the limit from i and `after` the limit from j. End values
are the interior limits. Each cut gives the actions **on the i portion by
the j portion** in local axes, using `cut_columns_local`. A positive axial
force is tension. Positive moments follow the right-hand rule.

The `Pa` arrays follow `stress_columns_Pa` for each named basis. Normal
stress is tension-positive, including radial stress. Torsional stress is
positive for right-handed torque about local x pointing toward j. Shear,
bending and intensified bending are magnitudes. Each signed row appends a
separate wall membrane control. For every part, `greatest` indexes its
winning row, using signed order. A constant part gives `any` and the i row
supplies its value. For a declaration using greatest absolute magnitude,
keep the sign at the selected location. The only change of location is
bend torsion, given by `absolute_peak_override`.

**Location criterion.** Match the same member and section and a distance
within 0.008 m of the indicated winner, with the correct one-sided limit
at a jump. A constant permits any distance on the member. Apply the value
test at the reported place as well. This band excludes every competing
bending maximum and separates each combined winner from the operands'
winners. Envelope locations use their source's rule.

## Section calculation

Write b for the outer radius and a for the inside radius on the named
basis. The nominal wall is as entered. Subtract the mill tolerance and
corrosion allowance, both lengths, to obtain the reduced wall. Let
`A = π(b² − a²)` and `I = A(b² + a²)/4`. The following use the independent
[T4-U6 section basis](../../validation/references/t4_u6/README.md#basis)
and the [T4-U4b annulus shear derivation](../../validation/references/t4_u4b/README.md).
Their derivations identify the quantities. Neither package supplies data.

* The straight pipe is closed at its ends. The pressure thrust is
  `H = p π a_reduced²` on both bases. A free cut of the wall and fluid
  gives the axial force N excluding pressure. The wall carries `Nw = N + H`.
  The longitudinal pressure and axial parts are `H/A` and `N/A`. Add them
  once for the total. Separately divide Nw by A to check the wall membrane.
  The case `dry` removes only the pressure of A.
* For the Lamé field on each annulus the radial and hoop stresses are
  `C − D/r²` and `C + D/r²`. The radial tractions at a and b are −p and
  zero. Hence the bore values are −p radial and `p(b² + a²)/(b² − a²)`
  hoop. The bend is unpressurized.
* Outer-fibre bending is `b hypot(My,Mz)/I`. Multiply each signed moment by
  its entered directional factor before taking the norm for the intensified
  part. On the bend, y denotes the out-of-plane bending moment and z the
  in-plane one. Torsional shear is `Tb/(2I)`.
* Use peak transverse shear on the bore, on either radius perpendicular to
  the shear vector. In the Saint-Venant annulus field the radial component
  vanishes there. The circumferential component in magnitude is
  `hypot(Vy,Vz) [(3+2ν)b² + (1+2ν)a²] / [4(1+ν)I]`. This is the transverse
  part alone.

## Straight line and its two competing peaks

Use local x and z as given and y = z × x. For load columns N, F, q, P, T,
M and p, apply N and T along x at j. The transverse tip force F, full-span
uniform load q and point force P at distance h all act along
`y + 0.75 z` (components, without normalization). Apply the tip couple
`M (z − 0.75 y)`. With x now denoting distance, d = L − x, a free cut gives

```
Vy = F + q d + P [before the point]
Mz = M + F d + q d² / 2 + P max(h − x, 0)
Vz = 0.75 Vy                 My = −0.75 Mz
```

N and T are constant. For each algebraic sum first combine the signed
components, including the pressure. This is linear for all signed stresses.
Recover both bending magnitudes and shear from the resulting components.
In particular the equal torques cancel in the difference. For absolute sum
and root sum of squares (RSS), factor each operand's own value at that
distance, side and basis, then sum magnitudes or take the Euclidean norm.
Apply this to the total itself as well.

On each side of h, `dMz/dx = −Vy`. The script checks that at both ends of
each piece the smaller `Mz dVy/dx` exceeds the largest `Vy²`. Thus Mz has
the sign of the constant shear slope throughout, its magnitude is concave
and its square has strictly negative second derivative throughout. The
endpoint bound extends inside because a concave magnitude takes its minimum
at an endpoint and the square of affine shear takes its maximum there.
Both bending measures are constant multiples of that magnitude. A positive
weighted sum of the magnitudes, or a sum of their weighted squares, also has
a unique stationary maximum per piece here. Bracket each derivative zero
between the ends and bisect. `first` and `second` give both candidates.
For bisection the generator uses the negative derivative of the absolute
moment, or of half the squared RSS for that method. For example the
difference has `Vy = 1880 − 2000 (4 − x)` after the point,
so its second candidate is at 3.06 m. Both shear norms and their unsigned
combinations are convex on each piece, so the end and jump limits suffice
for shear. A governs on the j side of the jump and B on the i side.

## Quarter bend and checks

Take the centreline at angle θ as `R (sin θ, 1 − cos θ, 0)` for zero to
π/2. Local x follows the tangent and z is global Z. With only a tip couple
`(X,Y,Z)`, the moment vector is constant in model axes. Projection gives
`T = X cos θ + Y sin θ`, `My = −X sin θ + Y cos θ` and `Mz = Z`.
T increases from X to Y. My is positive and greatest where T vanishes,
at `atan2(−X,Y)`. This gives the sole interior maximum of both bending
measures. Force and pressure terms vanish.

The generator checks the winning values against the other extrema, band
boundaries, ends, both jump limits, quarter stations and operand maxima.
It checks the two shear sides, premature magnitudes, combining separate
maxima and reassembling unsigned totals. Omitting pressure, each factor or
either reduction must change a compared stress by at least a hundred times
the CON-02 error, using the original case scale.

Envelope arrays follow the nine stress columns. Each pair is least then
greatest, each entry `[Pa, source, place]`. Compare corresponding ends,
jump limits and each operand's reported member maximum, retaining its
location. Exact ties use the first source in model order. The outer
envelope is checked again over its flattened operands.
