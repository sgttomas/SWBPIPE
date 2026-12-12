# Gap supports beside other nonlinear supports (G-2, G-MIX)

Invented exact references for the state of a gap support, alone with a
second gap (G-2) and beside a friction shoe on a one-way rest (G-MIX). They
give the state that DEL-04-04's law admits for every case, every deciding
quantity and margin exactly, and the displacements and reactions of that
state.

Governing text:
- `execution/PKG-04/DEL-04-04/ScopeOfWork.md`: the state names, the
  state-switched test, the friction law, the friction normal source, and the
  admissibility confirmation (REQ-013).
- `execution/PKG-04/DEL-04-01/ScopeOfWork.md` REQ-016: "An enclosure that
  touches its state's boundary does not establish that state."

**Status: candidate frozen references, derived by their author.** They
survived an independent refutation (no mechanical solution refuted); the
relabelling of rejected trials below, made after it in answer to its
findings, survived a bounded refutation and changes no value.
No product comparison has been made. Self-consistency establishes no product
conformance, acceptance or release.

**Refutation records.** Both sit outside `SHA256SUMS`. `REFUTATION.md`, beside
this README, is the first independent refutation; it examined this package at
commit `9a162b5486` of this package's branch (`39dc4e63d1` on the deriving
branch, the same bytes). `../rt_a3_friction_pressure/REFUTATION_ADDITION.md`,
in the pressure package, is the bounded refutation of the relabelling in all
three packages; it examined this one at `88e20844de` (`5df5db49a7` there). The
digests they cite are of those revisions. A later commit (`e3333d55e5`)
aligned the status and the labels text of the three packages and changed no
value, so this package's `SHA256SUMS` now differs from the digests they cite;
the commits named hold the bytes each record examined.

## Independence

`generators/kd5_gap_reference.py` uses only the Python standard library. It
reads, imports and runs no product code, product output, fixture or schema,
and reads no file but the ones it writes. Its author read no product code: the
inputs were the two scopes above and, for form and constants only, the frozen
packages `kd5_nonlinear`, `friction_one_way_normal`, `rt_a3_nonlinear` and
`w16_nonlinear_motion`. All inputs are invented. Every value is exact rational
arithmetic; `value` is the nearest binary64.

There are no product request documents here. The consumer tests' author
writes them.

## Constants

W-16's member constants (`validation/references/w16_nonlinear_motion`):

| Item | Value |
|---|---|
| Section | OD 0.206 m, wall 0.011 m. The leaves are the normalized binary64 values A = 0.0067387162419501045 m², I = Iy = Iz = 3.213188372067858e-05 m⁴, J = 2I, taken as exact rationals |
| Material | E = 5·2³⁵ Pa, G = 2³⁶ Pa (invented) |
| Element | Euler–Bernoulli space frame with St Venant torsion; every member axis-aligned |
| Loads | Nodal forces only; no weight, no pressure, no ground movement |

Every model is axis-aligned, so every element entry and direction cosine is
exact and the exact-element system is the intended system. Every input
(clearances, loads, μ) is exact in binary64, and the generator asserts it.

## Two formulations

Every combination of the nonlinear supports' states is solved twice:

- **A, the force method.** The flexibility of the support degrees of freedom
  of the anchored structure is written out by hand from unit-load integrals
  (below). Each nonlinear support's force is a redundant: a closed gap or an
  active rest prescribes its displacement, a sticking shoe holds its own, a
  sliding shoe carries T = −d·μ·N with N its rest's reaction of the same
  state (coupled exactly), and an open or inactive support carries nothing.
- **B, direct stiffness.** 12×12 Euler–Bernoulli frame elements in exact
  rationals, assembled; each state is a prescribed value or a coupled
  sliding force; exact Gauss–Jordan elimination.

A and B agree exactly on the displacement and reaction at every support DOF
of every combination. B also gives every nodal displacement and the anchor's
reaction, checked by global balance. The hand flexibilities equal B's
responses to unit loads.

**The state law, with strict inequalities** (DEL-04-04; a reaction is the
support-on-pipe force K·u − f):

| Support and state | Established when |
|---|---|
| gap closed (closing sense σ = ±1) | u = σ·c and contact −σ·R > 0 |
| gap open | R = 0 and open margin c − σ·u > 0 |
| one-way active (bearing sense s = +1) | u = 0 and s·R > 0 |
| one-way inactive | R = 0 and separation s·u > 0 |
| friction stick | its rest is active (N = s·R > 0), u = 0 and μ·N − \|T\| > 0 |
| friction slide d (d = ±1) | its rest is active, T = −d·μ·N and slip d·u > 0 |
| friction inactive | its rest is established released, and T = 0 |

