---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-10-02
package_id: PKG-10
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-004, SOW-005, SOW-006, SOW-007, SOW-008, SOW-009, SOW-010, SOW-018, SOW-025, SOW-026]
package_objective_refs: [OBJ-001, OBJ-011]
---

# The layout table

## Purpose and Objective Traceability

The person builds a model by typing it into the layout table, row by row, in
the real application window. Each row is an element of the piping ending at a
node: the person gives the offset from the node before and what the element
is, a node number is offered, and a branch starts from a node already
entered. The material, the section and what the run carries are offered from
the row above and shown as carried; the person can see everywhere a carried
value went; and each row enters the model when the person enters it, with no
queue between. `Deliverables.csv`, DEL-10-02: "The person types a run row by
row, giving the offset from the node before and what the element is, with a
node number offered and branches starting from nodes already entered;
material, section and what the run carries are offered from the row above and
shown as carried, and the person can see everywhere a carried value went;
rows enter the model directly."

The piece of work is DEL-10-02 in PKG-10, "The application window", of the
[accepted decomposition](../../_Decomposition/DECOMPOSITION.md). It is in
phase 2, the thin path, and of size M. The first thing the owner sees working
begins here: the thin path's first step is a cantilever "Typed into the
layout table in the real window" (section 16).

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-004 | Straight pipes and bends entered as rows, the nodes joining them made by the rows. | OBJ-001 | PRD/REQ-001 |
| SOW-005 | Tees and branches entered as rows; a branch starts from a node already entered. | OBJ-001 | PRD/REQ-001, PRD/REQ-006 |
| SOW-006 | Reducers entered as rows. | OBJ-001 | PRD/REQ-001 |
| SOW-007 | Valves and flanges entered as rows, the person choosing there whether each is given a pipe section (the item's note). | OBJ-001 | PRD/REQ-001, PRD/REQ-044 |
| SOW-008 | Expansion joints entered as rows. | OBJ-001 | PRD/REQ-001 |
| SOW-009 | Rigid elements entered as rows. | OBJ-001 | PRD/REQ-001 |
| SOW-010 | Supports, hangers and snubbers placed at nodes entered in the table. | OBJ-001 | PRD/REQ-001 |
| SOW-018 | The layout table itself: a row per element, ending at a node, by offset and kind, with a node number offered. | OBJ-001 | PRD/REQ-006 |
| SOW-025 | Carried values: offered from the row above, shown as carried, entering the model with the row when the person enters it. | OBJ-001, OBJ-011 | PRD/REQ-090 |
| SOW-026 | Seeing everywhere a carried value went. | OBJ-001 | PRD/REQ-090 |

OBJ-001 is activity A from start to finish in the real window; this piece
serves its first step, entering the line. OBJ-011 is that the engineer stays
informed and nothing is supplied silently; section 16 lists this piece among
those whose real-window checks show "No default, proposal or support
behaviour entered silently". The SOW-004 to SOW-010 items are shared with
DEL-05-01, which defines the records, and, for the elements, DEL-03-01, which
solves them; this piece is where the person enters them in the window.

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3):

- An **element** is what the person enters as a row of the layout table,
  ending at a node: a straight pipe, bend, tee or branch, reducer, valve,
  flange, expansion joint or rigid element. These eight are "the element
  kinds" in this scope.
- A **run** is a length of piping entered in sequence in the layout table.
- A **carried value** is a value offered from the row above in the layout
  table and shown as carried. The values carried are the nine PRD/REQ-090
  names: the material, the section, and what a run of pipe carries with it,
  its temperature, pressure, contents, insulation, lining, coating and
  exposure to wind. These are "the nine carried values" in this scope.
- A **support** is one of the kinds section 3 names: anchor, guide, line
  stop, rest that lifts off, gap, friction support, linear spring, variable
  spring, constant-effort hanger. A hanger is a support. A snubber is named
  beside the supports (PRD/REQ-021). These nine and the snubber are "the
  support kinds" in this scope.
- **Entering a row** is the person's act that ends the typing of a row and
  puts it into the model. "When the person enters it" (PRD/REQ-090) means at
  that act.

Outputs:

- **OUT-001** — The layout table in MOD-24, tables, at the planned location `product/window/tables/`, adapted from the earlier version's layout table (account row P-50), moved with its history and changed there as CLM-004 says. Serves SOW-004 to SOW-010, SOW-018, SOW-025 and SOW-026.
- **OUT-002** — The layout table's real-window step file under `product/checks/real-window/steps/`, which shows a run typed row by row, with a branch and carried values, entering the model directly, and nothing entered silently. Serves SOW-018, SOW-025 and SOW-026, and OBJ-011's real-window check (section 16).

Claims:

