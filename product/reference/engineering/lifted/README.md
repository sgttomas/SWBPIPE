# Solving with one lifted rest omitted

DEL-02-03 (d) supplies DEL-03-06. The inputs are invented, with
[shared provenance](../README.md). Copy only `generate.py` into an empty
directory and run `python3 -I -B generate.py`. It uses the Python standard
library, reads no files and writes `expected.json`. Require byte-for-byte
reproduction. Apply PRD/CON-02 to each solved value and require the
complete set of states together in each case.

## Three arms and a common fixed root

The origin is fixed in all six degrees of freedom. Run a straight
Euler–Bernoulli pipe with the stated section from there to each named tip.
Use the exact route with no pressure or other actions beyond the listed
point forces and contacts. Model +Y is up. The forces P and R are the
external and contact forces **on the pipe** along +Y. The opposite of R
acts on the support. A and B are rests under the pipe. C is a stop with
initial clearance g below it. Each contact has its own finite stiffness k.
The input tuples list kind, XYZ tip coordinates in m, initial clearance
in m and active rate in N/m.

For each tip, the arm's transverse stiffness K = 3EI/L³ follows from
integrating the moment of the tip load twice with zero root movement and
slope. I = π(OD⁴ − ID⁴)/64. Free motion is y = P/K. If that would put
the tip below −g, the unilateral law R = −k(y + g) and Ky = P + R give
y = (P − kg)/(K + k). Otherwise R = 0. The fixed root keeps the arms
independent.

1. Solve `source`. A lifts, B rests and C stays open.
2. Solve `target` with A left out by identity. Its motion is free and it
   has no load row. B lifts and C closes under this case's own loads.
3. Solve `own` with exactly the target forces and both rests available.
   A now bears load. Its displacement changes by more than the physical
   effect margin under PRD/CON-02.

DL-18 distinguishes the historical held-status method in
`validation/references/op_mf_held_status/README.md` at `a47e75ffc9`.
Here freezing the source states is a deliberately wrong calculation.
B would exert tension and C would remain open. Each changes a target
movement beyond the allowed error. No historical values enter the model.
