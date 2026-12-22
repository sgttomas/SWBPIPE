# Wind on two exposed runs

[Data provenance](../README.md#provenance) applies to every record.

DEL-02-04 (a) and the generated wind balance of (g), for DEL-03-07.
Copy only `generate.py` into an empty directory and run
`python3 -I -B generate.py` there. It needs just the standard library,
reads no files and writes `expected.json`. Every input is invented.
PRD/CON-02 applies throughout, including generated quantities.

Use one fixed anchor A and rigid joints B and C in the straight pipe
chain AB, BC, CD. The nominal section is bare, empty and unpressurized.
Use the exact route without pressure. The input coordinates and signed
up vector in each case are in model XYZ. No support can change state.
Both cases apply weight and wind. The applied and support loads act on
the pipe. A positive moment follows the right hand about its indicated axis.

For a pipe with endpoints i and j, let L be its length and r its midpoint.
Weight per metre is minus the bare mass per metre times g times up.
Only AB and CD are exposed. Each lies wholly at one entered elevation
`r · up`. No interpolation or exposed-layer diameter choice enters.
Wind force per metre in +Z is pressure there times shape factor times
outside diameter. Integrating each uniform vector q gives `F = L q` at r,
with zero free couple. Its moment about Q is `(r − Q) × F`.

Equilibrium gives the anchor force opposite the sum of the forces and its
couple opposite the sum of their moments about A. Move that reaction to Q
by adding `(A − Q) × F_anchor` to the couple. The two sums about Q must cancel.

The generator checks each case against every constant entered pressure,
and against reversing up or fixing it to +Z separately for elevation and
gravity. Each changes a signed anchor component by at least the physical
effect measure of PRD/CON-02. Even a constant chosen between entries to
match the net force would give the wrong moment. The two exposed runs
have unequal pressures and distinct centroids.
