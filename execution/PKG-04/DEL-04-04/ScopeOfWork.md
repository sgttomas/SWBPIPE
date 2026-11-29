---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-04-04
package_id: PKG-04
decomposition_basis: execution/_Decomposition/SOFTWARE_DECOMP.md
project_scope_refs: [SOW-012]
package_objective_refs: [OBJ-003]
---

# Scope of Work — DEL-04-04 Nonlinear support active-set solver

## Purpose and Objective Traceability

At each iteration of the product's controlled iterative solve, each nonlinear support takes the state the mechanics admits for that iterate, so that a model containing such supports converges to an admissible support state or reports, with its active set, why it did not. This deliverable decides those states: whether a one-way support bears, a gap is closed, a pipe has lifted off its support, and whether a friction support sticks or slides. Given the displacements and reactions of one solve iteration it classifies each such support, says which have changed and whether the set has settled, and records the result so a reader can see which supports carried load. A nonlinear case is only as right as these states: a support taken as bearing when the pipe has lifted gives wrong loads everywhere.

It serves SOW-012 under OBJ-003 (`execution/_Decomposition/SOFTWARE_DECOMP.md`, PKG-04, row DEL-04-04), and PRD §12.4 with FR-SOL-014 (gaps, one-way supports, lift-off and friction converge on validation cases and report diagnostics), the gapped-support and friction-support benchmarks of §22.2 and the nonlinear-convergence regression of §22.4. In `docs/RELEASE_TARGET_v1.0.md`, exit criterion 1 names this deliverable, with DEL-04-03, as owner of the supports of the reference system: its gap, lift-off and friction supports must solve on the exact route in the desktop without refusal. Under criterion 2 they pass closed-form or hand-calculation references frozen with an independent generator.

- **OUT-001** — The nonlinear support classifier: for one-way, gap, lift-off and friction supports, the state each takes from an iteration's displacements and reactions, the convergence verdict, and the record of states, changes and limitations.

## Deliverable Definition — Ontology

**Terms the classifier implements.**

- *Nonlinear support.* A support whose restraint depends on the solution: a one-way support (bears in one sense only), a gap (free until its clearance closes), a lift-off support (contact that can be lost) and a friction support (resists sliding up to a limit).
- *Nonlinear support record.* The support, its node and degree of freedom, its class with the sense in which it bears or closes, a gap's clearance and a friction support's coefficient.
- *State.* Active or inactive for a one-way, gap or lift-off support; for a friction support, inactive while its normal does not bear, otherwise sticking or sliding. In the system, an active one-way or lift-off support, a closed gap and a sticking friction support are each the rigid restraint DEL-04-03 defines on the support's degree of freedom; an inactive or open support is free; a sliding support is free in its tangential degree of freedom and carries the friction law's force.
- *State-switched test.* A support's governing quantity depends on its present state. An engaged support, a closed gap included, is judged on the sign of its reaction: it stays engaged while it bears. A released support is judged on its displacement towards the side it can bear against, or against its clearance: it engages when it would penetrate. Each is measured from the support's ground position, which an imposed support displacement moves, so re-engagement and lift-off are both observable.
- *Friction law.* A friction support whose normal bears is sticking while its tangential reaction satisfies |T| ≤ μ·N and sliding otherwise, N being the normal reaction of the current iterate. A sliding support carries a tangential force of magnitude μ·N opposing its motion; a sticking support holds its tangential degree of freedom. The law is static and history-free: each case is solved by itself, with no loading path, accumulated slip or carry-over between cases.
- *Friction normal source.* A friction support's normal N is either entered as a value or taken from a source: a linear support's restrained translational degree of freedom (N = |R| there), or a one-way or lift-off support named on its own translational degree of freedom (N = s·R while that support is active and s·R > 0, its bearing sense s, else +0). The source may be at another node than the friction support.
- *Supports that share a degree of freedom.* Two or more nonlinear supports at one node on one degree of freedom form a *group*. Each is judged and published on its own force: a sliding friction support carries μ·N opposing its slip; the support or supports holding the degree of freedom at one position carry the reaction there less the sliding forces; every other support carries exactly zero. The group's supports together are one law between the degree of freedom's displacement u and its total support force R: a stop (gap, one-way, lift-off) holds at its position (a gap at its clearance in its closing sense, a one-way or lift-off support at its ground) and carries force only in its bearing sense, so only the nearest stop of each sense can hold; a friction support holds at its seat (its ground) with any force within ±μ·N and carries μ·N against its slip elsewhere. The law's ordered states are held at a stop, free with the friction supports sliding one way, stuck at the seat, free sliding the other way, held at the other stop. A support alone on its degree of freedom is judged by the state-switched test and the friction law as before.
- *Convergence.* The set has converged when no support changes state and the residual is within the tolerance of its support class. A group has converged when its own law accepts the solved state: held, the total reaction at its position lies in what its supports there can carry; free, the solved displacement lies inside its state. Acceptance is that test alone; the transition only chooses the state solved next.
- *Admissibility confirmation.* A check, once the iteration has converged, that the converged state satisfies the state law: each support's deciding quantity (contact reaction, separation, stick margin μ·N − |T|, slip direction, and a friction normal derived from a reaction, which must be established as nonzero) lies strictly on its state's side, with its numerical error taken into account.
- *Active-set record.* The states of all nonlinear supports in a case, the supports that changed in the last iteration, the iteration settings, the convergence verdict, and the assumptions and limitations that apply.

