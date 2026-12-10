---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-05-04
package_id: PKG-05
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-028, SOW-029, SOW-030, SOW-031, SOW-032]
package_objective_refs: [OBJ-001]
---

# Changing many things at once

## Purpose and Objective Traceability

The person can change many things in a model at once. They can generate a run
or repeat a pattern; copy, mirror, rotate and split; renumber the nodes of a
run or a range; and find a value and change it over a chosen range. Each of
these is undone as one change, and what is joined stays joined
(`docs/PRD.md` §4.1, PRD/REQ-092).

This piece of work serves OBJ-001: activity A works from start to finish in
the real window, and the person can do each step, and so can the assistant
(decomposition §4). It lies in the area of work PKG-05, the model and how it is
changed, and is in phase 4, capability (decomposition §10).

| Scope item | What it asks | This piece contributes | Objective |
|---|---|---|---|
| SOW-028 | The person can generate a run or repeat a pattern. | The operations that generate a run and repeat a pattern | OBJ-001 |
| SOW-029 | The person can copy, mirror, rotate and split. | The operations that copy, mirror, rotate and split | OBJ-001 |
| SOW-030 | The person can renumber the nodes of a run or a range. | The operation that renumbers nodes | OBJ-001 |
| SOW-031 | The person can find a value and change it over a chosen range. | The operation that finds a value and changes it over a range | OBJ-001 |
| SOW-032 | Each change of many things at once is undone as one change, and what is joined stays joined. | Each operation above enters the history as one change and keeps what is joined. The history itself, in which such a change is one step, is DEL-05-03's, which shares this item | OBJ-001 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (decomposition §3):

- A **run** is a length of piping entered in sequence in the layout table.
- A **node** is a point of the model. Its **number** is a label the person
  gives and can change. Its **identity** stays the same through edits, saving
  and exchange (PRD/REQ-008, PRD/REQ-091).
- An **element** is what the person enters as a row of the layout table,
  ending at a node.
- A **block edit** is one of the eight changes of many things at once that
  PRD/REQ-092 names: generate a run, repeat a pattern, copy, mirror, rotate,
  split, renumber the nodes of a run or a range, and find a value and change
  it over a chosen range. The name is the decomposition's (decomposition §16).
- A **range** is what the person chooses for a renumbering or a
  find-and-change to apply to. The sources do not define it further.

- **OUT-001** — The block operations: the eight block edits, each an operation added to MOD-09, operations and history, through IF-08, the one list of operations, in files of their own, at the planned code location `product/crates/operations/`. Serves SOW-028, SOW-029, SOW-030, SOW-031 and SOW-032.
- **OUT-002** — Tests that apply each block edit to a test model and observe its geometry and connectivity, its undo as one change, and what IF-08 requires of it. Serves SOW-028 to SOW-032.

Where it lands and what it rests on:

