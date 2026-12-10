---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-05-05
package_id: PKG-05
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-015, SOW-016, SOW-033, SOW-034, SOW-035, SOW-036, SOW-037, SOW-038, SOW-039, SOW-040, SOW-041, SOW-042]
package_objective_refs: [OBJ-001, OBJ-011]
---

# Auditing the model: the setup step

## Purpose and Objective Traceability

Before solving, the engineer audits what they entered (`docs/PRD.md` §3,
activity A, step 2). They pass through a setup step that asks for anything
the model still needs and points out what looks wrong. This piece of work
makes that step. It lists every missing value and every suspect input in one
list, grades each item as one that prevents a solve, a warning or a note,
names what each item concerns, and takes the person there. The person can
mark a finding as intended, and can bypass the step. It also shows the
weight of the system and its centre of gravity, empty and with each set of
contents. The model checks that are spread over the mechanics adapter and
the operation engine are gathered into one part, and the seven checks of
`PRD/REQ-093` are added (`Deliverables.csv`, DEL-05-05).

It serves two objectives of the
[decomposition](../../_Decomposition/DECOMPOSITION.md) (section 4):

- OBJ-001: activity A works from start to finish in the real window, and
  the assistant can do each step as the person can.
- OBJ-011: the engineer stays responsible and informed. Nothing is supplied
  silently.

| Scope item | What this piece of work contributes | Objectives | PRD |
|---|---|---|---|
| SOW-015 | A missing value is reported in place, by name | OBJ-001, OBJ-011 | `PRD/REQ-003` |
| SOW-016 | The setup step lists what the model still needs before it can be solved, takes the person to each item, and can be bypassed. DEL-10-06 makes the step reachable in the window | OBJ-001 | `PRD/REQ-004` |
| SOW-033 | A change of direction along a run with no bend is pointed out | OBJ-001 | `PRD/REQ-093` |
| SOW-034 | Two nodes that are not joined, at one place or closer than a distance the person can see and change, are pointed out | OBJ-001 | `PRD/REQ-093` |
| SOW-035 | An element shorter than a length the person can see and change is pointed out | OBJ-001 | `PRD/REQ-093` |
| SOW-036 | A change of size along a run with no reducer is pointed out | OBJ-001 | `PRD/REQ-093` |
| SOW-037 | Two supports acting in the same direction at one point are pointed out | OBJ-001 | `PRD/REQ-093` |
| SOW-038 | A part of the piping joined to nothing or held by nothing is pointed out | OBJ-001 | `PRD/REQ-093` |
| SOW-039 | An end under pressure with no closure is pointed out | OBJ-001 | `PRD/REQ-093` |
| SOW-040 | Each finding is listed beside each missing value, and every item is graded as one that prevents a solve, a warning or a note. An item prevents a solve only where the model cannot be solved as it stands | OBJ-001 | `PRD/REQ-093`, `PRD/REQ-004` |
| SOW-041 | Each finding names what it concerns and takes the person there. A finding marked as intended is shown as such | OBJ-001 | `PRD/REQ-093` |
| SOW-042 | The weight of the system and its centre of gravity are shown, empty and with the contents of each operating condition and of the test | OBJ-001 | `PRD/REQ-094` |

The rest of `PRD/REQ-094` belongs to DEL-07-02 (SOW-043): for each solved
case, the sum of the support loads beside the sum of the loads applied.

## Deliverable Definition — Ontology

