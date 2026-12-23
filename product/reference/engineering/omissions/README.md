# Omitted supports in sums and extrema

DEL-02-04 (e, f) applies DL-73 to DEL-02-03 (d, e, f). Copy just `generate.py` into
an empty directory and run `python3 -I -B generate.py` there. It reads no
files. Compare `expected.json` byte for byte. The full
[engineering check](../README.md) also reconciles the original case and
support identities, states and reactions across independently generated
sets. See [provenance](../README.md).

Use PRD CON-02 in full for numerical comparisons. Check state, identity,
participation and source separately. An extreme must equal its own
governing reading exactly. Forces act on the pipe in model axes. Positive
moments follow the right-hand rule. Each block is a separate comparison
at one support and point. Never combine across models or supports.

## Original case inputs

The `originals_Fy_N` block gives the signed Y reaction in N.

* In [springs](../springs/README.md), the maintenance case leaves L2, V2
  and C2 out. The reversed case leaves L1, V1 and C1 out. Each companion
  case locks that support at installation. A rigid lock keeps the tip at
  zero displacement without spring or cold force. Its reaction is the
  negative of the applied tip force. Subtract maintenance from reversed
  at each identity, then use the same factors for absolute sum and SRSS.
  The envelope of these two cases must give the locked reading at both
  bounds. The omitted case contributes no reading.
* In [lifted](../lifted/README.md), source lifts rest A. This solved
  case gives a genuine zero. Target omits A because of source. Under the
  same downward force P in own, the rest engages. With beam stiffness
  K = 3EI/L³ and rest rate k, equilibrium gives displacement P/(K+k)
  and upward reaction −kP/(K+k). The arm is 1 m long. The script uses
  the original annulus and modulus and prints the reaction to 14 significant
  digits. Subtract own from target. Pair target separately with own and
  with source to distinguish the bearing load, the actual zero and omission.

## Supplied force and moment columns

Block `S` supplies the same two components in both frames at interface S.
The first two columns are model Fy in N and Mz in N·m. With S directed
along +Y and +Y up, the fallback axis is +X. The local triad is therefore
+Y, +X, −Z. The next columns are local F1 and M3 in the same units.
Project each input before combining it. M3 reverses the sign of Mz in
signed rows. Absolute sum and SRSS give nonnegative values in both frames.
The worked loads on the rigid seat come from balancing a force P applied
at signed X offset x. Force equilibrium gives −P and moment equilibrium
about S gives −xP. These supplied rows exercise the two component rules
independently of a particular spring's rotational degrees of freedom.
B and D are solved cases with S deliberately left out. They have no
load field. Z is an unloaded lock with both readings present.

Each sum states its method and factors. Omitted terms contribute zero.
If no operand participates the result at S stays left out without values.
Otherwise the result participates even if its value is zero. An omission
path lists the intervening sums from outer to inner, ending at the
omitted case. For example B minus A gives −8 kN and +4 kN·m. Adding A
back gives eligible zeros in both frames. In the three weighted sums, A and C supply
opposing terms of magnitude 12 kN and 6 kN·m respectively in the force
and moment columns. The signed answers vanish, the absolute answers double
those magnitudes, and SRSS multiplies them by √2. B's factor of seven
must have no effect.

## Reading extrema and unavailable results

Each column of `bounds` lists [least, greatest], each entry a value
and its original source. The named operands trace nested sources.
The positive and negative pairs each have one eligible operand, so
inserting an artificial zero changes a bound. The envelope of both pairs
has different model force and moment sources at **both** ends. Its local
components share a source at each end. `mixed_by_frame` gives the two
[least, greatest] flags for model then local components. A nested empty
envelope supplies no candidate. A set with no eligible readings has no
bounds or governing source. `gaps` keeps excluded identities and reasons,
including the path through an inner envelope.

Each `automatic_inputs` list is a separate inventory available to an
automatic summary, independent of declared envelopes. The four invalid
entries represent separate conditions at S. A missing reading on an
otherwise solved case, a failed solve, an unformed combination and a
support absent from the model each prevent a requested sum or envelope
from forming. The generator tries each alongside A and B for all three
methods (factors +1 for A and B, −1 for the invalid entry) and a named
envelope over the same three operands. Each refusal also prevents a
dependent sum or envelope. The automatic summary still ranks available readings and
retains the specific reasons for every gap. For exact ties the file shows
the first governing source in inventory order. The local upper moment
in the full inventory ties between nested and absolute.
