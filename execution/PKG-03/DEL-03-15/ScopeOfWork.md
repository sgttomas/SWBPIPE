---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-03-15
package_id: PKG-03
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-004, SOW-045, SOW-090, SOW-211]
package_objective_refs: [OBJ-001, OBJ-008, OBJ-016, OBJ-017]
---

# Ordinary kernel results at the limits of representation

## Purpose and Objective Traceability

The solver move exposes sixteen direct inputs for which the earlier kernel
supplies no ordinary answer. This work takes responsibility for obtaining
the missing quantities on the original inputs. It gives no authority to
choose a new product limit or to change a reference.

| Scope item | Contribution | Objective | PRD |
|---|---|---|---|
| SOW-004 | Form a straight element and a bend from the given geometry. | OBJ-001 | PRD/REQ-001 |
| SOW-045 | Form the equivalent nodal actions of the distributed load on the arc. | OBJ-001 | PRD/REQ-010 |
| SOW-090 | Solve the assembled cases on their own loads with the retained kernel. | OBJ-001, OBJ-008 | PRD/REQ-030, PRD/REQ-031 |
| SOW-211 | Account for each inherited stop and test the original input when it first becomes solvable. | OBJ-016, OBJ-017 | PRD/CON-02, PRD/CON-09 |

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

- **CLM-001** — The direct population comes from section 11 and
  `ReferenceClassification.csv`. The nine short-span inputs are
  `RF-RANGE-{CHAIN,SKEW,CONT}-{L-240,LEF-small,SIM-a}`. The range retries
  are `RF-RANGE-SKEW-E+960` and `RF-RANGE-SKEW-F-960`. The four condition
  estimates are `RF-LARGE-{CHAIN,TREE}-n10000-{AX,ROT}`. The bend is the
  case beginning at line 930 of `t4_i9/arc_load_references.txt`.
  These identities bound the work even if a predecessor restores a value.
- **CLM-002** — This work follows DEL-03-12 in MOD-03. DEL-03-09 then
  carries the geometry decision through the product entry and reports
  outcomes. The order of changes to case solving stays unchanged.
  Follow P-01a, P-02b and P-04c in the earlier-version account. P-06 stays
  with case solving. DEL-03-02 owns the measurement and cause investigation before any
  removal. Corrections to already measured misses follow the identified
  causes in their respective parts. No change that disturbs a miss can
  rely on a future correction to pass the current comparison.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Form the original straight elements wherever their represented
  endpoints define a nonzero span. Retain rejection of coincident endpoints
  and invalid reference directions. Keep the physical dimensions, stiffness,
  support laws and applied actions. Source: PRD/REQ-001, PRD/REQ-030, CLM-001.
- **REQ-002** — Carry the two range retries through assembly, solution and
  recovery. Preserve all contributions and return the requested actions
  and movements in their original physical scale. Source: PRD/REQ-030 and
  PRD/CON-02.
- **REQ-003** — Resolve the condition-estimate stops on the four generated
  sparse systems. Preserve the connectivity, degrees of freedom, constraints
  and loads. Demonstrate a reliable answer by independent comparison.
  Removing a guard alone earns no credit. Source: PRD/REQ-030, PRD/REQ-031,
  PRD/CON-02.
- **REQ-004** — Resolve the near-semicircle from its supplied coordinates,
  radius and plane. Distinguish an arc just below π from an impossible span.
  Give all twelve equivalent nodal actions for the specified intensity.
  Source: PRD/REQ-001, PRD/REQ-010, PRD/CON-02.
- **REQ-005** — Apply PRD/CON-01 through every changed path and PRD/CON-02 to
  the applicable references. Preserve the original comparisons, including
  state and range requirements. Measure and report newly obtainable values
  under the first-availability provisions of PRD/CON-02. An unanswered
  obligation remains open. Source: PRD/CON-01 to PRD/CON-04 and PRD/CON-09.
- **REQ-006** — Adapt the existing kernel in its own unit, maintaining
  IF-03 and the order of section 15. Leave the public case entry and its
  outcome diagnostics to DEL-03-09. Source: PRD/CON-07, PRD/CON-10, CLM-002.

- **AC-001** — All 801 requested quantities of the nine short-span
  inputs are available and meet their criteria. Verified by VER-001.