- **CLM-001** — Where the work lands, and when it may start. Section 15 (kept current in `execution/PRODUCT_STRUCTURE.md` §15): "MOD-24 adds". MOD-24, tables: "The engineering table and the layout table; show the selection they are given"; it hides "How rows are shown, sorted, edited and entered"; steward PKG-10; it depends on MOD-19, the application core, alone; it runs in the window; it is not high consequence; it is built from P-49 and P-50 (section 13). Its planned location is `product/window/tables/`, one build unit at one root; "A location is planned until the pull request that creates its build unit, which marks it built" (`execution/PRODUCT_STRUCTURE.md`, Locations). This piece defines no published entry (section 14) and removes no departure from the order (D-1 to D-9, section 13). The one other piece that lands in MOD-24 is DEL-10-08, "MOD-24 changes", in phase 3; this piece is in phase 2 (section 10). No order of section 15 names MOD-24 or this piece, and the sources give no other order than its phase. This piece uses what DEL-05-01 (the model's records, IF-02), DEL-05-02 (the one list of operations, IF-08), DEL-10-01 (the native side holding the open model, IF-22 and IF-29), DEL-10-09 (native answers in place of the browser copy, without which the window cannot apply an edit), DEL-10-06 (the shell, "written again around the carried view, tables and layout table", `Deliverables.csv`) and DEL-01-04 (the real-window runner) define, all in phase 2; the sources name no order between this piece and those beyond its use of what they define, and say no more of when it may start. Its check of a reopened model (AC-013) uses DEL-06-04's opening and saving, also in phase 2.
- **CLM-002** — PRD/CON-01 and expected values. MOD-24 is not among the parts that carry PRD/CON-01's comparison (MOD-02 to MOD-07, the solve process, the project file and hanger sizing; section 15, where it says which pieces carry the comparison), and the layout table is not a path a recorded result passes through on its way to the person: it enters the model, and shows no result. Section 16's row for this piece names no comparison and no reference package. So PRD/CON-01's comparison does not travel with this piece, and no reference set's criterion bears on it. This piece sets no tolerance or threshold. Reserved to the owner: any tolerance or threshold, including those for the reference sets' criteria and for PRD/CON-01's comparison, which the owner decides on a proposal Agent 0 owes; until then every reference criterion stays as its set states it and PRD/CON-01's test as `docs/PRD.md` has it (section 19); changes to `docs/PRD.md` and to the decomposition (`AGENTS.md`, "The owner's").
- **CLM-003** — What relies on this piece. The thin end-to-end path, step 1, a cantilever (a single straight pipe anchored at one end) "Typed into the layout table in the real window", carried by the integration owner PKG-10 with DEL-01-04's runner (section 16). DEL-06-04's real-window check reads each row of the layout table after a model is opened again (DEL-06-04/AC-003). DEL-05-05 names the layout table as a place where a missing value is reported in place, by name (DEL-05-05/REQ-001; TBD-001 here). DEL-10-03 makes the layout table and the 3D view show each other's changes at once (SOW-020). DEL-10-04 makes what is selected in the layout table selected in the 3D view (SOW-021), and takes the person from the list by kind to the place in the layout table (SOW-044). DEL-10-08 changes MOD-24 in phase 3. DEL-05-02 records "carried from the row above" as a value's origin only where the layout table carried it (DEL-05-02/REQ-005). DEL-01-06's history check reads P-50, whose `DoneBy` names this piece (the need DEL-01-06 declares on this piece).
- **CLM-004** — The earlier version's part, and what is to change in it. Account row P-50, "Layout table (run sheet)", is at `apps/desktop/src/features/model-tree/runSheet/` at `a47e75ffc9`: twenty files, as `git ls-tree` lists them there. Its disposition is adapted: "Rows enter the model when entered, not queued; it follows and drives the shared selection; it shows a reopened model" (`EarlierVersionAccount.csv`). Adapted means "moved with its history, then changed as the row says" (section 11); what the row does not change is carried as it is, within what this scope requires. The row also lists PRD/REQ-092 among the requirements the part serves. The queue the row names: at `a47e75ffc9` the layout table builds one batch from its draft rows and hands it to the review queue (`RunSheet.tsx:3`; the host's `registerBatch`, `RunSheet.tsx:37`, called at `RunSheet.tsx:349`), and tells the person to "Review and apply it in Pending changes" (`RunSheet.tsx:355`); section 5 says the same: "The layout table sends its rows through that queue." PRD/CON-10 does not carry that queue. Section 11 gives "the window's callers" of the queue to DEL-10-08, after DEL-05-02, and so does account row X-09; row P-50, `Deliverables.csv` ("rows enter the model directly") and section 16's check for this piece ("entering the model directly") give the layout table's own rows to this piece, in phase 2. DEL-10-08's scope states this as a disagreement of the decomposition with itself (DEL-10-08/TBD-002). This scope follows the three places that name the layout table: its rows entering directly is this piece's, and AC-011 does not wait on that entry.
- **CLM-005** — What neighbouring pieces of work own, which a builder might take for this piece's:
  - `DEL-05-01`: the model's records (IF-02), including the fields that hold the elements, supports, labels, source notes and the carried values, and a default held as a default.
  - `DEL-05-02`: the one list of operations (IF-08), through which a row's change applies directly on the native side, recording its author, its request and each value's origin.
  - `DEL-05-03`: undo and redo of every change, the rows this table enters included.
  - `DEL-05-04`: generating a run, repeating a pattern, copying, mirroring, rotating, splitting, renumbering nodes, and finding and changing a value over a range (SOW-028 to SOW-032).
  - `DEL-05-05`: the setup step and its findings, among them a change of direction with no bend and a change of size with no reducer.
  - `DEL-10-01`: the native side holding the open model with its revision, the boundary IF-22 and the one capability list IF-29.
  - `DEL-10-03`: drawing the model in the 3D view, and the layout table and the view showing each other's changes at once (SOW-019, SOW-020).
  - `DEL-10-04`: the selection shared by every view (SOW-021; account row P-52), and the list by kind that leads to a place in the layout table (SOW-044).
  - `DEL-10-05` and `DEL-10-08`: the model entry forms (account row P-54: loads and cases, supports, geometry, bends, components, pressure, conditions, materials and the rest), and, for `DEL-10-05`, entering operating conditions and showing a default as a default in the forms (SOW-014, SOW-057).
  - `DEL-10-06`: the window shell, its extension point IF-28, and where the layout table sits in the window.
  - `DEL-10-08`: the tables, model tree, inspector and forms reading "a read-only view of the model the native side sends for each revision" and committing each change directly (`Deliverables.csv`, DEL-10-08), the engineering table (P-49), the window's other callers of the queue, and the queue screens.
  - `DEL-10-09`: native answers to what the window computed with the browser copy of the core.
  - `DEL-10-10`: defining a load case and putting a force or moment at a node in the window, the cantilever's case and force among them.
  - `DEL-11-01`: the assistant entering a model through its tools.
  - `DEL-09-02` and `DEL-09-04`: models and layouts brought in by import.
  - `DEL-01-03`: the build-order check; `DEL-01-04`: the real-window runner; `DEL-01-06`: the history check over every carried part, and removing what is left of the earlier version.
  - The integration owner `PKG-10`: running the thin path end to end.

  Sources: section 15, Allocation; section 16; `Deliverables.csv`; `EarlierVersionAccount.csv`; `ScopeLedger.csv`.

