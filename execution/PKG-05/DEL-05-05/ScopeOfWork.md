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
contents, in the setup step beside what the model still needs. The person
and the assistant both read the items and the totals through the one
capability list.

The register puts it this way: it "Gathers into one part the model checks in
case solving that only warn or inform, gives the on-demand reading the
operation engine gave, and adds seven checks with PRD/REQ-066's finding, with
its window" (`Deliverables.csv`, DEL-05-05). The seven checks are those of
`PRD/REQ-093`. PRD/REQ-066's finding is an entered value that looks wrong on the
evidence of the file and the model alone (`PRD/REQ-066`). The two refusals
of the import of a layout, an unclassified component and an undefined
support, are the solver's admission check's (DEL-03-14). This piece lists
them.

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
| SOW-236 | An imported component still unclassified, and an imported support neither defined nor removed, are not yet defined. Each prevents a solve and is listed by the setup step, and SWBPIPE does not solve as though either were absent. DEL-09-04 brings them in, and DEL-03-14 makes the solver's admission check refuse them | OBJ-004, OBJ-011 | `PRD/REQ-066`, `PRD/REQ-093`, `PRD/REQ-004` |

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
the missing values (decomposition section 16, DEL-09-04's check (k)).

The **solver's own admission check** is every check that refuses a solve. It
stays in case solving and is published in IF-06 for the audit to read. "A
refusal is what a solve decides from the model and its cases before it
solves, the dense memory guard included". "An end met only while solving,
such as a singular system or a support loop that does not settle, is an
outcome, not a refusal" (section 15, "The admission check and the audit,
stated once"). From DEL-03-14 on, the check run alone gives "exactly the
refusals a solve would give, each by code and by the case and item it
names" (section 14, IF-06).

An **open condition**, marked `TBD`, is an act the accepted decomposition
gives to no piece of work. It is settled when the decomposition, and section
15 of `execution/PRODUCT_STRUCTURE.md`, give the act to a piece. A pull
request then reconciles this scope and removes the entry. The owner decides,
through Agent 0. A point this scope calls **undecided** is one the sources
leave a builder to guess. Pull request 739 of `sgttomas/SWBPIPE` listed it
for Agent 0, and this scope settles none of them.

- **OUT-001** — MOD-10, model audit, at `product/crates/model-audit/`. This piece of work adds it and defines its published entry IF-10, the setup step's findings, graded. MOD-10 finds what is missing, what is not yet defined and what looks wrong, grades each item, and reads the solver's own admission check. Serves SOW-015, SOW-016, SOW-033 to SOW-041, SOW-233 and SOW-236.
- **OUT-002** — The totals of weight and centre of gravity in MOD-10: empty, with the contents of each operating condition, and with the contents of the test. Serves SOW-042.
- **OUT-003** — The setup step's panel, added to MOD-25, window shell, at `product/window/shell/`, through its extension point IF-28, adding a panel to the window. It lists the items with their grades, and the totals beside them. It takes the person to each item, shows a finding marked as intended as such, and can be bypassed. Serves SOW-015, SOW-016, SOW-040, SOW-041 and SOW-042.
- **OUT-004** — Marking a finding as intended, added to MOD-09, operations and history, at `product/crates/operations/`, through its extension point IF-08, the one list of operations. This is the piece's only landing in MOD-09. Serves SOW-041.
- **OUT-005** — The change to MOD-07, case solving, at `product/crates/case-solving/`: "its model checks that only warn or inform move out" into MOD-10. Serves SOW-016 and SOW-040.
- **OUT-006** — Reading the setup step's items and the totals, added to MOD-19, application core, at `product/app/`, through its extension point IF-29, the one capability list. The person and the assistant read them from it. Serves SOW-016 and SOW-042.

Definitions and boundary:

- **CLM-001** — The parts this piece of work lands in, and how (decomposition sections 13 to 15):
  - MOD-10 adds, and defines IF-10;
  - MOD-07 changes (its model checks that only warn or inform move out);
  - MOD-09 adds, through IF-08 only;
  - MOD-19 adds, through IF-29;
  - MOD-25 adds, through IF-28.

  MOD-09's order does not include this piece. MOD-10 depends on MOD-01 (units), MOD-02 (model records), MOD-05 (loads) and MOD-07 (case solving). It does not depend on MOD-09, and MOD-09 does not depend on MOD-10. MOD-10 is high consequence. IF-10 is an in-process entry, and it may change freely.

  What IF-10 must hold: "A finding prevents a solve only where the solver's own admission check would refuse it: every check that refuses a solve is that admission check and stays in case solving; the checks that only warn or inform are the audit's, graded by PRD/REQ-093; the audit prevents no solve of its own (section 15)". This piece of work removes none of the departures D-1 to D-9.
- **CLM-002** — Where the parts are at the earlier version, `a47e75ffc9`:
  - **Model checks before a solve, and topology (P-12):** `core/product_physics/src/validation.rs`, `core/product_physics/src/validation/` and `core/product_physics/src/topology.rs`. They are adapted: "The checks that refuse a solve stay in case solving as its admission check, which DEL-03-14 extends to PRD/REQ-066's two items and completes, so that run alone it refuses exactly what a solve refuses; those that only warn or inform are gathered into the audit with PRD/REQ-093's grades and the missing checks" (`EarlierVersionAccount.csv`, P-12, done by DEL-05-05 and DEL-03-14). When this piece starts they are inside case solving, which DEL-03-01 moved.
  - **The operation engine's on-demand model checks:** `core/model_operations/operation_applier/src/model_checks.rs`. They are not carried, the audit giving that reading. The engine's document validator moves to the records (DEL-05-01) (`EarlierVersionAccount.csv`, P-22). These checks "read that part together with the document validator", where that part is the admission check the earlier version runs alone (section 15).
  - **The window's checks and missing-data panels:** `apps/desktop/src/features/diagnostics/` and `apps/desktop/src/features/missing-data/`, part of P-55. They are adapted into the bypassable setup list, each item opening its field (`EarlierVersionAccount.csv`, P-55). P-55 also holds the solve panels (`solve/`). The account names no piece of work for them, and which piece carries them is undecided.

  An adapted part is moved into the new structure keeping its history, and is changed only there (`PRD/CON-07`; decomposition section 11, "Adapted").
- **CLM-003** — Other pieces of work own these acts:
  - `DEL-10-06`: the window shell, its extension point IF-28, and making the setup step and solve reachable.
  - `DEL-05-01`: the model's records, and defaults held as defaults. Its fields include those for findings marked as intended, an unclassified component, an undefined support, and a value marked as from the file. It also holds the one validator of what a valid model is, which every opening and every change calls.
  - `DEL-05-02`: the one list of operations, IF-08, and the operation engine it moves.
  - `DEL-05-03`: undo and redo of every change.
  - `DEL-03-14`: the solver's admission check, complete. That covers its refusal of an unclassified component and an undefined support, and running alone to give exactly the refusals a solve gives.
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
  - `DEL-09-02`: listing what an imported CAEPIPE model could not carry, and leaving unsupplied a value a blank field takes from elsewhere.
  - `DEL-09-04`: the import of a layout from a PCF file and its entry IF-18. That covers bringing in components for the person to classify, supports with no restraint, and the four values marked as from the file, and listing what is not brought in.
  - `DEL-02-01`: the earlier version's recorded results, and the one comparison that applies `PRD/CON-01`'s test and `PRD/CON-02`'s rule.
  - `DEL-02-04`: the independent expected values for the totals of `PRD/REQ-094`.
  - `DEL-01-03`: the check of the build order.
  - `DEL-01-04`: the real-window runner.
  - `DEL-01-06`: the history check over every carried part, made when the earlier version is retired.

  Sources: decomposition sections 13 to 16, DL-48 to DL-50, and `Deliverables.csv`.
- **CLM-004** — The findings of SOW-233's kind are one, for the first release. The register says: "For the first release the only such finding is the one PRD/REQ-066 names, one weight repeated across unlike components: a criterion that says 'each finding' means that finding, and another is added only by a decision that names it" (`Deliverables.csv`, DEL-05-05; DL-49 (3)). It is a matter of precision settled by Agent 0 (HELP_HUMAN), as `AGENTS.md` ("The owner's") provides, "because PRD/REQ-066 gives one example and no rule for others, and a check needs a list". The weight is one marked as from the file (decomposition section 16). The seven findings of `PRD/REQ-093` stay seven, and this is an eighth kind, with its own source. What makes components "unlike" is undefined.
- **CLM-005** — A blank field in an imported CAEPIPE file. Agent 0 (HELP_HUMAN) settled it, as `AGENTS.md` ("The owner's") provides: HELP_HUMAN "may settle a matter of precision or detail … recording the resolution and its reason in the governing scope".
  - The resolution: "Where the format's documentation says a blank means the thing is absent or zero (no insulation, no offset, no gap), the file states that, and the import reads it so. Where the documentation says a blank takes a value from anywhere else (a code, a library, a material, a calculation from other fields, or any non-zero default), the value is not held by the file: it is not supplied and the setup step lists it as missing. A shear modulus that could be worked out stays not supplied."
  - The reason: "PRD/REQ-061's own example is a value taken from elsewhere, and nothing of that kind ships with the app; a documented blank-means-none is the file's own statement, and listing each as missing would make every import ask the person for things the file already says."

  Reading the file is DEL-09-02's. Listing such a value as missing is this piece's.
- **CLM-006** — A miss a piece did not cause, as Agent 0 settled it: "A piece is stopped by an expected value that agreed at its base and misses at its head, and by a miss at its base that is larger at its head. A miss present and no larger at both is reported by name with both values and stays unmet for the product; it stops the piece unless it is on a list of misses the owner has let stand for the time being, kept in the repository with the owner's decision beside each entry. Nothing goes on that list except by the owner's decision, which CON-02 already brings about: the measurement reports each miss to the owner with its cause. A miss on the list that grows fails." Its reason: "letting a known miss stand is accepting a risk, which is the owner's; and without such a list CON-04's check could pass no change while any inherited miss exists." Authority: `AGENTS.md`, "The owner's" (HELP_HUMAN "may settle a matter of precision or detail that cannot otherwise be resolved, by a practical resolution within normative engineering practice, recording the resolution and its reason in the governing scope"). It concerns `PRD/CON-02`'s expected values only; the comparison with the earlier version's recorded results under `PRD/CON-01` stays blocking (AC-015). Which piece keeps the list is TBD-005.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The setup step lists every value the model still needs before it can be solved, and names each one. A value an imported CAEPIPE file leaves unsupplied, because its blank would take a value from elsewhere, is among them (CLM-005). A missing value is also reported in place, by name: in the place where the value is entered. Each finding is listed beside the missing values, in one list. That place is the layout table and the forms (DEL-10-02, DEL-10-05), and reporting there is TBD-004. Source: SOW-015, SOW-016, SOW-040; `PRD/REQ-003`, `PRD/REQ-004`, `PRD/REQ-093`; CLM-005.
- **TBD-004** — The accepted decomposition gives no piece of work the act of reporting a missing value in place, by name, in the layout table and the forms. That includes opening that value's field there from its item. SOW-015 is this piece's, but it lands in neither the tables (MOD-24) nor the forms. The scopes of DEL-10-02 and DEL-10-05 hold the same open condition (DEL-10-02/TBD-001 and DEL-10-05/TBD-001). Waiting on it: AC-002, AC-008 for a missing value's field, and those parts of VER-005, which are not passed meanwhile.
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
- **REQ-004** — Every item is graded as one that prevents a solve, a warning or a note.
  - The audit shows the admission check's refusals as items that prevent a solve, and prevents no solve of its own. An item prevents a solve where, and only where, it is one of those refusals.
  - Because the admission check run alone refuses exactly what a solve refuses (DEL-03-14), the setup step lists everything the model still needs before it can be solved. A model the admission check refuses therefore has at least one item that prevents a solve.
  - The checks that only warn or inform come into the audit with PRD/REQ-093's grades.
  - Which of the eight kinds of finding are warnings and which are notes the sources do not say. That is undecided.

  Source: SOW-040; `PRD/REQ-093`, `PRD/REQ-004`; IF-10; decomposition section 15 ("The admission check and the audit, stated once") and section 16; `Deliverables.csv`, DEL-05-05.
- **REQ-005** — Each item names what it concerns and takes the person there. For a missing value, that means the field where the value is entered (TBD-004). Taking the person to a place in the model rests on the selection shared by every view. MOD-25 holds that selection and gives it to the view and the tables (section 13), and DEL-10-04 makes what is selected in one view selected in every view (`Deliverables.csv`). Source: SOW-016, SOW-041; `PRD/REQ-004`, `PRD/REQ-093`; `EarlierVersionAccount.csv`, P-55; decomposition section 13.
- **REQ-006** — The person can mark a finding as intended, and it is then shown as such. The marking is an operation in the one list of operations, added through IF-08. It holds what IF-08 must hold: declared once, applied whole or not at all, and recording its author, its request and the origin of its values. The mark is held in the field of the model's records that DEL-05-01 defines for it. Whether a finding graded as preventing a solve can be marked as intended is undecided. Source: SOW-041; `PRD/REQ-093`; decomposition sections 14 and 15 (MOD-02, "findings marked as intended").
- **REQ-007** — The setup step can be bypassed: the person can go on to solve without passing through it. Source: SOW-016; `PRD/REQ-004`.
- **REQ-008** — SWBPIPE shows the weight of the system and its centre of gravity in three forms: empty, with the contents of each operating condition, and with the contents of the test. MOD-10 forms these totals. They are shown in the setup step, beside what the model still needs, and read the same model (`Deliverables.csv` notes; DL-49).

  They are run against DEL-02-04's expected values for the totals of `PRD/REQ-094`, in each of the three forms (decomposition section 16; DL-50, point 30). They are held by the criterion `PRD/CON-02` gives them, as DEL-02-04's reference set applies it. Under `PRD/CON-02`, a quantity formed without a solve keeps the criterion its reference states, and takes the rule where it states none. Whether these totals are such a quantity is DEL-02-04's reading.

  What the totals rest on:
  - They rest on the weights the loads part, MOD-05, gives. MOD-10 depends on MOD-05 (section 13). DEL-03-07 completes those weights with lining and coating, and comes before this piece in case solving's order (section 15); the loads part's order ends with DEL-03-07 and does not include this piece.
  - The sources do not settle whether the totals with each operating condition's contents and with the test's rest on DEL-03-03's work (each case's own condition, and the hydrostatic test case), or only on the model's records and MOD-05. That is undecided.

  The earlier version's weight and centre-of-gravity panel is part of P-37a, which the account gives to DEL-07-02. Source: SOW-042; `PRD/REQ-094`, `PRD/REQ-010`, `PRD/CON-02`; decomposition sections 13, 15 and 16; DL-49; DL-50; `Deliverables.csv` (DEL-02-04, DEL-03-07, DEL-05-05).