**Boundary.** This deliverable classifies and records. It does not assemble or solve the nonlinear system.

- DEL-04-07 owns the assembled nonlinear iteration (assemble, solve, classify, update), its anti-chatter measures, the application of the friction force and of a closed gap's prescribed position in the system, and the running of the admissibility confirmation after convergence, with the publication of its outcome.
- DEL-04-01 assembles and solves each iteration.
- DEL-04-03 owns linear supports and the imposed movement of a support's ground.
- DEL-04-06 owns the diagnostic records a non-convergence is reported with.
- DEL-08-04 owns the export vocabulary for state codes, counts and flags.

What the admissibility confirmation requires is this deliverable's state law (REQ-013).

## Completion and Reliance Basis — Epistemology

A classified state is a statement about the discrete model under the friction law above. It is not a statement about the physical support. For a frictionless case with strict contact and a nonsingular reduced matrix the admissible state is unique, by linear complementarity theory; that does not guarantee convergence from every starting state. With friction, a converged state is one admissible state: it may depend on the starting states, and it says nothing about reachability through a loading history. With a friction normal taken from a one-way support, the iteration has been shown to cycle on a case that has an admissible state, and that case is reported not converged (`docs/RELEASE_LIMITATIONS_v1.0.md` LIM-019); convergence for that source class is not established. For one group with entered normals in an otherwise linear model the group's law is monotone, so the displacement and the total reaction at the degree of freedom are unique and the group's iteration moves towards them one ordered state at a time; the shares of supports holding at one position are not determined by statics without history. For several groups, a group beside other nonlinear supports and a group whose friction normal is derived, convergence is shown on the corpora named in REQ-015 and is not proved. At a node where supports share a direction the published loads are the solve's own, and the product does not confirm the support states there (the confirmation returns not established), so such a case's numerical standing is short of checks passed.

### Requirements