The rest is established first and the shoe is read from it, as in
`friction_one_way_normal`'s decided reading. A zero margin is weak: the state
is not established. A friction state that contradicts its source's state (a
sticking or sliding shoe on a released rest, an inactive shoe on a bearing
rest) is inadmissible.

**Rejected trials.** DEL-04-04 gives the physical normal N = s·R while the
source is active and s·R > 0, and +0 otherwise. A trial that assumes the rest
active, where the solve gives s·R ≤ 0, is rejected at the rest; its row reports
the signed value as `signed trial source reaction s*R_source (not > 0, so the
physical N is +0)`, and a stick trial's margin with it as `signed trial stick
margin mu*(s*R_source) - |T| (the physical N is +0)`, not as N or as the stick margin. The values are
the trials' own; no admitted value depends on them.

Two predicates decide establishment, written
separately (A lists every deciding quantity and its side; B establishes the
stops first, then the shoe), and they agree on every combination.

## G-2: two gaps on one cantilever

A(0,0,0) anchored, M(2,0,0), T(4,0,0); members A→M, M→T. Gaps on UZ at M
(clearance c_M) and at T (c_T = 2⁻¹⁰ m), closing in −Z except the mirror. A
tip load −P along Z at T.

Unit-load flexibility for vertical loads, x_i ≤ x_j:
f = x_i²(3x_j − x_i)/(6EI), so f_MM = 8/(3EI), f_MT = 20/(3EI),
f_TT = 64/(3EI). With a = 3EI:

- T alone closes at P* = a·c_T/64 = 252.695 N. Once T is closed, M sits at
  −(5/16)·c_T whatever P is, so M stays open when c_M > (5/16)·c_T and the
  boundary is c_M = (5/16)·c_T = 5·2⁻¹⁴ m.
- With M closed first (c_M < (5/16)·c_T), T is open while
  P < a(c_T − (5/2)c_M)/14; with c_M = 2⁻¹³ m that is 22/7·P*.
- Both closed: contact at M = a(20c_T − 64c_M)/112, at T = P + a(20c_M − 8c_T)/112.

| Case | c_M (m) | Tip load (N) | States (M / T) | Deciding margins |
|---|---|---|---|---|
| G2-T-CLOSED-M-OPEN | 2⁻¹¹ | −512 | open / closed | M open margin 3/16384 m; T contact 259.305 N |
| G2-BOTH-OPEN | 2⁻¹¹ | −128 | open / open | open margins 3.337e-4 m (M) and 4.819e-4 m (T) |
| G2-M-CLOSED-T-OPEN | 2⁻¹³ | −512 | closed / open | M contact 1027.305 N; T open margin 2.386e-4 m |
| G2-BOTH-CLOSED | 2⁻¹³ | −1024 | closed / closed | contacts 1732.769 N (M) and 229.814 N (T) |
| G2-M-TOUCH-BOUNDARY | 5·2⁻¹⁴ | −512 | **not established, naming gap M** | M at its clearance with zero contact; T contact 259.305 N |
| G2-MIRROR-M-CLOSED-T-OPEN | 2⁻¹³ | +512 | closed / open (closing in +Z) | as G2-M-CLOSED-T-OPEN; M's signed reaction is −1027.305 N |

**The boundary case.** No combination is strictly admissible. Two are weakly
admissible: (open, closed), with M's open margin exactly 0, and (closed,
closed), with M's contact exactly 0. They give identical physical values,
which the record publishes, and the record names `gap M` as the support on
its boundary. The asserted outcome is "not established".

**The mirror** has every displacement and reaction of G2-M-CLOSED-T-OPEN
with its sign reversed, and the same margins.

## G-MIX: a gap beside a friction shoe on a one-way rest

`friction_one_way_normal`'s L-frame on W-16's constants, with riser
h = 4 m and run a = 2 m: A(0,0,0) anchored, B(0,0,4), S(2,0,4); members
A→B, B→S.

| Support | Definition |
|---|---|
| gap B | at B on UX, closing in +X (σ = +1), c_B = 2⁻¹⁰ m |
| rest S | one-way at S on UZ, bearing on a positive reaction (s = +1) |
| shoe S | friction at S on UX, μ = 3/8, normal derived from rest S |

Loads: Gx at B, Px and Pz at S. Flexibility of the frame rooted at A, on
(B_x, S_x, S_z) (rotations free):

```
f(Bx,Bx) = f(Bx,Sx) = h³/(3EI)
f(Bx,Sz) = f(Sx,Sz) = −a h²/(2EI)
f(Sx,Sx) = h³/(3EI) + a/EA
f(Sz,Sz) = (a³/3 + a²h)/EI + h/EA
```

The coupling is negative: a +X force at B or S presses S down onto the rest.
With the gap closed, the riser top is held in X, so the rest's normal no
longer depends on Gx (10604.739 N at Pz = −10000 N, against 10000 N of
weight).

| Case | Gx (N) | Px (N) | Pz (N) | States (gap / rest / shoe) | Deciding margins |
|---|---|---|---|---|---|
| MIX-CLOSED-ACTIVE-SLIDE | 16384 | 0 | −10000 | closed / active / slide+ | gap contact 11700.973 N; rest contact N = 10604.739 N; slip u_x(S) = 9.697e-4 m |
| MIX-OPEN-ACTIVE-STICK | 2000 | 1000 | −10000 | open / active / stick | open margin 9.731e-4 m; N = 10002.137 N; stick margin 753.297 N |
| MIX-CLOSED-LIFTED | 16384 | 0 | 4096 | closed / inactive / inactive | gap contact 13059.305 N; separation 4.228e-3 m; N = 0 |
| MIX-NEAR-OPEN (observed) | 599427/128 | 0 | −10000 | open / active / slide+ | open margin 3.357e-9 m |
| MIX-NEAR-CLOSED (observed) | 1198855/256 | 0 | −10000 | closed / active / slide+ | gap contact 6.990e-4 N |

In MIX-CLOSED-ACTIVE-SLIDE the run carries S past its seat with the riser
top: holding S at u_x = 0 would need a force far beyond μN, so the shoe
slides +X with T = −μN = −3976.777 N.

**Near the gap's closure.** With Pz = −10000 N, the rest active and the shoe
sliding +X, u_x(B) is affine in Gx and reaches c_B at
Gx* = 401184444350933705107070886231165/85667768898867574973243850752 N
(4683.0266 N). MIX-NEAR-OPEN and MIX-NEAR-CLOSED are the multiples of
1/256 N on either side. Each is strictly admissible on the exact values, and
the generator asserts that. The records are marked `observed`: the state is
stated, not asserted of a consumer, since margins this small may lie inside a
solver's error.

**Robustness.** For the three asserted G-MIX cases, the strict state is
unchanged with EI and EA each perturbed by ±1e-9 relative, in all four
combinations.

## What each record holds

`references.json` has, per case: the inputs and primitive loads; the states;
`assertion` (`asserted`, `observed` or `asserted not established`); the
standing; each deciding quantity, the side it must lie on, and its exact
value; every nodal displacement and rotation; the anchor's reaction and each
nonlinear support's signed reaction; and `enumeration`, every combination of
states with its verdict (`strict`, `weak` or `inadmissible`) and deciding
quantities. G-2 records also carry the closed forms above, checked against
both formulations.

## What is not established

- **No product comparison.** DEL-04-01 REQ-016 states that a case with a gap
  support runs no confirmation today and is not established, with its named
  reason; a case whose friction normal comes from a one-way support is not
  established either (`friction normal source is not a base restraint`).
  These references give the exact outcome a confirmation would be judged
  against; they say nothing about the product's present standing.
- **Uniqueness with friction.** With friction, a strictly admissible state is
  one admissible state of the discrete model; the enumeration shows that no
  other combination is admissible for these loads, which is a property of
  these cases, not a general claim.
- **The G-2 boundary** is asserted not established; its physical values are
  unique, its state labels are not.
- **Observed cases** are not asserted of a consumer.
- **MIX-CLOSED-LIFTED's standing** rests on `friction_one_way_normal`'s
  decided reading of DEL-04-04's state-law parenthesis (the source's release
  is established first, and a friction support whose source is established
  released is inactive). Under the literal text of DEL-04-04's admissibility
  confirmation ("a friction normal derived from a reaction, which must be
  established as nonzero") its zero normal is not established and the case
  would be unconfirmed. The separation and the zero shoe force are the same
  under both.

## Reproduce

```sh
python3 -I -B generators/kd5_gap_reference.py            # check frozen bytes
python3 -I -B generators/kd5_gap_reference.py --summary  # cases and margins
python3 -I -B generators/kd5_gap_reference.py --write    # rewrite on purpose
shasum -a 256 -c SHA256SUMS
```

`SHA256SUMS` covers this README, the generator and `references.json`.
Resolve a disagreement against the mechanics above; never by matching a
product output.
