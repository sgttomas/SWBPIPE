---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-05-04
package_id: PKG-05
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-028, SOW-029, SOW-030, SOW-031, SOW-032, SOW-234]
package_objective_refs: [OBJ-001, OBJ-004]
---

# Changing many things at once

## Purpose and Objective Traceability

The person can change many things in a model at once. They can generate a run
or repeat a pattern; copy, mirror, rotate and split; renumber the nodes of a
run or a range; and find a value and change it over a chosen range. Each of
these is undone as one change, and what is joined stays joined
(`docs/PRD.md` §4.1, PRD/REQ-092). The person and the assistant
each choose what a change applies to by an attribute kept from an imported
file. Splits preserve it on both segments, while new, copied and repeated
records get none. Loads and attachments follow the requested geometry.
Each edit is available in the window and through tools (PRD/REQ-066,
PRD/REQ-070, PRD/REQ-092).

This piece of work serves two objectives (decomposition §4). OBJ-001: activity
A works from start to finish in the real window, and the person can do each
step, and so can the assistant. OBJ-004: activity D works from start to
finish, so the person can import a CAEPIPE model, or the layout of a line from
a PCF file, and keep working on it. It lies in the area of work PKG-05, the
model and how it is changed, and is in phase 4, capability (decomposition
§10).

| Scope item | What it asks | This piece contributes | Objective |
|---|---|---|---|
| SOW-028 | The person can generate a run or repeat a pattern. | The operations that generate a run and repeat a pattern | OBJ-001 |
| SOW-029 | The person can copy, mirror, rotate and split. | The operations that copy, mirror, rotate and split | OBJ-001 |
| SOW-030 | The person can renumber the nodes of a run or a range. | The operation that renumbers nodes | OBJ-001 |
| SOW-031 | The person can find a value and change it over a chosen range. | The operation that finds a value and changes it over a range | OBJ-001 |
| SOW-032 | Each change of many things at once is undone as one change, and what is joined stays joined. | Each operation above enters the history as one change and keeps what is joined. The history itself, in which such a change is one step, is DEL-05-03's, which shares this item | OBJ-001 |
| SOW-234 | An attribute a PCF file gives a line, a component or a support is kept as the file wrote it and cannot be changed; the person reads it in the tables and can choose by it what a change applies to; the assistant can read it and use it as the person can; SWBPIPE does not interpret it. | A change applied to what is chosen by a kept attribute, by the person and by the assistant. No block edit alters a kept attribute. The importer is DEL-09-04's and reading the attribute in the tables is DEL-10-04's; both share this item | OBJ-004 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (decomposition §3):

- A **run** is a length of piping entered in sequence in the layout table.
- A **node** is a point of the model. Its **number** is a label the person
  gives and can change. Its **identity** stays the same through edits, saving
  and exchange (PRD/REQ-008, PRD/REQ-091).
- An **element** is what the person enters as a row of the layout table,
  ending at a node.
- A **kept attribute** is whatever a PCF file says of a line, a component or
  a support beyond what is brought in as the layout and the four values. It is
  kept as the file wrote it, cannot be changed and is not interpreted
  (PRD/REQ-066).
- A **block edit** is one of the eight changes of many things at once that
  PRD/REQ-092 names: generate a run, repeat a pattern, copy, mirror, rotate,
  split, renumber the nodes of a run or a range, and find a value and change
  it over a chosen range. The name is the decomposition's (decomposition §16).
- A **range** is the list of records that a renumbering or a find-and-change
  applies to. The person sees the whole list before applying the edit.
  Choosing a line, a run, a selection or a kept attribute fills the list, and
  the person can take records out or add them. An edit is given the list, or
  a kept attribute by its name and exact text, from which it works out the
  list. Checking the edit shows the list, and the history holds the list and
  never the way it was chosen.

- **OUT-001** — The block operations: the eight block edits, and the choice of what a change applies to by a kept attribute. Each is found once on IF-08, the one list of operations, in MOD-09, operations and history. Copy, mirror and rotate are modes of the one transform already declared there, which this piece extends to every kind of component. Split has its declaration. The choice by a kept attribute is part of the edits it applies to and has no declaration of its own. New declarations and their examples are in files of this piece's own, at the planned code location `product/crates/operations/`. Serves SOW-028, SOW-029, SOW-030, SOW-031, SOW-032 and SOW-234.
- **OUT-002** — Tests on test models. They apply each block edit and observe its geometry and connectivity, its undo as one change, and what IF-08 requires of it. On a model whose records carry a kept attribute, they apply a change to what is chosen by the attribute and observe that the attribute is left unchanged. They also observe that a find-and-change that would change the attribute is refused and reported as refused. Serves SOW-028 to SOW-032 and SOW-234.
- **OUT-003** — Block-edit commands and tools through IF-29 in `product/app/`, panel additions through IF-28 in `product/window/shell/`, and real-window steps under `product/checks/real-window/steps/DEL-05-04/`, with the outcome each must show declared in `product/checks/real-window/coverage.json`. Serves SOW-028 to SOW-032 and SOW-234.

Where it lands and what it rests on:

- **CLM-001** — This piece of work adds to MOD-09, operations and history, through IF-08, to MOD-19 through IF-29 and to MOD-25 through IF-28 (section 15, Allocation; kept current in `execution/PRODUCT_STRUCTURE.md`). It defines no published entry and removes no departure. It makes three changes in MOD-09 and takes its place in that part's order (section 15, DL-76): the transform takes every kind of component, an operation can expand into existing ones, and the history knows such a step by the edit's own name and values. Its other additions go through extension points and are not contention. It rests on entries defined by phase-2 pieces of work, which land before this phase-4 piece (decomposition §10; section 14):
  - IF-08, the one list of operations, defined by DEL-05-02, which must hold "declared once; applied whole or not at all; each change records author, request and the origin of its values";
  - IF-09, the change history, defined by DEL-05-03, which groups a request across documents with authors, origins and pending marks;
  - IF-02, the model's records, defined by DEL-05-01, which must hold that "identities never change through edits, saving and exchange" and which holds every field the requirements name, the kept attribute among them;
  - IF-29, the one capability list, defined by DEL-10-01, from which the window's commands and the assistant's tools are served;
  - IF-25, the tool endpoint a scripted client calls, defined by DEL-11-01. The one scripted client is DEL-01-04's, pointed at the real tool endpoint by DEL-11-01 (DL-50, point 10).

  Add panel controls through IF-28 (DEL-10-06) and offer each block edit
  to both layers of IF-29. Use the IF-08 declarations once, including
  operations already present. The tools come from the assistant layer of
  IF-29, with IF-02 model schemas (P-58).

  The rule that a kept attribute cannot be changed rests on DEL-05-01 and DEL-05-02. DEL-05-01 defines the field as kept and unchangeable, and DEL-05-02's operations, through which every change passes, refuse a change to it. This piece shows the refusal for its own edits (PRD/REQ-066; SOW-234; IF-02, "an attribute kept from an imported file cannot be changed" (section 14); section 15's treatment of MOD-02; the description of DEL-05-02 in `Deliverables.csv`; DL-49 (2)). Apart from those three changes, the additions leave shared provider files untouched. New edits take arguments of a shape that MOD-19 and MOD-21 already accept. MOD-09 is not among the parts, nor the paths a recorded result passes through, whose change carries CON-01's comparison, so this piece carries none (section 15).
- **CLM-002** — Neighbouring work that a builder might take for this piece's:
  - `DEL-05-02`: defining the one list of operations (IF-08), moving the earlier version's operations with their history, recording author, request and origin, and refusing a change to a kept attribute.
  - `DEL-05-03`: the change history, with undo, redo and grouping by request (IF-09).
  - `DEL-05-01`: the model's records, with identities, labels and the fields every requirement names (IF-02), the kept attribute defined as kept and unchangeable among them.
  - `DEL-10-01`: owning the one capability list (IF-29), from which the window's commands and the assistant's tools are served.
  - `DEL-11-01`: serving the assistant's tools from that list, and the tool endpoint a scripted client calls (IF-25).
  - `DEL-10-08`: moving existing P-54 geometry and bulk forms. `DEL-10-05` adapts the case and load forms. `DEL-10-06` owns the shell and IF-28.
  - `DEL-10-02`: the layout table (P-50).
  - `DEL-10-04`: the shared selection, the model listed by kind, and reading a kept attribute in the table that lists the model by kind, where a change to it is refused.
  - `DEL-09-04`: importing a layout from a PCF file and keeping its attributes unchanged (IF-18).
  - `DEL-05-05`: findings about input that looks wrong, such as two nodes at one place that are not joined.
  - PKG-10, the integration owner, with DEL-01-04's runner: activity A walked through in the real window by the person and by the scripted client.

  This piece provides the missing controls, including generating runs,
  repeating patterns, renumbering and find-and-change (§§15–16).

