---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-03-15
package_id: PKG-03
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-004, SOW-045, SOW-090, SOW-188, SOW-207, SOW-211]
package_objective_refs: [OBJ-001, OBJ-008, OBJ-016, OBJ-017]
---

# Ordinary kernel results at the limits of representation

## Purpose and Objective Traceability

The solver move exposes sixteen direct inputs for which the earlier kernel
supplies no ordinary answer. DEL-03-02 corrects the eleven range and
short-span inputs before replacing the number gate. This piece rechecks
them after DEL-03-12 and obtains the remaining large-system and bend
results on the original inputs. It also resolves the diameter boundary.
It gives no authority to choose a new product limit or to change a reference.

| Scope item | Contribution | Objective | PRD |
|---|---|---|---|
| SOW-004 | Form a straight element and a bend from the given geometry. | OBJ-001 | PRD/REQ-001 |
| SOW-045 | Form the equivalent nodal actions of the distributed load on the arc. | OBJ-001 | PRD/REQ-010 |
| SOW-090 | Solve the assembled cases on their own loads. | OBJ-001 | PRD/REQ-030 |
| SOW-188 | Retain the frame solver and hold each change to the recorded comparison. | OBJ-008, OBJ-017 | PRD/CON-01 |
| SOW-207 | Remove inherited refusals where the represented geometry is valid. | OBJ-016 | PRD/CON-09 |
| SOW-211 | Adapt the carried calculations and check the original inputs. | OBJ-016, OBJ-017 | PRD/CON-10 |

## Deliverable Definition — Ontology

An **input** is a carried direct fixture with its original words, units,
axes, load assembly and requested quantities. Preserve the distinction
between a required mechanism refusal and a missing answer. The **ordinary
entry** produces the value without any machinery excluded by PRD/CON-03.
An earlier request through case solving can test the same geometry but
cannot replace the direct fixture.

- **OUT-001** — The ordinary element and assembled solve in the existing
  solver kernel (MOD-03, IF-03), with targeted tests of each cause.
- **OUT-002** — Direct comparisons through the reference runner. Test the
  required quantities when they first become available. Retain the
  original attempts and recheck every unaffected expectation.

- **CLM-001** — Section 11 and `ReferenceClassification.csv` name the
  direct suites. DEL-03-01 VER-005 identifies the sixteen inputs.
  The nine short-span inputs are
  `RF-RANGE-{CHAIN,SKEW,CONT}-{L-240,LEF-small,SIM-a}`. The range retries
  are `RF-RANGE-SKEW-E+960` and `RF-RANGE-SKEW-F-960`. The four condition
  estimates are `RF-LARGE-{CHAIN,TREE}-n10000-{AX,ROT}`. The bend is the
  case beginning at line 930 of `t4_i9/arc_load_references.txt`.
  These identities fix the missing-input population even if a predecessor
  restores a value. The related family controls and the diametric and
  overlong chords of VER-004 are additional checks outside that count.
- **CLM-002** — This work follows DEL-03-12 in MOD-03. DEL-03-09 then
  carries the geometry decision through the product entry and reports
  outcomes. The order of changes to case solving stays unchanged.
  Follow P-01a, P-02b, P-03 and P-04c in the earlier-version account.
  P-01a performs the structural factorization and solution. P-03
  supplies the order and skyline. P-06 stays with case solving.
  DEL-03-13 and DEL-03-02 re-examine the
  direct cases. DEL-03-02 measures and identifies causes before removal.
  `DEL-03-02/REQ-016` corrects short spans, range loss and the unscaled
  `RF-SKEW-T-CANT-OFF-122-r1e-08` with its scaled siblings. Apply the
  same REQ-001 and REQ-002 controls here after removal of the machinery.
  Complete the sparse condition-estimate work on the four large cases
  and any related smaller CHAIN and TREE controls. A shared cause is
  corrected once at its first use. Other corrections belong with the parts
  responsible for the identified causes. Assign them before the first
  change that would disturb a miss. Section 15 applies at every step,
  even when a later piece will repair a miss.
  Two further groups found by the DEL-03-02 measurement are corrected
  here (DL-84). Each is fixed by its inputs and stays assigned whatever
  its count becomes.
  - Models almost free to move, which a spring 1e-8 to 1e-12 as stiff as
    the pipe holds: `RF-CHAIN-T-{n03,n05,n10}-r1e-12`,
    `RF-CHAIN-T-n10-r1e-10`, `RF-WEAK-W-L-r1e-12` and the r1e-12 members of
    `RF-SKEW-A-CANT-{AX,OFF}-{122,345}`, `RF-SKEW-T-CANT-{AX,OFF}-{122,345}`
    and `RF-SKEW-T-PIN-{AX,OFF}-{122,345}`, at every entry that runs them.
    `RF-SKEW-T-CANT-OFF-122-r1e-08` stays with DEL-03-02.
  - Bend loads whose terms grow with the parameter k and cancel: the
    90 degree cases of `t4_i9/arc_load_references.txt` with k from 1e11
    to 1e40.

  At DEL-03-13's head, before any removal, the first group had 129 misses
  and the second 65. DEL-03-02's corrections may lower either number. For
  each input this piece shows that every applicable value meets its
  criterion, or brings the remaining miss and its cause to the owner.