Not allocated by the decomposition:

- **TBD-001** — Reporting a missing value in place, by name, in the layout table, and taking the person from the setup step's item to that value's field there. PRD/REQ-003 says "A missing value is reported in place, by name" (SOW-015), and DEL-05-05's scope names the layout table as such a place. The accepted decomposition gives SOW-015 to DEL-05-05 alone, which lands in no part of the window that holds the layout table, and gives the act to no piece that lands in MOD-24; DEL-05-05's scope states which piece writes the report there as undecided. This scope does not give it to this piece or to another. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give the act to a piece of work; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. No requirement, criterion or check of this scope waits on it; DEL-05-05/AC-002 and DEL-05-05/AC-008 do.

Not settled by the sources, and stated here as such:

- Whether the person can still see where a carried value went after the
  model is saved and opened again. It turns on whether a value's origin is
  held in the model's records or only with the change history, which
  DEL-05-02's scope states as undecided.
- Whether the layout table reads the read-only view the native side sends
  for each revision from the start, or from DEL-10-08's change to the tables.
- What of PRD/REQ-092, which account row P-50 lists, the layout table serves
  in the window. No PRD/REQ-092 item is this piece's; the operations are
  DEL-05-04's.
- Whether a bend entered in the layout table takes the preview before a bend
  insertion that account row X-10 gives the forms as their own
  preview-then-commit step (DL-23); DEL-10-08's scope states this as not
  settled. That preview is not an approval (DEL-05-02/REQ-004), and this
  scope's checks pass the layout table either way.
- How the layout table, whose part may depend on MOD-19 alone (section 13),
  comes by what it uses at `a47e75ffc9` from code that lands elsewhere or is
  not carried: the context menu (`RunSheet.tsx:15`), which DEL-10-06 moves
  into MOD-25; the view commands of the shared selection (`RunSheet.tsx:16`;
  P-52, DEL-10-04); the component, pressure and bend forms (`RunSheet.tsx:20`,
  `:21`, `:23`; `runSheetModel.ts:13`, `:16-17`; `runSheetComponents.ts:4`;
  P-54, DEL-10-05 and DEL-10-08); and the queue and the window's own model
  type (`RunSheet.tsx:10`, `:13-14`). This scope requires only the order
  (AC-015). DEL-10-06's scope states the context menu's case as not settled.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The person can build a model by typing it into the layout table in the real application window. Each element of the piping is a row ending at a node: the person gives the offset from the node before and what the element is. Every one of the element kinds can be entered this way. The node a row ends at is placed at the position of the node before, moved by the offset. Source: SOW-004 to SOW-009, SOW-018; PRD/REQ-001; PRD/REQ-006; section 3 ("element").