- **CLM-003** — Some of these operations exist in the earlier version, and other work carries them. At `a47e75ffc9`, `core/model_operations/operation_applier/src/geometry_operations.rs` holds the operations `split_pipe_run` and `transform_pipe_run`. The second translates, rotates or mirrors a run, in place or as a copy, and the applier reaches both through `geometry_operations::resolve_geometry` (`lib.rs:1780`). They are among the operations of account row P-22, which DEL-05-02 adapts and moves with their history. At the same commit, `apps/desktop/src/features/bulk-change/` and `apps/desktop/src/features/geometry-tools/` hold the window's forms that assemble a change over a selection, or a split into parts, from existing operations. DEL-10-08 carries those forms (P-54). DEL-05-02 adapts P-22 so split and transform work on connected, loaded geometry. Use those operations here and add the missing edits through IF-08. The checks below exercise the carried operations through the new controls.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The person can generate a run and can repeat a pattern, each as one block edit. Source: SOW-028; PRD/REQ-092.
- **REQ-002** — The person can copy, mirror, rotate and split, each as one block edit. For every block edit, the stored model coordinates equal the coordinates the request determines, worked out independently of the product in IEEE 754 double precision (`binary64`): exact equality for operations with no trigonometry and no unit conversion (translations by exact `binary64` offsets in the model's unit, axis-aligned mirrors in a plane of the model's axes, and exact dyadic splits), and absolute error at most `64 * 2^-52 * scale` for unit-converted non-rotational edits (such as translating a millimetre model by an offset entered in inches, where `scale = max(||p_orig||, ||p_ref||)`) and for rotations (including 90-degree rotations, where a general trigonometric implementation legitimately differs by ~1 ULP, and general-angle rotations), where `2^-52` is IEEE 754 `binary64` machine epsilon and `scale = max(||p_orig||, ||pivot||, ||p_ref||)` for rotations (unit-invariant, and exact `0` if all terms are zero). Checking stored coordinates directly prevents display-rounding drift while allowing ordinary binary64 trigonometric rounding. Source: SOW-029, PRD/REQ-092.
- **REQ-003** — The person can renumber the nodes of a run or a range. A node's number is a label: renumbering changes the numbers the person asks to change, and no identity. Two nodes may end with the same number, because a number is a label. Before the edit is applied, it lists each number that more than one node would then have, and it does not refuse. Source: SOW-030; PRD/REQ-092; PRD/REQ-091; PRD/REQ-008; IF-02 (section 14).
- **REQ-004** — The person can find a value of one named field and change it over a chosen range. Every match is shown before the edit is applied. Where the value is found within the range, it is changed to the new value as entered, in the unit it was entered in. A value that does not match, a value of another field, and any value outside the range are left as they were. A quantity in another unit matches when it is the same quantity by the rule the product already uses to compare coordinates in different units. Source: SOW-031; PRD/REQ-092; PRD/REQ-005.
- **REQ-005** — Each block edit is undone as one change, and redone as one. Source: SOW-032; PRD/REQ-092; PRD/REQ-007; the description of DEL-05-03 in `Deliverables.csv` ("a change of many things is one step").
- **REQ-006** — What is joined stays joined: no block edit breaks a joint between parts of the model it keeps. (i) An edit can move part of the model in place while that part is joined to a part the edit does not move. The shared node then moves with the moved part, and every element ending on it still ends on it, so the unmoved neighbour's element follows; no node is duplicated. (ii) Where a split replaces an element, its two successors are joined at the new node, and each keeps the joint the replaced element had at its end. Both cases keep the existing joints of a connected piping model. Source: SOW-032, PRD/REQ-092.
- **REQ-007** — Each block edit is an operation on the one list of operations (IF-08). It is declared once, applied whole or not at all, and records who made it, for which request, and where its values came from. A value it enters is one the request gives, one the edited records already hold, or one the requested edit determines from them, such as a mirrored position. SWBPIPE supplies no value of its own. Expose each edit in the window and through IF-29 to both actors, without duplicating IF-08 declarations. Source: IF-08 and IF-29 (section 14); OBJ-001 and the paragraph above its table (decomposition §4); PRD/REQ-070; PRD/REQ-003.
- **REQ-008** — This deliverable shall perform no act owned by another deliverable and shall perform no act owned by another package. The acts it excludes: defining or changing the one list of operations itself, apart from the transform and the expansion that DL-76 gives this piece, moving the earlier version's operations, recording authorship, and the operations' refusal of a change to a kept attribute (`DEL-05-02`); the change history and its undo and redo, apart from the named step that DL-76 gives this piece (`DEL-05-03`); defining or adding fields of the model's records, the kept attribute's definition as unchangeable among them (`DEL-05-01`); owning the one capability list (`DEL-10-01`); serving the assistant's tools and the tool endpoint (`DEL-11-01`); the carried forms (`DEL-10-05`, `DEL-10-08`) and shell infrastructure (`DEL-10-06`); the layout table (`DEL-10-02`); selection, the model listed by kind, and reading a kept attribute there (`DEL-10-04`); importing a PCF file and keeping its attributes (`DEL-09-04`); and findings about suspect input (`DEL-05-05`). Each is cited to its owner in CLM-002.
- **REQ-009** — Both actors can choose by a kept attribute what a change applies to, on a line, a component or a support. The choice names the attribute and compares its text byte for byte. It does not interpret it. No block edit, and no change chosen by a kept attribute, alters a kept attribute. The rule that a kept attribute cannot be changed is held by DEL-05-01 and DEL-05-02 (CLM-001), and this piece shows the refusal for its own edits. A find-and-change names the field it changes. When that field is a kept attribute, the whole edit is refused and reported as refused, whether or not anything matches, and the attribute is left unchanged. A kept attribute whose text only looks like the value never stops a change to another field. Every block edit leaves every kept attribute unchanged. Both split segments keep the exact attribute and source association. No other new, copied or repeated record inherits them. Source: SOW-234; PRD/REQ-066; PRD/REQ-092; PRD/REQ-070; the description of DEL-05-04 in `Deliverables.csv`; its row in section 16; IF-02 and IF-08 (section 14); the description of DEL-05-02 in `Deliverables.csv`; DL-49 (2).
- **REQ-010** — Splits and transforms retain physical loads, their points of application and attachments as the request determines, without loss, duplication or disconnection. An explicit weight follows DEL-05-02 REQ-017: its force stays fixed in model axes. Source: P-22, §§15–16 and PRD/REQ-092.
- **REQ-011** — Copy, mirror, rotate and repeat take every kind of component a model can hold, not only straight pipes, whether it has one end, two or more. A component's direction, centre of gravity, offsets and connector frames turn with it, a bend keeps its arc between the same pipes, and what is attached to the component goes with it. A mirror gives the reflected part. Where the values of a part cannot describe its reflection, the edit is refused and names the part. All this holds for a component the edit selects. A component left out of the selection never turns, except an expansion joint that DEL-05-02 lets turn with the pipe it replaces. Any other in-place rotation or mirror is refused where a selected element meets a component left out, or where the edit would move a node or an end of one, whatever that component holds, and the refusal names it. DEL-05-02 states this rule. The person can then select the component too. Source: SOW-028; SOW-029; PRD/REQ-092; PRD/REQ-001.
- **REQ-012** — A copied or repeated record keeps what the existing copy keeps. A value the copy does not change keeps its note. It keeps its origin if that is a library or an accepted proposal. Otherwise it is entered by whoever makes the copy. If it still waits for the person's decision, it still waits on the copy and stays the assistant's. A value the transform changes, such as a turned direction, is entered by whoever makes the copy and has no note. A reference to a copied record points to its copy. No copied record has a number, a confirmation, a kept attribute or a link to the coordinate frame of an imported file. Source: DEL-05-02 REQ-005; PRD/REQ-002; PRD/REQ-066; PRD/REQ-071; PRD/REQ-091.
- **REQ-013** — Each repeat of a pattern starts at the end node of the one before, or stands apart if the person asks for that. When a pattern has more than one possible start or end, the person names them. Being at the same place never joins two nodes. Where a repeat joins, the shared node is one point and keeps the supports and loads it has. The supports and loads at the start node of the pattern are copied to it, with two exceptions. A support is left out if a support at the shared node already acts in the same direction and holds at least as firmly. A load is left out if the shared node already has a load of the same kind, in the same load case and the same direction. The method below says how directions and firmness are compared. Each one left out is listed before the edit is applied, with its value beside the value that stays. Source: SOW-028; SOW-032; PRD/REQ-092; PRD/REQ-093.