- **CLM-003** — Ordinary engineering arithmetic can use scaling and
  wider intermediates where loss of range or precision requires them.
  Keep the element formulas, equations, sparse ordering and skyline
  LDLᵀ recurrence. Adapt arithmetic in formation, assembly, factorization,
  solution and recovery as needed. Keep the existing dense entry for
  the cases requiring it. Show the numerical reason for each change.
  No second solver, certification, retained-precision result records or
  new acceptance bound is authorized. PRD/REQ-033 still applies to its
  stated model. The larger direct cases set no new performance target.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Recheck the correction made at DEL-03-02. Form the
  original straight elements wherever their represented
  endpoints define a nonzero span. Retain rejection of coincident endpoints
  and invalid reference directions. Require the nonzero-span
  test in place of the absolute length cutoff. A nonzero span can still lose stiffness
  if (2E)I underflows before division by length, as on LEF-small.
  Apply REQ-002 in formation as well. Keep the physical dimensions,
  stiffness, support laws and applied actions. Source: PRD/REQ-001,
  PRD/REQ-030, PRD/CON-09, CLM-001.
- **REQ-002** — Preserve the DEL-03-02 correction. Carry the two range
  retries through assembly, solution and
  recovery. Scaling the stiffness and load together leaves the movement
  unchanged. Protect the range of the right-hand side and the solution
  independently where necessary. Preserve every contribution and return
  actions and movements in the original physical scale. Recheck the skew
  parent and scaled family together. Source: PRD/REQ-030,
  PRD/CON-02, CLM-002 and CLM-003.
- **REQ-003** — Resolve the condition-estimate stops on the four generated
  sparse systems. Preserve the connectivity, degrees of freedom, constraints
  and loads. Keep the condition estimate visible. Evaluate loss against
  the arithmetic actually used, including on the smaller related models.
  Retain singularity detection. Demonstrate reliability by independent
  comparison. Removing a guard alone earns no credit. Source: PRD/REQ-030, PRD/REQ-031,
  PRD/CON-02.
- **REQ-004** — Resolve the near-semicircle from its supplied coordinates,
  radius and plane. Replace the inherited exclusion just below π with
  a test of the represented geometry. Resolve the sign of the span
  margin 4R² − |d|² even where the rounded half chord equals the radius.
  Where the chord is exactly a diameter, the supplied plane and side
  determine the semicircle. Admit it when both are defined. A negative
  margin is impossible even if the computed chord length rounds to 2R.
  Retain the checks on the plane, on zero length and on impossible spans.
  Give all twelve equivalent nodal actions for the specified intensity.
  In `constructor_rejects_degenerate_geometry` the carried φ = π refusal
  example is overturned under PRD/CON-09 for a defined plane and side,
  and every other example of that test stays. Preserve the original
  input at R = 1 and check the semicircle on it under VER-004.
  Source: PRD/REQ-001, PRD/REQ-010, PRD/CON-02, PRD/CON-09 and DL-69.
- **REQ-005** — Apply PRD/CON-01 through every changed path and PRD/CON-02 to
  the applicable references. Preserve the original comparisons, including
  state and range requirements. Measure and report newly obtainable values
  under the first-availability provisions of PRD/CON-02. An unanswered
  obligation remains open. Source: PRD/CON-01 to PRD/CON-04 and PRD/CON-09.
