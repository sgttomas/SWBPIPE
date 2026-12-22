# Point force inside a straight span

DEL-02-04 (i) and the interior application in (g). Copy only `generate.py`
to an empty directory and run `python3 -I -B generate.py`. It reads no
files. Compare both models in `expected.json` under PRD CON-02 in full.
[Provenance](../README.md) covers both.

In model axes fix A and leave B free. Apply the one force P along Y at
(a,0,0) with no couple or other load. R acts on the pipe. Positive rotation
is right-handed about Z. AB reports the action of the material to the
right on that to the left, in model axes, on the nominal section. A minus
after a station indicates the limit from smaller x, a plus from larger x.
Thus the shear and moment from equilibrium are P and P(a−x) before the
load, then both zero. R balances P and Pa. The free end translates with
the section at a, plus its rotation times (L−a). Integrating the moment
divided by EI from the clamp gives rotation Pa²/(2EI) and bending
translation Pa³/(3EI) at a. The rotation is that of the cross-section.

For the shear-deformable case add Pa/(G Aₛ) to translation. Here ν is zero
by design, so G = E/[2(1+ν)] = E/2. To derive the energy-equivalent area,
take polar coordinates on the section with y = r sin θ. Under unit shear
the two shear stresses are the cross-sectional gradient of

    φ = (−r³ + 3(R²+b²)r + 3R²b²/r) sin θ / (8I).

The field has zero curl (zero Poisson contraction), divergence −y/I
for longitudinal equilibrium and zero normal component at both radii
b and R. Integration by parts gives unit resultant along Y and
1/Aₛ = ∫|∇φ|² dA = ∫φ y/I dA. Integrating sin² over the circle gives
π and the remaining three radial primitives are those in the generator.
Only the length a carries shear. Suppressing this term must change the
tip displacement by the physical-effect measure. Removal and relocation
to either end must change both tip displacement and root moment.
