# Component weight on a line with no corrosion allowance entered

DEL-02-04 (b), for the ordinary solve comparisons of DEL-03-02 and the
generated loads of DEL-03-07. [Data provenance](../README.md#provenance)
applies throughout. The invented inputs come from the
[seismic component weight generator](../../validation/references/seismic_component_weight/generators/scw_reference.py)
(`INPUTS` and the eight ordinary EX cases per geometry in `case_specs`).
The case names identify their counterparts there. This package has its
own inputs and results. It preserves those earlier examples unchanged.

Copy only `generate.py` to an empty directory and run
`python3 -I -B generate.py` there. It uses the Python standard library,
reads no files and writes `expected.json`. From the repository root run
`python3 -I -B product/reference/engineering/check.py component_weight`
to reproduce and compare the file in isolation. Every quantity uses
PRD/CON-02. No support can change state.

## Model and readings

Use the entered line with **nominal mechanical wall** explicitly marked
on each member, a 1.5 mm mill tolerance, no corrosion allowance field,
no pressure declaration or regions and Euler–Bernoulli bending.
DEL-03-11 REQ-004 distinguishes this from an earlier unmarked section
with no allowance, which uses the mill-reduced wall for mechanics and
metal. An explicit zero allowance would mask a lost mark.

A is at the origin. AB, BC and CD run consecutively along +X. The
member axes coincide with model XYZ. CANT fixes all six degrees of
freedom at A. FIXED also fixes all six at D. The remaining nodes are free.
All vectors use XYZ, with right-handed rotations and couples.
For every case the generator supplies

- `load` for each full-span intensity in N/m and the valve wrench at C,
  and `resultant.A` for their sum about A
- `motion` in m and rad at all four nodes
- `end` for actions **on the member** at its first (i) and last (j)
  node, and `support` for actions **on the line** at each anchor, in N
  and N·m. Axial tension gives negative Fx at i and positive Fx at j.

The comparison uses the marked pressureless request in both solver
modes, at both the value and typed entries. It reads movements, member
actions and support loads directly. It also recovers line intensities
from the two end forces, the valve wrench from the end actions meeting
at C and the applied resultant from anchor equilibrium. These last
readings check what reached the structure.

## Loads and section

For outside radius R, wall t and mill deduction m, the metal inner radius
is r = R − t and the contents radius is b = r + m. With insulation
thickness h, use the three densities in the model to form

    μ = π [ρ_m (R² − r²) + ρ_c b² + ρ_i ((R + h)² − R²)]
    A = π (R² − r²)     I = π (R⁴ − r⁴)/4     J = 2I
    G = E / (2 (1 + ν))

AB and CD carry q = μ g k. For weight k points down (−Z). For seismic
loading k holds the signed g-factors. The valve replaces the entire
distributed load of BC with F = W k at C and a couple offset × F.
W is an entered force even when seismic gravity changes to 10 m/s².
BC has three times the pipe EA, GJ and EI. In TWO the flange at B
is marked unconsumed, so AB retains its full distributed load and
ordinary stiffness. No flange force acts.

## Solution

First release D. Starting at D with a zero wrench, take moments and
forces from the right. The j action includes all loads to its right
and any load there, including the valve at C. Transport it to i, add
the uniform load acting at midspan and negate to obtain the i action.
The next member to the left carries the opposite action at its right end.

Integrate from the fixed A. For span length L, axial extension is
(N_j L + q_x L²/2)/EA and twist is T_j L/GJ. In the Y plane use
(shift, slope, moment) = (u_y, θ_z, M_z), in Z use (u_z, −θ_y, −M_y).
At distance d back from j the bending moment is M_j + F_j d + q d²/2,
where F_j and q act in the shift direction. Integrating curvature
and its first moment gives

    slope_j − slope_i = (M_j L + F_j L²/2 + q L³/6)/EI
    shift_j − shift_i = slope_i L + (M_j L²/2 + F_j L³/3 + q L⁴/8)/EI

For FIXED let a, b and c now denote the integrals along the whole
line of 1, distance to D and squared distance to D, each divided by
the local stiffness scale. End loads at D add F_x a/EA and T a/GJ to
the free extension and twist. In each bending plane they add

    [shift]     1  [ c  b ] [force ]
    [slope] =  ──  [ b  a ] [moment]
               EI

Solve these equations for the loads that cancel the free motion.
Repeat the member equilibrium and integration with these loads at D.
Check zero motion there and overall force and moment balance about A
using rational arithmetic with π to 49 decimal places. Round only the
published responses to binary64.

The generator checks the physical effect of changing only stiffness,
only metal mass, both together, the valve stiffness scale, and the
contents bore (including restoring the earlier allowance). It also
omits each distributed constituent, drops or doubles the valve force
and its couple, drops the offset, restores the BC line load with or
without the valve, and wrongly scales W with gravity. Each control
must separate a solved response by the physical-effect measure of
PRD/CON-02. Uniformly changing stiffness can leave forces unchanged,
so movements carry that check.