- **REQ-006** — Adapt the existing kernel in its own unit, maintaining
  IF-03 and the order of section 15. Leave the public case entry and its
  outcome diagnostics to DEL-03-09. Preserve the history of the carried
  sources through the move and all adaptations. Source: PRD/CON-01,
  PRD/CON-03, PRD/CON-07, PRD/CON-10, CLM-002 and CLM-003.

- **AC-001** — All 801 requested quantities of the nine short-span
  inputs remain available and meet their criteria after DEL-03-12. Verified by VER-001.
- **AC-002** — Both range inputs still yield all 62 requested quantities and
  meet their criteria. The skew parent and all its RF-RANGE scalings
  meet theirs as well. The direct fixture controls also pass.
  Verified by VER-002.
- **AC-003** — All 594 requested quantities of the four large inputs
  are available and meet their criteria, as do the smaller RF-LARGE
  CHAIN and TREE controls. Required mechanism refusals are preserved. Verified by VER-003.
- **AC-004** — The original near-π vector is formed and all twelve
  components meet the applicable criterion. The separate diametric
  control forms the specified semicircle with finite stiffness and
  equivalent nodal actions in equilibrium. An impossible span or an
  undefined bend plane still fails. Verified by VER-004.
- **AC-005** — Every recorded case passes the unchanged PRD/CON-01
  comparison. All applicable independent values are checked. No new
  miss or lost result, substituted input or unreported first measurement
  is admitted. Verified by VER-005.
- **AC-006** — The changes keep the kernel boundary, direction of
  dependencies and ordinary arithmetic obligations. The original
  examples and expected values remain intact except for the one refusal
  named in REQ-004. Its input stays. Verified by VER-006.
- **AC-007** — Each retained file of P-01a, P-02b, P-03 and P-04c
  traces to its original location at `a47e75ffc9`. Verified by VER-007.

## Production and Verification Method — Praxeology

Isolate each cause in a small change. Establish the original failure before
changing arithmetic. Compare the assembled equations, solution and recovery
separately. The author and independent reviewer each build and run the
comparisons VER-001 through VER-005 at the reviewed head. State where the
first loss occurs. Measure the time and memory cost of changes to arithmetic.
Use the named original and independently generated neighboring cases.

- **VER-001** — Executable check of the original nine direct inputs.
  Run first at `DEL-03-02/VER-021` and repeat here.
  Check each member’s endpoints, local frame and length, then every
  requested result by identity and SI unit. Check the stiffness terms
  of LEF-small against independently scaled calculations. Force a
  premature underflow and require detection. Collapse the span and make the
  reference direction parallel in separate controls. Both must be refused.
- **VER-002** — Executable check of both range inputs with their
  original load ledgers. Run first at `DEL-03-02/VER-021` and repeat
  here. Check the required sparse and dense readings,
  the skew parent and every RF-RANGE case. Compare the small rotations
  and the zero reactions under the original rules. Apply PRD/CON-02
  for agreement of solved values. Separately require the direct
  fixture’s check of representation at the original scale. Compare
  absolute error to 1e-9 times the larger of the expected magnitude
  and the fixture’s stated scale. Keep the original controls on all eleven
  inputs. Any failed fixture check fails VER-002. Name the quantity
  and bring the cause to the owner before reliance.
  On the two range retries independently zero, halve and double the
  nonzero results. Require detection of all 26 substitutions in each
  trial, including where PRD/CON-02 alone would admit them. Omit a
  load and leave a reaction in scaled units in separate controls. Detect the omission
  by load identity and contribution even where a zero answer falls
  within the absolute allowance. Each control must fail.
- **VER-003** — Executable check of the generated systems. Regenerate
  all twelve large inputs and check their original hashes. Trace the
  ordering and first columns in P-03 into P-01a’s `ProfileFactor`. Exercise the
  four 10,000-member inputs in sparse mode with independent R1 readings
  where applicable. Check the smaller chains and trees at every supplied
  size. Run the separate parity cases and required refusals.
  Drop a member and perturb a rotation independently. Each must fail.