- **CLM-001** — This piece of work adds to MOD-09, operations and history, through IF-08, the one list of operations (decomposition §15, Allocation). It defines no published entry and removes no departure. An addition through an extension point is not contention, so this piece is in no part's order (decomposition §15). It rests on three entries defined by phase-2 pieces of work, which land before this phase-4 piece: IF-08, the one list of operations, which DEL-05-02 defines and which must hold "declared once; applied whole or not at all; each change records author, request and the origin of its values"; IF-09, the change history, which DEL-05-03 defines and which must hold "every change can be undone, whoever made it; one request's changes undo together"; and IF-02, the model's records, which DEL-05-01 defines and which must hold that "identities never change through edits, saving and exchange" (decomposition §10, §14). No order in section 15 names this piece, and nothing in the decomposition waits on it. MOD-09 is not among the parts, nor the paths a recorded result passes through, whose change carries CON-01's comparison, so this piece carries none (decomposition §15).
- **CLM-002** — Neighbouring work that a builder might take for this piece's. Defining the one list of operations (IF-08), moving the earlier version's operations with their history, and recording author, request and origin belong to `DEL-05-02`. The change history and undo, redo and grouping by request (IF-09) belong to `DEL-05-03`. The model's records, with identities, labels and the fields every requirement names (IF-02), belong to `DEL-05-01`. The one capability list (IF-29), from which the window's commands and the assistant's tools are served, belongs to `DEL-10-01`. Serving the assistant's tools from that list belongs to `DEL-11-01`. The window's forms for geometry and for changes over a selection (P-54) are adapted by `DEL-10-05` and `DEL-10-08`. The layout table (P-50) belongs to `DEL-10-02`, and the shared selection and the model listed by kind to `DEL-10-04`. Findings about input that looks wrong, such as two nodes at one place that are not joined, belong to `DEL-05-05`. Activity A, walked through in the real window by the person and by the scripted client, is carried by PKG-10, the integration owner, with DEL-01-04's runner (decomposition §10, §11, §15, §16; `EarlierVersionAccount.csv` rows P-22, P-50, P-54).
- **CLM-003** — Some of these operations exist in the earlier version, and other work carries them. At `a47e75ffc9`, `core/model_operations/operation_applier/src/geometry_operations.rs` holds the operations `split_pipe_run` and `transform_pipe_run`. The second translates, rotates or mirrors a run, in place or as a copy, and the applier reaches both through `geometry_operations::resolve_geometry` (`lib.rs:1780`). They are among the operations of account row P-22, which DEL-05-02 adapts and moves with their history. At the same commit, `apps/desktop/src/features/bulk-change/` and `apps/desktop/src/features/geometry-tools/` hold the window's forms that assemble a change over a selection, or a split into parts, from existing operations. They are account row P-54, adapted by DEL-10-05 and DEL-10-08. No row of the account names this piece. The allocation gives this piece additions only, so it does not settle whether this piece may change a carried operation that misses a criterion here (decomposition §15; `EarlierVersionAccount.csv`).

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The person can generate a run and can repeat a pattern, each as one block edit. Source: SOW-028; PRD/REQ-092.
- **REQ-002** — The person can copy, mirror, rotate and split, each as one block edit. Source: SOW-029; PRD/REQ-092.
- **REQ-003** — The person can renumber the nodes of a run or a range. A node's number is a label: renumbering changes the numbers the person asks to change, and no identity. Source: SOW-030; PRD/REQ-092; PRD/REQ-091; PRD/REQ-008; IF-02 (decomposition §14).
- **REQ-004** — The person can find a value and change it over a chosen range, and nowhere outside that range. Source: SOW-031; PRD/REQ-092.
- **REQ-005** — Each block edit is undone as one change, and redone as one. Source: SOW-032; PRD/REQ-092; PRD/REQ-007; the description of DEL-05-03 in `Deliverables.csv` ("a change of many things is one step").
- **REQ-006** — What is joined stays joined: no block edit breaks a joint between parts of the model it keeps. Source: SOW-032; PRD/REQ-092.
- **REQ-007** — Each block edit is an operation on the one list of operations (IF-08). It is declared once, applied whole or not at all, and records who made it, for which request, and where its values came from. It enters no value that the request did not give and the edited records did not already hold. Being on the list is how the block edit reaches the window's commands and the assistant's tools (IF-29), so the assistant can do what the person can. Source: IF-08 and IF-29 (decomposition §14); OBJ-001 and the paragraph above its table (decomposition §4); PRD/REQ-070; PRD/REQ-003.
- **REQ-008** — This deliverable shall perform no act owned by another deliverable and shall perform no act owned by another package. The acts it excludes: defining or changing the one list of operations itself, moving the earlier version's operations, and recording authorship (`DEL-05-02`); the change history and its undo and redo (`DEL-05-03`); defining or adding fields of the model's records (`DEL-05-01`); declaring capabilities on the one capability list (`DEL-10-01`); serving the assistant's tools (`DEL-11-01`); the window's forms (`DEL-10-05`, `DEL-10-08`); the layout table (`DEL-10-02`); selection and the model listed by kind (`DEL-10-04`); and findings about suspect input (`DEL-05-05`). Each is cited to its owner in CLM-002.

- **AC-001** — Each of the eight block edits that PRD/REQ-092 names is applied on a test model built for it: generate a run, repeat a pattern, copy, mirror, rotate, split, renumber the nodes of a run or a range, and find a value and change it over a chosen range. Each gives the geometry, numbers or values its request determines. A find-and-change alters the value on every record in the range and on no record outside it. Verified by VER-001.
- **AC-002** — After each block edit, one undo returns the model to its state before the edit, record for record, with identities and labels included. One redo returns it to its state after the edit. The history holds the edit as one step. Verified by VER-002.
- **AC-003** — For each block edit, every joint between parts of the model that the edit keeps exists after the edit. Verified by VER-003.
- **AC-004** — Renumbering the nodes of a run or a range changes the numbers it is asked to change and leaves every node's identity unchanged. Verified by VER-004.
- **AC-005** — Each block edit is found once on the one list of operations. A block edit of which any part is refused leaves the model unchanged. Each applied block edit records its author, its request and the origin of each value it enters, and enters no value that the request did not give and the edited records did not hold. Verified by VER-005.
- **AC-006** — The work adds the block edits through IF-08 in files of their own. It contains none of the acts REQ-008 excludes. Verified by VER-006.