- **REQ-002** — A node number is offered for each new row and shown as offered, as a value SWBPIPE offers is (section 3, "default, proposal": "A value or case SWBPIPE offers. It is shown as such and enters the model only when the person or the assistant puts it there"); the person can enter the row with it or give another, and the node then carries the number the row was entered with. The number offered follows the earlier table's numbering, which account row P-50 does not change: numbers counted from a start by a step, both of which the person can change, moving only forward, and none that a node of the model or another row already carries (`runSheetModel.ts:126`, `:356-386`; `runSheetView.ts:626-641`; `RunSheet.tsx:566-570`, `:601-602`, at `a47e75ffc9`). There the number also made the node's identity; here it is a label, and the identity is the records' (PRD/REQ-008, PRD/REQ-091). Source: SOW-018; PRD/REQ-006 ("a node number is offered"); PRD/REQ-091 (numbers are labels the person gives); section 3 ("default, proposal"); account row P-50; section 11 (adapted).
- **REQ-003** — A branch starts from a node already entered: the row's first element is joined at that node itself, and its offset is measured from it. Source: SOW-005, SOW-018; PRD/REQ-006 ("a branch starts from a node already entered").
- **REQ-004** — The person can place each of the support kinds at a node entered in the layout table. Source: SOW-010; PRD/REQ-001; section 3 ("support"); PRD/REQ-021.
- **REQ-005** — Where a valve or a flange is entered in the layout table, whether it is given a pipe section is the person's choice, made there. Source: SOW-007 and its note; PRD/REQ-044 ("Whether a valve or a flange is given a pipe section is the person's choice where it is made").
- **REQ-006** — In a new row, each of the nine carried values is offered from the row above and shown as carried, so that the person can tell it from a value they typed. A value the person types in its place is the row's value and is not shown as carried. A row that starts a branch from a node offers what the row ending at that node holds (or, where no row of the table ends there, what the elements meeting at the node hold where they all agree), and the rows after it carry from the row above as any other: this is the earlier table's behaviour, which account row P-50 does not change (`runSheetModel.ts:502-530`, `:596-605` at `a47e75ffc9`). Each carried value takes the form the model's records give it (IF-02, DEL-05-01): the earlier table carries a material by the record it names, a section by name or as an outside diameter and a wall, and temperature, pressure and contents through the operating-condition set a pipe refers to (`runSheetModel.ts:59`, `:629-654`, `:693-698`; the earlier schema's `condition_set_ref`, `schemas/model.schema.yaml:2180-2183`); the layout table adds no field of its own. Source: SOW-025; PRD/REQ-090; account row P-50; section 11 (adapted); section 15, MOD-02's treatment ("Later pieces of work use these fields; they do not add them").
- **REQ-007** — The carried values enter the model with the row, when the person enters it, and not before. The change a row makes records, for each value, the origin it actually has: carried from the row above for a carried value, entered by the person for a typed one. Source: SOW-025; PRD/REQ-090 ("They enter the model with the row, when the person enters it"); IF-08 ("each change records author, request and the origin of its values"); DEL-05-02/REQ-005.
- **REQ-008** — Nothing enters the model silently from the layout table: every value a row puts into the model is one the person typed, or one shown in that row as carried or as offered when the person entered it. Source: OBJ-011; section 16, OBJ-011 ("No default, proposal or support behaviour entered silently (real-window checks)", carried by this piece among others); PRD/REQ-003 ("Nothing is supplied silently"); PRD/CON-10 ("Not carried: … anything that supplies a value silently").
- **REQ-009** — The person can see everywhere a carried value went: every row it was carried into. Source: SOW-026; PRD/REQ-090.
- **REQ-010** — Each row enters the model directly, when the person enters it: it is applied on the native side as a change through the one list of operations, with no queue, review or approval between. Source: `Deliverables.csv`, DEL-10-02 ("rows enter the model directly"); account row P-50 ("Rows enter the model when entered, not queued"); PRD/CON-10 (the queue is not carried); section 16, DEL-10-02 ("entering the model directly").
- **REQ-011** — The layout table follows and drives the shared selection: it shows as selected what it is given, and gives out what the person selects in it. Source: account row P-50 ("it follows and drives the shared selection"); section 13, MOD-24 ("show the selection they are given"); PRD/REQ-006 ("What is selected in one is selected in the other").
- **REQ-012** — The layout table shows a model opened from a file: a row for each element, ending at its node, with its labels and values. Source: account row P-50 ("it shows a reopened model").
- **REQ-013** — P-50 is moved into the new structure with its history and then changed there as the account says; the earlier version's code is not edited where it stands. Source: account row P-50 (adapted); section 11 ("moved with its history, then changed as the row says"); PRD/CON-07; PRD/CON-10; the need DEL-01-06 declares on this piece.
- **REQ-014** — MOD-24 is one build unit at `product/window/tables/` and depends on MOD-19 and on no other part, and not on the earlier version's code. Source: section 13 (MOD-24 depends on MOD-19); `execution/PRODUCT_STRUCTURE.md`, Locations; PRD/CON-07.
- **REQ-015** — The layout table is shown in the real application window by a step file under `steps/`, written by this piece. Source: section 15, "Shared things outside the product" ("each capability adds its own step file"); `execution/PRODUCT_STRUCTURE.md`, Locations; `docs/PRD.md` §7 ("Each requirement is shown by using the product, in the real application window, on a model built for the purpose"); section 16, DEL-10-02 and the thin path.
- **REQ-016** — DEL-10-02 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-005 belong to `DEL-05-01`, `DEL-05-02`, `DEL-05-03`, `DEL-05-04`, `DEL-05-05`, `DEL-10-01`, `DEL-10-03`, `DEL-10-04`, `DEL-10-05`, `DEL-10-06`, `DEL-10-08`, `DEL-10-09`, `DEL-10-10`, `DEL-11-01`, `DEL-09-02`, `DEL-09-04`, `DEL-01-03`, `DEL-01-04`, `DEL-01-06` and the integration owner `PKG-10`, and the choices in CLM-002 to the owner; each is cited to its owner in CLM-005 and CLM-002. Source: section 15, Allocation; section 16; `Deliverables.csv`; `EarlierVersionAccount.csv`.

