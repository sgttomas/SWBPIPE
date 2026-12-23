# One weight basis for gravity, inertia and audit

[Data provenance](../README.md#provenance) applies to every record.

DEL-02-04 (b) and the weight, centre of gravity and generated balances
of (g), for DEL-03-07 and DEL-05-05. Copy only `generate.py` into an empty
directory. Run `python3 -I -B generate.py` there to write `expected.json`.
The generator uses the standard library and reads no files. All inputs
are invented. Every comparison uses PRD/CON-02.

## Reading the example

A single nominal straight AB cantilever carries a lumped component at B.
A is fixed, with no support that can change state. Use the exact route,
without pressure or thermal loading. Each chosen bare source defines a
model. Each model has four forms, empty, operating fills light and heavy,
and a test fill. These are mechanical load cases using the specified
contents, with test pressure and temperature exercised separately in
the conditions package. For each form compare gravity alone, equivalent
static seismic alone and both together. Read the identical results for
the imported `mass` and `force` models from `mass_and_force`, and the
alternative chosen from the wall dimensions and density from `section`.
The imported values conflict with the wall in all three models.

In the generator, WALL gives inner radius and outer radius in m followed
by density in kg/m³. Each layer gives thickness in m and density in kg/m³.
The component at B is a mass in kg. Up is −Y and the seismic acceleration
is along +Z.

All positions and loads use model XYZ. Each entry in `applied_YZ_N`
gives a force on the pipe with zero X component at the corresponding
`point_X_m` on the X axis and zero free couple. AB's summed line
intensity is an alternative representation of its distributed sources.
Count them once. The anchor reaction on the pipe is also the support
force sum. Its right-hand couple is at A. Both moment sums are at Q.

## Calculation

For the force import divide by the recorded g to obtain mass per metre.
For the section use π times the difference of squared radii times density.
Use that same annulus formula for the lining inside the wall, coating
outside the wall and insulation outside the coating. Fill just the clear
bore inside the lining. Multiply each linear mass by length. The component
is already a mass. Multiplying each mass by g gives its plan weight. Divide
the sum of mass times position by total mass to obtain the centre of gravity.

The direction of gravity opposes up. The seismic input is the signed
equivalent force per unit mass applied to the pipe. For either or both
multiply each mass by the case acceleration. Uniform distributed loads act
at midspan. With total mass m and first mass moment H about A, the reaction
opposes the net force and its couple is `(0, H a_z, −H a_y)`. The generator
takes moments of the applied loads about Q from the first moment and
transfers the reaction separately to Q, checking equilibrium.

The controls resolve both competing bare choices, add both, misuse the
conversion, change fill, exchange the lining and coating specifications,
remove each layer with geometry recomputed and omit or double each mass
at fixed geometry. They omit, reverse and duplicate each active acceleration
in turn. Each variant must move a signed support force by the PRD/CON-02
physical effect measure. Pairwise weights and centres and using A in
place of Q must also be distinguishable beyond the applicable error.