The **setup step** is the list of what the model still needs, and of input
that looks wrong, graded as preventing a solve, a warning or a note. Activity
A step 2 calls this auditing (decomposition section 3, "setup step,
finding"). An **item** is one entry of that list: a missing value or a
finding. A **finding** is input that is complete but looks wrong. There are
seven kinds, the seven checks of `PRD/REQ-093` (SOW-033 to SOW-039). A
**missing value** is a value the model still needs before it can be solved
(`PRD/REQ-004`). Some of these are engineering data that SWBPIPE never
supplies (`PRD/REQ-002`, `PRD/REQ-003`). The **solver's own admission
check** decides whether case solving refuses a model as it stands. It is
what IF-10 grades against.

- **OUT-001** — MOD-10, model audit, at `product/crates/model-audit/`. This piece of work adds it and defines its published entry IF-10, the setup step's findings, graded. MOD-10 finds what is missing and what looks wrong, grades each item, and reads the solver's own admission check. Serves SOW-015, SOW-016 and SOW-033 to SOW-041.
- **OUT-002** — The totals of weight and centre of gravity in MOD-10: empty, with the contents of each operating condition, and with the contents of the test. Serves SOW-042.
- **OUT-003** — The setup step's panel, added to MOD-25, window shell, at `product/window/shell/`, through its extension point IF-28, adding a panel to the window. It lists the items with their grades and the totals, takes the person to each item, shows a finding marked as intended as such, and can be bypassed. Serves SOW-015, SOW-016, SOW-040, SOW-041 and SOW-042.
- **OUT-004** — Marking a finding as intended, added to MOD-09, operations and history, at `product/crates/operations/`, through its extension point IF-08, the one list of operations. Serves SOW-041.
- **OUT-005** — The change to MOD-07, case solving, at `product/crates/case-solving/`: its model checks move out into MOD-10. Serves SOW-016 and SOW-040.

Definitions and boundary:

- **CLM-001** — The parts this piece of work lands in, and how (decomposition sections 13 to 15): MOD-10 adds, and defines IF-10; MOD-07 changes, because its model checks move out; MOD-09 adds, through IF-08; MOD-25 adds, through IF-28. MOD-10 depends on MOD-01 (units), MOD-02 (model records), MOD-05 (loads) and MOD-07 (case solving). It is high consequence. IF-10 is an in-process entry, and it may change freely. What it must hold: "A finding prevents a solve only where the solver's own admission check would refuse it". MOD-10 reads that admission check, which stays in case solving. This piece of work removes none of the departures D-1 to D-9.
- **CLM-002** — Where the parts to be gathered are at the earlier version, `a47e75ffc9`. Model checks before a solve, and topology (P-12): `core/product_physics/src/validation.rs`, `core/product_physics/src/validation/` and `core/product_physics/src/topology.rs`. These are adapted: they are gathered into the audit, with `PRD/REQ-093`'s grades and the missing checks (`EarlierVersionAccount.csv`, P-12). The operation engine's model checks are in `core/model_operations/operation_applier/src/model_checks.rs`. That file runs the solve's own checks without solving, and the document checks of `document_validator.rs` beside it. These move with the operation engine (DEL-05-02) and are gathered here (`Deliverables.csv` notes). The window's checks and missing-data panels are in `apps/desktop/src/features/diagnostics/` and `apps/desktop/src/features/missing-data/` (part of P-55). They are adapted into the bypassable setup list, each item opening its field (`EarlierVersionAccount.csv`, P-55). When this piece of work starts, the mechanics adapter's checks are inside case solving, which DEL-03-01 moved, and the operation engine's are inside operations, which DEL-05-02 moved.
- **CLM-003** — Other pieces of work own these acts:
  - `DEL-10-06`: the window shell, its extension point IF-28, and making the setup step and solve reachable.
  - `DEL-05-01`: the model's records, including the field for findings marked as intended, and defaults held as defaults.
  - `DEL-05-02`: the one list of operations, IF-08.
  - `DEL-05-03`: undo and redo of every change.
  - `DEL-03-09`: the three solve outcomes, with the reason and the place.
  - `DEL-03-11`: what the exact route admits.
  - `DEL-03-07`: the loads generated from weight, with lining and coating.
  - `DEL-03-03`: each case's own operating condition, and the hydrostatic test case.
  - `DEL-07-02`: for each solved case, the sum of the support loads beside the sum of the loads applied.
  - `DEL-10-04`: listing the model by kind, and the one selection shared by every view.
  - `DEL-10-02`: the layout table.
  - `DEL-10-05`: the forms for cases and loads, and showing a default as a default there.
  - `DEL-10-01`: the one capability list, IF-29.
  - `DEL-11-01`: the assistant's tools.
  - `DEL-09-02`: listing what an imported CAEPIPE model could not carry.
  - `DEL-02-01`: the earlier version's recorded results, and `PRD/CON-01`'s comparison.
  - `DEL-01-03`: the check of the build order.
  - `DEL-01-04`: the real-window runner.

  Sources: decomposition sections 13 to 15 and `Deliverables.csv`.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The setup step lists every value the model still needs before it can be solved, and names each one. A missing value is also reported in place, by name: in the place where the value is entered. Each finding is listed beside the missing values, in one list. Source: SOW-015, SOW-016, SOW-040; `PRD/REQ-003`, `PRD/REQ-004`, `PRD/REQ-093`.
- **REQ-002** — SWBPIPE points out each of the seven kinds of input that is complete but looks wrong, as `PRD/REQ-093` lists them:
  1. a change of direction along a run with no bend;
  2. two nodes that are not joined, at one place or closer than a distance;
  3. an element shorter than a length;
  4. a change of size along a run with no reducer;
  5. two supports acting in the same direction at one point;
  6. a part of the piping joined to nothing or held by nothing;
  7. an end under pressure with no closure.

  Source: SOW-033 to SOW-039; `PRD/REQ-093`.
- **REQ-003** — The person can see and change the distance in the second check and the length in the third, and each check applies the value the model holds. Any value SWBPIPE offers for either is a default. It is shown as a default where it is entered, and it enters the model only when the person or the assistant puts it there. Source: SOW-034, SOW-035; `PRD/REQ-093`, `PRD/REQ-003`.
- **REQ-004** — Every item is graded as one that prevents a solve, a warning or a note. An item prevents a solve only where the model cannot be solved as it stands, that is, only where the solver's own admission check would refuse it. The grading agrees with that admission check. The setup step lists what the model still needs before it can be solved, so a model the admission check refuses has at least one item that prevents a solve. Source: SOW-040; `PRD/REQ-093`, `PRD/REQ-004`; IF-10; decomposition section 16.
- **REQ-005** — Each item names what it concerns and takes the person there. For a missing value, that means the field where the value is entered. Source: SOW-016, SOW-041; `PRD/REQ-004`, `PRD/REQ-093`; `EarlierVersionAccount.csv`, P-55.
- **REQ-006** — The person can mark a finding as intended, and it is then shown as such. The marking is an operation in the one list of operations, added through IF-08. It holds what IF-08 must hold: declared once, applied whole or not at all, and recording its author, its request and the origin of its values. The mark is held in the field of the model's records that DEL-05-01 defines for it. Source: SOW-041; `PRD/REQ-093`; decomposition sections 14 and 15 (MOD-02, "findings marked as intended").
- **REQ-007** — The setup step can be bypassed: the person can go on to solve without passing through it. Source: SOW-016; `PRD/REQ-004`.
- **REQ-008** — SWBPIPE shows the weight of the system and its centre of gravity in three forms: empty, with the contents of each operating condition, and with the contents of the test. MOD-10 forms these totals. Source: SOW-042; `PRD/REQ-094`; decomposition section 13 (MOD-10).
- **REQ-009** — The assistant can work through the setup step as the person can: read its items and totals, and mark a finding as intended, by the same operation. Source: OBJ-001 and decomposition section 4; `PRD/REQ-070` ("work through the setup step").
- **REQ-010** — The model checks are gathered into one part, MOD-10, which defines IF-10. MOD-10 depends on no part other than MOD-01, MOD-02, MOD-05 and MOD-07. The model checks move out of MOD-07, and MOD-07 keeps the solver's own admission check, which MOD-10 reads. The marking operation is added through IF-08, and the panel through IF-28. Neither changes its part's existing files. Source: CLM-001, CLM-002; decomposition sections 13 to 15; `Deliverables.csv` notes.
- **REQ-011** — Order. In MOD-07's order, this piece of work comes last, after DEL-03-06 (a case solved on another case's lifted rests). It starts its change to case solving only after DEL-03-06 has landed and held `PRD/CON-01`'s test. It uses entries that must already exist:
  - IF-02, the model's records, defined by DEL-05-01;
  - IF-06, solving a case, defined by DEL-03-01;
  - IF-08, defined by DEL-05-02;
  - IF-28, defined by DEL-10-06;
  - `PRD/CON-01`'s comparison, from DEL-02-01.

  DEL-09-02 (import of a CAEPIPE model) relies, in its check, on this setup step listing an imported model's missing values (SOW-131; decomposition section 16). Source: decomposition sections 14 to 16.