- **REQ-001** — Nonlinear supports act on the degrees of freedom of the 3D frame model; no local contact model replaces it (`docs/CONTRACT.md` OPS-K-MECH-1).
- **REQ-002** — The classifier covers one-way restraints, gaps, lift-off and friction, for use by a controlled iterative method (SOW-012; PRD §12.4).
- **REQ-003** — Every nonlinear case reports its convergence state, each support's state, and any unresolved non-convergence (`docs/CONTRACT.md` OPS-K-SOLVER-2).
- **REQ-004** — Classification is deterministic: the same trial facts and starting states give the same states, changes and verdict on every run, so every classifier check is deterministic (`docs/CONTRACT.md` OPS-K-SOLVER-1).
- **REQ-005** — A nonlinear support that lacks a solve-required value (a gap's clearance, a friction coefficient, a normal or tangential reaction, a trial state) is a blocking finding. No value, tolerance or coefficient is defaulted (`docs/CONTRACT.md` OPS-K-DATA-2; PRD §5.5).
- **REQ-006** — Clearances, displacements, forces and friction quantities keep their dimension; a mismatch is rejected (`docs/CONTRACT.md` OPS-K-UNIT-1).
- **REQ-007** — The classifier computes mechanics only; no state, verdict or text implies acceptability, compliance or approval (`docs/CONTRACT.md` OPS-K-MECH-2; PRD §21.2).
- **REQ-008** — The active-set record carries what a report needs without parsing message text: the iteration settings, each support's state, the supports that changed, the diagnostics, and the assumptions and limitations.
- **REQ-009** — Classification follows the state-switched test and the friction law defined above.
- **REQ-010** — Convergence is judged per support class (gap, one-way, lift-off, friction) against the governed relative residual tolerance, absolute residual floor and iteration cap of the class, which DEL-09-03/REQ-007 holds and restricts. The classifier sets and relaxes none of them.
- **REQ-011** — Friction on a rotational degree of freedom is refused by name: a force limit μ·N cannot be applied as a moment.
- **REQ-012** — The four classes converge on the validation cases and report diagnostics, and the reference system's gap, lift-off and friction supports are admitted and converge (PRD FR-SOL-014, §22.2; release target exit criterion 1).
- **REQ-014** — Supports that share a degree of freedom are judged together on their group's law and published per support on their own force (the term above), on both routes. An open or released support in a group publishes exact zero there. No arrangement of nonlinear supports on one degree of freedom is refused for being shared. A movement imposed on the ground of a support in a group is refused (DEL-04-03), so a group's stops are at their entered clearances, which are not negative, and its law is never inconsistent.
- **REQ-015** — A group's transition between states, used only when its law does not accept the solved state, follows four path clauses, each with its reason: (1) a stop that lets go moves the group to the nearest seat in the driven sense where a friction support has capacity; (2) on a free state entered from a position by the load, a solve that lands back behind that position moves the group on to the far position, the entry being kept only when the pass that entered it changed no support outside the group; (3) entered starting states that hold at two different positions are read as the seat nearest zero; (4) when the full state at the start of a pass (every support's record and every group's state) repeats one seen in that solve, a group that moves moves and the supports outside every group keep their states for that pass. With them every admitted start of every unique case of `validation/references/shared_dof_supports` reaches the reference state within the cap.
- **REQ-016** — Where two or more supports hold a group's degree of freedom at one position and statics without history does not determine their shares, the case warns `NONLINEAR_SUPPORT_SHARES_NOT_DETERMINED` once for that degree of freedom with the total reaction, the published convention and the range of each holder it names, and each holder's reaction row states its range. The convention: a stop bearing in its sense carries the whole and a friction support beside it none (no slip has occurred); friction supports holding together share in proportion to their capacities; of two stops of one sense at one position, the first in the model's order carries the whole. The message is bounded below 1000 characters by construction: it names at most three holders with their ranges, those that bear first, and how many more there are; every holder is in its references and every range on its reaction row. On a result with combinations the warning is shown as supplied text, unverified, until the readers check its presence, message and references (a later change).
- **REQ-013** — A converged state is presented as confirmed only when the admissibility confirmation establishes it for every nonlinear support. A weakly active support, a deciding quantity that cannot be established on its state's side, or a case on which no confirmation runs leaves the state unconfirmed: the case's standing says so with a named reason, and the state is never presented as confirmed. A confirmed state with friction is one admissible state, not the only one.

**Undecided.**

- Convergence tolerances and caps for classes and model sizes beyond the measured fixture set are not yet set. Until one is measured and adopted, the affected case states that its tolerance policy is undecided.
- No friction model with history across load steps or cases is selected; one enters only by a change of scope made under the delegation in force. It matters for differences between cases: on an invented bar whose sustained force slides it and whose operating case adds cooling, operating minus sustained gives an axial-force change of 0 N as solved, against +512 N under a sequential history that sticks from the sustained position.

### Acceptance criteria

- **AC-001** — For each class and each transition (a one-way support that bears and one that releases; a gap that stays open, closes and re-opens; lift-off and re-engagement; friction that sticks, slides in each direction, and slides with a normal that changes between iterates), the state the classifier returns from the trial facts of the hand-calculation and frozen reference cases, including the gapped-support and friction-support cases of PRD §22.2, equals the reference state exactly. Agreement of the converged displacements and reactions with those references is DEL-04-07/AC-002.
- **AC-002** — The classifier's inputs are an iteration's displacements and reactions and its outputs are states, changes and a verdict. It holds no stiffness, assembles nothing and solves nothing, and the assembled iteration reaches it only through that interface.
- **AC-003** — Repeated runs from the same starting states give identical states and records. On a frictionless case with strict contact and a nonsingular reduced matrix, every run that converges reaches the one admissible state.
- **AC-004** — A case that does not settle within its cap, or whose states cycle, is reported as not converged with the supports still changing and each support's state; it is never published as converged.
- **AC-005** — A missing clearance, friction coefficient, normal or tangential reaction or trial state, a non-finite input, a negative clearance, friction coefficient or tolerance, a dimension mismatch, and friction on a rotational degree of freedom are each refused with a blocking finding that names the support. No value is defaulted.
- **AC-006** — The active-set record of a converged and of a non-converged case contains every field of REQ-008, and a report can state each support's state from the record alone.
- **AC-007** — Contact at exact touch, loss of contact, and friction beside a retained spring classify as the hand calculation requires.
- **AC-008** — No classifier output or message states or implies acceptability, compliance or approval.
- **AC-009** — The gap, lift-off and friction supports of the release target's reference system are admitted on the exact route, and each takes and reports the state of the reference system's references in the converged solve DEL-04-07's iteration reaches.
- **AC-011** — From every listed start of `validation/references/shared_dof_supports`, on both routes and in both solver modes: every unique case converges to the reference state with the displacement, each support's own force and the anchor within the nonlinear tolerance of their class; every case that is not unique converges within what the reference marks determined, and where shares are not determined the warning of REQ-016 is published once and names each holder in its references, and each holder's reaction row states the reference's range. No transition can accept a state the group's law does not accept: with a wrong transition a case is refused at the cap, never published in a wrong state.
- **AC-010** — Each converged state of the confirmation references is confirmed. A converged state with a weakly active support, or with a deciding quantity moved to the wrong side of its state, is not presented as confirmed, and its standing names the reason; no case on which the confirmation did not run is presented as confirmed.

## Production and Verification Method — Praxeology

**Method choices that define the classifier.**

- The nonlinear solve is an active-set fixed-point iteration: assemble, solve, classify, update the active set. The classifier is the "classify" step: it takes an iterate's trial facts and never assembles or solves.
- Classification switches its governing quantity with the support's state.
- A sliding support carries a bounded tangential force, not a released degree of freedom, with its normal taken from the current iterate.
- Tolerances are class-tiered and tighten-only; an unmeasured entry stays undecided instead of borrowing another class's value, and the classifier sets no tolerance or default of its own.

**How each criterion is examined.**

- **VER-001** — AC-001 and AC-007, comparison with named references: each class and transition is classified from the trial facts of the hand calculations under `validation/hand_calcs/nonlinear` and of the frozen packages `validation/references/rt_a3_nonlinear` (the §22.2 cases), `kd5_nonlinear` (an exact-rational reference) and `w16_nonlinear_motion`, derived without product code, and the returned states are compared with the reference states exactly.
- **VER-002** — AC-002, executable check with judgment by a reviewer who did not write the code: the check observes the classifier's dependencies and its use by the assembled iteration; the reviewer examines whether the classifier forms or solves any system.
- **VER-003** — AC-003 to AC-006, executable check: observes repeat-run identity, convergence of the frictionless uniqueness cases from different starting states, the non-convergence report at the cap, a negative test for each missing-data refusal with its named support, and the record's fields.
- **VER-004** — AC-008, judgment by a reviewer who did not write the code: examines classifier texts against `docs/claims_registry.md`.
- **VER-005** — AC-009: the reference-system run on the exact route, with its support states compared against the reference system's frozen references.
- **VER-007** — AC-011, comparison with a named reference and executable check: `core/product_physics/tests/shared_dof_supports_references.rs` reads the frozen package at its committed path; `core/solver/nonlinear_integration/src/shared_dof_tests.rs` substitutes wrong transitions and switches off each path clause of REQ-015 against cases that stop at the cap without it; `core/product_physics/tests/shared_dof_supports_family.rs` judges a generated family, the riser subset included, by forces recovered from node equilibrium.
- **VER-006** — AC-010, comparison with a named reference and executable check: the converged states and deciding quantities of `validation/references/kd5_nonlinear`, derived in exact rational arithmetic without product code, are confirmed; the check observes each committed mutation (a weakly active support, a deciding quantity on the wrong side) left unconfirmed with its named reason, and no unconfirmed case presented as confirmed.

## Governing Values and Decisions — Axiology

- **AX-001** — *The right state before a converged one.* Better is exact agreement of support states with the state law and the independent references on more support configurations, with fewer refusals. Convergence is never bought by loosening a tolerance, raising a cap, or accepting a state that violates its contact condition.
- **AX-002** — *Fewer iterations on practical models.* Better is fewer iterations to the same states. This never changes a converged state or hides a case that cycles.
- **AX-003** — *Say what was assumed, assume nothing.* A reader must be able to see each support's state and the friction law's limits in the result; a shorter record that drops them is worse. No state is admitted without being reported, a missing clearance, coefficient or reaction always fails closed, and no tolerance, coefficient or default is invented.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | SOW-012 OBJ-003 | REQ-001 REQ-002 REQ-009 REQ-012 | AC-001 | VER-001 | Outside source: hand calculations in `validation/hand_calcs/nonlinear` and the closed-form and exact-rational references `validation/references/rt_a3_nonlinear` and `kd5_nonlinear`, which import no product code |
| OUT-001 | SOW-012 OBJ-003 | REQ-002 | AC-002 | VER-002 | The method keeps assembly and the solve outside the classifier; the reviewer judges that the code keeps to it |
| OUT-001 | SOW-012 OBJ-003 | REQ-004 | AC-003 | VER-003 | Outside source for uniqueness: linear complementarity theory for the strictly complementary, nonsingular frictionless problem. Repeat-run identity is the product's own earlier output and only guards against change |
| OUT-001 | SOW-012 OBJ-003 | REQ-003 REQ-010 | AC-004 | VER-003 | DEL-09-03/REQ-007 holds the cap behaviour and `docs/CONTRACT.md` OPS-K-SOLVER-2 the report |
| OUT-001 | SOW-012 OBJ-003 | REQ-005 REQ-006 REQ-011 | AC-005 | VER-003 | PRD §5.5, `docs/CONTRACT.md` OPS-K-DATA-2 and OPS-K-UNIT-1 state the expected refusals, with hand-derived expected findings |
| OUT-001 | SOW-012 OBJ-003 | REQ-008 | AC-006 | VER-003 | The criterion states the expected fields (`docs/CONTRACT.md` OPS-K-SOLVER-2) |
| OUT-001 | SOW-012 OBJ-003 | REQ-009 | AC-007 | VER-001 | Outside source: hand calculations in `validation/hand_calcs/nonlinear` and `validation/references/w16_nonlinear_motion`, derived without product code |
| OUT-001 | SOW-012 OBJ-003 | REQ-007 | AC-008 | VER-004 | The reviewer's reading against PRD §21.2 and `docs/claims_registry.md` |
| OUT-001 | SOW-012 OBJ-003 | REQ-014 REQ-015 REQ-016 | AC-011 | VER-007 | The frozen reference `validation/references/shared_dof_supports`, derived without product code; the corpora of REQ-015 were built by the implementer who chose the path clauses |
| OUT-001 | SOW-012 OBJ-003 | REQ-012 | AC-009 | VER-005 | Release target exit criterion 1 requires the admission; the expected states come from the reference system's frozen references, generated without product code |
| OUT-001 | SOW-012 OBJ-003 | REQ-013 | AC-010 | VER-006 | Outside source: `validation/references/kd5_nonlinear`, exact-rational states and deciding quantities derived without product code. The confirmation concerns the discrete model: with friction it establishes one admissible state, not uniqueness or reachability through a loading history |
