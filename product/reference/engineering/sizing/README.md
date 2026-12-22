# Sizing from a rigid load, then checking the selected hanger

DEL-02-03 (j) supplies DEL-03-10. The cases and hardware are invented
([shared provenance](../README.md)). In an empty directory containing
only `generate.py`, run `python3 -I -B generate.py`. The generator uses
the Python standard library and reads no files. Require `expected.json`
to match the committed file byte for byte. PRD/CON-02 covers the solved
quantities, travel and dimensionless variation. Require the full listed
states for each solve. The internal equilibrium check tests only the
derivation.

## Inputs

Each model is an Euler–Bernoulli cantilever from the fixed origin to H
along +X. Use the exact route, no pressure, and just the point loads in
`loads`. W represents point weights. O is a separate operating case.
Use the given signed components as complete case actions. The sole
candidate H is at the free tip, initially a constant-effort hanger acting
as designed. In `with_rest` split the member at its midpoint R and add
the stated finite-stiffness rest with zero clearance. Without R the
midpoint load is zero.

+Y is up. Positive H force acts on the pipe along the unit direction n
given in the model. The position of H is the signed projection of tip
movement on n. R reactions and midpoint movements are positive along +Y.
Reverse the force sign for pipe-on-support loads.

## Independent calculation

Let P be the midpoint load along +Y and T the dot product of the tip force
with n. The annular section has I = π(OD⁴ − ID⁴)/64. Integrating the
product of the bending moments for two transverse unit loads at x and z
along the arm gives the flexibility

    ∫₀ˣ (x − s)(z − s) ds / (EI) = x²(3z − x)/(6EI),   x ≤ z.

For loads at L/2 and L the midpoint, mutual and tip flexibilities are
a = c/8, b = 5c/16 and c = L³/(3EI). In the inclined models the section
is circular, P is zero and there is no rest, so only c in direction n
enters the solve. For the model with R, n is +Y.

With H supplying force F, and k the rest stiffness on the branch being
tried, midpoint movement u and hanger position y obey

    u = a(P − ku) + b(T + F)
    y = b(P − ku) + c(T + F).

A present rest engages only when u < 0. Otherwise use k = 0. Check both
branches and require exactly one admissible answer. A deliberately omitted
rest always uses k = 0 and has no load entry.

Eliminating u gives y = BP + C(T + F) with B = b/(1 + ak) and
C = c − bkB. Thus holding the hanger at y = 0 requires H₀ = −T − BP/C.
With cold force D and rate r the force becomes F = D − ry, giving
y = C(D − H₀)/(1 + Cr). Use the H₀ of the current case and branch
in this equation. For the model with a rest, the generator checks the
solution against the two original equations. Without a rest, the equal transverse
flexibilities also allow a check by calculating the two deflections first
and then projecting the resulting displacement onto n.

1. Solve W with H held rigid. Its reaction sets D for sizing and placement.
2. Apply D in W and O with r = 0. Travel is the range of the two signed
   positions, before the separately stated travel allowance.
3. Install the specified variable spring with cold force D and its stated
   rate. Solve W and O again. The selected variation is the range of
   these installed forces divided by D. The cold position in W is zero
   by construction. Check load band, stroke with allowance, and the
   variation against the invented request in `criteria`.

## Controls

* `inclined` and `vertical` differ only in n. Projection on the nearest
  model axis changes the rigid load by the PRD/CON-02 effect margin.
* `large` scales all forces, rates and E in the inclined case by 2⁴⁴.
  The rigid load is exactly 1600 × 2⁴⁴ N and travel is unchanged. The
  check rejects dropping that load or clipping it to 2⁵³ N.
* `own` and `dependent` use the same model. For the latter solve O first
  with the initial hanger and omit the lifted R in W alone. R also lifts
  in O with the sizing load and with the selection installed. In the
  own-support W case R bears load. The two rigid loads must differ by the
  physical-effect margin. Include R when finding the largest compared
  force in W. For all schedules check the installed position
  against the wrong constant-load position at that margin.