- **REQ-009** — The assistant can work through the setup step as the person can: read its items and totals, and mark a finding as intended, by the same operation. This piece adds the reading of the setup step's items and the totals to the one capability list (IF-29), in files of its own. The person and the assistant both read them from it. The marking reaches both as an operation of IF-08's list. Source: OBJ-001 and decomposition section 4; `PRD/REQ-070` ("work through the setup step"); DL-49 (4); `Deliverables.csv`, DEL-05-05 ("the items and the totals are read through the one capability list, by the person and by the assistant"); section 15.
- **REQ-010** — The model checks in case solving that only warn or inform are gathered into one part, MOD-10, which defines IF-10. Every check that refuses a solve stays in case solving as its admission check, which MOD-10 reads.

  The operation engine's on-demand model checks are not carried. The audit gives the reading they gave: the admission check's refusals and the records' validator's findings on the model (section 15; P-22). No model check remains in operations. MOD-10 depends on no part other than MOD-01, MOD-02, MOD-05 and MOD-07.

  The parts this piece adapts from P-12 and P-55, the ones CLM-002 names, are in the new structure with their history reaching their locations at `a47e75ffc9` (CLM-002). The marking operation is added through IF-08, the reading through IF-29, and the panel through IF-28. None changes its part's existing files. Source: CLM-001, CLM-002; `PRD/CON-07`; decomposition sections 11 and 13 to 15; DL-49 (A), (D).