## Production and Verification Method — Praxeology

Choices that define the product:

- Each block edit is an operation added through IF-08 in files of its own,
  under `product/crates/operations/` (decomposition §15).
- The checks run on test models built for the purpose. They are cheap enough
  to run on every change while the work is under way (decomposition §16).
- Section 13 of the decomposition marks MOD-09 as high consequence: a part
  where a change bears on numerical meaning, stored data, permissions or what
  crosses a boundary. Under `AGENTS.md` (Verification), VER-002,
  VER-003 and VER-004 are the targeted regression checks that the author adds.
  The decisive comparison is VER-002, the model after an edit and its undo
  against the model before it, record by record, and the reviewer runs it at
  the reviewed head.
- An expected value in these checks is the value the request determines. It
  is never changed to make a check pass (`AGENTS.md`, Verification).

- **VER-001** — Executable check (observes geometry, node numbers and values on a test model): applies each of the eight block edits that AC-001 lists, taken from PRD/REQ-092 and not from the operations present, and compares node positions, elements, numbers and changed values with those the request determines, including records just outside a find-and-change's range.
- **VER-002** — Executable check (observes the model and its history): after each block edit, compares the model after one undo with the model before the edit, record by record with identities and labels, compares the model after one redo with the model after the edit, and counts the steps the edit added to the history.
- **VER-003** — Executable check (observes connectivity): for each block edit, lists which parts meet at each node before and after the edit, and fails on any joint between kept parts that is missing after it.
- **VER-004** — Executable check (observes identities and labels): renumbers the nodes of a run and of a range on a test model, and compares every node's identity before and after, and its number with the number asked for.
- **VER-005** — Executable check (observes the operation list and the recorded change): finds each block edit once on the list, applies one block edit with one part made to be refused and compares the model with its state before, and reads the author, request and origin recorded for each value an applied block edit entered.
- **VER-006** — Judgment by the reviewer of the pull request: reads the diff against REQ-008 and CLM-002, and confirms that the block edits are added through IF-08 in files of their own and that no act REQ-008 excludes is in it.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is fewer operations and less code for the same eight block edits, each declared once on the list and checked by the build's own tests rather than by machinery of its own. That may never be gained by giving up undo as one change, what is joined staying joined, or an identity kept through a renumbering.
- **AX-002** — Better is a block edit whose every entered value the person can trace to the request or to the records it came from. That may never be gained by supplying a value silently (PRD/REQ-003).

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001 | REQ-001, REQ-002, REQ-003, REQ-004, CLM-003 | AC-001 | VER-001 | The list of eight is PRD/REQ-092's, so a block edit that is absent, or present but giving the wrong geometry, numbers or values, fails. A find-and-change that touches a record outside its range fails on the records just outside it. Agreement with the earlier version's operations is not the measure. |
| OUT-001 | OBJ-001 | REQ-005, CLM-001 | AC-002 | VER-002 | An edit that enters the history as several steps, or whose undo leaves any record, identity or label different from before, fails the record-by-record comparison. This is the decisive comparison the reviewer runs. |
| OUT-001 | OBJ-001 | REQ-006 | AC-003 | VER-003 | A joint lost by any of the eight edits fails. The check observes connectivity only; whether the geometry is right is AC-001's. |
| OUT-001 | OBJ-001 | REQ-003, CLM-001 | AC-004 | VER-004 | A renumbering that changes an identity, or a number not asked for, fails. |
| OUT-001 | OBJ-001 | REQ-007, CLM-001 | AC-005 | VER-005 | A block edit missing from the list, declared twice, half-applied when one part is refused, or carrying a value without its origin, fails. The check observes the recording; serving the edit to the window and the assistant is DEL-10-01's and DEL-11-01's, and is shown by PKG-10's walk-through of activity A. |
| OUT-002 | OBJ-001 | REQ-008, CLM-002 | AC-006 | VER-006 | The reviewer reads the diff against the owners in CLM-002, so an act that belongs to a neighbour is found by reading and not by a test. |