- **AC-001** — Each of the eight block edits that PRD/REQ-092 names is applied by each actor on a test model built for it: generate a run, repeat a pattern, copy, mirror, rotate, split, renumber the nodes of a run or a range, and find a value and change it over a chosen range. Each gives the geometry, numbers or values its request determines. A find-and-change changes the value it looks for wherever that value is found within the range. It leaves a non-matching value within the range, and a matching value outside it, as they were. Each computed position is checked directly on the stored model coordinates against an independently computed IEEE 754 `binary64` reference: exact equality for operations with no trigonometry and no unit conversion (translations by exact `binary64` offsets in the model's unit, axis-aligned mirrors, exact dyadic splits), and absolute error at most `64 * 2^-52 * scale` for unit-converted non-rotational edits (`scale = max(||p_orig||, ||p_ref||)`) and for rotations (including 90-degree rotations, general-angle rotations, and multi-step composed rotations, with `scale = max(||p_orig||, ||pivot||, ||p_ref||)`, exact `0` if all terms are zero) (REQ-002). Verified by VER-001.
- **AC-002** — After each block edit, one undo returns the model to its state before the edit, record for record, with identities, labels, and each value's origin and the assistant's mark included. One redo returns it to its state after the edit. The history holds the edit as one step, preserving source notes, authorship and confirmations. Verified by VER-002.
- **AC-003** — For each block edit, every joint between parts of the model that the edit keeps exists after the edit. An edit that moves part of the model in place moves the node that part shares with an unmoved part. Every element that ended on that node still ends on it, and no node is duplicated. A split's two successors are joined at the new node, and each keeps the joint the replaced element had at its end (REQ-006). Verified by VER-003.
- **AC-004** — Renumbering the nodes of a run or a range changes the numbers it is asked to change, in the order of the list, and leaves every node's identity and every other node's number unchanged. New numbers may overlap the old ones. Each number that several nodes would share is listed before the edit is applied. Verified by VER-004.
- **AC-005** — Each of the eight block edits is found once on the one list of operations, copy, mirror and rotate as the three modes of the one transform. Each of the eight, with any part of it refused, leaves the model unchanged. Each applied block edit records its author, its request and the origin of each value it enters. Every value it enters is one the request gives, one the edited records held, or one the requested edit determines from them. An edit that expands into others gives one receipt under its own name, with the operations it expanded into, and checking it first gives the same receipt. The history knows the step by the same name and values. Its redo applies the same operations again and reaches no record added since. Verified by VER-005.
- **AC-006** — Apart from the three changes DL-76 gives it in MOD-09, the work uses carried operations and adds through IF-08, IF-28 and IF-29 in files of its own. It contains none of the acts REQ-008 excludes. Verified by VER-006.
- **AC-007** — On a model whose records carry a kept attribute, built without the importer, a change applied to the lines, components or supports chosen by that attribute applies to exactly those records. Text that differs in any byte does not match. This holds when the person makes the change, and when the scripted client makes it through the tool path. Verified by VER-007.
- **AC-008** — On a model whose records carry kept attributes, each of the eight block edits, and a change chosen by a kept attribute, leaves unchanged every kept attribute on a record that exists both before and after the edit. A find-and-change that names a kept attribute as its field is refused whole and reported as refused, and leaves the model unchanged, whether or not anything matches. One that names another field goes ahead beside a kept attribute whose text looks like the value. For either actor, both split segments retain the exact attributes and source. Copies, repeats and other new records get none. Verified by VER-008.
- **AC-009** — Splitting and transforming a connected loaded run preserves the requested geometry, connectivity, attachments and physical loads. A 10 m straight pipe with a 1 kN transverse load at 7 m split at 4 m has one load, 3 m into segment two, with 7 kN·m root moment. Verified by VER-009.
- **AC-010** — Both actors perform all eight edits directly through the one capability list in the real window. Each applies once and undoes in one step. Selection by a kept attribute, distinct notes on equal values and relabelling preserve identity and source. Verified by VER-010.
- **AC-011** — For every kind of component in IF-02, a rotated, mirrored, copied or repeated run holds the direction, centre of gravity, offsets, frames, ends and attachments worked out by hand from the request. A run that can be solved gives the same result as the original once its loads and supports turn with it. With gravity acting, this holds where the turned direction of gravity is one that a model can state. Explicit weights stay fixed in model axes and are compared separately (REQ-010). A part whose reflection cannot be described is refused by name. Verified by VER-011.
- **AC-012** — Copies and repeats hold what REQ-012 states, and repeats join as REQ-013 states, for either actor. Verified by VER-002 and VER-003.

## Production and Verification Method — Praxeology

Choices that define the product:

- Apart from the three changes in DL-76, use existing operations and add
  through IF-08 in files of this piece's own, under
  `product/crates/operations/` (section 15; `execution/PRODUCT_STRUCTURE.md`,
  Locations).
- Build in this order, each in a pull request of its own: the transform in
  place for bends, with the panel that offers them; the transform for every
  other kind of component, and copies; the expansion of an operation with the
  named step; renumber and find-and-change; generate and repeat; the remaining
  panels, tools and real-window steps. The first two let a component be selected
  and turn all of it. They keep DEL-05-02's refusal for a component left out of
  the selection, and rewrite its statement of what a transform can turn. VER-011
  is met only when both are done.
- An edit is declared once on the list like any other. One whose work
  existing operations can do expands into them, through the path a batch
  takes, so there is one way to apply an edit and every existing check runs
  on it. Its receipt is one change under its own name, which holds the
  operations it expanded into in order. Checking it first gives the same
  receipt. The receipt also lists what the person must see before applying:
  the records and matches chosen, node numbers that would be shared, and
  each support or load left out where a repeat joins, with the value that
  stays. An edit without such a list has the receipt it has today. The
  history starts from the step a batch already makes and adds the edit's
  name and values. Redo applies the recorded operations again and never
  works them out anew. What makes one step depend on another is read from
  those operations (DEL-05-03).
- Move geometry with the transform in one operation, never node by node. A
  move by single nodes bends the pipes between them for a moment, and a
  check on one of those moments can refuse a move that is right as a whole.
  Repeat a pattern as copies of that transform. The transform today gives
  every end a new identity, so the second piece must let a copy share the end
  node it joins. Reconnecting an end afterwards works for straight pipes
  only.
- At the shared node of a joined repeat, compare what each support does in
  model axes: every direction in which it holds or pushes, with its sense,
  from its restraints, its stiffness axis or its entered direction. Leave a
  support out only when one support that stays already does all of this. A
  support that holds both ways covers one that holds one way, but not the
  reverse. Two rests that face opposite ways both stay. Compare friction
  only with friction.
- The support that stays must also hold at least as firmly in each of those
  directions. It is rigid where the other is rigid. Where the other has a
  spring, rotational or snubber stiffness, it is rigid or its stiffness is
  no smaller. It has no gap where the other has none, and no larger gap
  where the other has one. Otherwise both stay. PRD/REQ-093 then points out
  the two supports at one point.
- When a support is left out, leave out and list with it the movements
  imposed on it, its behaviour in each load case and its hanger sizing. A
  friction support that takes its normal force from it takes it from the
  support that stays.
- Compare the force and the moment of a load at that node separately, in
  model axes, each by its direction and sense. Leave a load out of a load
  case only when one load of the same kind in that case already has a force
  and a moment along each direction this one has. A weight and an ordinary
  load are different kinds. The copy stays in every other load case that
  holds the original.
- A new edit takes its target and one `run` object. A count is the number of
  new identities given. A first node number and a step are text, as node
  numbers are. MOD-19 and MOD-21 then need no change. If an edit cannot take
  this shape, stop and ask Agent 0 before changing either part.
- To generate a run, ask for the node it starts from, the position of each
  new node or the length and direction of each leg, and how a leg is divided
  into equal parts, by the identities of its new nodes. Take the section,
  material, local Y and other properties only where the request gives them
  or names the row to copy them from. REQ-012 governs a value copied from a
  row too, so one that still waits for the person's decision still waits. If
  no operation on the list can hold that, stop and ask Agent 0. A pipe
  cannot be made without a section, a material and a local Y. Name each one
  that is missing and apply nothing. Leave any other value empty.
- Find a quantity by its field. In the unit searched for, the number must be
  the same. In another unit, convert both numbers to the canonical unit of the
  quantity, as the check of a split does, and use `same_after_conversion`:
  the two may differ by at most `4 * 2^-52` times the larger magnitude. A
  conversion from one unit to the other instead would miss -20 °C against
  -4 °F. Text and choices must be the same.
- The checks run on test models built for the purpose. The kept-attribute
  checks run on model records that carry the field, which DEL-05-01 defines,
  with no importer. They are cheap enough to run on every change while the
  work is under way (decomposition §16).
- Geometry and applied loads bear on numerical meaning. Add VER-001
  to VER-004, VER-008, VER-009 and VER-011 as targeted regression checks. The
  reviewer repeats those comparisons at the reviewed head.

- An expected value in these checks is the value the request determines. It
  is never changed to make a check pass (`AGENTS.md`, Verification).

- **VER-001** — Executable check (observes stored geometry, node numbers and values on a test model): applies each of the eight block edits that AC-001 lists, as each actor, taken from PRD/REQ-092 and not from the operations present, and compares stored node coordinates, elements, numbers and changed values directly with those the request determines, worked out independently of the product in IEEE 754 `binary64`; its find-and-change runs over a range holding several matching values and a non-matching one, with a matching value outside the range, the same quantity in another unit and in another field, and converted values just inside and just outside the rule for equality in another unit, with -20 °C and -4 °F matching each way; every match is shown before it is applied; translations by exact `binary64` offsets in the model's unit, axis-aligned mirrors in a plane of the model's axes, and exact dyadic splits of a pipe whose two ends are stored in one unit are compared for exact equality; a split of a pipe whose ends are stored in different units is held to the bound for unit conversion; a mixed-unit non-rotational translation (for example, translating a millimetre model by a 1-inch offset, failing any implementation that ignores or drops the unit conversion) is compared with absolute error at most `64 * 2^-52 * scale` (`scale = max(||p_orig||, ||p_ref||)`); a 90-degree rotation about a model axis, a single general-angle rotation, and a multi-step rotation composition (for example, four 17-degree rotations of `(1, 0)` about the origin) are compared directly on stored coordinates against the independent `binary64` reference with absolute error at most `64 * 2^-52 * scale`, where `scale = max(||p_orig||, ||pivot||, ||p_ref||)` (exact `0` if all terms are zero), failing any implementation that writes display-rounded coordinates into the model.
- **VER-002** — Executable check (observes the model and its history): after each block edit, compares the model after one undo with the model before the edit, record by record with identities, labels, and each value's origin and mark as they were before the edit, compares the model after one redo with the model after the edit, and counts the steps the edit added to the history. Compare notes, source associations, author and confirmation separately from pending marks. Do this as each actor. In a separate case, make an independent edit after the block edit, undo the block edit alone, make another and redo it. Compare each state with one built by hand that holds the independent edits (DEL-05-03 REQ-002 and REQ-004). Then make an edit that depends on the block edit, and check that the undo is refused and changes nothing. Copy and repeat values that are entered, from a library, proposed, imported, carried, confirmed and pending, some that the copy turns and some that it does not, with notes, numbers on nodes, pipes and supports, links to an imported frame, and references inside and outside the copied part. Compare each copy with REQ-012. Mix block edits with weight edits on the same pipes in random histories, and hold every undo and redo to DEL-05-03 REQ-004.
- **VER-003** — Executable check (observes connectivity): for each block edit, lists which parts meet at each node before and after the edit, and fails on any joint between kept parts that is missing after it, on any new joint the request does not ask for, and on two nodes at one place where the request asks for a joint; it repeats a pattern joined and apart, with one possible end and with several, and places a repeat on an existing node without joining it; it repeats, joined, a pattern with a support and a load at its start node, at its end node and at both, and compares the shared node and the list of what was left out with REQ-013, using a guide with a rest, which both stay, a rest with a rest, and two loads of one kind in the same load case and direction with different values, each listed beside the one that stays. It also uses an anchor with a rest, each way round, two rests that face opposite ways, a rigid rest copied onto a spring, a spring copied onto a rigid rest, two equal springs, a support with a gap copied onto one without, a hanger with a rest, a support with a movement imposed on it and a friction support that relies on it, forces that point opposite ways, a force with a moment, a weight with an ordinary load, and a load held by two load cases of which one already has its like; it also mirrors and translates in place a part joined to one that does not move; it rotates in place a part joined to a part it does not move, checking that the shared node moved with the moved part, that every element ending on it before still ends on it, and that the number of nodes is unchanged; and it splits an element, checking that the two successors meet at the new node and each holds the joint the replaced element had at its end.
- **VER-004** — Executable check (observes identities and labels): renumbers the nodes of a run and of a range on a test model that stores them out of order, and compares every node's identity before and after, its number with the number asked for, and the numbers of nodes outside the range with those before. It includes new numbers that overlap the old ones, a swap, and numbers that several nodes would share, which must be listed before the edit is applied and must not stop it.
- **VER-005** — Executable check (observes the operation list and the recorded change): finds each of the eight block edits once on the list, copy, mirror and rotate as modes of the one transform, applies, as each actor, each of the eight with one part made to be refused after an earlier part has succeeded, compares the model, its revision and the history with their state before, checks an expanded edit first and compares the operations shown with those then applied, changes by a separate edit which records a find-and-change would match and checks that its redo reaches no new record, reads the edit's own name and values from the step in the history, and reads the author, request and origin recorded for each value an applied block edit entered against the request, the records and what the edit determines from them.
- **VER-006** — Judgment by the reviewer of the pull request: reads the diff against REQ-008 and CLM-002, and confirms that the additions use IF-08, IF-28 and IF-29 in files of their own, that the only provider edits are the three DL-76 names, that IF-08 and IF-09 still hold what section 14 asks of them, and that no act REQ-008 excludes is in it.
- **VER-007** — Executable check (observes which records a change reaches): on a model whose lines, components and supports carry a kept attribute, some with it, some without and some with text that differs by a space, a leading zero or letter case, applies a change to the records chosen by it, once as the person's change and once by the scripted client through the tool path, and compares the records changed with those that hold exactly that text.
- **VER-008** — Executable check (observes kept attributes and the refusal): on a model whose lines, components and supports carry kept attributes, applies each of the eight block edits and a change chosen by a kept attribute, comparing every kept attribute on a record present before and after with its value before; and runs a find-and-change that names a kept attribute as its field, once where its text matches and once where nothing does, observing each time that the request is reported as refused and the model left as it was. It then runs one that names an ordinary field, beside a kept attribute whose text looks like the value, observing that the ordinary value changes and the attribute does not. Run both authors. Compare source associations as well as bytes on each segment after splitting and on every retained record. Check absence on copies, repeats and other new records, then undo and redo.
- **VER-009** — Executable check of stored geometry, connections, attachments and loads. Apply AC-009's split for each actor. Compute root moment independently from load and lever arm before and after. Rotate a loaded run in place while joined to an unselected pipe. Check the shared node and every attached load and support against the requested transformation, including force direction, application point and moment. Repeat for a mirror, a copy and a repeated pattern. Carry on the run an explicit weight beside a load that is not a weight. Compare each weight with DEL-05-02 REQ-017, and refuse a turn that tilts a weight couple whose offset is unknown. A blanket refusal as in the earlier `geometry_operations.rs:334–361,430` fails.
- **VER-010** — Executable check through DEL-01-04's real-window runner. For each PRD/REQ-092 edit use the panel and, from equivalent records, the scripted tool path. Observe the actual changed range, geometry, attribution and one-step undo. Include selection and refusal by kept attribute. Give equal values distinct notes and relabel through DEL-05-02 before editing. Compare identities, references, notes, origins and marks. Check an expanded edit first in the window and compare the operations and matches shown with those applied. Name each demonstrated scope item and declare the outcome of each of the eight edits separately. Omit one edit while its neighbour under the same item remains, and falsify an observed outcome, to show the check fails.
- **VER-011** — Executable check of components. Take the kinds from IF-02, so that a kind added later without a case fails. Include components with one end, three ends and no classification. Build a loaded run through each with a direction, a centre of gravity off the axis, an offset, attached loads and supports, and the frames of an expansion joint. Rotate, mirror, copy and repeat it as each actor, about model axes and a skew axis. Compare every stored vector, end and attachment with those worked out by hand, whether or not the kind can be solved. Solve the run before and after for each kind that can be solved, and compare displacements and support actions by magnitude and direction with the original turned by hand. Do this with gravity where its turned direction is one of the six a model can state, and without gravity for a skew axis. Name the supports that cannot be stated once turned and check that the edit refuses them. Compare explicit weights separately, fixed in model axes, and never turn one to make a result agree. Leave the component out between selected pipes, beside a selected pipe or component on one side only, two in a row and one at the open end of a line. Do this with and without directions and loads on it, and where it meets the selection only through an end or a third node. Check that every in-place rotation and mirror is refused and names it, and that a shift, a copy of the pipes alone and a turn elsewhere in the model still go through. Check an expansion joint against its own rule in DEL-05-02. Check that an expansion joint that may turn does turn, that a load at its far end stays on it, and that a terminal linked to a component only through a pressure region stops the turn, also where the terminal names only its node. Select it, and check that the same move gives the right result, or is refused where none can be stated. Include a bend turned about an axis outside its plane and a mirror that reverses its arc, a reducer with an eccentric offset, a tee with its branch, and a part whose reflection cannot be described. Check that every turn that DEL-05-02 refuses until this piece goes through once the component is selected and gives the right result. A turn that is still refused is on a named list, each with the statement in this scope or DEL-05-02 that requires the refusal. It fails on a component left facing its old way.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is fewer operations and less code for the same block edits, each declared once on the list and with the choice by a kept attribute built in, and checked by the build's own tests rather than by machinery of its own. That may never be gained by giving up undo as one change, what is joined staying joined, an identity kept through a renumbering, or a kept attribute left as the file wrote it.
- **AX-002** — Better is a block edit whose every entered value the person can trace to the request, to the records, or to what the requested edit determines from them. That may never be gained by supplying a value silently (PRD/REQ-003).

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001 | REQ-001, REQ-002, REQ-003, REQ-004, CLM-003 | AC-001 | VER-001 | The list of eight is PRD/REQ-092's, so a block edit that is absent, or present but giving the wrong geometry, numbers or values, fails. A find-and-change that overwrites the non-matching value in its range, misses the matching one, or touches the matching value outside it, fails. Agreement with the earlier version's operations is not the measure. Stored coordinates are checked directly against an independent `binary64` reference: exact for exact-offset same-unit translations, axis-aligned mirrors and exact dyadic splits, and within `64 * 2^-52 * scale` for mixed-unit non-rotational translations (such as a 1-inch offset in a millimetre model, failing ignored unit conversion) and for rotations (including 90-degree rotations, general-angle rotations and composed rotations such as four 17-degree rotations). An implementation that writes display-rounded coordinates or single-precision values into the model drifts far past that bound and fails, while any correct `binary64` trigonometric implementation (including `cos(pi/2) = 6.12e-17`) passes (REQ-002). |
| OUT-001 | OBJ-001 | REQ-005, CLM-001 | AC-002 | VER-002 | An edit that enters the history as several steps, or whose undo leaves any record, identity, label, origin or mark different from before, fails the record-by-record comparison. |
| OUT-001 | OBJ-001 | REQ-006 | AC-003 | VER-003 | A joint lost by any of the eight edits fails. The check observes connectivity only; whether the geometry is right is AC-001's. These implementations fail: an edit in place that leaves the shared node behind; one that detaches the unmoved neighbour's element; one that duplicates the shared node to keep the neighbour in place; and a split whose successors do not meet at the new node or lose the replaced element's end joints (REQ-006). |
| OUT-001 | OBJ-001 | REQ-003, CLM-001 | AC-004 | VER-004 | A renumbering that changes an identity or a number not asked for, follows storage order, overwrites a number still to be moved, or refuses or hides a shared number, fails. |
| OUT-001 | OBJ-001 | REQ-007, CLM-001 | AC-005 | VER-005 | A block edit missing from the list or declared twice, any of the eight half-applied when one part is refused, or a value without its origin or supplied by SWBPIPE of its own, fails. AC-010 checks both layers in use. |
| OUT-002 | OBJ-001 | REQ-008, CLM-002 | AC-006 | VER-006 | The reviewer reads the diff against the owners in CLM-002 and the three changes in DL-76, so an act that belongs to a neighbour is found by reading and not by a test. |
| OUT-001 | OBJ-004 | REQ-009, CLM-001 | AC-007 | VER-007 | Because some lines, components and supports lack the attribute or hold nearly the same text, a change that reaches a record without exactly that text, or misses one with it, fails. Running the change both as the person's and through the scripted client's tool path shows that the assistant can do what the person can. IF-29 serves the IF-08 operation to both layers. |
| OUT-001 | OBJ-004 | REQ-009, CLM-001 | AC-008 | VER-008 | Every block edit is tried. A split or a copy that drops or rewrites a kept attribute on a record it keeps fails. Four find-and-changes fail: one that changes a kept attribute; one that names a kept attribute and is accepted because nothing matches; one that is refused without being reported as refused; and one that names another field and is stopped by a kept attribute whose text looks like the value. It does not try other pieces' operations. A missing source on a split segment or a false one on a copy, repeat or other new record fails. |
| OUT-002 | OBJ-001 | REQ-006, REQ-010, CLM-003 | AC-009 | VER-009 | A connected edit refused, a lost attachment, duplicated point load or altered moment fails against the requested transformation. |
| OUT-001 | OBJ-001 | REQ-010, REQ-011 | AC-011 | VER-011 | A kind of component without a case, a component left out or one that keeps its old direction or centre of gravity, a bend whose arc leaves its pipes, a lost attachment or a silent wrong reflection fails against vectors worked out by hand and against the solved original. |
| OUT-001 | OBJ-001 | REQ-012, REQ-013 | AC-012 | VER-002, VER-003 | A copy that loses a note or library origin, confirms a pending value, or carries a number, a kept attribute or a link to an imported frame fails. So does a repeat that joins by place alone, duplicates the shared node, or leaves out a support or load without listing it. |
| OUT-003 | OBJ-001, OBJ-004 | REQ-001, REQ-002, REQ-003, REQ-004, REQ-005, REQ-007, REQ-009 | AC-010 | VER-010 | Missing controls, a tool unavailable to the assistant, a wrong range, coalesced notes or partial undo fails the observed step. |