- **AC-001** — In the real application window, a row of each of the eight element kinds, listed from section 3, is typed into the layout table with its offset and its kind and entered; after each is entered, the model the native side holds has an element of that kind joining the node before to that row's node. Verified by VER-001.
- **AC-002** — On a run of at least three rows whose offsets are non-zero and different on all three axes, each node a row ends at is at the position of the node before plus that row's offset, the node before being the previous row's end or, for a row that starts a branch, the node it starts from. Verified by VER-001.
- **AC-003** — A new row offers a node number before the person gives one, shown as offered, and a number the person types in its place is not shown as offered. The numbers offered to successive new rows count from the start the person sets by the step the person sets, moving only forward and passing over any number a node of the model or another row already carries; after the person changes the step, the next number offered is above the last one offered and the one after it is the new step further on. A row entered with the offered number ends at a node carrying that number; a row entered with another number typed in its place ends at a node carrying the typed number. Verified by VER-002.
- **AC-004** — A row that starts a branch from a node entered at least two rows earlier is joined at that node itself: its first element and the earlier row share the one node, and no second node is made at that place. Verified by VER-001.
- **AC-005** — Each of the support kinds, placed in the layout table at a different node entered there, is held in the model as a support of that kind at that node itself, by its identity, and at no other node. Verified by VER-003.
- **AC-006** — Of a valve and a flange entered with a pipe section, and a valve and a flange entered without, the row above each holding a section, the model gives a pipe section to the first two and to neither of the others. Verified by VER-004.
- **AC-007** — In a new row, each of the nine carried values shows the value of the row above, marked as carried, in a cell shown without changing which columns are shown; a value the person types in its place shows no carried mark; a row starting a branch from a node shows what the row ending at that node holds. Verified by VER-005.
- **AC-008** — Before a row is entered, the model holds no element for it and nothing else in the model has changed; after it is entered, its element holds each carried value as it was shown and each value as typed, and the change records "carried from the row above" as the origin of exactly the carried values and "entered" by the person of the typed ones. Verified by VER-001 and VER-006.
- **AC-009** — Every value that entering a row of the layout table puts into the model, on a record the row creates or on one it changes, is one the person typed in that row, or one shown in that row, in a cell shown and with its mark, as carried or as offered when the person entered it; the identities SWBPIPE gives, the node positions it computes from the offsets typed, and the references by which the new records join the nodes they start and end at are the only exceptions. Verified by VER-007.
- **AC-010** — For a value carried from a row, the window shows as reached by it every row it was carried into, and none of the rows that hold an equal value typed by the person or carried from another row. Verified by VER-008.
- **AC-011** — Each row is in the model the native side holds as soon as the person enters it, with no other act, and nothing in the layout table holds rows for a review, an approval or a later apply; MOD-24 refers to no part of the approval queue. A preview before a bend insertion, if the layout table takes it, is part of entering that row and is not such a step. Verified by VER-001 and VER-009.
- **AC-012** — Given the identity of an element whose row is neither first nor last, on a run whose identities, node numbers and row order do not coincide, the layout table shows that row as selected and no other; when the person selects another row, the table gives out that row's element identity. Verified by VER-010.
- **AC-013** — A model typed into the layout table, saved and opened again in an application started afresh, after another model file was opened, is shown with a row for each element entered, ending at its node, with its labels and values as entered, and with no row of the other model. Verified by VER-011.
- **AC-014** — Each of the twenty files under `apps/desktop/src/features/model-tree/runSheet/` at `a47e75ffc9` is reached by the history (`git log --follow`) of a file under `product/window/tables/`, or is named in the pull request as removed by the change account row P-50 states and was moved under `product/window/tables/` before it was removed there; nothing under `apps/` is edited where it stands. Verified by VER-012.
- **AC-015** — MOD-24 builds as its own unit at `product/window/tables/`, the build-order check passes on it with its only dependency on another part being MOD-19, it imports nothing from the earlier version's code, and `execution/PRODUCT_STRUCTURE.md` marks its location built. Verified by VER-013.
- **AC-016** — The work contains none of the acts CLM-005 gives to other pieces of work. Verified by VER-014.

