# Cancellation in two independent beam solves

DEL-02-04 (j), REQ-018 and VER-014. Copy only `generate.py` to an empty
directory and run `python3 -I -B generate.py`. It reads no files. The
invented model records and responses are in `expected.json`. Use PRD
CON-02 in full. The positive and negative residuals are separate solves.
The two orders in each case have identical answers. Use all original loads,
including the three distinct identical loads on each member. The order
arrays describe assembly contributions at B, never additional loads.

All pipes run along +X from A at the origin. No body loads. The only
bending plane is XY. Components are in model axes with right-hand moments
and section rotations. R denotes reactions on the pipe, F and M at member
ends are actions **on** the member at its first (i) and last (j) node.
At B without a member prefix, F and M are net assembled loads. Use the
nominal annulus with second moment π(D⁴ − (D − 2t)⁴)/64.

* **Tip.** For the ordered forces at B let P be their exact sum. At x the
  bending moment is P(L − x). Integrate curvature M/EI once for the tip
  rotation PL²/(2EI) and again for translation PL³/(3EI). Force and moment
  balance about A give the two opposite reactions.
* **Joint.** Clamp A and C and hold all B translations. For one uniform
  load q the equivalent forces are qL/2 each by symmetry. With s = x/L,
  the unit end rotations give deflections Ls(1−s)² and −Ls²(1−s).
  Integrating q times these functions gives +qL²/12 and −qL²/12. Thus AB
  contributes −10⁸⁰ and BC +10⁸⁰ N·m at B. They cancel before the small
  couple M rotates the joint. Twice differentiating the same shapes gives
  resisting moments 4EIθ/L at B and 2EIθ/L at the fixed end on each span.
  The balancing shear pair is ±6EIθ/L². Hence θ = ML/(8EI). Subtract the
  equivalent loads from these stiffness actions to get end actions.
  B is end j on AB and end i on BC. Each span carries half of the residual M.
  A virtual unit rotation at B gives end curvature of magnitude 4/L
  there, so the two spans together do internal work 2(4EIθ/L). The
  generator checks this against the applied couple.
  As an independent equilibrium check the two exact member moments at B
  sum to M. Their rounded individual values cannot preserve that sum.

The generator compares the ordered sum, opposite terms first and net alone
in exact arithmetic. It drops M or P and separately perturbs one opposing
moment by one part in 10¹⁵. Each wrong rotation must miss at its own
original case scale. The only compared rotation in either case is at B.
Forces and moments never enter the rotation scale. The generator also
checks the published load identities and order separately from the sums.
The internal arithmetic checks and exact file reproduction set no product
tolerance. See [provenance](../README.md).