- **REQ-012** — Because it changes case solving, this piece of work carries `PRD/CON-01`'s comparison:
  - It compares with the results that DEL-02-01 records for the bound set, the groups G1 to G3 of section 11.
  - It runs the comparison through the path it changes, by `PRD/CON-01`'s test as `docs/PRD.md` states it.
  - It holds every recorded value and support state.
  - It runs the comparison together with the carried and new expected values (`PRD/CON-02`).

  Combinations are not part of `PRD/CON-01`'s test. The requests outside the bound set are held to their independent expected values alone: G4, and those that declare no pressure treatment (section 11; the risk R-1 of section 19). Where a requirement releases a recorded result, the work names that single result, with its case and its requirement, and every other value stays held. Section 15 foresees no release for this piece of work. Two values the owner has decided on are not yet numbers: the tolerances for the reference sets' criteria, and the tolerance for `PRD/CON-01`'s comparison. Both are to be set to engineering practice, on a proposal Agent 0 owes the owner. Until the owner decides, every reference criterion stays as its reference set states it, and `PRD/CON-01`'s test stays as `docs/PRD.md` has it. Source: decomposition sections 11, 15, 16 and 19.
- **REQ-013** — This piece of work shall perform no act owned by another deliverable, and shall perform no act owned by another package. These acts belong to the owners named in CLM-003:
  - the window shell, IF-28, and making the setup step and solve reachable;
  - the model's record fields and their definition, and a default held as a default;
  - the one list of operations;
  - undo and redo;
  - the three solve outcomes and their reasons;
  - lifting a refusal of the exact route;
  - generating the weight loads, with lining and coating;
  - each case's own operating condition and the hydrostatic test case;
  - the sums of support loads and applied loads for a solved case;
  - listing the model by kind, and the shared selection;
  - the layout table;
  - the forms for cases and loads;
  - the capability list;
  - the assistant's tools;
  - listing what an imported CAEPIPE model could not carry;
  - recording the earlier version's results;
  - the build-order check;
  - the real-window runner.

  Source: CLM-003.

