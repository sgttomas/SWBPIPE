---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-10-10
package_id: PKG-10
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-052]
package_objective_refs: [OBJ-001]
---

# Entering a load case and a point load

## Purpose and Objective Traceability

In the real application window the person defines a load case and puts a
force or a moment at a node, and nothing is filled in for them. This is the
first entry of cases and loads in the rebuilt window; the fuller entry comes
later (`Deliverables.csv`, DEL-10-10: "The person defines a load case and puts
a force or moment at a node in the window, with nothing filled in for them;
the fuller entry of cases and loads comes later.").

The piece of work is DEL-10-10 in PKG-10, the application window, of the
[accepted decomposition](../../_Decomposition/DECOMPOSITION.md). It is of size
S and in phase 2, the thin path (section 10). It was split out early so that
the thin path can be used in the window (section 21, DL-32): the first step
of the thin end-to-end path is a cantilever "Typed into the layout table in
the real window, with its load case and force entered there." (section 16).

| Scope item | What it asks | This piece contributes | Objective | PRD |
|---|---|---|---|---|
| SOW-052 | "The person defines the load cases. A load case is any set of loads the person puts together, applied together and solved as one, so that every support responds to the whole of it. SWBPIPE has no fixed kinds of case." | The window's first entry of it: the person defines cases and puts into each a force or a moment at a node, and the case holds what they put together, with no kind to choose. DEL-05-01 shares the item: it defines the case record with no fixed kind. Solving a case as one belongs to DEL-03-01 (CLM-004). | OBJ-001: activity A works from start to finish in the real window; the step this serves is setting up the cases. | PRD/REQ-011 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with four of this piece's
own:

- A **load case** is any set of loads the person puts together, solved as one
  (PRD/REQ-011; section 3).
- A **point load** is a force or a moment applied at a node (PRD/REQ-010;
  SOW-048).
- The **entry** is what this piece adds to the window: the panel, or panels,
  in which the person defines a case and puts a point load in it.
- A value is **filled in** when the entry puts it into the model as entered,
  or shows it in a field as though entered, without the person having typed
  or chosen it. The identity the model gives a new record (PRD/REQ-008) and
  the record of who made a change, for which request and from what source
  (IF-08) are not values the person enters. A field of a new record held as a
  default, not as an entered value (`DEL-05-01/AC-008`), is not filled in.
- Three points are left open by the sources, and the checks are written so
  that either reading passes them:
  - whether "with nothing filled in for them" forbids the entry to show a
    default at all, or allows a default shown as a default, which enters the
    model only when the person or the assistant puts it there (PRD/REQ-003);
    the checks pass a field that opens empty and one that opens with a value
    marked as a default, and fail one that opens with a value shown as though
    entered;
  - whether the unit in which a number is typed, where the entry shows one
    before the person chooses it, is a value filled in; the checks do not
    examine the unit shown, and compare the held quantity with the number
    typed, in the unit shown or chosen when it was typed;
  - whether the node may be taken from what the person has selected; the
    checks run with nothing selected.

Outputs:

- **OUT-001** — The entry: added to MOD-25, the window shell, at its planned location `product/window/shell/`, through IF-28, the extension point for adding a panel, in files only this piece writes. In it the person defines a load case and puts a force or a moment at a node into a case they choose, with nothing filled in. Serves SOW-052.
- **OUT-002** — This piece's step file under `product/checks/real-window/steps/`, outside the product, which DEL-01-04's runner runs in the real window in the change check. Serves SOW-052.

Where it lands and what it rests on:

- **CLM-001** — Where the work lands. Section 15 (Allocation, kept current in `execution/PRODUCT_STRUCTURE.md` §15): "MOD-25 adds (through IF-28)". MOD-25, the window shell, "Arranges the panels, holds the shared selection and gives it to the view and the tables, holds the conversation panel, and adds panels through one extension point" (section 13); it is not marked high consequence; its planned location is `product/window/shell/` (`execution/PRODUCT_STRUCTURE.md`, Locations). IF-28, "Adding a panel to the window", is defined by DEL-10-06, and what must hold is "A new panel needs no change to the shell" (section 14). This piece defines no published entry and removes no departure (section 13). It uses, and does not change, IF-29, the one capability list, of which section 14 says "Commands and tools are served from the list, never declared again; a capability not on the list cannot be called" (defined by DEL-10-01); IF-22, the boundary between window and native side (DEL-10-01); IF-08, the one list of operations (DEL-05-02); and IF-02, the model's records (DEL-05-01). At `a47e75ffc9` the operations hold a change that creates a load case and one that puts a primitive load in a case (`core/model_operations/operation_applier/src/lib.rs:2423` and `:2451`), and a primitive load may be a concentrated force or a concentrated moment at a node (`lib.rs:6128-6135`); the operations move with DEL-05-02 and are declared on the capability list by DEL-10-01, whose description says every operation is declared once in one list.
- **CLM-002** — When the work may start. It is in phase 2 (section 10). No order of section 15 names this piece: MOD-25's order is DEL-10-06 > DEL-10-04 > DEL-10-08, and "Additions through an extension point (IF-05, IF-08, IF-28, IF-29) are not contention" (section 15). The sources give no other order than its phase. Its check runs only once what it uses exists: IF-28 (DEL-10-06), IF-29 and IF-22 (DEL-10-01), the operations (DEL-05-02), the records (DEL-05-01), the window able to apply an edit, which without DEL-10-09 it cannot (section 11), and DEL-01-04's runner; that is a fact of the check, not an order the sources state. The thin path lists it among the pieces it runs through (section 16).
- **CLM-003** — What relies on this piece, and what the earlier version gives it. The thin end-to-end path, step 1, carried by the integration owner, PKG-10, with DEL-01-04's runner, enters the cantilever's load case and force in the real window (section 16). DEL-10-05, "Cases and loads in the window" (phase 4), is the fuller entry. No row of `EarlierVersionAccount.csv` names this piece, so it moves and adapts no part of the earlier version. The earlier load form is row P-54, adapted by DEL-10-05 and DEL-10-08 ("Each form commits directly as one undoable change; the load form starts with no magnitude and no target."), and its prefill is row X-08, "The silent prefill in the load form", left by DEL-10-05; at `a47e75ffc9` that prefill is in `apps/desktop/src/features/load-cases/LoadCaseManagerPanel.tsx:2041-2057`, which gives a new point load the first node of the model and a magnitude of 250 (lines 2048 and 2052). What is kept of the earlier version is moved with its history and changed only there (PRD/CON-07), so this piece reproduces none of that form's code in its own files.
- **CLM-004** — What neighbouring pieces own, which a builder might take for this piece's. The fuller entry of cases and loads (operating conditions, every other load, a point load inside a span among them, combinations and envelopes with their categories, proposed cases, support behaviour per case, cases marked for snubbers), and the moving and adapting of the earlier load form with its prefill left, are `DEL-10-05`'s (`Deliverables.csv`; section 11; P-54, X-08). The forms reading the native side's view of the model and committing directly, and the queue screens, are `DEL-10-08`'s (P-54, X-09). The records of a case and a load, with a default held as a default and no field of a case fixing it to a kind, are `DEL-05-01`'s. The operations that create a case and put a load in it, and the record of each change's author, request and source, are `DEL-05-02`'s; undo and redo are `DEL-05-03`'s. The setup step's list of what the model still needs is `DEL-05-05`'s; who reports a missing value in place in this entry is TBD-002. Holding the open model on the native side, checking the revision an edit expects, and the one capability list are `DEL-10-01`'s. The shell and IF-28 are `DEL-10-06`'s. The native answers the window needs to show quantities and apply an edit are `DEL-10-09`'s. Solving a case as one, with forces and moments applied at a point, is `DEL-03-01`'s (SOW-048), and the results of a point load inside a span are `DEL-03-12`'s. Categories and proposed cases are `DEL-04-03`'s. The layout table is `DEL-10-02`'s, the 3D view `DEL-10-03`'s, and the shared selection and listing loads by kind `DEL-10-04`'s. Entering the case and the force through the assistant's tools, as the thin path's fifth step does with the scripted client, is `DEL-11-01`'s. The real-window runner and its scripted client are `DEL-01-04`'s. Running the thin path end to end is the integration owner's, `PKG-10` (section 16). Entering the cantilever's declaration of how its pressure is treated is TBD-001.
- **CLM-005** — The comparison with the earlier version's recorded results, and expected values. MOD-25 is not among the parts whose change carries PRD/CON-01's comparison, and this piece changes no path a recorded result passes through on its way to the person (section 15, "CON-01 travels with consequence"), so it carries no comparison, releases no recorded result and holds no expected value. The tolerances for the reference sets' criteria and for PRD/CON-01's comparison are to be set to engineering practice on a proposal Agent 0 owes the owner; until the owner decides, every reference criterion stays as its reference set states it and PRD/CON-01's test stays as `docs/PRD.md` has it (section 19, "Tolerances"). None of them bears on this piece, and it sets no threshold. It is not a change to numerical meaning, reference data, persistence, permissions or export controls, nor a destructive operation (`AGENTS.md`, Verification), so no targeted regression check and decisive comparison are required of it beyond its own checks.

Open conditions:

- **TBD-001** — Entering, in the window before DEL-03-11, how the cantilever's pressure is treated. The thin path's cantilever "declares how its pressure is treated, with no pressure, so it is on the exact route before DEL-03-11." (section 16). On that route, at `a47e75ffc9`, a case without explicit pressure regions gets a blocking finding: "every exact-profile case requires pressure_regions, including explicit [] when no pressure region is present" (`core/product_physics/src/pressure_runtime.rs:413-416`); DEL-03-11, in phase 3, makes the exact route take a model with no pressure without asking for pressure data it does not need (section 11). The accepted decomposition gives no piece of work the act of entering, in the window in phase 2, the model's pressure treatment and each case's statement that it has no pressure region: this piece is given the case and the point load, DEL-10-02 the layout table, and DEL-10-05, in phase 4, every other load. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to a piece of work, after which a pull request reconciles this scope and removes this entry. The owner decides, through Agent 0. No requirement, criterion or check of this scope waits on it: the entry writes no such declaration for the person (REQ-002), and a declaration the person enters through it is an entered value. The thin path's solve (section 16, step 2) waits on it.
- **TBD-002** — Reporting a missing value in place, by name, in this entry. The item (SOW-015, PRD/REQ-003) is given to DEL-05-05, whose scope says the place is the layout table and the forms, that it lands in neither, and that which piece writes the report there is undecided; DEL-05-01's scope says the same. The accepted decomposition gives no piece of work the act of writing that report in the window's places of entry, this entry among them. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to a piece of work, after which a pull request reconciles this scope and removes this entry. The owner decides, through Agent 0. No requirement, criterion or check of this scope waits on it.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — In the real application window the person defines a load case, and puts a force or a moment at a node of the open model into a case they choose. They can define more than one case, and put more than one point load in a case. Source: `Deliverables.csv` DEL-10-10; SOW-052; PRD/REQ-011 ("The person defines the load cases"); PRD/REQ-010 (forces and moments applied at a point); section 16 (DEL-10-10; the thin path, step 1).
- **REQ-002** — Nothing is filled in for the person: no field of the entry opens, at any opening, with a value shown as though the person had entered it, and nothing enters the model as entered that the person did not type or choose. Whether the entry may show a default, marked as one, is open (the Words). Source: `Deliverables.csv` DEL-10-10 ("with nothing filled in for them"); section 16 (DEL-10-10: "A case with a point load entered with nothing filled in"); PRD/REQ-003.
- **REQ-003** — The model holds what the person entered, and nothing else changes: each case holds exactly the point loads put in it, each at the node chosen, a force or a moment as chosen, with each component's sign and size, and its unit, as typed (PRD/REQ-005; IF-01, "Every quantity carries its unit"). The change reaches the model the native side holds. Source: SOW-052 ("any set of loads the person puts together"); PRD/REQ-011; PRD/REQ-003; section 14 (IF-01, IF-22).
- **REQ-004** — There are no fixed kinds of case: defining a case asks the person for nothing that limits which loads it may hold, and a case holds a force and a moment put together. Source: SOW-052 ("SWBPIPE has no fixed kinds of case"); PRD/REQ-011.
- **REQ-005** — The entry is added through IF-28 with no change to the shell, in files only this piece writes, all in MOD-25 at `product/window/shell/` apart from its step file; it reaches the model through capabilities on the one capability list and declares none. Source: section 15 (Allocation: "MOD-25 adds (through IF-28)"; "adds: it adds files only it writes"); section 14 (IF-28, IF-29); `execution/PRODUCT_STRUCTURE.md` (Locations).
- **REQ-006** — The entry is shown in the real application window by a step file under `product/checks/real-window/steps/`, written by this piece, which DEL-01-04's runner runs in the change check. Source: section 16 (DEL-10-10: "real-window step"); section 15 ("The real-window runner: each capability adds its own step file"); `execution/PRODUCT_STRUCTURE.md` (Locations); `docs/PRD.md` §7; PRD/CON-04.
- **REQ-007** — The entry reproduces no code of the earlier version without its history: the earlier load form is moved and adapted by DEL-10-05 and DEL-10-08 (CLM-003), and what is kept is moved with its history and changed only there. Source: PRD/CON-07; `EarlierVersionAccount.csv` P-54, X-08.
- **REQ-008** — DEL-10-10 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-004 belong to `DEL-10-05`, `DEL-10-08`, `DEL-05-01`, `DEL-05-02`, `DEL-05-03`, `DEL-05-05`, `DEL-10-01`, `DEL-10-06`, `DEL-10-09`, `DEL-03-01`, `DEL-03-12`, `DEL-04-03`, `DEL-10-02`, `DEL-10-03`, `DEL-10-04`, `DEL-11-01`, `DEL-01-04` and the integration owner `PKG-10`, each cited to its owner in CLM-004; the acts of TBD-001 and TBD-002 belong to no piece until the decomposition gives them. Source: section 15, Allocation; section 16; `Deliverables.csv`; `EarlierVersionAccount.csv`.

- **AC-001** — In the real window, on a model of at least four nodes with nothing selected, the person defines two cases, puts into the first a force at the second node, with components of different sizes along all three model axes, one of them negative, and a moment about two model axes at the third node, and puts into the second a force at the fourth node, each entered as one load or as one load per axis, as the entry takes it. Afterwards the model the native side holds differs from the model before only by the two cases and the loads entered: each load is in the case it was put in, at its node, a force or a moment as entered, each component with its sign and size in the unit in which it was typed; each field of each new record holds the value typed or chosen for it or, where none was, no entered value; and no other record or field of the model has changed, identities aside. Verified by VER-002.
- **AC-002** — Every field of the entry, for a case and for a point load, opens either with no value or with a value marked as a default, and none with a value shown as though entered, each time it opens: the first time, and again for a second case and for a second load after a first has been entered. Verified by VER-001.
- **AC-003** — For each field the entry shows for a case and for a point load, a submission that leaves that field untouched puts into the model no entered value for it: the model gains nothing, or holds that field missing, or holds a default offered there as a default. Verified by VER-003.
- **AC-004** — Defining a case asks for nothing that limits which loads it may hold, and the first case of AC-001 holds both its force and its moment. Verified by VER-002 and VER-006.
- **AC-005** — Every file the work adds, changes, renames or deletes is a file it adds under `product/window/shell/`, or its step file under `product/checks/real-window/steps/`; no existing file of MOD-25 or of any other part, the capability list among them, is changed. Verified by VER-004.
- **AC-006** — The entry's changes reach the model the native side holds, through capabilities already on the one capability list, and the entry declares no capability of its own. Verified by VER-002 and VER-004.
- **AC-007** — The step file runs in the real window, with DEL-01-04's runner, in the change check on macOS, and every step in it runs and passes. Verified by VER-005.
- **AC-008** — The work contains none of the acts CLM-004 gives to other pieces of work, and its files reproduce no code of the earlier version without its history. Verified by VER-006.

## Production and Verification Method — Praxeology

Choices that define the product:

- The entry is a panel, or panels, added to the window through IF-28, in
  files of its own, calling capabilities served from the one capability list.
  It changes no part, and declares no operation or capability (section 15;
  IF-28; IF-29).
- The checks drive the real window as the person would, through DEL-01-04's
  runner, and read the outcome from the model the native side holds, not from
  what the entry shows of it. Their expected values are written in the step
  file from what it types before it runs. Each executable check of the window
  also runs against planted wrong entries, built in the step file's test
  support and never shipped, so that it is shown able to fail.

Verification entries:

- **VER-001** — Executable check (observes each field of the entry as the real window shows it, through DEL-01-04's runner): on a model of at least four nodes with nothing selected, the step opens the entry to define a case and then a point load, then again for a second case and for a second load after a first is entered, and each time reads every field: it passes a field that holds no value and one whose value the window marks as a default, and fails a field that shows a value, in it or as a hint, without that mark (a hint naming what the field is for is not a value; the unit shown with a number is not examined, as the Words say); a planted entry that opens a point load with a magnitude of 250 and the model's first node fails it, and so does one that opens the second load with the first load's values.
- **VER-002** — Executable check (observes the open model as the native side holds it, read through the runner from the native side, before and after, against expected values the step file holds before it runs, taken from what it types): the step makes AC-001's entry in the real window and compares the model after with the model before, record by record and field by field, the fields of each new record taken from DEL-05-01's definition, not from the entry; it passes only if the difference is the two cases and the loads entered, each load in its case, at its node, force or moment, with every component's sign and size in the unit in which it was typed, every field of a new record holding the value the step typed or chose for it or, where it typed or chose none, missing or held as a default, and nothing else changed but identities; planted entries that put each load in every case, put it at the first node, drop a sign, swap two axes, or add a load the person did not enter each fail it, and so does an entry that changes only the window's own copy of the model.
- **VER-003** — Executable check (observes the model as the native side holds it, as VER-002 does): for each field the entry shows for a case and for a point load, the step fills every other field and leaves that one untouched, submits, and reads the model: it passes only if that field holds no entered value, so that either nothing was added, or the field is missing, or it holds as a default the default the entry offered there; the planted entry of VER-001 fails it on the magnitude and on the node.
- **VER-004** — Executable check (observes `git diff --name-status` between the pull request's base and its head): every path listed has status added and lies under `product/window/shell/` or is the step file under `product/checks/real-window/steps/`, except a file of `product/window/shell/generated/` changed only by running the generator, as DEL-01-02's generator comparison shows; any other changed, renamed or deleted path, or an added path elsewhere, fails, naming the path; a control branch that registers the panel by a one-line change to an existing file of the shell fails it.
- **VER-005** — Executable check (observes the run of the hosted check `harness` at the pull request's head): the run on macOS shows DEL-01-04's runner running this piece's step file in the real window, with every step of the file reported run and passed; a step skipped or not run, or the file absent from the run, fails it.
- **VER-006** — Judgment by the independent reviewer (reads the pull request's diff against CLM-004 and REQ-004, and against the earlier version's window code at `a47e75ffc9`, the load form in `apps/desktop/src/features/load-cases/` first among it): names any act CLM-004 gives to another piece of work, any choice offered when a case is defined that limits which loads it may hold, and any code reproduced from the earlier version without its history; passes only if it names none.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is less: a thin entry in files of its own, added through the extension point and calling capabilities already on the list, with fewer files and no change to the shell, no new operation and no new capability. It never trades away that nothing is filled in for the person, or that the model holds exactly what the person entered.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001 | REQ-001, REQ-003, CLM-001 | AC-001 | VER-002 | Two cases and loads at three nodes other than the first, with nothing selected, tell apart the readings an entry could get wrong: an entry that puts every load in every case, or in the only case, or at the first or selected node, or that drops a sign, swaps axes, or confuses a force with a moment, gives a model unlike the expected one and fails. The population of fields is DEL-05-01's definition and the whole model, not the entry's own fields, so a value written silently into a field the entry does not show, a load the person did not enter, or a change to another record fails. The model is read from the native side and the expected values come from what the step types, so an entry that shows the right values without changing the native model, or that changes only the window's copy, fails. The planted entries show the check can fail. |
| OUT-001 | OBJ-001 | REQ-002, CLM-003 | AC-002 | VER-001 | An entry that prefills a magnitude or a node as though entered, as the earlier form did, fails at the first opening; one that carries the last load's values into the next fails at the second. A field opening empty and one opening with a marked default both pass, so neither reading of "nothing filled in" decides the result; nor do the unit shown or a node taken from the selection, for the same reason. The planted entries show the check can fail. |
| OUT-001 | OBJ-001 | REQ-002 | AC-003 | VER-003 | An entry that shows an empty field but supplies a value on submission, or puts an offered default into the model as an entered value though the person left it untouched, fails. The fields are the entry's own; a field the entry does not show is covered by VER-002, which takes its fields from DEL-05-01's definition. |
| OUT-001 | OBJ-001 | REQ-004 | AC-004 | VER-002, VER-006 | A case that refuses its moment because of a kind chosen or given when it was defined fails VER-002. A choice that would limit the loads only for a kind the step did not choose is not exercised by VER-002, so the reviewer reads every choice the entry offers when a case is defined. A category, a label the person gives that limits nothing (PRD/REQ-014), does not fail. |
| OUT-001 | OBJ-001 | REQ-005, CLM-001 | AC-005 | VER-004 | Registering the panel by editing the shell, declaring a new capability in the application core, or adding files in any other part fails by path. The control branch shows the check can fail. |
| OUT-001 | OBJ-001 | REQ-003, REQ-005, CLM-001 | AC-006 | VER-002, VER-004 | An entry whose changes never reach the native side fails VER-002; one that declares a capability of its own must change or add a file outside MOD-25 and fails VER-004. |
| OUT-002 | OBJ-001 | REQ-006 | AC-007 | VER-005 | A step file that exists but is not run, or whose steps are skipped, in the change check fails; the run is read from the hosted check, not from the step file. |
| OUT-001 | OBJ-001 | REQ-007, REQ-008, CLM-003, CLM-004 | AC-008 | VER-006 | The acts and their owners come from section 15, section 16, `Deliverables.csv` and the account; the reviewer reads the diff against them and against the earlier load form, so taking up the fuller entry, the records, the operations or the earlier form's code fails. |
