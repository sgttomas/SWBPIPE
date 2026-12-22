# Starting positions, occasional loads and offset reactions

DEL-02-03 (c, i) and DEL-02-04 (g). Copy only `generate.py` into an empty
directory. Run `python3 -I -B generate.py` there. It reads no files.
Compare `expected.json` under PRD CON-02 in full. The three cases share
one invented model. See [provenance](../README.md).

Use five straight nominal Euler–Bernoulli pipes, from clamp A to the tips
defined by the offsets. Use the exact route with no pressure, weight or
thermal effects. All forces act on the pipe. Coordinates, translations
and forces are in model XYZ, with right-handed moments. The snubber
local components use e1 along its direction, e3 along e1 × up, each
normalized, then e2 = e3 × e1. A snubber applies no free couple. Its
moment about P is (tip − P) × reaction, once per snubber.

The gap, rest and friction shoe face outward along their respective arms.
Only the gap has clearance. Friction is enabled. Their outward axial
loads cause extension PL/EA and keep all three clear. Their states and
both snubber states together form one admitted reading.

For B and C let D be the diagonal flexibility with axial entry L/EA and
two transverse entries L³/(3EI), from integrating axial strain and bending
curvature under a tip force. In a marked case use ordinary force F alone
for starting position DF. For occasional force Q and signed snubber force
r along unit n, the additional movement is D(Q + rn). Its projection on n
equals −r/k, zero for the rigid device. Therefore

    r = −(n · DQ) / (n · Dn + 1/k).

The reverse case has its own ordinary loads and starting positions. With
no marking each tip moves freely under F + Q. The generator separately
tests no device, zero starting position, nearest-axis substitution and
replacing finite stiffness by a rigid restraint.

For the balance, transfer net tip loads to A to derive the clamp reaction
and couple. Translate that reaction to P and sum the supports. Separately
sum the original applied forces and their moments at P. Both pairs must
cancel. Reversing, removing or counting either snubber twice, or measuring
its moment about A, must be detectable. The directions and both load
families also supply the combination checks.