- **AC-001** — On a test model built to lack each kind of value a solve needs, the setup step lists each missing value by name, in one list with the findings. Source: SOW-015, SOW-016, SOW-040.
- **AC-002** — In the real window, each missing value of that model is reported by name at the place where it is entered. Source: SOW-015.
- **AC-003** — Each of the seven findings of REQ-002 is raised on a test model built to show it, and only that finding is raised. It is not raised once that one defect is corrected. Source: SOW-033 to SOW-039; decomposition section 16.
- **AC-004** — The distance and the length of REQ-003 can be seen and changed by the person. Changing either one changes whether its finding is raised, on a model placed either side of the value. A value SWBPIPE offers for either is shown as a default and is not in the model until someone puts it there. Source: SOW-034, SOW-035; `PRD/REQ-003`.
- **AC-005** — Every item has one of the three grades. On every test model of AC-001 and AC-003, the grading agrees with the solver's own admission check on the same model: an item prevents a solve where, and only where, that check refuses the model. Source: SOW-040; IF-10; decomposition section 16.
- **AC-006** — On every recorded case of the bound set that the solver admits, no item prevents a solve. Source: IF-10; `PRD/REQ-093`.
- **AC-007** — Each item names what it concerns. Source: SOW-041.
- **AC-008** — In the real window, choosing an item takes the person to it: to the field where a missing value is entered, or to the place a finding concerns. Source: SOW-016, SOW-041.
- **AC-009** — A finding marked as intended by the operation of REQ-006 is shown as intended, and the change records its author, its request and the origin of its values. Source: SOW-041; IF-08.
- **AC-010** — In the real window, the person can request a solve without passing through the setup step, while items are still listed. Source: SOW-016.
- **AC-011** — The weight and the centre of gravity of a test model, empty, with each operating condition's contents and with the test's contents, match a hand calculation of that model. Source: SOW-042; decomposition section 16.
- **AC-012** — In the real window, the person sees the weight and the centre of gravity, empty, with each operating condition's contents and with the test's contents. Source: SOW-042.
- **AC-013** — A scripted client, through the assistant's tools, reads the setup step's items and totals and marks a finding as intended by the same operation as the person. Source: OBJ-001; `PRD/REQ-070`.
- **AC-014** — MOD-10 builds as its own part and depends only on MOD-01, MOD-02, MOD-05 and MOD-07. The model checks named in CLM-002 are found in MOD-10, or in MOD-07 where they are the solver's own admission check, and nowhere else. The marking operation and the panel are added through IF-08 and IF-28 in files of their own. Source: REQ-010; CLM-001, CLM-002.
- **AC-015** — `PRD/CON-01`'s comparison passes, through the changed path, on every recorded value and support state of the bound set. Any result released is named singly, with its case and its requirement. The carried and new expected values are met as their reference sets state them. Source: REQ-012; decomposition sections 15 and 16.
- **AC-016** — The work contains no act that REQ-013 assigns to another piece of work. Source: REQ-013; CLM-003.