- **REQ-011** — Order. Case solving's order in section 15 is an order of changes to case solving. In it, this piece's change comes last, after DEL-03-14 (the solver's admission check, complete). That change starts only after DEL-03-14 has landed and held `PRD/CON-01`'s test. The piece is in phase 4, capability (`Deliverables.csv`). The sources say no more about when its other work, in MOD-10, MOD-09, MOD-19 and MOD-25, may start.

  It uses entries that must already exist:
  - IF-02, the model's records, defined by DEL-05-01, with the fields for an unclassified component, an undefined support and a value marked as from the file (DL-48), and with the records' validator;
  - IF-06, solving a case, defined by DEL-03-01, with the admission check run alone, completed by DEL-03-14;
  - IF-08, defined by DEL-05-02;
  - IF-28, defined by DEL-10-06;
  - IF-29, defined by DEL-10-01;
  - the one comparison from DEL-02-01, which applies `PRD/CON-01`'s test and `PRD/CON-02`'s rule;
  - DEL-02-04's expected values for the totals.

  Two pieces rely on this setup step:
  - DEL-09-02 (import of a CAEPIPE model), in its check, on its listing an imported model's missing values (SOW-131; decomposition section 16);
  - DEL-09-04 (import of a layout from a PCF file), on its listing an unclassified component and an undefined support, its check (k). DEL-09-04 is done only after this piece (decomposition section 15, "For the owner"; DL-49).

  Source: decomposition sections 14 to 16; DL-48; DL-49.
- **REQ-012** — Because it changes case solving, this piece of work carries `PRD/CON-01`'s comparison:
  - It compares with the results that DEL-02-01 records for the bound set, the groups G1 to G3 of section 11.
  - It runs the comparison through the path it changes, by `PRD/CON-01`'s test as `docs/PRD.md` states it.
  - It holds every recorded value and support state.

  The carried and new expected values (DEL-02-02, DEL-02-03, DEL-02-04) are held beside it, through DEL-02-01's one comparison (DL-50):
  - every solved result by `PRD/CON-02`'s rule;
  - a quantity formed without a solve, and the forming of a combination from given results, by the criterion their reference states, taking the rule where it states none;
  - where along a member a stress is greatest, by its reference's own criterion.

  Combinations are not part of `PRD/CON-01`'s test. The requests outside the bound set are held to their independent expected values alone: G4, and those that declare no pressure treatment (section 11; the risk R-1 of section 19). Where a requirement releases a recorded result, the work names that single result, with its case and its requirement, and every other value stays held. Section 15 foresees no release for this piece of work. Source: `PRD/CON-01`, `PRD/CON-02`; decomposition sections 11, 15, 16 and 19; DL-50.
- **TBD-005** — The list of misses the owner has let stand, and the piece that keeps it and makes DEL-02-01's comparison read it. Agent 0 decided how a miss a piece did not cause is treated (CLM-006); the accepted decomposition places the list with no piece. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to a piece; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. Waiting on it: AC-015's and VER-006's exception for a miss on that list; until the list exists no miss is on it.
- **REQ-013** — This piece of work shall perform no act owned by another deliverable, and shall perform no act owned by another package. These acts belong to the owners named in CLM-003:
  - the window shell, IF-28, and making the setup step and solve reachable;
  - the model's record fields and their definition, a default held as a default, and the records' validator;
  - the one list of operations, and the operation engine;
  - undo and redo;
  - the solver's admission check, its refusal of an unclassified component and an undefined support, and running alone to give exactly the refusals a solve gives;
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
  - reading an imported CAEPIPE file, listing what it could not carry, and leaving unsupplied a value its blank would take from elsewhere;
  - reading a PCF file, bringing its components, supports and four values into the model, and listing what is not brought in;
  - recording the earlier version's results, and the one comparison;
  - the expected values for the totals;
  - the build-order check;
  - the real-window runner;
  - the history check over every carried part.

  Source: CLM-003.
- **REQ-014** — An imported component still unclassified, and an imported support neither defined nor removed, are not yet defined. The setup step lists each one with the missing values, names it, and grades it as preventing a solve, as the solver's admission check refuses them (DEL-03-14). SWBPIPE does not solve as though either were absent. The checks read these from the model's records (DEL-05-01's fields), so they need no importer. Source: SOW-236; `PRD/REQ-066`, `PRD/REQ-093`, `PRD/REQ-004`; decomposition section 16 (DEL-05-05, and DEL-09-04's check (k)); DL-48; DL-49 (1).
- **REQ-015** — An entered value that looks wrong on the evidence of the file and the model alone is a finding. The findings of this kind are the one CLM-004 lists: one weight, marked as from the file, repeated across unlike components. Like every finding, it is listed beside the missing values, graded (REQ-004), names what it concerns and takes the person there (REQ-005), and can be marked as intended (REQ-006). The check reads the model's records, with their values marked as from the file, so it needs no importer. What makes components "unlike" is undefined (CLM-004). Source: SOW-233; `PRD/REQ-066`, `PRD/REQ-093`; CLM-004; decomposition section 16; DL-48.
- **REQ-016** — The models the solver refuses on the carried cases are the same before and after the checks that only warn or inform move out. Source: decomposition section 16, DEL-05-05; DL-49 (D).

- **AC-001** — On a test model built to lack each kind of value a solve needs, the setup step lists each missing value by name. On a model holding a missing value and a finding together, both are listed, in one list. On a model holding a finding the records' validator (DEL-05-01) gives without blocking, the setup step lists that finding. Source: SOW-015, SOW-016, SOW-040; REQ-010; decomposition section 15.
- **AC-002** — In the real window, each missing value of that model is reported by name at the place where it is entered. Not passed until TBD-004 is settled. Source: SOW-015.
- **AC-003** — Each of the seven findings of REQ-002 is raised on a test model built to show it, and only that finding is raised. It is not raised once that one defect is corrected. Source: SOW-033 to SOW-039; decomposition section 16.
- **AC-004** — The distance and the length of REQ-003 can be seen and changed by the person. Changing either one changes whether its finding is raised, on a model placed either side of the value. A value SWBPIPE offers for either is shown as a default and is not in the model until someone puts it there. Source: SOW-034, SOW-035; `PRD/REQ-003`.
- **AC-005** — Every item has one of the three grades. On every test model of AC-001, AC-003, AC-017, AC-019 and AC-022, each refusal the admission check run alone gives is listed as an item that prevents a solve, naming what the refusal names, and no other item prevents a solve. Source: SOW-040; IF-10; decomposition sections 15 and 16.
- **AC-006** — On every recorded case of the bound set that the solver admits, no item prevents a solve. Source: IF-10; `PRD/REQ-093`.
- **AC-007** — Each item names what it concerns. Source: SOW-041.
- **AC-008** — In the real window, choosing an item takes the person to it: to the field where a missing value is entered, or to the place a finding concerns. For a missing value's field it is not passed until TBD-004 is settled. Source: SOW-016, SOW-041.
- **AC-009** — A finding marked as intended by the operation of REQ-006 is shown as intended, and the change records its author, its request and the origin of its values. Source: SOW-041; IF-08.
- **AC-010** — In the real window, on a model just opened that has items, the person can request a solve without first visiting the setup step. Source: SOW-016.
- **AC-011** — The weight and the centre of gravity MOD-10 forms for the models of DEL-02-04's totals set meet DEL-02-04's expected values. They are compared in each of the three forms: empty, with each operating condition's contents, and with the test's contents. The criterion is the one `PRD/CON-02` gives them, as DEL-02-04's reference set applies it. Source: SOW-042; `PRD/CON-02`; decomposition section 16; DL-50, point 30.
- **AC-012** — In the real window, on a model of DEL-02-04's totals set, the person sees the weight and the centre of gravity in the setup step: empty, with each operating condition's contents, and with the test's contents. Each is shown under the name of its condition, and each meets DEL-02-04's expected value under the criterion of AC-011. Source: SOW-042; `Deliverables.csv`, DEL-05-05.
- **AC-013** — A scripted client, through the assistant's tools, reads the setup step's items and totals through the one capability list. It marks a finding as intended by the same operation as the person. The window reads the items and totals from the same capability. Source: OBJ-001; `PRD/REQ-070`; DL-49 (4); decomposition section 16.
- **AC-014** — MOD-10 builds as its own part and depends only on MOD-01, MOD-02, MOD-05 and MOD-07. Every check of P-12 that only warns or informs is in MOD-10, and every one that refuses a solve stays in MOD-07. No model check, of P-12 or of the operation engine's `model_checks.rs`, is anywhere else, and none is in operations. The marking operation, the reading on the capability list and the panel are added through IF-08, IF-29 and IF-28 in files of their own. Source: REQ-010; CLM-001, CLM-002.
- **AC-015** — `PRD/CON-01`'s comparison passes, through the changed path, on every recorded value and support state of the bound set. Any result released is named singly, with its case and its requirement. Through DEL-02-01's one comparison, the carried and new expected values solvable at base (each run by its own accepted entry point) are held by `PRD/CON-02`'s rule, or by their reference's own criterion where `PRD/CON-02` keeps it: a value met at the base commit and missed after fails, and so does a miss that is larger after; a miss present and no larger at both is reported by name with both values, stays unmet for the product, and fails unless it is on the list of misses the owner has let stand (CLM-006; TBD-005), where a listed miss that grows fails; one that solved at base and does not after fails. Source: REQ-012; CLM-006; decomposition sections 15 and 16; DL-50.
- **AC-016** — The work contains no act that REQ-013 assigns to another piece of work. Source: REQ-013; CLM-003.
- **AC-017** — Two models are built without the importer: one whose records hold an unclassified component, and one whose records hold a support neither defined nor removed. On each, the setup step lists the component or support with the missing values, names it, and grades it as preventing a solve, as the solver's admission check refuses it (DEL-03-14). Each item is no longer listed once that component is classified, or that support is defined or removed. Source: SOW-236; decomposition section 16.
- **AC-018** — On each of those two models, the setup step's items that prevent a solve are the admission check's refusals of that component or support (DEL-03-14), and no solve proceeds as though either were absent. Each model is otherwise solvable: it solves once its one component is classified, or its one support is defined or removed. Source: SOW-236; IF-10; decomposition section 16.
- **AC-019** — A model is built without the importer whose records hold one weight, marked as from the file, repeated across unlike components. On it, the finding of REQ-015 is raised and names those components. It is not raised once one of the weights is changed. No other finding of that kind is raised on any test model. Source: SOW-233; CLM-004; decomposition section 16.
- **AC-020** — Each part this piece adapts from P-12 and P-55, the ones CLM-002 names, is in the new structure with its history reaching its location at `a47e75ffc9`. Source: REQ-010; CLM-002; `PRD/CON-07`; decomposition section 11.
- **AC-021** — On every model of the carried cases, the models the solver refuses after this piece's change to case solving are exactly those it refuses before it. Source: REQ-016; decomposition section 16.
- **AC-022** — A model's records hold no value for a quantity that a blank field of an imported CAEPIPE file left unsupplied (CLM-005), among them a shear modulus that the material's other values would let be worked out. On it, the setup step lists the value as missing, by name, and the audit supplies no value for it. Source: REQ-001; CLM-005.

## Production and Verification Method — Praxeology

Choices that define the product:

- Grading reads the solver's own admission check. MOD-10 does not judge for
  itself whether a model can be solved, and prevents no solve of its own
  (IF-10; decomposition sections 13 and 15).
- The checks run on the model's records, as IF-02 gives them. That includes
  what an import leaves unclassified, undefined or marked as from the file,
  so no check needs the importer (DL-48). Nothing in the setup step changes
  the model except the marking operation, which goes through the one list of
  operations (IF-08).
- The panel is added through IF-28, the operation through IF-08 and the
  reading through IF-29, so that neither the shell, the operation list nor
  the capability list changes (decomposition section 15).
- An adapted part is moved with its history, then changed (`PRD/CON-07`).
- This piece of work changes case solving, a high-consequence part, and so
  bears on numerical meaning (`AGENTS.md`, "Verification"). Its targeted
  regression checks are VER-002, VER-006 and VER-011. The author runs them.
  The independent reviewer runs VER-006, the decisive comparison, and
  VER-011 at the reviewed head.

- **VER-001** — Executable check (it observes the setup step's items on test models, each built to show one kind of missing value or one of the seven findings of REQ-002, on the same model with that defect corrected, on one model holding a missing value and a finding together, on a model holding a finding the records' validator gives without blocking, and on a model holding no value for a quantity a blank left unsupplied, a shear modulus the material's other values would give among them): every kind is listed by name; both items of the combined model are listed in one list; the validator's finding is listed; each finding is raised only on its own model and not once it is corrected; each item names what it concerns; moving the distance or the length across a model's value changes whether its finding is raised; and the unsupplied value is listed as missing, by name, with no value supplied for it.
- **VER-002** — Executable check (it observes each item's grade beside the refusals the solver's own admission check run alone gives on the same model): on every test model of VER-001 and VER-009, each refusal is listed as an item that prevents a solve, naming what it names, and no other item prevents a solve; on VER-009's first two models the items that prevent a solve are the refusals of that component or support, no solve proceeds as though either were absent, and the same models with the component classified, or the support defined or removed, solve; and on every recorded case of the bound set that the solver admits, no item prevents a solve.
- **VER-003** — Executable check (it observes the marking operation through the one list of operations from a test caller): the finding is then shown as intended, and the change records its author, its request and the origin of its values.
- **VER-004** — Comparison with a named reference (DEL-02-04's independent expected values for the totals of `PRD/REQ-094`, under the criterion `PRD/CON-02` gives them as DEL-02-04's reference set applies it): it observes MOD-10's weight and centre of gravity for each model of that set, in each of the three forms.
- **VER-005** — Executable check (DEL-01-04's runner, with a step file of its own in the real window, and its scripted client through the assistant's tools), with a comparison with a named reference for the totals (DEL-02-04's expected values, under the criterion of VER-004). It observes: on a model just opened that has items, a solve requested before the setup step is visited; the setup step reached in the window, listing a missing value and a finding of one model together; each missing value reported by name where it is entered, once TBD-004 is settled; an item chosen taking the person to its place, and to a missing value's field once TBD-004 is settled; the distance and length seen and changed, with any offered value shown as a default; a finding marked as intended and shown so; on a model of DEL-02-04's totals set, the totals shown in the setup step, each number under the name of its condition, against DEL-02-04's values; and the scripted client reading the items and totals through the one capability list and marking a finding.
- **VER-006** — Comparison with a named reference (DEL-02-01's one comparison: the earlier version's recorded results for the bound set G1 to G3 under `PRD/CON-01`'s test, and the carried and new reference packages' and benchmarks' expected values solvable at base, each run by its own accepted entry point — through DEL-03-01's moved command-line runner for runner-driven suites and each package's own direct entry point where the runner does not drive it — under `PRD/CON-02`'s rule, or their reference's own criterion where `PRD/CON-02` keeps it): it observes `PRD/CON-01`'s four clauses on every recorded case, run through case solving as this piece of work leaves it, each released result named singly, and compares every expected value at base and head under CLM-006's rule (a value met at base and missed after, a miss larger after, a model that no longer solves, or any inherited miss not on the owner's list of TBD-005 fails; a miss present and no larger at both is reported by name with both values). The author runs it, and the independent reviewer runs it again at the reviewed head.
- **VER-007** — Executable check (DEL-01-03's build-order check, and a search of the product's source): it observes that MOD-10 is its own build unit and depends only on MOD-01, MOD-02, MOD-05 and MOD-07; that every check of P-12 named in CLM-002 that only warns or informs is in MOD-10 and every one that refuses a solve is in MOD-07; that no model check of P-12 or of `model_checks.rs` is anywhere else, operations included; and that the operation, the capability reading and the panel are added in files of their own.
- **VER-008** — Judgment by the independent reviewer of the pull request, who examines the diff against REQ-013 and CLM-003 and names any act that belongs to another piece of work.
- **VER-009** — Executable check (it observes the setup step's items on models built from records alone, with no importer: one holding an unclassified component, and the same with it classified; one holding a support neither defined nor removed, and the same with it defined, and with it removed; one holding one weight, marked as from the file, repeated across unlike components, and the same with one of those weights changed). The first two each list their component or support with the missing values, named and graded as preventing a solve, and list neither once it is classified, defined or removed. The third raises the finding of REQ-015, naming the components, and does not raise it once a weight is changed. No other finding of that kind is raised on any test model.
- **VER-010** — Executable check (this piece's own, observing Git history): `git log --follow` on each file this piece adapts from P-12 and P-55, the ones CLM-002 names, reaches its location at `a47e75ffc9`. It does not wait on DEL-01-06, which makes the same check for every carried part when the earlier version is retired.
- **VER-011** — Comparison with a named reference (the set of models the solver refuses on the carried cases at the base of this piece's change to case solving): it observes the set the solver refuses on the same models at the head, model by model, and any model refused at one and admitted at the other fails by name.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is fewer places that decide what is checked before a solve: one part, reading the solver's own admission check rather than repeating it. Less code is better, and so is deleting the scattered checks rather than wrapping them. This may never be gained by dropping any finding of REQ-002 or REQ-015, any missing value, anything not yet defined, or any grade, or by letting a grade disagree with what the solver refuses.
- **AX-002** — Better is an audit that tells the engineer more, with nothing decided for them. An item names what it concerns and takes the person there. A threshold is theirs to see and change. A finding they mark as intended stays visible as intended. This may never be gained by supplying a value silently or by blocking a solve the solver would admit.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001, OBJ-011 | REQ-001, REQ-010 | AC-001 | VER-001 | The kinds of missing value come from what the solver's admission check needs, not from what happens to be listed. A model lacking a kind that no item names fails. A list that shows only one item of the combined model fails. An audit that lists only its own findings, and not the records' validator's, fails. One that lists the validator's non-blocking finding beside its own passes. |
| OUT-003 | OBJ-001, OBJ-011 | REQ-001 | AC-002 | VER-005 | A missing value shown only in the setup list, and not where it is entered, fails. Reporting it in the layout table and the forms is given to no piece (TBD-004), and this criterion is not passed until that is settled. |
| OUT-001 | OBJ-001 | REQ-002 | AC-003 | VER-001 | The population is the seven kinds `PRD/REQ-093` names, one model for each. A check that is missing, or one raised on the corrected model or on another kind's model, fails. |
| OUT-001 | OBJ-001, OBJ-011 | REQ-003 | AC-004 | VER-001, VER-005 | A fixed or hidden threshold fails the change across the value. A value applied without being shown as a default fails in the window. |
| OUT-001 | OBJ-001, OBJ-004 | REQ-004, CLM-001 | AC-005 | VER-002 | The refusals come from the solver's own admission check run alone (DEL-03-14), not from the audit's list. An audit that shows only the first refusal, misses one, names another thing, or grades a check that only warns or informs as preventing a solve, fails. |
| OUT-001 | OBJ-001 | REQ-004, CLM-001 | AC-006 | VER-002 | The recorded cases of the bound set are a population independent of the test models. Any item preventing a solve on a case the solver admits fails. |
| OUT-001 | OBJ-001 | REQ-005 | AC-007 | VER-001 | An item without the identity of what it concerns fails. |
| OUT-003 | OBJ-001 | REQ-005 | AC-008 | VER-005 | An item that does not take the person to the place it concerns, in the real window, fails. Opening a missing value's field in the layout table or the forms waits on TBD-004, and that half is not passed meanwhile. |
| OUT-004 | OBJ-001 | REQ-006 | AC-009 | VER-003 | A mark made outside the one list of operations, a mark not shown, or a change without author, request and origin fails. |
| OUT-003 | OBJ-001 | REQ-007 | AC-010 | VER-005 | The solve is requested before the setup step is ever visited. A window that requires one visit first fails. |
| OUT-002 | OBJ-001 | REQ-008 | AC-011 | VER-004 | DEL-02-04's values are independent expected values, and its set tells each two of the forms apart (DEL-02-04/AC-008). A total missing for any of the three forms, or one taken with the wrong contents, fails. The criterion is `PRD/CON-02`'s as DEL-02-04's set applies it, and no threshold is supplied here. |
| OUT-003 | OBJ-001 | REQ-008 | AC-012 | VER-005 | Each number shown, with the condition it is shown under, is compared with DEL-02-04's expected values. Totals missing, shown for fewer than the three forms, shown outside the setup step, or shown under the wrong condition, fail. |
| OUT-006 | OBJ-001 | REQ-009 | AC-013 | VER-005 | The scripted client reaches only the assistant's tools. If it cannot read the items and the totals through the capability list, or cannot make the mark, the check fails. So does a window that reads them by a path of its own. Serving the tools from the capability list is DEL-10-01's and DEL-11-01's. |
| OUT-005 | OBJ-001 | REQ-010, REQ-011, CLM-001, CLM-002 | AC-014 | VER-007 | The list of checks comes from CLM-002, not from what is found in MOD-10. A check that only warns left in case solving fails, and so do a refusing check moved to the audit, a model check left in operations, and a planted dependency against the order. |
| OUT-005 | OBJ-001 | REQ-012, CLM-006, TBD-005 | AC-015 | VER-006 | The references are the earlier version's recorded results for the bound set, and the reference packages. Agreement with the recorded results shows consistency with the earlier version, not correctness. `PRD/CON-01`'s test is unchanged and blocking. For `PRD/CON-02`'s expected values, an inherited miss present and no larger at base and head is reported by name with both values and fails unless on the owner's list (CLM-006, TBD-005). Requests outside the bound set are held to expected values alone, and a difference in them from the earlier version is not detected (R-1). |
| OUT-001 | OBJ-001, OBJ-004, OBJ-011 | REQ-013, CLM-003 | AC-016 | VER-008 | The owners come from decomposition sections 13 to 16 and DL-48 to DL-50. A diff that writes another piece of work's act fails review. |
| OUT-001 | OBJ-004, OBJ-011 | REQ-014 | AC-017 | VER-009 | The models are built from records alone, so the importer cannot hide a gap. A component or support that is not listed, not named or not graded as preventing a solve fails. So does one still listed once classified, defined or removed. |
| OUT-001 | OBJ-004, OBJ-011 | REQ-014, CLM-001 | AC-018 | VER-002 | The controls solve once the one thing is classified, defined or removed, so a refusal for another reason fails. An item that prevents a solve where the admission check gives no refusal fails, and so does a solve that proceeds as though the component or support were absent. |
| OUT-001 | OBJ-004, OBJ-011 | REQ-015, CLM-004 | AC-019 | VER-009 | The population is CLM-004's one finding. A finding that is not raised, that is raised once the weights differ, or that comes with a finding of this kind CLM-004 does not list, fails. What makes components unlike is undefined (CLM-004). Until it is defined, whether a test model's components are unlike is open to dispute. |
| OUT-005 | OBJ-001 | REQ-010, CLM-002 | AC-020 | VER-010 | The locations at `a47e75ffc9` come from the account (P-12, P-55), not from the new structure. A part written afresh, with no history reaching its old location, fails. |
| OUT-005 | OBJ-001 | REQ-016 | AC-021 | VER-011 | The reference is the solver's own refusals at the base, on the same models. A refusing check moved into the audit, so that the solve admits a model it refused, fails, and so does one that newly refuses. It holds the set of refused models, and not each refusal's code, which DEL-03-14's check holds. |
| OUT-001 | OBJ-001, OBJ-011 | REQ-001, CLM-005 | AC-022 | VER-001 | An audit that works the value out from other fields, or lists nothing, fails. The case of a blank that means none is the import's to read (DEL-09-02), and is not observed here. |
