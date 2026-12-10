---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-05-05
package_id: PKG-05
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-015, SOW-016, SOW-033, SOW-034, SOW-035, SOW-036, SOW-037, SOW-038, SOW-039, SOW-040, SOW-041, SOW-042, SOW-233, SOW-236]
package_objective_refs: [OBJ-001, OBJ-004, OBJ-011]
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
contents.

The register says the model checks spread over the mechanics adapter and the
operation engine are gathered into one part (`Deliverables.csv`, DEL-05-05).
The mechanics adapter's share is this piece's to gather. The operation
engine's share is given to no piece (TBD-003). This piece also adds the
seven checks of `PRD/REQ-093` and, for the import of a layout, three things:
the two items that prevent a solve, an unclassified component and an
undefined support, and its finding, an entered value that looks wrong on the
evidence of the file and the model alone (`PRD/REQ-066`).

It serves three objectives of the
[decomposition](../../_Decomposition/DECOMPOSITION.md) (section 4):

- OBJ-001: activity A works from start to finish in the real window, and
  the assistant can do each step as the person can.
- OBJ-004: activity D works from start to finish. The person imports a
  CAEPIPE model, or the layout of a line from a PCF file, and keeps working
  on it.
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
| SOW-233 | An entered value that looks wrong on the evidence of the file and the model alone is a finding. The kind is CLM-004's one: one weight repeated across unlike components. DEL-09-04 enters the values from the file | OBJ-004, OBJ-011 | `PRD/REQ-066`, `PRD/REQ-093` |
| SOW-236 | An imported component still unclassified, and an imported support neither defined nor removed, are not yet defined. Each prevents a solve and is listed by the setup step, and SWBPIPE does not solve as though either were absent. DEL-09-04 brings them in | OBJ-004, OBJ-011 | `PRD/REQ-066`, `PRD/REQ-093`, `PRD/REQ-004` |

The rest of `PRD/REQ-094` belongs to DEL-07-02 (SOW-043): for each solved
case, the sum of the support loads beside the sum of the loads applied.

## Deliverable Definition — Ontology