## Production and Verification Method — Praxeology

Choices that define the product:

- Grading reads the solver's own admission check. MOD-10 does not judge for
  itself whether a model can be solved (IF-10; decomposition section 13).
- The checks run on the model's records, as IF-02 gives them. Nothing in
  the setup step changes the model except the marking operation, which goes
  through the one list of operations (IF-08).
- The panel is added through IF-28 and the operation through IF-08, so that
  neither the shell nor the operation list changes (decomposition section 15).
- This piece of work changes case solving, a high-consequence part, and so
  bears on numerical meaning (`AGENTS.md`, "Verification"). Its targeted
  regression checks are VER-002 and VER-006. The author runs both. The
  independent reviewer runs VER-006, the decisive comparison, at the reviewed
  head.

- **VER-001** — Executable check (it observes the setup step's items on test models, each built to show one kind of missing value or one of the seven findings of REQ-002, and the same model with that defect corrected): every kind is listed by name, each finding is raised only on its own model and not once it is corrected, each item names what it concerns, and moving the distance or the length across a model's value changes whether its finding is raised.
- **VER-002** — Executable check (it observes each item's grade beside the solver's own admission check on the same model): on every test model of VER-001, an item prevents a solve where, and only where, the admission check refuses the model; and on every recorded case of the bound set that the solver admits, no item prevents a solve.
- **VER-003** — Executable check (it observes the marking operation through the one list of operations from a test caller): the finding is then shown as intended, and the change records its author, its request and the origin of its values.
- **VER-004** — Comparison with a named reference (a hand calculation, made without product code, of a test model's weight and centre of gravity, empty, with each operating condition's contents and with the test's contents): it observes MOD-10's totals.
- **VER-005** — Executable check (DEL-01-04's runner, with a step file of its own in the real window, and its scripted client through the assistant's tools): it observes the setup step reached in the window; each missing value reported by name where it is entered; an item chosen taking the person to its field or place; the distance and length seen and changed, with any offered value shown as a default; a finding marked as intended and shown so; a solve requested with items still listed; the totals shown; and the scripted client reading the items and totals and marking a finding.
- **VER-006** — Comparison with a named reference (the earlier version's recorded results, as DEL-02-01 records them for the bound set G1 to G3, together with the carried and new reference packages' expected values): it observes `PRD/CON-01`'s four clauses on every recorded case, run through case solving as this piece of work leaves it, and each released result named singly. The author runs it, and the independent reviewer runs it again at the reviewed head.
- **VER-007** — Executable check (DEL-01-03's build-order check, and a search of the product's source): it observes that MOD-10 is its own build unit and depends only on MOD-01, MOD-02, MOD-05 and MOD-07; that no model check named in CLM-002 remains outside MOD-10, except the solver's own admission check in MOD-07; and that the operation and the panel are added in files of their own.
- **VER-008** — Judgment by the independent reviewer of the pull request, who examines the diff against REQ-013 and CLM-003 and names any act that belongs to another piece of work.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is fewer places that decide what is checked before a solve: one part, reading the solver's own admission check rather than repeating it. Less code is better, and so is deleting the scattered checks rather than wrapping them. This may never be gained by dropping any of the seven findings, any missing value or any grade, or by letting a grade disagree with what the solver refuses.
- **AX-002** — Better is an audit that tells the engineer more, with nothing decided for them. An item names what it concerns and takes the person there. A threshold is theirs to see and change. A finding they mark as intended stays visible as intended. This may never be gained by supplying a value silently or by blocking a solve the solver would admit.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001, OBJ-011 | REQ-001 | AC-001 | VER-001 | The kinds of missing value come from what the solver's admission check needs, not from what happens to be listed. A model lacking a kind that no item names fails. |
| OUT-003 | OBJ-001, OBJ-011 | REQ-001 | AC-002 | VER-005 | A missing value shown only in the setup list, and not where it is entered, fails. |
| OUT-001 | OBJ-001 | REQ-002 | AC-003 | VER-001 | The population is the seven kinds `PRD/REQ-093` names, one model for each. A check that is missing, or one raised on the corrected model or on another kind's model, fails. |
| OUT-001 | OBJ-001, OBJ-011 | REQ-003 | AC-004 | VER-001, VER-005 | A fixed or hidden threshold fails the change across the value. A value applied without being shown as a default fails in the window. |
| OUT-001 | OBJ-001 | REQ-004, CLM-001 | AC-005 | VER-002 | The admission check is the solver's own. A grade of preventing a solve where the solver admits the model, or a refused model with no such item, fails. |
| OUT-001 | OBJ-001 | REQ-004, CLM-001 | AC-006 | VER-002 | The recorded cases of the bound set are a population independent of the test models. Any item preventing a solve on a case the solver admits fails. |
| OUT-001 | OBJ-001 | REQ-005 | AC-007 | VER-001 | An item without the identity of what it concerns fails. |
| OUT-003 | OBJ-001 | REQ-005 | AC-008 | VER-005 | An item that does not take the person to the field or place it concerns, in the real window, fails. |
| OUT-004 | OBJ-001 | REQ-006 | AC-009 | VER-003 | A mark made outside the one list of operations, a mark not shown, or a change without author, request and origin fails. |
| OUT-003 | OBJ-001 | REQ-007 | AC-010 | VER-005 | A solve that cannot be requested while items are listed fails. |
| OUT-002 | OBJ-001 | REQ-008 | AC-011 | VER-004 | The hand calculation is made without product code. A total missing for any of the three forms, or one differing from the calculation, fails. |
| OUT-003 | OBJ-001 | REQ-008 | AC-012 | VER-005 | Totals not shown in the window, or shown for fewer than the three forms, fail. |
| OUT-003 | OBJ-001 | REQ-009 | AC-013 | VER-005 | The scripted client reaches only the assistant's tools. If it cannot read the items or make the mark, the check fails. Serving the tools from the capability list is DEL-10-01's and DEL-11-01's. |
| OUT-005 | OBJ-001 | REQ-010, REQ-011, CLM-001, CLM-002 | AC-014 | VER-007 | The list of checks to be gathered comes from CLM-002, not from what is found in MOD-10. A planted dependency against the order, or a check found elsewhere, fails. |
| OUT-005 | OBJ-001 | REQ-012 | AC-015 | VER-006 | The reference is the earlier version's recorded results for the bound set, with the reference packages. Agreement shows consistency with the earlier version, not correctness. Requests outside the bound set are held to expected values alone, and a difference in them is not detected (R-1). |
| OUT-001 | OBJ-001, OBJ-011 | REQ-013, CLM-003 | AC-016 | VER-008 | The owners come from decomposition sections 13 to 15. A diff that writes another piece of work's act fails review. |