## Production and Verification Method — Praxeology

Choices that define the product:

- The earlier layout table is moved with its history into MOD-24 and changed
  there: its rows go to the native side as changes through the one list of
  operations when each is entered, instead of to the review queue; it shows
  the selection it is given and gives out the person's; and it shows the model
  the native side holds, a reopened one included (account row P-50; section
  11; IF-08; IF-22).
- What the layout table enters is the model's records as DEL-05-01 defines
  them; it adds no field of its own (section 15, MOD-02's treatment: "Later
  pieces of work use these fields; they do not add them").
- MOD-24 is not high consequence (section 13), and this piece is none of the
  kinds of change `AGENTS.md` ("Verification") singles out; no decisive
  comparison is added beyond the checks below.

Checks:

- **VER-001** — Executable check (observes, through DEL-01-04's runner in the real application window, the model the native side holds, read from the native side and not from the table, before and after each row is entered): a step file types a run of at least ten rows, holding one row of each of the eight element kinds written in the step from section 3 and not read from the table, with whole-number offsets in one length unit non-zero and different on all three axes, and one row starting a branch from a node entered at least two rows earlier; before each row is entered, the bend's row included, the whole native model equals, record by record and field by field, the model read before that row was begun, and after it is entered, with no other act (a bend's preview-then-commit, if the table takes one, counted as entering it), it holds an element of that row's kind joining the node before, by its identity, to a node whose position equals, exactly in the unit typed, the position of the node before plus the offset, and the branch's first element shares the identity of the earlier row's end node with no second node at that place; a kind the table cannot enter fails, naming it.
- **VER-002** — Executable check (observes, through DEL-01-04's runner, the number each new row shows, with its mark, before the person types one, and the number the native model's node carries after entry): on a model one of whose nodes already carries 120, the step sets the start to 100 and the step to 10, and three successive new rows, each entered with the number offered, must be offered 100, 110 and 130, each shown marked as offered; the step then sets the step to 5, and the next row, entered with the number offered, must be offered a number above 130, and the row after it that number plus 5; that last row is entered with another number typed in its place, which shows no offered mark; each node carries the number its row was entered with.
- **VER-003** — Executable check (observes, through DEL-01-04's runner, the supports the native model holds): the step places, at ten different nodes entered in the table, none of them the last row's end, one support of each kind written in the step from section 3 and `docs/PRD.md` (anchor, guide, line stop, rest that lifts off, gap, friction support, linear spring, variable spring, constant-effort hanger, snubber); each node, by its identity, holds exactly the one support of the kind placed there and no other node holds one; a kind the table cannot place fails, naming it.
- **VER-004** — Executable check (observes, through DEL-01-04's runner, the native model's records and the rows shown): with a section in the row above each, a valve and a flange are entered with a pipe section and a valve and a flange without; the native model gives a section to exactly the first two, and each row shows the choice made for it.
- **VER-005** — Executable check (reads, through DEL-01-04's runner, each cell of a new row with its label and its carried mark, against the values typed in the row above): on a model with two operating conditions, the step types two rows that differ in each of the nine carried values written in the step from PRD/REQ-090 (material, section, temperature, pressure, contents, insulation, lining, coating, exposure to wind), each compared in the form the model's records hold it, per condition where they hold it so; it then opens a new row without changing which columns are shown, and each of the nine shows the second row's value with a carried mark, a value from the first row or an unmarked carried value failing, and a value the step then types over shows no carried mark; a row then started as a branch from the first row's end node shows the first row's values, not the second's.
- **VER-006** — Executable check (observes, through DEL-01-04's runner, the native model and the change it records, before and after VER-005's new row is entered): before entry the native model holds no element for the row and is otherwise unchanged from before the row was begun; after entry its element holds each carried value as shown and each typed value, and the recorded change names the person as author and gives "carried from the row above" as the origin of exactly the values shown carried and "entered" of exactly the values typed.
- **VER-007** — Executable check (observes, through DEL-01-04's runner, every field of the native model that differs between the model read just before and just after each row of VER-001, VER-003 and VER-005 is entered, on records created and records changed alike, against what the step typed and what the row showed, with its mark, in a cell shown just before entry): a value neither typed nor so shown, including one held in a column not shown, one written into an existing record such as the node before, a shared section or an operating-condition set, and an offered node number not marked as offered, fails, naming the record and field; identities, node positions computed from typed offsets and the references joining the new records to their nodes are excepted; as a control, the same comparison given the after-model with one value added to an existing record that no row showed fails, naming it.
- **VER-008** — Executable check (observes, through DEL-01-04's runner, which rows the window shows as reached by a carried value): the step types a material in row 1, carried through rows 2 to 4 with the section typed over in row 3, a second material in row 5 carried to row 6, and in row 7 the first material typed over row 6's carried one, carried to row 8; in row 9 the step types over row 9's carried material the same material, and row 10 carries from row 9; the window shows rows 2, 3 and 4 as reached by row 1's material and none of rows 5, 6 and 7, and row 8 as reached by row 7's material and neither row 9 nor row 10; it is run in one session, without saving and opening again, because whether that holds after reopening is not settled.
- **VER-009** — Executable check (observes, through DEL-01-04's runner, what the window shows after each row of VER-001 is entered, and searches MOD-24's source): no review, approval or pending step appears between entering a row and the model holding it (a bend's preview-then-commit, if the table takes one, is part of entering it), and the search finds no reference in MOD-24 to the approval queue (`BatchReviewPanel`, `operationBatchService`, a queued batch or its registration); the search is a proxy, read by the reviewer.
- **VER-010** — Executable check (observes the layout table at its boundary with the window shell, mounted with a stand-in for the shell that gives and receives the selection by identity): on a run with a branch whose identities, node numbers and row order do not coincide, given the identity of an element whose row is neither first nor last, the table shows that row selected and no other, and selecting another row gives out that row's element identity; a table that selects by row position, node number or any label fails on this run.
- **VER-011** — Executable check (observes, through DEL-01-04's runner, each row the layout table shows, with its labels and values, against the step's own list of what it entered): the step types a run with a branch, a support and carried values, saves it to a model file with DEL-06-04's capability, starts the application afresh, opens a second model file, then opens the first; the table shows a row for each element of the step's list with the values entered and no row of the second model; it runs once DEL-06-04's opening and saving have landed.
- **VER-012** — Executable check (takes the population from `git ls-tree a47e75ffc9 apps/desktop/src/features/model-tree/runSheet/`, not from the new location, and runs `git log --follow` from `product/window/tables/`) and Judgment by the independent reviewer (reads each removal the pull request names against account row P-50, and confirms that no file under `product/window/tables/` reproduces an earlier file without its history): each of the twenty files is reached by a file's history, or is named as removed and its history shows it moved under `product/window/tables/` before its removal there; a file missing both fails, naming it; the diff under `apps/` holds only moves out of it.
- **VER-013** — Executable check (DEL-01-03's build-order check on the product's TypeScript build, and a search of MOD-24's imports): MOD-24's unit at `product/window/tables/` builds; the order check, which DEL-01-03's own check shows fails a planted import against the order, passes with MOD-19 as MOD-24's only dependency on another part; no import reaches the earlier version's code; and `execution/PRODUCT_STRUCTURE.md` marks MOD-24's location built.
- **VER-014** — Judgment by the independent reviewer (reads the pull request's diff against CLM-005 and names any act that belongs to another piece of work).

## Governing Values and Decisions — Axiology

- **AX-001** — Better is less code: the earlier layout table moved and adapted, with what handed rows to the queue taken out and the order between parts left to the build's own check, rather than a new table. That may never be gained by a row that waits for an apply, or by a value entering the model that the person did not type or see offered in the row.
- **AX-002** — Better is a run entered with fewer keystrokes, through values carried from the row above and a node number offered. That may never be gained by a carried value the person cannot see as carried, or cannot trace to every row it went to.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001 | REQ-001, REQ-015, CLM-001 | AC-001 | VER-001 | The eight kinds are written in the step from section 3, not taken from the table's menu, so a table that offers no row for, say, a reducer or an expansion joint fails by name. The model is read from the native side, so a table that shows a row it never put into the model, or a step file that reads the table rather than the model, fails. |
| OUT-001 | OBJ-001 | REQ-001 | AC-002 | VER-001 | Reading by identity which nodes each element joins catches a table that places nodes right but joins each new element to the run's first node. Offsets non-zero and different on all three axes catch swapped axes; three or more rows catch offsets taken from the run's first node or as absolute positions; the branch row catches an offset measured from the previous row's end rather than the branch's node. Expected positions are the sums of the offsets the step typed, independent of the product. Positions are compared exactly in the one unit typed; the sources give no criterion of agreement across units, and none is used. |
| OUT-001 | OBJ-001 | REQ-002 | AC-003 | VER-002 | A table with no start or step the person sets, one that offers the largest number in use plus one or any unused number (it is not offered 100, 110, 130), one that offers 120 though a node carries it, one that ignores a changed step or moves backward after it, one that shows the offered number as plain text like a typed one, or one that keeps the offered number when another is typed, fails. The values 100, 10, 120 and 5 are the fixture's, not thresholds. |
| OUT-001 | OBJ-001 | REQ-003 | AC-004 | VER-001 | A branch made as a new node at the same coordinates looks joined in the window and fails, because the check reads node identity from the native model. A branch from the last row's end would pass under a wrong rule, so the branch starts two rows back. |
| OUT-001 | OBJ-001 | REQ-004 | AC-005 | VER-003 | The ten kinds are written in the step from section 3 and the PRD, so a table that places only some kinds fails by name. Each kind at its own node, none the last, catches a table that places every support at the last row's node or at the wrong one; reading the node's identity catches a support placed at a new node made at the same place. |
| OUT-001 | OBJ-001 | REQ-005 | AC-006 | VER-004 | A table that gives every valve and flange the section carried from the row above fails on the two entered without; one that never gives one fails on the two entered with. |
| OUT-001 | OBJ-001, OBJ-011 | REQ-006 | AC-007 | VER-005 | The nine are written in the step from the PRD, not read from the table's columns, so a value the table does not carry fails by name. The two rows above differ in every value, so carrying from the wrong row fails. A carried value in a hidden column, or shown with no mark, fails. Two operating conditions catch a table that carries only the first condition's temperature and pressure where the records hold them per condition. The branch row catches a table that offers the row above in the table to a branch, where the carried rule offers the row ending at the branch's node. |
| OUT-001 | OBJ-001, OBJ-011 | REQ-007 | AC-008 | VER-001, VER-006 | A table that writes carried values into the model as the new row opens, before it is entered, fails the before-reading. A change that records every value as entered, or every value as carried, fails, because the step knows which it typed. A table that writes anything into the native model before a row is entered, on any of VER-001's rows, the bend's included, fails VER-001's whole-model comparison. |
| OUT-002 | OBJ-011 | REQ-008 | AC-009 | VER-007 | The population is every field that differs in the native model across each row's entry, on records created and changed alike, so a value supplied silently is in it whatever record or field it is in: a default written into the node before, a shared section or an operating-condition set fails, as does a default filled into a column not shown; the reference is what the step typed and what the window showed, not the model itself. An offered node number shown as plain text, not marked as offered, fails (section 3). The control, a value added to an existing record, shows the comparison can fail on a changed record. |
| OUT-001 | OBJ-001 | REQ-009 | AC-010 | VER-008 | A table that shows every row holding an equal value fails on row 7; one that stops at the first row carried into fails on rows 3 and 4; one that follows a carry past a typed value fails on rows 5 and 6. A table that infers carrying from equal values in unbroken runs of rows, and not from the origin each change records, shows rows 9 and 10 as reached by row 7's material and fails. Whether this survives saving and reopening is not settled and is not examined. |
| OUT-001 | OBJ-001 | REQ-010, CLM-004 | AC-011 | VER-001, VER-009 | A table that holds rows until an apply fails VER-001, because the model is read after each row and before the next. A table that writes a row's end node as soon as its offset is typed, or whose bend preview writes provisional nodes or records into the native model, fails VER-001's whole-model comparison before entry, which an element count would miss. A table that applies at once but still registers a queued batch, or keeps a pending step, fails VER-009. The source search is a proxy and can miss a queue under another name; the reviewer reads it. |
| OUT-001 | OBJ-001 | REQ-011 | AC-012 | VER-010 | Identities, node numbers and row order do not coincide and the element is neither first nor last, so a table that selects by position or by label fails. The cross-view half (selected in the 3D view, shown in the table) is DEL-10-04's check and is not claimed here. |
| OUT-001 | OBJ-001 | REQ-012 | AC-013 | VER-011 | The population is the step's own list of what it entered, not the rows the table happens to show. Starting the application afresh removes anything the window kept, and opening a second model first catches a table that keeps showing an earlier model. It depends on DEL-06-04's capability in the same phase. |
| OUT-001 | OBJ-001 | REQ-013, CLM-004 | AC-014 | VER-012 | The population is the twenty files at `a47e75ffc9`, so moving one file and writing the rest afresh fails by name. A removal is accepted only when its history shows the move first and the reviewer reads it against row P-50. A rewrite that copies an earlier file's content without its history can pass the command; the reviewer's reading is what catches it. |
| OUT-001 | OBJ-001 | REQ-014, CLM-001 | AC-015 | VER-013 | An import from MOD-24 into any part but MOD-19, or into the earlier version's code, fails the build's own check, whose failure on a planted import DEL-01-03 shows. |
| OUT-001 | OBJ-001 | REQ-016, CLM-005 | AC-016 | VER-014 | The acts and their owners come from section 15, section 16, `Deliverables.csv` and the account; the reviewer reads the diff against them. Reporting a missing value in place in the layout table is TBD-001 and belongs to no piece yet, so its presence or absence is not judged here. |
