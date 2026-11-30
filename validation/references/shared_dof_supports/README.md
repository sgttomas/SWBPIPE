# Nonlinear supports that share a node and degree of freedom

Invented closed-form references for two or more nonlinear supports (gap, one-way, lift-off, friction) acting on
one node and one degree of freedom (DOF). Under the rule they test, each support is judged, and its load
published, on its own force. They are the reference for the repair of the defect that LIM-048 recorded as it
stood at main `68ff7e780c` (`docs/RELEASE_LIMITATIONS_v1.0.md` there).
"LIM-048" in the package's own source and case strings (inside `references.json`) means that entry as it stood
at main `68ff7e780c`; the rule under test is DEL-04-04 REQ-014's.

**Status: frozen analytical reference.** It was derived without product code, and frozen before the repair it
judges was written. Family H was added after the repair, by its implementer, through this generator and without
product code; its records are read by a reviewer who did not make them. No product comparison has been made. Self-consistency establishes no product conformance,
acceptance or release (F-PIP-3). All model data are invented and are not engineering data. Nothing in this
package comes from any private evaluation.

## Independence

`generators/shared_dof_supports_reference.py` uses only the Python standard library. It reads, imports and runs no
product code, product output, fixture or schema. Its author read the model and results schemas for vocabulary
only: the support tokens and the sign convention of a published reaction. The author read no solver or
product-physics source. One input was taken as data from the independent admissibility sweep: case E's geometry,
section, material, supports and load. The sweep's checker was not used, and every value here is derived from the
mechanics below. The models carry no pressure, no self-weight and no temperature.

## Governing text

The support laws are DEL-04-04's ([scope](../../../execution/PKG-04/DEL-04-04/ScopeOfWork.md)), quoted:

- *State.* "Active or inactive for a one-way, gap or lift-off support; for a friction support, inactive while its
  normal does not bear, otherwise sticking or sliding. In the system, an active one-way or lift-off support, a
  closed gap and a sticking friction support are each the rigid restraint DEL-04-03 defines on the support's
  degree of freedom; an inactive or open support is free; a sliding support is free in its tangential degree of
  freedom and carries the friction law's force."
- *State-switched test.* "An engaged support, a closed gap included, is judged on the sign of its reaction: it
  stays engaged while it bears. A released support is judged on its displacement towards the side it can bear
  against, or against its clearance: it engages when it would penetrate. Each is measured from the support's
  ground position, which an imposed support displacement moves, so re-engagement and lift-off are both
  observable."
- *Friction law.* "A friction support whose normal bears is sticking while its tangential reaction satisfies
  |T| ≤ μ·N and sliding otherwise, N being the normal reaction of the current iterate. A sliding support carries a
  tangential force of magnitude μ·N opposing its motion; a sticking support holds its tangential degree of
  freedom. The law is static and history-free: each case is solved by itself, with no loading path, accumulated
  slip or carry-over between cases."
- *Admissibility confirmation.* "… each support's deciding quantity (contact reaction, separation, stick margin
  μ·N − |T|, slip direction, and a friction normal derived from a reaction, which must be established as nonzero)
  lies strictly on its state's side …"
- On uniqueness: "For a frictionless case with strict contact and a nonsingular reduced matrix the admissible
  state is unique, by linear complementarity theory … With friction, a converged state is one admissible state:
  it may depend on the starting states …"

**The rule under test**, decided by the SWBPIPE Agent 0 and stated in DEL-04-04 REQ-014, applies on both routes. Each
support at a shared DOF is judged and published on its own force:

- each sliding friction support carries its own force, of magnitude μ·N, opposing its slip;
- the one support that bears there carries the reaction at the DOF less the sliding forces. That support is a
  closed gap, an active one-way or lift-off support, or a sticking friction support;
- every other support carries exactly zero.

Here "reaction", "T" and "R" in DEL-04-04's law are read as that support's own force, never the total at the DOF.

## Conventions

