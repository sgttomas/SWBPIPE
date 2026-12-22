# Applied point loads, eccentricity and a free couple

DEL-02-04 (g), applied side for DEL-03-09. Run `python3 -I -B generate.py`
in an empty directory containing only that script. It reads no files.
Use PRD CON-02 in full on `expected.json`, with source and node identities
exact. All vectors are in model XYZ order. Forces and free couples are on
the pipe, moments use the right-hand rule and coordinates are undeformed.
See [provenance](../README.md) and [the interior load](../span/README.md).

The model has three straight members joined rigidly, no distributed loads
and one clamp at A. The eccentricity is the path CD. Each source entry
gives the original application point, force and applied free couple.
Compute its moment about P by adding (position − P) × force to the free
couple. Sum the forces and these moments. Independently balance the
cantilever at A to get the reaction and clamp couple, then transport that
reaction to P. The two sides have opposite signs.

Moving the D force to C removes (0,1,0) × (60,−250,130) = (130,0,−60)
N·m. The second case adds this to the original couple. Both sums now agree
case to case, yet every source identity changes and the point and couple
differ measurably. Check each source before totals. The edited case changes
one force under the original identities. The generator tests all these
distinctions and reverses, omits and duplicates each contribution, including
the free couple. It also tests the wrong moment origin.