- **VER-004** — Executable check at the ordinary curved element
  constructor and load entry using the twenty supplied binary64 words.
  Compare with the original independent four-term values and bounds.
  The carried test excludes this near-π case from its accuracy assertion.
  Apply the PRD/CON-02 fallback for a quantity formed without a solve.
  Try both radii one representable step away. The smaller radius cannot
  span the chord. The larger radius forms a different arc whose values
  can still be within tolerance. Reject its substitution by comparing all
  twenty input words bit for bit. Also detect a changed plane and an
  omitted end moment. Give DEL-03-09 the same geometry test.
  Also exercise the isolated 180-degree inputs in the annular bend
  reference. Its generator uses R sin(π) as a coordinate. On the
  represented endpoints that nonzero term makes the margin negative.
  Reject the overlong chords. Separately supply the endpoints (R, 0, 0)
  and (−R, 0, 0), with the arc bowing toward +Y. Require angle π, the
  specified side, midpoint (0, R, 0) and the corresponding end tangents.
  Reverse the side and check the reflection. Require finite symmetric
  stiffness and a symmetric positive definite 6 by 6 end flexibility.
  Compare with independent integration of the thin arc. Apply a uniform
  load, check all twelve finite nodal actions and balance the force
  and moment about the first end. A zero or parallel reference direction
  must fail. These are controls outside the sixteen missing inputs.
- **VER-005** — Comparison with a named reference. Run DEL-02-01’s
  comparison on every recorded case and the independent references on
  the full affected population, including both modes where required,
  all 213 robustness inputs and all 79 T4-I9 vectors. Reconcile the
  identity and count of each newly measured input with CLM-001. Bring
  each result requiring owner attention under PRD/CON-02 to the owner
  with its cause before reliance. Mutate one value, remove a required
  quantity and change a support state. Each must fail.
- **VER-006** — Judgment by the independent reviewer, from the actual
  sources, graph and changes since the base. Trace the changes through
  the existing equations and solver under CLM-003. Require the geometry
  tests of REQ-001 and REQ-004 in place of the inherited cutoffs. Reject
  special cases keyed to fixtures, unsupported threshold changes, omitted
  actions, silently changed units or states, substituted answers and
  reintroduced certifying machinery. Run the build-order and change
  checks on each revision.
- **VER-007** — Executable check of Git history. Enumerate P-01a, P-02b,
  P-03 and P-04c from the account and the tree at `a47e75ffc9`. Trace
  each retained file with `git log --follow` through its moves to its
  original path. Account for each removal by its governing row. Replace
  a moved file with a fresh copy in a control and require failure.

## Governing Values and Decisions — Axiology

- **AX-001** — Keep a refusal visible until the ordinary answer is
  defensible. Never turn an inconclusive solve into an apparently usable number.
- **AX-002** — A direct numerical test establishes only the tested path.
  Verify the public entry independently. A different limit, any relaxation
  of the requirements and the product verdict remain the owner’s decisions.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001, OBJ-008 | REQ-001, CLM-001 | AC-001 | VER-001 | After both removals distinct spans still give all requested values. Coincidence and a parallel axis fail. |
| OUT-001 | OBJ-001, OBJ-008 | REQ-002, CLM-001 | AC-002 | VER-002 | The range and skew controls still return each physical action at its original scale. |
| OUT-001 | OBJ-001, OBJ-008 | REQ-003, CLM-001 | AC-003 | VER-003 | Generated systems retain their hashes, solve sparsely and agree with independent readings. |
| OUT-001 | OBJ-001, OBJ-008 | REQ-004, CLM-001 | AC-004 | VER-004 | The original arc and the diameter form and the nodal actions balance. A negative margin fails even when the rounded chord equals the diameter. |
| OUT-002 | OBJ-008, OBJ-016 | REQ-005, CLM-001 | AC-005 | VER-005 | Every identity and first measurement is accounted for on the checked revision. |
| OUT-001 | OBJ-016, OBJ-017 | REQ-006, CLM-002, CLM-003 | AC-006 | VER-006 | The build and review find no reverse call or change to the references. |
| OUT-001 | OBJ-017 | REQ-006, CLM-002 | AC-007 | VER-007 | The complete carried population traces to the earlier tree. |