The **setup step** is the list of what the model still needs, and of input
that looks wrong, graded as preventing a solve, a warning or a note. Activity
A step 2 calls this auditing (decomposition section 3, "setup step,
finding"). An **item** is one entry of that list: a missing value, something
not yet defined, or a finding.

A **finding** is input that is complete but looks wrong. There are eight
kinds:

- the seven checks of `PRD/REQ-093` (SOW-033 to SOW-039);
- the import of a layout's one finding (SOW-233; CLM-004).

A **missing value** is a value the model still needs before it can be
solved (`PRD/REQ-004`). Some of these are engineering data that SWBPIPE
never supplies (`PRD/REQ-002`, `PRD/REQ-003`). Two things are **not yet
defined** (SOW-236): an imported component still unclassified, and an
imported support neither defined nor removed. The setup step lists them with
the missing values (decomposition section 16, DEL-09-04's check (k)). The
**solver's own admission check** decides whether case solving refuses a
model as it stands. It is what IF-10 grades against.

An open condition, marked `TBD`, is an act the accepted decomposition gives
to no piece of work. It is settled when the decomposition, and section 15 of
`execution/PRODUCT_STRUCTURE.md`, give the act to a piece. A pull request
then reconciles this scope and removes the entry. The owner decides,
through Agent 0. Pull request 739 of `sgttomas/SWBPIPE` records each open
condition here as open. A point this scope calls **undecided** is one the
sources leave a builder to guess. Pull request 739 lists it for Agent 0, and
this scope settles none of them.

- **OUT-001** — MOD-10, model audit, at `product/crates/model-audit/`. This piece of work adds it and defines its published entry IF-10, the setup step's findings, graded. MOD-10 finds what is missing, what is not yet defined and what looks wrong, grades each item, and reads the solver's own admission check. Serves SOW-015, SOW-016, SOW-033 to SOW-041, SOW-233 and SOW-236.
- **OUT-002** — The totals of weight and centre of gravity in MOD-10: empty, with the contents of each operating condition, and with the contents of the test. Serves SOW-042.
- **OUT-003** — The setup step's panel, added to MOD-25, window shell, at `product/window/shell/`, through its extension point IF-28, adding a panel to the window. It lists the items with their grades and the totals, takes the person to each item, shows a finding marked as intended as such, and can be bypassed. Serves SOW-015, SOW-016, SOW-040, SOW-041 and SOW-042.
- **OUT-004** — Marking a finding as intended, added to MOD-09, operations and history, at `product/crates/operations/`, through its extension point IF-08, the one list of operations. This is the piece's only landing in MOD-09. Serves SOW-041.
- **OUT-005** — The change to MOD-07, case solving, at `product/crates/case-solving/`: its model checks move out into MOD-10. Serves SOW-016 and SOW-040.

Definitions and boundary:

- **CLM-001** — The parts this piece of work lands in, and how (decomposition sections 13 to 15):
  - MOD-10 adds, and defines IF-10;
  - MOD-07 changes, because its model checks move out;
  - MOD-09 adds, through IF-08 only;
  - MOD-25 adds, through IF-28.

  MOD-09's order does not include this piece. MOD-10 depends on MOD-01 (units), MOD-02 (model records), MOD-05 (loads) and MOD-07 (case solving). It does not depend on MOD-09, and MOD-09 does not depend on MOD-10. MOD-10 is high consequence. IF-10 is an in-process entry, and it may change freely. What it must hold: "A finding prevents a solve only where the solver's own admission check would refuse it".

  MOD-10 reads that check. That the check stays in case solving is a reading of MOD-10's description and its dependence on MOD-07. Which of the checks moved out of case solving form the admission check, and stay, and which move to MOD-10, is undecided. This piece of work removes none of the departures D-1 to D-9.
- **CLM-002** — Where the parts are at the earlier version, `a47e75ffc9`:
  - **Model checks before a solve, and topology (P-12):** `core/product_physics/src/validation.rs`, `core/product_physics/src/validation/` and `core/product_physics/src/topology.rs`. These are adapted: they are gathered into the audit, with `PRD/REQ-093`'s grades and the missing checks (`EarlierVersionAccount.csv`, P-12). When this piece starts they are inside case solving, which DEL-03-01 moved.
  - **The operation engine's model checks:** `core/model_operations/operation_applier/src/model_checks.rs`. That file runs the solve's own checks without solving, and calls the document validator, `document_validator::validate_model_document` (`model_checks.rs:48`). Every apply calls that validator too: `apply_operation` runs `run_with_context`, which checks every applied result with it and refuses one with a blocking finding (`lib.rs:2809-2817`). These are in operations, which DEL-05-02 moves (P-22). Taking them out is open (TBD-003).
  - **The window's checks and missing-data panels:** `apps/desktop/src/features/diagnostics/` and `apps/desktop/src/features/missing-data/`, part of P-55. They are adapted into the bypassable setup list, each item opening its field (`EarlierVersionAccount.csv`, P-55). P-55 also holds the solve panels (`solve/`). The account names no piece of work for them, and which piece carries them is undecided.

  An adapted part is moved into the new structure keeping its history, and is changed only there (`PRD/CON-07`; decomposition section 11, "Adapted").
- **CLM-003** — Other pieces of work own these acts:
  - `DEL-10-06`: the window shell, its extension point IF-28, and making the setup step and solve reachable.
  - `DEL-05-01`: the model's records, and defaults held as defaults. Its fields include those for findings marked as intended, an unclassified component, an undefined support, and a value marked as from the file.
  - `DEL-05-02`: the one list of operations, IF-08, and the operation engine it moves.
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
  - `DEL-09-04`: the import of a layout from a PCF file and its entry IF-18. That covers bringing in components for the person to classify, supports with no restraint, and the four values marked as from the file, and listing what is not brought in.
  - `DEL-02-01`: the earlier version's recorded results, and `PRD/CON-01`'s comparison.
  - `DEL-02-04`: the independent expected values for the totals of `PRD/REQ-094`.
  - `DEL-01-03`: the check of the build order.
  - `DEL-01-04`: the real-window runner.
  - `DEL-01-06`: the history check over every carried part, made when the earlier version is retired.

  Sources: decomposition sections 13 to 16, DL-48, and `Deliverables.csv`.
- **CLM-004** — The findings of SOW-233's kind are one, for the first release: one weight, marked as from the file, repeated across unlike components. "Each finding" of that kind means that one. Another is added only by a decision that names it. Agent 0 (HELP_HUMAN) settled this as a matter of precision, as `AGENTS.md` ("The owner's") provides, and pull request 739 of `sgttomas/SWBPIPE` records it. The reason: `PRD/REQ-066` gives one example ("such as") and no rule for others, and a check needs a list. The seven findings of `PRD/REQ-093` stay seven. This is an eighth kind, with its own source. What makes components "unlike" is undefined.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The setup step lists every value the model still needs before it can be solved, and names each one. A missing value is also reported in place, by name: in the place where the value is entered. Each finding is listed beside the missing values, in one list. That place is the layout table and the forms (DEL-10-02, DEL-10-05). This piece of work does not land in either, and which piece writes the report there is undecided. Source: SOW-015, SOW-016, SOW-040; `PRD/REQ-003`, `PRD/REQ-004`, `PRD/REQ-093`.
- **REQ-002** — SWBPIPE points out each of the seven kinds of input that is complete but looks wrong, as `PRD/REQ-093` lists them:
  1. a change of direction along a run with no bend;
  2. two nodes that are not joined, at one place or closer than a distance;
  3. an element shorter than a length;
  4. a change of size along a run with no reducer;
  5. two supports acting in the same direction at one point;
  6. a part of the piping joined to nothing or held by nothing;
  7. an end under pressure with no closure.

  Source: SOW-033 to SOW-039; `PRD/REQ-093`.
- **REQ-003** — The person can see and change the distance in the second check and the length in the third, and each check applies the value the model holds. Any value SWBPIPE offers for either is a default. It is shown as a default where it is entered, and it enters the model only when the person or the assistant puts it there. Two things are undecided: whether SWBPIPE offers a starting value for either, and whether the check runs before the model holds one. Source: SOW-034, SOW-035; `PRD/REQ-093`, `PRD/REQ-003`.
- **REQ-004** — Every item is graded as one that prevents a solve, a warning or a note. An item prevents a solve only where the model cannot be solved as it stands, that is, only where the solver's own admission check would refuse it. The grading agrees with that admission check.

  Three points are left open:
  - One further statement is a reading of `PRD/REQ-004` ("lists what the model still needs before it can be solved") and of section 16 ("grading agrees with the solver's admission"): a model the admission check refuses has at least one item that prevents a solve. The sources do not settle it, and it is undecided.
  - Of the items the admission check does not refuse, the sources do not say which are warnings and which are notes, among them each of the eight kinds of finding. That is undecided.
  - Which models case solving refuses is held fixed by no check in this scope as the model checks move out (AC-005).

  Source: SOW-040; `PRD/REQ-093`, `PRD/REQ-004`; IF-10; decomposition section 16.
- **REQ-005** — Each item names what it concerns and takes the person there. For a missing value, that means the field where the value is entered. Taking the person to a place in the model rests on the selection shared by every view. MOD-25 holds that selection and gives it to the view and the tables (section 13), and DEL-10-04 makes what is selected in one view selected in every view (`Deliverables.csv`). Opening a missing value's field rests on the layout table and the forms (REQ-001). Source: SOW-016, SOW-041; `PRD/REQ-004`, `PRD/REQ-093`; `EarlierVersionAccount.csv`, P-55; decomposition section 13.
- **REQ-006** — The person can mark a finding as intended, and it is then shown as such. The marking is an operation in the one list of operations, added through IF-08. It holds what IF-08 must hold: declared once, applied whole or not at all, and recording its author, its request and the origin of its values. The mark is held in the field of the model's records that DEL-05-01 defines for it. Whether a finding graded as preventing a solve can be marked as intended is undecided. Source: SOW-041; `PRD/REQ-093`; decomposition sections 14 and 15 (MOD-02, "findings marked as intended").
- **REQ-007** — The setup step can be bypassed: the person can go on to solve without passing through it. Source: SOW-016; `PRD/REQ-004`.
- **REQ-008** — SWBPIPE shows the weight of the system and its centre of gravity in three forms: empty, with the contents of each operating condition, and with the contents of the test. MOD-10 forms these totals.

  What the totals rest on:
  - They rest on the weights the loads part, MOD-05, gives. MOD-10 depends on MOD-05 (section 13). DEL-03-07 completes those weights with lining and coating, and it comes before this piece in case solving's order (section 15).
  - The sources do not settle whether the totals with each operating condition's contents and with the test's rest on DEL-03-03's work (each case's own condition, and the hydrostatic test case), or only on the model's records and MOD-05. That is undecided.

  What is undecided about how the totals are shown and checked:
  - The scope places their display in this piece's panel (OUT-003), but that is not settled. The earlier version's weight and centre-of-gravity panel is part of P-37a, which the account gives to DEL-07-02. Which piece carries the display is undecided.
  - Section 16 gives a hand calculation to compare with, and DEL-02-04's independent expected values include the totals of `PRD/REQ-094`. Where DEL-02-04's reference set states a criterion of agreement, it stays as the set states it. For the hand calculation the sources state none, and that is undecided.

  Source: SOW-042; `PRD/REQ-094`, `PRD/REQ-010`; decomposition sections 13, 15 and 16; `Deliverables.csv` (DEL-02-04, DEL-03-07).
- **REQ-009** — The assistant can work through the setup step as the person can: read its items and totals, and mark a finding as intended, by the same operation. Source: OBJ-001 and decomposition section 4; `PRD/REQ-070` ("work through the setup step").
- **TBD-002** — The accepted decomposition gives no piece of work the act of adding the reading of the setup step's items and totals to the one capability list, IF-29. Without that addition, the assistant cannot read the items and totals. The marking operation reaches the assistant through IF-08's list, so it does not wait on this. Waiting on it: the reading half of REQ-009 and AC-013, and the scripted client's reading in VER-005.
- **REQ-010** — The model checks, spread over the mechanics adapter and the operation engine, are gathered into one part, MOD-10, which defines IF-10. For the checks that move out of MOD-07 this can be examined now. For the operation engine's checks it is unmet, and cannot be examined, until TBD-003 is settled: no piece of work is given taking them out of operations. MOD-10 depends on no part other than MOD-01, MOD-02, MOD-05 and MOD-07. MOD-07 keeps the solver's own admission check, which MOD-10 reads, and where the line between the two falls is undecided (CLM-001). The parts this piece adapts from P-12 and P-55, the ones CLM-002 names, are in the new structure with their history reaching their locations at `a47e75ffc9` (CLM-002). The marking operation is added through IF-08, and the panel through IF-28. Neither changes its part's existing files. Source: CLM-001, CLM-002; `PRD/CON-07`; decomposition sections 11 and 13 to 15.
- **TBD-003** — The accepted decomposition gives no piece of work two acts: taking the operation engine's model checks out of operations, and deciding where the document validator lives, which every apply calls (CLM-002).
  - The register's note for this piece says it gathers the model checks "spread over the mechanics adapter and the operation engine" (`Deliverables.csv`). But section 15 lands this piece in MOD-09 only by adding through IF-08, and leaves it out of MOD-09's order.
  - Section 13 gives MOD-10 no dependency on MOD-09, and MOD-09 none on MOD-10. So the validator cannot move to MOD-10 while operations call it, and MOD-10 cannot call into operations.

  Waiting on it: the gathering of the operation engine's checks into MOD-10. For those checks REQ-010 and AC-014 are unmet, and VER-007 reports them as still in operations, until it is settled; they are not passed meanwhile. For the checks that move out of case solving, all three can be examined now.
- **REQ-011** — Order. Case solving's order in section 15 is an order of changes to case solving. In it, this piece's change comes last, after DEL-03-06 (a case solved on another case's lifted rests). That change starts only after DEL-03-06 has landed and held `PRD/CON-01`'s test. The piece is in phase 4, capability (`Deliverables.csv`). The sources say no more about when its other work, in MOD-10, MOD-09 and MOD-25, may start.

  It uses entries that must already exist:
  - IF-02, the model's records, defined by DEL-05-01, with the fields for an unclassified component, an undefined support and a value marked as from the file (DL-48);
  - IF-06, solving a case, defined by DEL-03-01;
  - IF-08, defined by DEL-05-02;
  - IF-28, defined by DEL-10-06;
  - `PRD/CON-01`'s comparison, from DEL-02-01.

  Two pieces rely, in their checks, on this setup step (SOW-131; decomposition section 16):
  - DEL-09-02 (import of a CAEPIPE model), on its listing an imported model's missing values;
  - DEL-09-04 (import of a layout from a PCF file), on its listing an unclassified component and an undefined support, its check (k).

  Source: decomposition sections 14 to 16; DL-48.
- **REQ-012** — Because it changes case solving, this piece of work carries `PRD/CON-01`'s comparison:
  - It compares with the results that DEL-02-01 records for the bound set, the groups G1 to G3 of section 11.
  - It runs the comparison through the path it changes, by `PRD/CON-01`'s test as `docs/PRD.md` states it.
  - It holds every recorded value and support state.
  - It runs the comparison together with the carried and new expected values (`PRD/CON-02`).

  Combinations are not part of `PRD/CON-01`'s test. The requests outside the bound set are held to their independent expected values alone: G4, and those that declare no pressure treatment (section 11; the risk R-1 of section 19). Where a requirement releases a recorded result, the work names that single result, with its case and its requirement, and every other value stays held. Section 15 foresees no release for this piece of work.

  Two values the owner has decided on are not yet numbers: the tolerances for the reference sets' criteria, and the tolerance for `PRD/CON-01`'s comparison. Both are to be set to engineering practice, on a proposal Agent 0 owes the owner. Until the owner decides, every reference criterion stays as its reference set states it, and `PRD/CON-01`'s test stays as `docs/PRD.md` has it. Source: decomposition sections 11, 15, 16 and 19.
- **REQ-013** — This piece of work shall perform no act owned by another deliverable, and shall perform no act owned by another package. These acts belong to the owners named in CLM-003:
  - the window shell, IF-28, and making the setup step and solve reachable;
  - the model's record fields and their definition, and a default held as a default;
  - the one list of operations, and the operation engine;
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
  - reading a PCF file, bringing its components, supports and four values into the model, and listing what is not brought in;
  - recording the earlier version's results;
  - the expected values for the totals;
  - the build-order check;
  - the real-window runner;
  - the history check over every carried part.

  Source: CLM-003.
- **REQ-014** — An imported component still unclassified, and an imported support neither defined nor removed, are not yet defined. The setup step lists each one with the missing values, names it, and grades it as preventing a solve. SWBPIPE does not solve as though either were absent. The checks read these from the model's records (DEL-05-01's fields), so they need no importer. Source: SOW-236; `PRD/REQ-066`, `PRD/REQ-093`, `PRD/REQ-004`; decomposition section 16 (DEL-05-05, and DEL-09-04's check (k)); DL-48.
- **TBD-001** — The accepted decomposition gives no piece of work the act of making the solver's own admission check refuse a model with an unclassified component or an undefined support. The decomposition says each prevents a solve (SOW-236). IF-10 lets an item prevent a solve only where that admission check would refuse the model. So REQ-014's grade, and SWBPIPE not solving as though either were absent, rest on that refusal. Waiting on it: the refusal in AC-018, and VER-002's comparison of the grade with the admission check on VER-009's first two models.
- **REQ-015** — An entered value that looks wrong on the evidence of the file and the model alone is a finding. The findings of this kind are the one CLM-004 lists: one weight, marked as from the file, repeated across unlike components. Like every finding, it is listed beside the missing values, graded (REQ-004), names what it concerns and takes the person there (REQ-005), and can be marked as intended (REQ-006). The check reads the model's records, with their values marked as from the file, so it needs no importer. What makes components "unlike" is undefined (CLM-004). Source: SOW-233; `PRD/REQ-066`, `PRD/REQ-093`; CLM-004; decomposition section 16; DL-48.

- **AC-001** — On a test model built to lack each kind of value a solve needs, the setup step lists each missing value by name. On a model holding a missing value and a finding together, both are listed, in one list. Source: SOW-015, SOW-016, SOW-040.
- **AC-002** — In the real window, each missing value of that model is reported by name at the place where it is entered. Source: SOW-015.
- **AC-003** — Each of the seven findings of REQ-002 is raised on a test model built to show it, and only that finding is raised. It is not raised once that one defect is corrected. Source: SOW-033 to SOW-039; decomposition section 16.
- **AC-004** — The distance and the length of REQ-003 can be seen and changed by the person. Changing either one changes whether its finding is raised, on a model placed either side of the value. A value SWBPIPE offers for either is shown as a default and is not in the model until someone puts it there. Source: SOW-034, SOW-035; `PRD/REQ-003`.
- **AC-005** — Every item has one of the three grades. On every test model of AC-001, AC-003, AC-017 and AC-019, an item prevents a solve only where the solver's own admission check refuses the same model. That such an item is present wherever the check refuses the model rests on the reading in REQ-004 that the sources do not settle. Source: SOW-040; IF-10; decomposition section 16.
- **AC-006** — On every recorded case of the bound set that the solver admits, no item prevents a solve. Source: IF-10; `PRD/REQ-093`.
- **AC-007** — Each item names what it concerns. Source: SOW-041.
- **AC-008** — In the real window, choosing an item takes the person to it: to the field where a missing value is entered, or to the place a finding concerns. Source: SOW-016, SOW-041.
- **AC-009** — A finding marked as intended by the operation of REQ-006 is shown as intended, and the change records its author, its request and the origin of its values. Source: SOW-041; IF-08.
- **AC-010** — In the real window, on a model just opened that has items, the person can request a solve without first visiting the setup step. Source: SOW-016.
- **AC-011** — The weight and the centre of gravity of a test model are compared, in each of three forms: empty, with each operating condition's contents, and with the test's contents. They match a hand calculation of that model, and DEL-02-04's independent expected values for the totals of `PRD/REQ-094` where its reference set has them. The criterion of agreement with the hand calculation is undecided (REQ-008). Source: SOW-042; decomposition section 16; `Deliverables.csv`, DEL-02-04.
- **AC-012** — In the real window, the person sees the weight and the centre of gravity: empty, with each operating condition's contents, and with the test's contents. Each is shown under the name of its condition, and each matches the hand calculation of AC-011. Source: SOW-042.
- **AC-013** — A scripted client, through the assistant's tools, reads the setup step's items and totals and marks a finding as intended by the same operation as the person. Source: OBJ-001; `PRD/REQ-070`.
- **AC-014** — MOD-10 builds as its own part and depends only on MOD-01, MOD-02, MOD-05 and MOD-07. Every model check named in CLM-002 is found in MOD-10, or in MOD-07 where it is the solver's own admission check, and nowhere else. For the checks of P-12 this can be examined now. For the operation engine's checks it is unmet until TBD-003 is settled, and is not passed meanwhile. The marking operation and the panel are added through IF-08 and IF-28 in files of their own. Source: REQ-010; CLM-001, CLM-002.
- **AC-015** — `PRD/CON-01`'s comparison passes, through the changed path, on every recorded value and support state of the bound set. Any result released is named singly, with its case and its requirement. The carried and new expected values are met as their reference sets state them. Source: REQ-012; decomposition sections 15 and 16.
- **AC-016** — The work contains no act that REQ-013 assigns to another piece of work. Source: REQ-013; CLM-003.
- **AC-017** — Two models are built without the importer: one whose records hold an unclassified component, and one whose records hold a support neither defined nor removed. On each, the setup step lists the component or support with the missing values, names it, and grades it as preventing a solve. Each item is no longer listed once that component is classified, or that support is defined or removed. Source: SOW-236; decomposition section 16.
- **AC-018** — On each of those two models, the solver's own admission check refuses the model, and SWBPIPE does not solve it as though the component or support were absent. Each model is otherwise solvable: it solves once its one component is classified, or its one support is defined or removed. Source: SOW-236; IF-10; decomposition section 16 (DEL-09-04's check (k)).
- **AC-019** — A model is built without the importer whose records hold one weight, marked as from the file, repeated across unlike components. On it, the finding of REQ-015 is raised and names those components. It is not raised once one of the weights is changed. No other finding of that kind is raised on any test model. Source: SOW-233; CLM-004; decomposition section 16.
- **AC-020** — Each part this piece adapts from P-12 and P-55, the ones CLM-002 names, is in the new structure with its history reaching its location at `a47e75ffc9`. Source: REQ-010; CLM-002; `PRD/CON-07`; decomposition section 11.

## Production and Verification Method — Praxeology

Choices that define the product:

- Grading reads the solver's own admission check. MOD-10 does not judge for
  itself whether a model can be solved (IF-10; decomposition section 13).
- The checks run on the model's records, as IF-02 gives them. That includes
  what an import leaves unclassified, undefined or marked as from the file,
  so no check needs the importer (DL-48). Nothing in the setup step changes
  the model except the marking operation, which goes through the one list of
  operations (IF-08).
- The panel is added through IF-28 and the operation through IF-08, so that
  neither the shell nor the operation list changes (decomposition section 15).
- An adapted part is moved with its history, then changed (`PRD/CON-07`).
- This piece of work changes case solving, a high-consequence part, and so
  bears on numerical meaning (`AGENTS.md`, "Verification"). Its targeted
  regression checks are VER-002 and VER-006. The author runs both. The
  independent reviewer runs VER-006, the decisive comparison, at the reviewed
  head.

- **VER-001** — Executable check (it observes the setup step's items on test models, each built to show one kind of missing value or one of the seven findings of REQ-002, on the same model with that defect corrected, and on one model holding a missing value and a finding together): every kind is listed by name; both items of the combined model are listed in one list; each finding is raised only on its own model and not once it is corrected; each item names what it concerns; and moving the distance or the length across a model's value changes whether its finding is raised.
- **VER-002** — Executable check (it observes each item's grade beside the solver's own admission check on the same model): on every test model of VER-001 and VER-009, an item prevents a solve only where the admission check refuses the model, and the check reports each refused model that has no such item, which fails AC-005 only if the reading in REQ-004 is settled as written; on VER-009's first two models the admission check refuses and no solve proceeds as though the component or support were absent, and the same models with the component classified, or the support defined or removed, solve; and on every recorded case of the bound set that the solver admits, no item prevents a solve.
- **VER-003** — Executable check (it observes the marking operation through the one list of operations from a test caller): the finding is then shown as intended, and the change records its author, its request and the origin of its values.
- **VER-004** — Comparison with a named reference (a hand calculation, made without product code, of a test model's weight and centre of gravity, empty, with each operating condition's contents and with the test's contents; and DEL-02-04's independent expected values for the totals of `PRD/REQ-094`, under the criterion its reference set states): it observes MOD-10's totals in each of the three forms.
- **VER-005** — Executable check (DEL-01-04's runner, with a step file of its own in the real window, and its scripted client through the assistant's tools), with a comparison with a named reference for the totals (the hand calculation of VER-004). It observes: on a model just opened that has items, a solve requested before the setup step is visited; the setup step reached in the window, listing a missing value and a finding of one model together; each missing value reported by name where it is entered; an item chosen taking the person to its field or place; the distance and length seen and changed, with any offered value shown as a default; a finding marked as intended and shown so; the totals shown, each number under the name of its condition, against the hand calculation; the scripted client reading the items and totals and marking a finding.
- **VER-006** — Comparison with a named reference (the earlier version's recorded results, as DEL-02-01 records them for the bound set G1 to G3, together with the carried and new reference packages' expected values): it observes `PRD/CON-01`'s four clauses on every recorded case, run through case solving as this piece of work leaves it, and each released result named singly. The author runs it, and the independent reviewer runs it again at the reviewed head.
- **VER-007** — Executable check (DEL-01-03's build-order check, and a search of the product's source): it observes that MOD-10 is its own build unit and depends only on MOD-01, MOD-02, MOD-05 and MOD-07; that no model check named in CLM-002 remains outside MOD-10, except the solver's own admission check in MOD-07, the operation engine's checks being reported as still in operations, and the criterion as unmet for them, until TBD-003 is settled; and that the operation and the panel are added in files of their own.
- **VER-008** — Judgment by the independent reviewer of the pull request, who examines the diff against REQ-013 and CLM-003 and names any act that belongs to another piece of work.
- **VER-009** — Executable check (it observes the setup step's items on models built from records alone, with no importer: one holding an unclassified component, and the same with it classified; one holding a support neither defined nor removed, and the same with it defined, and with it removed; one holding one weight, marked as from the file, repeated across unlike components, and the same with one of those weights changed). The first two each list their component or support with the missing values, named and graded as preventing a solve, and list neither once it is classified, defined or removed. The third raises the finding of REQ-015, naming the components, and does not raise it once a weight is changed. No other finding of that kind is raised on any test model.
- **VER-010** — Executable check (this piece's own, observing Git history): `git log --follow` on each file this piece adapts from P-12 and P-55, the ones CLM-002 names, reaches its location at `a47e75ffc9`. It does not wait on DEL-01-06, which makes the same check for every carried part when the earlier version is retired.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is fewer places that decide what is checked before a solve: one part, reading the solver's own admission check rather than repeating it. Less code is better, and so is deleting the scattered checks rather than wrapping them. This may never be gained by dropping any finding of REQ-002 or REQ-015, any missing value, anything not yet defined, or any grade, or by letting a grade disagree with what the solver refuses.
- **AX-002** — Better is an audit that tells the engineer more, with nothing decided for them. An item names what it concerns and takes the person there. A threshold is theirs to see and change. A finding they mark as intended stays visible as intended. This may never be gained by supplying a value silently or by blocking a solve the solver would admit.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001, OBJ-011 | REQ-001 | AC-001 | VER-001 | The kinds of missing value come from what the solver's admission check needs, not from what happens to be listed. A model lacking a kind that no item names fails. A list that shows only one item of the combined model fails. |
| OUT-003 | OBJ-001, OBJ-011 | REQ-001 | AC-002 | VER-005 | A missing value shown only in the setup list, and not where it is entered, fails. Which piece writes the report in the layout table and the forms is undecided (REQ-001), so the step can run only once that is settled. |
| OUT-001 | OBJ-001 | REQ-002 | AC-003 | VER-001 | The population is the seven kinds `PRD/REQ-093` names, one model for each. A check that is missing, or one raised on the corrected model or on another kind's model, fails. |
| OUT-001 | OBJ-001, OBJ-011 | REQ-003 | AC-004 | VER-001, VER-005 | A fixed or hidden threshold fails the change across the value. A value applied without being shown as a default fails in the window. |
| OUT-001 | OBJ-001, OBJ-004 | REQ-004, CLM-001 | AC-005 | VER-002 | The admission check is the solver's own. A grade of preventing a solve where the solver admits the model fails. A refused model with no such item fails only if the reading in REQ-004 is settled as written. On AC-017's models the comparison waits on TBD-001. The grading follows the admission check wherever it is put. No check in this scope holds the set of models case solving refuses fixed across the move of the model checks, and `PRD/CON-01` binds only cases that solved. |
| OUT-001 | OBJ-001 | REQ-004, CLM-001 | AC-006 | VER-002 | The recorded cases of the bound set are a population independent of the test models. Any item preventing a solve on a case the solver admits fails. |
| OUT-001 | OBJ-001 | REQ-005 | AC-007 | VER-001 | An item without the identity of what it concerns fails. |
| OUT-003 | OBJ-001 | REQ-005 | AC-008 | VER-005 | An item that does not take the person to the field or place it concerns, in the real window, fails. |
| OUT-004 | OBJ-001 | REQ-006 | AC-009 | VER-003 | A mark made outside the one list of operations, a mark not shown, or a change without author, request and origin fails. |
| OUT-003 | OBJ-001 | REQ-007 | AC-010 | VER-005 | The solve is requested before the setup step is ever visited. A window that requires one visit first fails. |
| OUT-002 | OBJ-001 | REQ-008 | AC-011 | VER-004 | The hand calculation is made without product code. DEL-02-04's values are independent expected values. A total missing for any of the three forms, or one differing from either reference, fails. For the hand calculation the criterion of agreement is undecided, and no threshold is supplied here. |
| OUT-003 | OBJ-001 | REQ-008 | AC-012 | VER-005 | Each number shown, with the condition it is shown under, is compared with the hand calculation. Totals missing, shown for fewer than the three forms, or shown under the wrong condition, fail. Which piece carries the display is undecided (REQ-008). |
| OUT-003 | OBJ-001 | REQ-009 | AC-013 | VER-005 | The scripted client reaches only the assistant's tools. If it cannot read the items or make the mark, the check fails. Serving the tools from the capability list is DEL-10-01's and DEL-11-01's. Reading the items and totals cannot be examined until TBD-002 is settled. The marking can be examined now. |
| OUT-005 | OBJ-001 | REQ-010, REQ-011, CLM-001, CLM-002 | AC-014 | VER-007 | The list of checks to be gathered comes from CLM-002, not from what is found in MOD-10. A planted dependency against the order, or a check found elsewhere, fails. Which checks count as the admission check is undecided (CLM-001), and the search can be judged only against that decision. For the operation engine's checks the criterion is unmet, and cannot be examined, until TBD-003 is settled; the checks of P-12 alone do not pass it. |
| OUT-005 | OBJ-001 | REQ-012 | AC-015 | VER-006 | The reference is the earlier version's recorded results for the bound set, with the reference packages. Agreement shows consistency with the earlier version, not correctness. Requests outside the bound set are held to expected values alone, and a difference in them is not detected (R-1). |
| OUT-001 | OBJ-001, OBJ-004, OBJ-011 | REQ-013, CLM-003 | AC-016 | VER-008 | The owners come from decomposition sections 13 to 16 and DL-48. A diff that writes another piece of work's act fails review. |
| OUT-001 | OBJ-004, OBJ-011 | REQ-014 | AC-017 | VER-009 | The models are built from records alone, so the importer cannot hide a gap. A component or support that is not listed, not named or not graded as preventing a solve fails. So does one still listed once classified, defined or removed. |
| OUT-001 | OBJ-004, OBJ-011 | REQ-014, CLM-001 | AC-018 | VER-002 | The controls solve once the one thing is classified, defined or removed, so a refusal for another reason fails. No piece of work is yet given the refusal (TBD-001). Until it is settled the refusal cannot be examined, and it is not met by grading alone. The controls can be examined now. |
| OUT-001 | OBJ-004, OBJ-011 | REQ-015, CLM-004 | AC-019 | VER-009 | The population is CLM-004's one finding. A finding that is not raised, that is raised once the weights differ, or that comes with a finding of this kind CLM-004 does not list, fails. What makes components unlike is undefined (CLM-004). Until it is defined, whether a test model's components are unlike is open to dispute. |
| OUT-005 | OBJ-001 | REQ-010, CLM-002 | AC-020 | VER-010 | The locations at `a47e75ffc9` come from the account (P-12, P-55), not from the new structure. A part written afresh, with no history reaching its old location, fails. |
