# Vectors, supplied reactions and named envelopes

DEL-02-04 (e, f). Copy only `generate.py` into an empty directory and run
`python3 -I -B generate.py`. It reads no files. Compare `expected.json`
under PRD CON-02 in full. Use [stress](../stress/README.md) for all nine
stress parts, sections, sides and peaks, and [conditions](../conditions/README.md)
for the test-minus-operating combination. See [provenance](../README.md).

## Beam

An invented straight nominal Euler–Bernoulli pipe starts fixed at A at
the origin and runs L along a = (0.6, 0.8, 0) to B. Use +Y up, no pressure
or other loads. The anchor direction is a, so the support frame and member
frame coincide. Local rows use the three axes in `frame` in order. XYZ rows
use model axes, as do translations and rotations. Read each vector as three
components followed by the magnitude. Tip force F and free couple T are
the two XYZ vectors in each input. Units are N, N·m, m and rad. Moments
and rotations follow the right-hand rule.

Both cuts give actions on the portion toward A by the portion toward B.
The i cut has F and T + L a × F. The j cut has F and T. The anchor acts
on the pipe oppositely to the i cut. Split each vector into projections
parallel and perpendicular to a. Integrating axial strain, bending curvature
and twist gives the free end values

    u = L F∥/(EA) + L³ F⊥/(3EI) + L²(T × a)/(2EI)
    θ = L(1+ν) T∥/(EI) + L T⊥/(EI) + L²(a × F)/(2EI).

Here A is metal area, I the annular second moment and GJ = EI/(1+ν).
For algebraic sums combine signed components then take their norm.
For absolute sums and RSS apply each factor and then take the sum of
absolute values or the Euclidean norm separately in every column of each
frame. The generator challenges premature norms, rotation of unsigned
rows and substitution of the other two methods.

## Supplied reactions

The script independently calculates the same cases as
[contact](../contact/README.md) and [snubber](../snubber/README.md).
For the inclined shoe use the local applied loads of slide and hold.
With hub stiffness H, the scalar normal reaction is minus the first
component times k/(H+k). Oppose the tangent load with the same ratio
limited by the friction cap divided by the tangent load magnitude.
Transform both reactions to XYZ with the shoe triad. N and T at C are
separate. For the two marked cases project each occasional force through
the tip flexibility D. Divide minus that projection by n·Dn plus the
device compliance to get the reaction along n. Use that reaction once at
B and once for the other device at C. Free couples are zero throughout.
Apply each named method to its two supplied rows with the listed factors.
The shared check compares these inputs to the separate physical packages.
Repeat on live rows when the corresponding cases become available.

## Arithmetic and source controls

The separate `large` examples are supplied anchor force components on the
pipe in model X at A, in N. Treat the listed operands as binary64. Multiplying
the spacing above 1 by 2⁵³ gives 2 N. The second sum cancels equal opposite
terms around 1 N. Exact rational arithmetic derives both. Dropping either
answer fails at that combination's scale. Keep the separate historical
constant-effort input for its own consumer.

An envelope takes each column separately. Each pair lists the low then
high [value, original source]. `mixed` gives the corresponding two flags
for the three components. Traverse the named operands for the source
chain. Ties use the first listed source here. The named envelope has a
governing zero at A in X and north controls only the upper Z force
component there. The outside case is excluded. A further envelope takes
this one and the combinations. No unsigned or mixed row implies a single
simultaneous load. In the supplied local normal and snubber rows, two
components tie at zero across every operand. Naming the first source for
those zeros can flag a mix even when the axial winner also attains each
zero. These flags describe the source choices in the table.

The six [spring](../springs/README.md) identities in `exclusions` are
deliberate omissions. Their cases have solutions and explicitly marked
states. Contrast them with east's actual zero. The
[omission comparisons](../omissions/README.md) use these same support
identities and a rest left out because of another case. Their supplied
seat inventories include separate missing readings, failed solves,
unformed combinations and absent supports.