- **AC-002** — Both range inputs yield all 62 requested quantities and
  meet their criteria. Verified by VER-002.
- **AC-003** — All 594 requested quantities of the four large inputs
  are available and meet their criteria. Required mechanism refusals are
  preserved. Verified by VER-003.
- **AC-004** — The original near-π vector is formed and all twelve
  components meet the applicable criterion. An impossible span still
  fails. Verified by VER-004.
- **AC-005** — Every recorded case passes the unchanged PRD/CON-01
  comparison. All applicable independent values are checked. No new
  miss or lost result, substituted input or unreported first measurement
  is admitted. Verified by VER-005.
- **AC-006** — The changes keep the kernel boundary, direction of
  dependencies and ordinary arithmetic obligations. The original
  examples and expected values remain intact. Verified by VER-006.

## Production and Verification Method — Praxeology

Isolate each cause in a small change. Establish the original failure before
changing arithmetic. Compare the assembled equations, solution and recovery
separately. The author and independent reviewer each build and run the
decisive comparison on the exact change. State where the first loss occurs.
Use the named original and independently generated neighboring cases.

- **VER-001** — Executable check of the original nine direct inputs.
  Check each member’s endpoints, local frame and length, then every
  requested result by identity and SI unit. Collapse the span and make the
  reference direction parallel in separate controls. Both must be refused.
- **VER-002** — Executable check of both range inputs with their
  original load ledgers. Check the permitted sparse and dense entries.
  Omit a load and leave a reaction in scaled units in separate controls.
  Each must fail.
- **VER-003** — Executable check of the generated systems. Regenerate
  all twelve large inputs and check their original hashes. Exercise the
  four 10,000-member inputs in sparse mode with independent R1 readings
  where applicable. Run the separate parity cases and required refusals.
  Drop a member and perturb a rotation independently. Each must fail.
- **VER-004** — Executable check at the ordinary curved element
  constructor and load entry using the twenty supplied binary64 words.
  Check the original independent four-term values and bounds under the
  carried criterion. Try the neighboring radii one representable step
  below and above. The smaller radius cannot span the chord. Reject
  substitution of the larger radius for the actual input, a changed
  plane and a missing end moment. Give DEL-03-09 the same geometry test.
- **VER-005** — Comparison with a named reference. Run DEL-02-01’s
  comparison on every recorded case and the independent references on
  the full affected population, including both modes where required,
  all 213 robustness inputs and every T4-I9 vector. Reconcile the
  identity and count of each newly measured input with CLM-001. Bring
  each result requiring owner attention under PRD/CON-02 to the owner
  with its cause before reliance. Mutate one value, remove a required
  quantity and change a support state. Each must fail.
- **VER-006** — Judgment by the independent reviewer, from the actual
  sources, graph and changes since the base. Reject special cases keyed
  to fixtures, arbitrary threshold changes, omitted actions, silently
  changed units or states, substituted answers and reintroduced certifying
  machinery. Run the build-order and change checks on each revision.

## Governing Values and Decisions — Axiology

- **AX-001** — Keep a refusal visible until the ordinary answer is
  defensible. Never turn an inconclusive solve into an apparently usable number.
- **AX-002** — A direct numerical test establishes only the tested path.
  Verify the public entry independently. A different limit, any relaxation
  of the requirements and the product verdict remain the owner’s decisions.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001, OBJ-008 | REQ-001, CLM-001 | AC-001 | VER-001 | Distinct spans give all requested values. Coincidence and a parallel axis fail. |
| OUT-001 | OBJ-001, OBJ-008 | REQ-002, CLM-001 | AC-002 | VER-002 | Each physical action returns at the original scale. |
| OUT-001 | OBJ-001, OBJ-008 | REQ-003, CLM-001 | AC-003 | VER-003 | Generated systems retain their hashes, solve sparsely and agree with independent readings. |
| OUT-001 | OBJ-001, OBJ-008 | REQ-004, CLM-001 | AC-004 | VER-004 | The original span and the impossible neighbor have different outcomes. |
| OUT-002 | OBJ-008, OBJ-016 | REQ-005, CLM-001 | AC-005 | VER-005 | Every identity and first measurement is accounted for on the checked revision. |
| OUT-001 | OBJ-016, OBJ-017 | REQ-006, CLM-002 | AC-006 | VER-006 | The build and review find no reverse call or change to the references. |