- **Force.** A support force is the force of the support on the pipe, along the global DOF, positive in the
  global axis's sense. This is the convention the product states for `support_reaction_component_v2`
  ("support-on-pipe; positive global force …") and for `nonlinear_support_final_reaction` ("positive value follows
  the global frame DOF reaction sign convention").
- **Anchor.** The anchor's reactions use the same convention: global axes, moments about the anchor node,
  right-handed.
- **Displacement.** u is the displacement of the shared DOF, measured from the undisplaced position, where every
  support has its ground. No support movement is imposed.
- **Support senses.** These use the model's tokens.

| Support | Token | Held at | Bears with | Free while |
|---|---|---|---|---|
| gap closing + | `closes_when: positive_displacement`, clearance g | u = +g (closed, `active`) | R ≤ 0 | u ≤ +g (open, `inactive`) |
| gap closing − | `closes_when: negative_displacement` | u = −g | R ≥ 0 | u ≥ −g |
| one-way + | `active_when: positive_reaction` | u = 0 (`active`) | R ≥ 0 | u ≥ 0 (`inactive`) |
| lift-off + | `contact_when: positive_reaction` | as one-way + | | |
| friction, normal N > 0 | `friction_coefficient` μ; `normal_reaction` N, or `normal_reaction_source` | stick: u = 0, \|T\| ≤ μN | | slide d (d = ±1): T = −d·μN with d·u > 0 |
| linear spring | family `spring`, `stiffness` k_s | | R = −k_s·u always | |

- **Lift-off.** DEL-04-04 gives the lift-off support the same state-switched test as the one-way support, so here
  the two are the same law.
- **Friction with a positive normal.** A friction support whose normal is positive bears and is never `inactive`.
  Its normal is either an entered `normal_reaction` or the reaction of a rest that is active.
- **States.** Gap, one-way and lift-off are `active` or `inactive`; a gap is active when it is closed. Friction is
  `inactive`, `stick`, `slide+` or `slide-`, where the sign is the sign of the slip.
- **Starting states.** These use the product's `initial_state` tokens: `active` and `inactive` for a gap, one-way
  or lift-off; `sticking`, `sliding` and `inactive` for friction.
- **Equilibrium at the node.** k_tot·u = F + Σ(nonlinear support forces), where k_tot is the structure's stiffness
  at the DOF plus any linear springs there. The anchor's reaction on the DOF is −k·u, so applied load, support
  forces and anchor sum to zero.

### Readings of the boundary words

Away from a boundary every reading gives the same unique combination. At a boundary, DEL-04-04's words leave two
things open, and the package publishes the admitted set under each reading:

- *Does a zero reaction "bear"?* (The same open reading as `friction_one_way_normal`, open reading 1.)
- *Does a zero slip count as sliding?* The law as written classifies a slide trial that does not move in its own
  direction as sticking, and the friction package reads it that way. A "lax" reading also admits it.

| Reading | Zero reaction bears | Zero slip may slide | Stick test | Open gap or released support at touch |
|---|---|---|---|---|
| as written (a) | no | no | \|T\| ≤ μN | admitted (touch is not penetration) |
| as written (b) | yes | no | \|T\| ≤ μN | admitted |
| lax | yes | yes | \|T\| ≤ μN | admitted |
| strict confirmation | no | no | \|T\| < μN | not admitted |

## Models

Every model has an anchor at A on all six DOF and a free end where the supports act. There is no pressure,
self-weight or temperature, and every load is a nodal force. Inputs are exact decimals. Where an input is not
exactly representable in binary64 (μ = 0.3, g = 0.001 m, D = 0.1683 m), the generator checks that rounding every
input to binary64 changes no state in any unique case. The boundary witnesses therefore use dyadic inputs
(μ = 3/8).

**AX (axial; most cases).**

- **Geometry.** One straight member A(0,0,0) → S(15,0,0) m. The shared DOF is UX at S, along the member's axis.
- **Section and material.** Outside diameter 0.25 m, wall 0.015625 m, corrosion allowance 0, so
  A = π·t·(D − t) = (15/4096)·π m². E = 1·10⁹ Pa, an invented soft material chosen so that a 1 mm clearance closes
  under loads of a few kN. ν = 1/4 is not exercised.
- **Stiffness.** k = E·A/L = (1953125/8)·π N/m = 766 990.394 N/m, and k·(1 mm) = (15625/64)·π N = 766.990 N.
- **Independent of the route.** A straight member's axial stiffness E·A/L is the same for a Timoshenko and an
  Euler–Bernoulli member. Every AX value is therefore the same on the exact route and on the pressure-free route.
- **The rest of a derived normal.** It is a one-way support at S on UZ (`active_when: positive_reaction`), carrying
  a nodal force −W on UZ at S. S is held on UZ by the active rest and the load acts at S. A straight member's axial
  and transverse responses are uncoupled, so the member is not bent and the rest carries exactly W, whatever the
  beam theory or the axial state. The rest is never released: released, the free end would move down by
  W/k_z > 0 for any transverse stiffness k_z > 0, which penetrates its ground. So N = W in every state that can be
  admitted.

**TR (the arrangement of LIM-048 as it stood at main `68ff7e780c`, transverse).**

- **Geometry.** One straight member A(0,0,0) → S(12,0,0) m.
- **Supports at S.** A one-way rest on UZ carrying W, friction on UY taking the rest's reaction as its normal,
  and a guide of two opposed gaps on UY. The shared DOF is UY at S, laterally across the member.
- **Section and material.** As AX's section, with steel E = 2·10¹¹ Pa and ν = 1/4, so G = E/(2(1+ν)) = 8·10¹⁰ Pa.
  I = (1695/67108864)·π m⁴.
- **Stiffness.** k is the cantilever's tip stiffness, and it depends on the beam theory:
  - Euler–Bernoulli: k_EB = 3EI/L³ = (27587890625/3145728)·π = 27 551.624 N/m. The tabulated values use k_EB.
  - Timoshenko: k_T = 1/(L³/(3EI) + L/(κ·G·A)), where κ is the shear coefficient of the route's Timoshenko member.
    κ is a named input that this package does not derive.
  - For every κ > 0, 0 < k_T < k_EB.
- **The normal is W on every route.** It is exactly W for the reason given under AX: bending about Y and about Z
  are uncoupled.

**E (the sweep's smallest failing model).**

- **Geometry.** Members A(0,0,0) → B(3,0,0) → C(6,0,0) m.
- **Section and material.** Outside diameter 0.1683 m, wall 0.00711 m, corrosion allowance 0; E = 2·10¹¹ Pa,
  ν = 0.3.
- **Supports and load.** At C on UZ: a gap closing + with clearance 2 mm, and friction with μ = 0.3 and an
  entered normal of 10 000 N. The load is +500 N on UZ at C.
- **Route.** The sweep solved it on the exact route with Timoshenko members.
- **Nothing depends on the stiffness.** The expected result holds the shared DOF at zero with the load on it, so
  no member is loaded. It does not depend on the tip stiffness or the beam theory (only k > 0 is used).
  k_EB = 32 545.087 N/m is published only for the robustness check.

## Closed forms and uniqueness proofs

Let s = sign(F). Every proof below enumerates every combination of states. For a unique case it shows that each
combination but one breaks some support's own law; for a case that is not unique it shows which combinations
remain (G-OW-OW, for example, admits three as written). The generator repeats each proof mechanically for each case: formulation B solves
every combination exactly and records, in `why_other_combinations_fail`, the law each rejected combination breaks.
The proofs use only k > 0, g > 0, μ > 0 and N > 0, except G-STOP0-*, whose stop has zero clearance (g = 0).

Three facts recur:

- **(R1) Coincident positions.** Two rigid restraints held at different positions cannot both hold. Examples are
  a closed gap and a sticking friction support (u = ±g against u = 0), or two opposed closed gaps.
- **(R2) A positive normal.** A friction support whose normal is positive is never inactive.
- **(R3) Sliding needs slip.** A sliding friction support needs slip in its own direction, d·u > 0. A combination
  that holds the DOF at u = 0 by another rigid restraint therefore cannot have a sliding support, except under the
  lax reading, where its force is then one point of the sticking set.

### A. Gaps alone (a two-sided clearance); the single-gap control; same-sense gaps

The case is frictionless with strict contact and a positive stiffness, so the admissible state is unique (DEL-04-04,
LCP theory). By enumeration:

- **Both gaps closed** is impossible (R1).
- **Both open:** u = F/k, admissible if and only if −g₋ ≤ u ≤ g₊.
- **Gap + closed:** u = g₊ and R₊ = k·g₊ − F, admissible if and only if R₊ ≤ 0, that is F ≥ k·g₊.
- **Gap − closed:** the mirror, admissible if and only if F ≤ −k·g₋.

These three conditions partition the line of F (they overlap only at |F| = k·g, where R = 0). The result follows:

- **|F| < k·g:** u = F/k, both open, both forces 0, anchor FX = −F.
- **F > k·g₊:** u = g₊, the gap closing + carries R₊ = k·g₊ − F < 0 and the other carries 0, anchor FX = −k·g₊.
- **Two gaps of the same sense with g₁ < g₂:** only the nearer can close. If the farther gap is closed, then
  u = g₂ > g₁, so the nearer, open gap penetrates.

### B. A guide closed on each side in turn

Model AX, g₊ = 1 mm and g₋ = 2 mm, in two load cases of one model, +20 000 N and −20 000 N. Each load case is solved
by itself (DEL-04-04: "no loading path … or carry-over between cases"), so case 2's starting states are the model's
entered ones, not case 1's final ones. The results:

- B-POS: u = +1 mm and R₊ = (15625/64)π − 20000 N.
- B-NEG: u = −2 mm and R₋ = 20000 − (15625/32)π N.

Uniqueness is as in A.

### C. A one-way or lift-off support with a gap on one DOF

**Opposed (C-OPP, C-LO).** A rest bearing + at u = 0, and a stop closing + at u = +g.

- **Load toward the rest (F < 0).** The unique state is: rest active, R = −F > 0, u = 0, stop open (0 < g), and
  the anchor carries nothing. The other combinations fail:
  - Rest released: then u ≥ 0 is needed. With the stop open, u = F/k < 0, which penetrates. With the stop
    closed, R_stop = k·g − F > 0, which pulls.
  - Both rigid: they are held at different positions (R1).
- **Load away from the rest (F > 0).** The rest cannot be active, since R = −F < 0 does not bear. The result is
  the single-gap result of A.

**Same sense (C-SAME).** A rest bearing + at u = 0, and a stop closing − at u = −g, behind it.

- **F < 0.** The rest bears with R = −F, and the stop stays open (u = 0 > −g). The other combinations fail:
  - Rest released with the stop closed: u = −g < 0 penetrates the rest.
  - Both active: they are held at different positions (R1).
  - Both free: u = F/k < 0 penetrates the rest.
- **F > 0.** Both are free.

### D. A shoe with friction beside a stop (the central case)

Model AX. A friction support with coefficient μ and normal N stands with two opposed gaps of clearance g on UX at
S. The normal is either entered (D-N) or derived from the rest carrying W (D-W, where N = W by the argument under
Models). The capacity is c = μN, and k·g = 766.990 N. The cases use the numbers of LIM-048 as it stood at main `68ff7e780c`: N = W = 10 000 N,
μ = 0.3 (c = 3000 N), g = 1 mm, and loads of 1000 N and 5000 N across. The loads are applied axially here, plus
3500 N for regime (ii).

| Regime | Condition | u | Friction | Gap on the load's side | Other gap | Anchor FX |
|---|---|---|---|---|---|---|
| (i) | \|F\| < c | 0 | stick, T = −F | open, 0 | open, 0 | 0 |
| (ii) | c < \|F\| < c + k·g | (F − s·c)/k | slide s, T = −s·c | open, 0 | open, 0 | −(F − s·c) |
| (iii) | \|F\| > c + k·g | s·g | slide s, T = −s·c | closed, R = s·k·g + s·c − F | open, 0 | −s·k·g |

**Proof** (F > 0; F < 0 is the mirror). There are 4 friction states × 2 × 2 gap states = 16 combinations. By (R2)
the four with friction inactive fail. By (R1) both gaps closed fails, and so do stick with either gap closed.
That leaves seven combinations: stick with both gaps open, and slide± with each of open/open, gap+ closed and
gap− closed.

*(i) 0 < F < c.*

- **stick, open, open:** u = 0, T = −F, |T| = F < c. Both gaps are free (−g < 0 < g). **Admitted.**
- **slide+, open, open:** k·u = F − c < 0, so u < 0. This contradicts slide+.
- **slide+, gap+ closed:** u = g and R₊ = k·g − F + c > 0. The gap pulls. *This is the inadmissible state LIM-048 (at main `68ff7e780c`)
  reports from a sliding start: "the closed guide would have to pull."*
- **slide+, gap− closed:** u = −g < 0, which contradicts slide+.
- **slide−, open, open:** k·u = F + c > 0, so u > 0. This contradicts slide−.
- **slide−, gap− closed:** u = −g and R₋ = −k·g − F − c < 0. The gap pulls.
- **slide−, gap+ closed:** u = g > 0, which contradicts slide−.

*(ii) c < F < c + k·g.*

- **stick:** |T| = F > c, which breaks the friction law. Stick with a gap closed fails by (R1).
- **slide+, open, open:** u = (F − c)/k, with 0 < u < g. Both gaps are free. **Admitted.**
- **slide+, gap+ closed:** R₊ = k·g + c − F > 0. The gap pulls.
- **slide+, gap− closed:** u = −g contradicts slide+.
- **slide− (every gap combination):** fails as in (i). The force F + c only grows.

*(iii) F > c + k·g.*

- **stick:** fails as in (ii).
- **slide+, open, open:** u = (F − c)/k > g. Gap+ penetrates.
- **slide+, gap+ closed:** u = g > 0 and R₊ = k·g + c − F < 0, so the gap bears. Gap− is free (g > −g).
  **Admitted.**
- **slide+, gap− closed:** contradicts slide+.
- **slide−:** fails as in (i).

**Derived normal (D-W).** There are 24 starts: rest × friction × gap+ × gap−. Every combination with the rest
released fails on the rest alone, because the free end would sink by W/k_z and penetrate. With the rest active,
N = W, and the proof above applies unchanged. D-N and D-W give identical forces in every regime; the generator
checks this.

So in each of (i), (ii) and (iii) the admissible state is unique. Uniqueness determines the result of a solve that
converges to an admissible state; it does not show that every start converges. That every start reaches it is what
the repair must demonstrate, and the 12 (D-N) or 24 (D-W) starts listed in each case record are the starts it is
tested from.

**Boundaries. The law admits more than one state label there; this package lists them and picks none.**

- **|F| = c exactly (D-BND1-POS, D-BND1-NEG, D-W-BND1-POS).** The inputs are μ = 3/8 and N = W = 8000 N, so
  c = 3000 N and F = ±3000 N, all exact in binary64. Every reading gives the same physical values: u = 0, T = −F,
  both gaps carrying 0, anchor 0. The labels differ:
  - Under the law as written (both readings of a zero reaction), only {stick} is admitted, since |T| ≤ μN holds
    with equality. The slide trial has u = 0, so it does not move in its own direction.
  - Under the lax reading, {stick} and {slide in the load's direction} are both admitted.
  - Strict confirmation establishes neither, because the stick margin is exactly 0.
- **|F| = c + k·g exactly.** The shoe slides and reaches the stop with the stop carrying exactly 0. The physical
  values are the same under every reading:
  - {slide, stop open} is admitted under both as-written readings and the lax reading, because touch is not
    penetration.
  - {slide, stop closed carrying 0} is admitted only where a zero reaction bears: one as-written reading and the
    lax reading.
  - Strict confirmation establishes neither: the open label has zero separation and the closed one zero force.
  - So the counts are 1, 2 and 2 under the three non-strict readings and 0 under strict confirmation, as
    `boundary_D_II_III` states.

  F* = 3000 + (15625/64)·π N = 3766.990393942820614859… N contains π, so it cannot be entered. D-NEAR-II
  (964349/256 N, sliding with the guide open by 2.8·10⁻⁹ m) and D-NEAR-III (482175/128 N, the guide closed and
  carrying 0.0018 N) straddle it at 1/256 N. Both are unique, with tiny margins.

**LIM-048's arrangement, laterally (D-LIM-T-*, model TR).** The closed form above holds with k the tip stiffness.

- (i) does not depend on k.
- (iii) requires F > c + k·g. That holds for every κ when it holds for k_EB, since k_T < k_EB.
- So the states are the same on both routes. Only the closed gap's force s·k·g + s·c − F, the anchor's
  FY = −k·u and its MZ = −L·k·u differ, and they are given for k_EB.
- With Timoshenko members, substitute k_T. With 5000 N across, the closed side carries 2000 − k·(1 mm) N:
  1972.448 N for k_EB.
- In the probe of LIM-048 as it stood at main `68ff7e780c` the closed side carries 1992.8 N for its member, whose k·g ≈ 7.2 N: the same law with
  another member. That is the correct closed-side magnitude, not what was published: the exact route published
  4992.8 N on the friction support and on each gap, and the pressure-free route published none of these loads.
- The tip's rotation depends on the beam theory and is not referenced.

### E. The sweep's smallest failing model

Expected from every start (friction sticking, sliding or inactive; gap active or inactive):

- friction stick, T = −500 N;
- gap open, 0;
- u_z(C) = 0;
- every other displacement and rotation 0;
- every anchor reaction 0.

This is regime (i) of D with one gap, so the proof is (i)'s with gap− absent. In particular, (slide+, gap
closed) needs R_gap = k·g − 500 + 3000 > 0, a pulling gap, for any k > 0. That is the state the sweep found
published from a sliding start. E-GUIDE adds the guide's other gap (closing −, 2 mm), and the result is the same.

### F. Pairs of other kinds

- **Two sliding friction supports** (capacities c₁ = 1500 N, c₂ = 3000 N), load |F| > c₁ + c₂ (F-FF-ABOVE).
  - Expected: both slide in the load's direction, each carrying its own capacity, T₁ = −s·1500 and T₂ = −s·3000.
    u = (F − s·4500)/k, and the anchor carries −(F − s·4500).
  - Proof (F > 0): both stick needs |T₁ + T₂| = F ≤ c₁ + c₂, which fails. One sticking and one sliding fails by
    (R3). Both slide−, or opposite slides, contradict the sign of u. Both slide+ gives u = (F − 4500)/k > 0, which
    is consistent. Neither can be inactive (R2).
- **Two friction supports with c₁ < |F| < c₁ + c₂** (F-FF-BETWEEN-LOW, F = 2500 N, below c₂; F-FF-BETWEEN-HIGH,
  F = 4000 N, above both). **Not unique in force; see G.**
- **A gap with a sliding friction support** (F-GF): regimes (ii) and (iii) of D with one gap, and a load away from
  the gap (F = −5000 N), which slides freely with u = (F + c)/k.
- **A gap sharing its DOF with a linear spring only** (F-GS, the control; k_s = 10⁶ N/m).
  - Closed (F > (k + k_s)·g): u = g, the spring carries −k_s·g = −1000 N, the gap carries (k + k_s)·g − F, and
    the anchor carries −k·g.
  - Open: u = F/(k + k_s), the spring carries −k_s·u, the anchor carries −k·u, and the gap carries 0.
  - The admissible state is unique, as in A with stiffness k + k_s.

### G. Not unique: what is determined, and what a test may assert

For each case, `determined` gives the displacement, the sum of the nonlinear supports' forces, the anchor, each
support's force range, and the admitted state combinations under each reading. A test should assert those and
nothing more.

**Two friction supports below the sum of their capacities** (G-FF-STICK: F = +1000 N, below either capacity;
F-FF-BETWEEN-LOW, F = 2500 N; F-FF-BETWEEN-HIGH, F = 4000 N). These are determined:

- **States.** Both stick. That is the only combination admitted as written: sliding needs slip (R3), and both
  slide+ needs F > c₁ + c₂.
- **Displacement and totals.** u = 0, T₁ + T₂ = −F, the anchor carries 0, and the members are unloaded.
- **Split.** Not determined. It is any pair with |Tᵢ| ≤ cᵢ summing to −F:
  - T₁ ∈ [max(−c₁, −F − c₂), min(c₁, c₂ − F)];
  - for G-FF-STICK, T₁ ∈ [−1500, 1500] and T₂ ∈ [−2500, 500];
  - for F-FF-BETWEEN-LOW, T₁ ∈ [−1500, 500] and T₂ ∈ [−3000, −1000];
  - for F-FF-BETWEEN-HIGH, T₁ ∈ [−1500, −1000] and T₂ ∈ [−3000, −2500].

  A sticking support may even push along the load (T₁ = +500 N in F-FF-BETWEEN-LOW). The "smaller slides at its
  capacity, the larger sticks with the rest" split is one end of the interval. Its label is admitted only under
  the lax reading, because a slide with zero slip is otherwise stick.

**Two one-way supports of the same sense** (G-OW-OW), and a one-way with a lift-off of the same sense (G-OW-LO),
with F = −20 000 N toward them. These are determined:

- u = 0;
- R₁ + R₂ = 20 000 N, with each Rᵢ in [0, 20 000];
- the anchor carries 0.

Which support bears is not determined. {active, inactive}, {inactive, active} and {active, active} (with any split)
are all admitted. G-OW-OW-AWAY, with the load away from them, is a unique control: both are free.

**Two gaps of the same sense and equal clearance** (G-GG-SAME, F = +50 000 N). These are determined:

- u = g;
- R₁ + R₂ = k·g − F;
- the anchor carries −k·g.

Which gap bears, and the split, are not determined.

**A shoe against a stop of zero clearance** (G-STOP0-*, friction capacity 3000 N, stop closing + with clearance
0). The stop's position is the friction's sticking position, so two rigid restraints coincide.

- *Below capacity (+1000 N).* These are determined: u = 0, T + R = −1000 N, and the anchor carries 0.
  - The friction's force is any T in [−1000, 3000] N; it cannot fall below −F, because the stop only pushes −.
  - The stop's force is any R in [−4000, 0] N.
  - The friction sticks as written. The stop is open (with R = 0) or closed.
- *Above capacity (+5000 N).* These are determined: u = 0, T + R = −5000 N, the stop closed, and the anchor
  carries 0.
  - The friction is anywhere in [−3000, 3000] N.
  - The stop carries between −8000 and −2000 N.
  - The familiar "slides at −3000 N, the stop takes −2000 N" is one end. Its label is admitted only under the lax
    reading.

**A shoe with a positive clearance is never "held against its stop" by a load below capacity.** Under DEL-04-04's
history-free law, sticking holds the DOF at its ground position, u = 0, not where an earlier load left it. So a
load below capacity gives the unique regime (i) of D: stick, u = 0, both gaps open. Holding the shoe at the stop
under a reduced load needs a loading history, which the law excludes. The indeterminate version that exists under
this law is the zero-clearance stop above.

### H. Added after the repair: opposed stops at one position, and a normal from a rigid restraint

**A rest and a hold-down at one position** (H-OPP-NEG, H-OPP-POS: a one-way + and a lift-off − on S's UX, both at
the ground, F = ∓20 000 N). Both are held at u = 0, so they carry the tip's whole reaction together, S = −F. These
are determined: u = 0, R_rest + R_hold = −F, and the anchor carries 0. The split is not: the two can push against
each other by any amount, R_rest ≥ 0 and R_hold ≤ 0, so R_rest ∈ [max(0, S), +∞) and R_hold ∈ (−∞, min(0, S)].
The combination in which only the stop whose sense S has bears, carrying S, and the other is free with exactly 0,
is admitted under every reading but strict; both bearing is admitted under every reading.

**A shoe whose normal is a rigid restraint's reaction** (H-RIGID-POS, H-RIGID-NEG). The shoe (μ 0.3) and a gap
closing + (1 mm) share S's UX; the shoe's normal is the reaction of a rigid guide on S's UZ (`normal_reaction_source`,
family `guide`), and the weight W = 10 000 N acts on UZ. The guide carries the weight whatever the structure, so
N = W = 10 000 N by statics and the capacity is c = 3000 N. Then the shoe is case D's with an entered normal:

- *+10 000 N.* Above c + k·g, so the shoe slides + carrying −3000 N and the gap closes: u = 0.001 m, the gap carries
  −(7000 − k·g) = −7000 + (15625/64)·π = −6233.010 N, the anchor −k·g.
- *−10 000 N.* Away from the gap: the shoe slides − carrying +3000 N with the gap open, u = −7000/k =
  −(448/15625)/π = −9.127e-3 m, the anchor +7000 N.

Each is unique from every start (the guide has no state).

## Coverage

What this package's cases reach, and where each arrangement of the repair is pinned beyond it:

- two opposed gaps, the single-gap control and same-sense gaps (A); a guide closed on either side (B);
- a one-way or lift-off support with a gap (C);
- a shoe beside a guide, with an entered normal, a normal derived from a rest, and LIM-048's lateral arrangement,
  in each regime and at the boundary (D);
- the sweep's smallest failing model (E);
- two frictions, a gap with a sliding friction, a gap with a linear spring (F);
- the cases that are not unique: two frictions holding together, two stops of one sense, two equal gaps, a shoe at
  a zero-clearance stop (G);
- opposed stops at one position, and a shoe on a rigid restraint's normal (H).

Not in the package, and pinned by product tests (`core/product_physics/tests/shared_dof_soundness.rs`):

- a friction normal taken from one of two opposed stops at one position. The source's own force is not determined
  by statics (the stops can preload each other), so only the decided convention fixes the normal; the reference
  cannot carry it without that convention, and the product test pins the convention's value;
- a grouped shoe on a zero derived normal, and a normal that changes in the pass that formed it (the stale applied
  force).

## Cases

The full records are in `references.json`. Each holds:

- the model, the supports with their product tokens, and the loads;
- `starts`, every combination of starting states;
- for a unique case, `expected`: the displacement, each support's state and own signed force, the anchor's six
  reactions, the equilibrium check, and each support's deciding margin;
- `why_other_combinations_fail`;
- for a case that is not unique, `admissible` and `determined`;
- two counts, named apart: `complete_final_state_tuples`, the number of complete final-state tuples (the product
  of every support's state count, the rest's included), and `enumeration_records_visited`, the number of records
  the enumeration visits. They differ in the D-W and D-LIM cases (32 and 17): there one record of a released rest
  stands for, and rejects at once, the 16 tuples beneath it.

Values are exact, as rational functions of π with rational coefficients (most reduce to a + b·π + c/π; F-GS-OPEN's
do not). A value in π is also given to 40 digits.

| Id | Arrangement (model) | Load (N) | Starts | u (m) | Each support: state, own force (N) | Unique |
|---|---|---|---|---|---|---|
| A-CLOSE-POS / -NEG | two opposed gaps ±1 mm (AX) | ±50000 | 4 | ±0.001 | closing side active ∓(50000 − 766.990) = ∓49233.010; other 0 | yes |
| A-OPEN-POS / -NEG | two opposed gaps ±1 mm (AX) | ±500 | 4 | ±(32/15625)/π = ±6.519e-4 | both inactive 0 | yes |
| A-SINGLE-CLOSE / -OPEN / -AWAY | one gap +1 mm (AX) | 50000 / 500 / −5000 | 2 | 0.001 / 6.519e-4 / −6.519e-3 | active −49233.010 / inactive 0 / inactive 0 | yes |
| A-SAME-UNEQUAL | gaps closing + at 1 and 2 mm (AX) | 50000 | 4 | 0.001 | near active −49233.010; far inactive 0 | yes |
| B-POS / B-NEG | guide +1 / −2 mm, two load cases (AX) | +20000 / −20000 | 4 | 0.001 / −0.002 | gap+ active −19233.010 / gap− active +18466.019; other 0 | yes |
| C-OPP-NEG, C-LO-NEG | one-way (lift-off) + with stop closing + 1 mm (AX) | −20000 | 4 | 0 | rest active +20000; stop inactive 0 | yes |
| C-OPP-POS-OPEN, C-LO-POS-OPEN | same | 500 | 4 | 6.519e-4 | both inactive 0 | yes |
| C-OPP-POS, C-LO-POS | same | 20000 | 4 | 0.001 | rest inactive 0; stop active −19233.010 | yes |
| C-SAME-NEG / -POS-OPEN | one-way + with stop closing − 1 mm (AX) | −20000 / 500 | 4 | 0 / 6.519e-4 | rest active +20000, stop 0 / both 0 | yes |
| D-N-I, D-W-I (POS/NEG) | shoe μ 0.3, N = W = 10000, guide ±1 mm (AX) | ±1000 | 12 / 24 | 0 | friction stick ∓1000; gaps inactive 0; rest active 10000 (D-W) | yes |
| D-N-II, D-W-II | same | ±3500 | 12 / 24 | ±(32/15625)/π = ±6.519e-4 | friction slide± ∓3000; gaps inactive 0 | yes |
| D-N-III, D-W-III | same | ±5000 | 12 / 24 | ±0.001 | friction slide± ∓3000; side gap active ∓(2000 − 766.990) = ∓1233.010; other 0 | yes |
| D-NEAR-II / -III | shoe, entered N (AX) | 964349/256 / 482175/128 | 12 | 9.99997e-4 / 0.001 | slide+ −3000; gap+ inactive 0 / active −0.00179 | yes (tiny margins) |
| D-BND1-POS/-NEG, D-W-BND1-POS | shoe μ 3/8, N = W = 8000 (AX) | ±3000 | 12 / 24 | 0 | friction ∓3000 (stick as written; stick or slide lax); gaps 0 | values yes, label no |
| D-LIM-T-I-POS | LIM-048's arrangement, lateral (TR) | 1000 | 24 | 0 | friction stick −1000; gaps 0; rest 10000 | yes, any k |
| D-LIM-T-III-POS / -NEG | same | ±5000 | 24 | ±0.001 | slide± ∓3000; side gap ∓(2000 − k·0.001) = ∓1972.448 (k_EB); anchor FY ∓27.552, MZ ∓330.619 | yes, any k ≤ k_EB |
| E | sweep: gap + 2 mm, friction μ 0.3 N 10000 (E) | 500 | 6 | 0 | friction stick −500; gap inactive 0; anchor 0 | yes, any k |
| E-GUIDE | E plus gap closing − 2 mm (E) | 500 | 12 | 0 | friction stick −500; both gaps 0 | yes, any k |
| F-FF-ABOVE-POS / -NEG | two frictions, capacities 1500 and 3000 (AX) | ±6000 | 9 | ±(96/15625)/π = ±1.956e-3 | slide± ∓1500 and ∓3000; anchor ∓1500 | yes |
| F-FF-BETWEEN-LOW / -HIGH | same | 2500 / 4000 | 9 | 0 | both stick; split indeterminate (see G) | states yes, forces no |
| F-GF-SLIDE-OPEN / -CLOSED / -AWAY | gap + 1 mm with friction 3000 (AX) | 3500 / 5000 / −5000 | 6 | 6.519e-4 / 0.001 / −2.608e-3 | slide+ −3000, gap 0 / slide+ −3000, gap −1233.010 / slide− +3000, gap 0 | yes |
| F-GS-CLOSED / -OPEN | gap + 1 mm with spring 1e6 N/m (AX) | 50000 / 1000 | 2 | 0.001 / 5.659e-4 | gap −48233.010, spring −1000 / gap 0, spring −565.934 | yes |
| G-FF-STICK | two frictions 1500, 3000 (AX) | 1000 | 9 | 0 | both stick; T₁ ∈ [−1500, 1500], T₁ + T₂ = −1000 | states yes, forces no |
| G-OW-OW, G-OW-LO | two one-way (one-way + lift-off) of one sense (AX) | −20000 | 4 | 0 | sum 20000, each in [0, 20000]; which bears not determined | no |
| G-OW-OW-AWAY | same | 500 | 4 | 6.519e-4 | both inactive 0 | yes |
| G-GG-SAME | two gaps + at 1 mm (AX) | 50000 | 4 | 0.001 | sum −49233.010; which bears not determined | no |
| G-STOP0-BELOW / -ABOVE | friction 3000 with a stop + of zero clearance (AX) | 1000 / 5000 | 6 | 0 | T ∈ [−1000, 3000] / [−3000, 3000], T + R = −F | no |
| H-OPP-NEG / -POS | rest (one-way +) and hold-down (lift-off −) at one position (AX) | ∓20000 | 4 | 0 | sum ±20000; rest in [max(0, S), +∞), hold in (−∞, min(0, S)] | no |
| H-RIGID-POS / -NEG | shoe μ 0.3 on a rigid guide's normal (W 10000) with gap + 1 mm (AX) | ±10000 | 6 | 0.001 / −9.127e-3 | slide+ −3000, gap −6233.010 / slide− +3000, gap 0; guide 10000 | yes |

**Exact values** (k = (1953125/8)·π N/m for AX):

- the closing side in A carries −50000 + (15625/64)·π;
- the closed gap in D(iii) carries ∓(2000 − (15625/64)·π);
- the closed side in D-LIM-T-III carries ∓(2000 − (220703125/25165824)·π);
- u = (F − s·c)/k in D(ii) is s·(32/15625)/π.

## Tolerance class

DEL-04-04/AC-001 and DEL-04-07/AC-002 apply:

- **States.** A unique case's support states must equal these exactly.
- **Displacements and forces.** They must agree within the nonlinear tolerance of their class, in the governed
  per-class record (DEL-09-03/REQ-007). This package sets no number.
- **The near-boundary cases.** D-NEAR-II and D-NEAR-III have margins of 2.8·10⁻⁹ m and 1.8·10⁻³ N. They test
  classification at the boundary and should be read with the product's error bound in mind.
- **Cases that are not unique.** A test asserts only the `determined` quantities.

Whether the product should refuse a case that is not unique is not decided here.

## Cross-checks (exact unless stated; the count is in `references.json` `checks`)

- **A = B.** The closed forms (formulation A) equal the enumeration (formulation B) in every displacement, state
  and force of every unique case.
- **Uniqueness.** Every unique case has exactly one admissible combination, the same one, under each of the four
  readings, with every force determined. Every case that is not unique has the stated admitted sets, a determined
  displacement, and a determined sum of forces.
- **Equilibrium.** Along the DOF: applied load + support forces + anchor = 0. For D-W and TR, also vertically:
  weight + rest + anchor FZ = 0.
- **D-N = D-W.** In every regime and direction, the entered and the derived normal give identical forces.
- **Mirror.** Five reflected pairs (A-CLOSE, D-N-I, D-N-II, D-N-III and F-FF-ABOVE, each POS against NEG): the
  negative twin's displacement is the negated one, and its forces, sorted, are the negated forces, sorted (in a
  mirror the loaded gap changes identity). This check compares the binary64 `value` fields, not the exact forms;
  the other twins are covered by A = B and by D-N = D-W.
- **Robustness.**
  - For every unique case, every input is rounded to binary64, and the state must be unchanged under strict
    confirmation.
  - For TR and E, the tip stiffness is scaled to 1/4 and 1/1000 of k_EB, and the state must be unchanged.
- **The boundary witnesses.** They are checked against the admitted sets stated above. D-NEAR-II and D-NEAR-III
  bracket F*.

## Reproduce

```sh
python3 -I -B generators/shared_dof_supports_reference.py          # check frozen bytes
python3 -I -B generators/shared_dof_supports_reference.py --write  # rewrite on purpose
shasum -a 256 -c SHA256SUMS
```

`SHA256SUMS` covers this README, the generator and `references.json`. Resolve any disagreement against the
mechanics above. Never resolve it by matching a product output.
