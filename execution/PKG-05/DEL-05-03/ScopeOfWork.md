---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-05-03
package_id: PKG-05
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-022, SOW-032, SOW-146]
package_objective_refs: [OBJ-001, OBJ-005]
---

# Undo and redo for every change

## Purpose and Objective Traceability

Every change to a model can be undone and redone, whoever made it. A change
of many things at once is one step. Everything the assistant did in answer
to one request can be undone together, and any one of its changes on its
own. This is what lets the engineer "change a support, solve again, and keep
the change or undo it" (`docs/PRD.md` §3, activity A step 5), and lets them
undo one change of the assistant's or everything it did for one request
(`docs/PRD.md` §3, activity E).

The piece of work is DEL-05-03 in PKG-05, "The model and how it is changed",
of the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 14 to 16). It is in phase 2, the thin path, and
of size M.

| Scope item | What this piece contributes | Objectives | PRD |
|---|---|---|---|
| SOW-022 | Every change can be undone and redone, whoever made it. DEL-10-08 shares the item: the window's tables, tree, inspector and forms commit each change directly. | OBJ-001 (activity A, by the person and by the assistant); OBJ-005 (activity E) | PRD/REQ-007 |
| SOW-032 | A change of many things at once is undone as one change, and what is joined stays joined. DEL-05-04 shares the item: it makes the changes of many things. | OBJ-001 | PRD/REQ-092 |
| SOW-146 | Every change the assistant makes can be undone, singly or as the whole of what it did in answer to one request. DEL-11-04 shares the item: it gives the person this in the conversation panel. | OBJ-005 (activity E: undo one change or everything done for one request) | PRD/REQ-071 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with three of this piece's
own:

- A **change** is one application of an operation from the one list of
  operations that change a model (IF-08, the one list of operations, defined
  by DEL-05-02), applied whole or not at all, with the author, the request and
  the origin of its values recorded on it (IF-08). The author is the person or
  the assistant.
- A **step** is what one undo takes back and one redo restores. A change of
  many things at once, applied whole, is one step (PRD/REQ-092; IF-08).
- A **request group** is the set of changes recorded for one request of the
  assistant's (PRD/REQ-071; IF-08 records the request).
- The **change history** (IF-09) is this piece's: the record of steps that
  undo and redo move through. It is not the **history of the model's saved
  states** and the solves recorded against them (PRD/REQ-035), which belongs
  to the project file (DEL-06-01). The decomposition keeps the two apart, and
  so does this scope.

Outputs:

- **OUT-001** — The change history in MOD-09, operations and history (the part that holds "the one list of operations that change a model, applied whole or not at all, with who made each change, for which request, from what source, and undo", and hides how a change is checked, applied and undone). It publishes IF-09, the change history: undo, redo, and groups for one request. Planned code location: `product/crates/operations/` (`execution/PRODUCT_STRUCTURE.md`, Locations). Serves SOW-022, SOW-032 and SOW-146.
- **OUT-002** — The history tests that show every operation kind undone and redone, a change of many things undone as one step, and one request's changes undone together, and that serve as this piece's targeted regression check. Serves SOW-022, SOW-032 and SOW-146.

Claims:

- **CLM-001** — Where the work lands (section 15). DEL-05-03 changes MOD-09, operations and history, and defines IF-09, the change history. IF-09 as the register gives it: kind, in-process and stored inside the project file; what it gives, the change history: undo, redo, groups for one request; what must hold, every change can be undone, whoever made it, and one request's changes undo together; how it may change, free (section 14). Who stores the change history in the project file is TBD-002. MOD-09 is high consequence (section 13). MOD-09's order is DEL-05-02 > DEL-05-03 > DEL-10-09 > DEL-06-03: DEL-05-02, which moves the operations, declares them once and records author, request and origin (IF-08), lands before this piece; DEL-10-09, which removes MOD-09's browser build, and DEL-06-03, which moves library apply out of MOD-09, land after it. This piece removes no departure from the order (section 13). The part comes from P-25c of `EarlierVersionAccount.csv`, "Undo, redo and the queue state", at `apps/desktop/src/features/workspace/operationsSessionState.ts`, `apps/desktop/src/features/workspace/sessionModel.ts` and the undo and queue parts of `apps/desktop/src/features/workspace/workspaceSession.ts` at `a47e75ffc9`. Its disposition is written again: that code is read for what it learned, and new code in MOD-09 replaces it. What changes: "Undo per change, grouped by request, held natively, surviving recovery" (P-25c, serving PRD/REQ-007, PRD/REQ-071 and PRD/REQ-081).
- **CLM-002** — What relies on this piece. The thin end-to-end path (section 16) runs through it: in step 5 a scripted client builds and solves the cantilever through SWBPIPE's tools and one of its changes is undone. DEL-05-04's check undoes each block edit as one change; DEL-06-02's check recovers unsaved work and its change history, the assistant's included; DEL-10-08 brings the window's own edits to direct changes that undo as one change before the queue screens go (section 11); DEL-11-01's check undoes a change applied through a tool; DEL-11-04's check undoes a request from the conversation panel (section 16).
- **CLM-003** — What neighbouring pieces own, which a builder might take for this piece's: the operations themselves, their declaration in one list, applying a change whole, and recording its author, request and origin are `DEL-05-02`'s; the changes of many things at once (generating a run or repeating a pattern, copying, mirroring, rotating, splitting, renumbering, finding and changing a value over a range) are `DEL-05-04`'s; the model's records and the identities that stay the same through edits are `DEL-05-01`'s; the one capability list (IF-29) itself, through which the window's commands and the assistant's tools are served (who adds undo and redo to it is TBD-001), the revision a call expects, and never presenting a result as current after a change to the model (PRD/REQ-032), an undo included, are `DEL-10-01`'s; the window's undo and redo commands, and its callers committing directly, are `DEL-10-08`'s; serving undo to a harness or scripted client as a tool is `DEL-11-01`'s; showing the assistant's changes and offering undo of a change or a request in the conversation panel is `DEL-11-04`'s; recovering unsaved work and its change history after a crash is `DEL-06-02`'s; the project file and the history of saved states are `DEL-06-01`'s; moving library apply out of MOD-09 is `DEL-06-03`'s; removing MOD-09's browser build is `DEL-10-09`'s; removing the earlier version's code at P-25c's location once nothing new depends on it is `DEL-01-06`'s (`docs/PRD.md` §6, the condition on one repository; section 11).
- **CLM-004** — This piece carries no comparison under PRD/CON-01 (the kept solver's results against its recorded results): section 15 does not name MOD-09 among the parts that comparison travels with, and section 16 gives this piece none. It uses no reference package.

Not allocated by the decomposition:

- **TBD-001** — No piece of work is given the act of adding undo and redo to the one capability list (IF-29, through which the window's commands and the assistant's tools are served), so that they can be called as commands and as tools. Section 15 gives this piece no addition to MOD-19, the application core, through IF-29, and gives no other piece this addition. The accepted decomposition does not yet give this act to a piece of work. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. Pull request 739 of `sgttomas/SWBPIPE` records it as open. What waits on it here: REQ-001's undo and redo called as the assistant through its tools, and the thin path's step 5 (CLM-002), which undoes a change made by the scripted client. AC-001 is examined through MOD-09's own calls (IF-09) until it is settled.
- **TBD-002** — No piece of work is given the act of storing the change history in the project file, which IF-09's kind ("stored inside the project file") requires. The project file is DEL-06-01's (phase 4), and neither its row nor its check names the change history. The accepted decomposition does not yet give this act to a piece of work. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. Pull request 739 of `sgttomas/SWBPIPE` records it as open. What waits on it here: IF-09's stored kind (CLM-001), and how far back the change history reaches across saving and reopening (below).

Not settled by the sources, and stated here as such:

- How far back the change history reaches: from the opening of the model, or
  also across saving and reopening (TBD-002 bears on it).
- Whether undoing one earlier change, or one request's changes, takes back
  only those changes while later changes stay, or can be made only after the
  later changes are undone first.
- Whether an undo or redo is itself recorded with its author and request.
- Where the origin recorded for each value and the mark on a value the
  assistant entered are held: as fields of the model's records, and so saved
  with the model, or only with the change history. IF-08 says each change
  records the origin of its values; the fields section 15 lists for the
  model's records (MOD-02) name neither.
- How an undone request group is redone: all of it together, or change by
  change.
- Whether undoing back to a state that was solved brings that state's
  results back as current.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Every change can be undone and redone, whoever made it: every operation kind declared on the one list of operations (IF-08), whether the person or the assistant made the change. Undo and redo can be called for the person and for the assistant, since the assistant can do whatever the person can. Source: PRD/REQ-007; PRD/REQ-070; `docs/PRD.md` §3 activity A step 5; SOW-022; IF-09 (section 14); decomposition section 4 (each activity holds whether the person or the assistant does the work); section 16, DEL-05-03's row.
- **REQ-002** — Undoing a change returns the model to its state before the change, and redoing it returns the model to its state after the change, in every record: identities, labels, units, source notes and kept attributes (whatever a PCF file says of a line, a component or a support beyond what is brought in as the layout and the four values, kept as the file wrote it, unchangeable and not interpreted). The origin recorded for each value and the mark on a value the assistant entered are restored exactly as well, wherever they are held (undecided, ontology). A redone change keeps the author and request recorded on it. Source: PRD/REQ-007; PRD/REQ-008 (an identity stays the same through edits); PRD/REQ-071 (every change the assistant makes is recorded as the assistant's; a value the assistant entered stays marked until the person changes or confirms it); PRD/REQ-066 and SOW-234 (a kept attribute is kept as the file wrote it and cannot be changed); decomposition section 3 ("kept attribute"); IF-02 and IF-08, what must hold (section 14).
- **REQ-003** — A change of many things at once, applied whole, is one step: one undo takes all of it back and one redo restores all of it. After the undo, what was joined before the change is joined as it was; after the redo, as it was after the change. Source: PRD/REQ-092; SOW-032; IF-08 (applied whole or not at all); `Deliverables.csv`, DEL-05-03 ("a change of many things is one step").
- **REQ-004** — Each change the assistant makes can be undone on its own, and the whole of what it did in answer to one request can be undone together, as one act. Each of those changes can be redone, as every change can (REQ-001); how an undone request group is redone is undecided (ontology). The request group is read from the request IF-08 records on each change. Source: PRD/REQ-071; PRD/REQ-007; `docs/PRD.md` §3 activity E; SOW-146; IF-09; section 16, DEL-05-03's row.
- **REQ-005** — The change history is held on the native side, in MOD-09, and the window holds none of it. It holds changes that have been applied; nothing of the earlier version's queue state is carried, and no change waits in it for approval. Source: P-25c ("held natively"); decomposition section 17 (one native authority holds the open model, its history and its results); PRD/CON-10 (not carried: the queue in which a person approved each of the assistant's changes).
- **REQ-006** — The change history survives a crash: when crash recovery restores unsaved work, the change history comes back with it, the assistant's changes and their request groups included, and undo and redo work on it as before. Source: P-25c ("surviving recovery"); PRD/REQ-081; PRD/REQ-076 (unsaved work held for crash recovery includes the assistant's); `Deliverables.csv`, DEL-06-02.
- **REQ-007** — DEL-05-03 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-003 belong to `DEL-05-02`, `DEL-05-04`, `DEL-05-01`, `DEL-10-01`, `DEL-10-08`, `DEL-11-01`, `DEL-11-04`, `DEL-06-02`, `DEL-06-01`, `DEL-06-03`, `DEL-10-09` and `DEL-01-06`; each is cited to its owner in CLM-003. Source: decomposition section 15, Allocation; `Deliverables.csv`.

- **AC-001** — For every operation kind declared on the one list (IF-08) when the check runs, a change of that kind made as the person and one made as the assistant are each undone and then redone, by calls made as the person and as the assistant. The check takes the kinds from the list itself: a kind on the list that cannot be undone or redone fails it, and so does a kind on the list for which the check has no change to apply, named by the failure, so that a kind added later through IF-08 fails the check until a change of that kind is given to it. Verified by VER-001.
- **AC-002** — After each undo in AC-001 the model's records equal the records before the change, and after each redo they equal the records after it, compared in full: identities, labels, units, source notes and kept attributes included, on a model whose records carry a kept attribute. The origin of each value and the assistant's marks, wherever they are held, equal those before the change after the undo and those after it after the redo, and a redone change carries the same author and request it carried before its undo. Verified by VER-001 and VER-005.
- **AC-003** — A change of many things applied whole, on a test model with joined nodes, is taken back by one undo and restored by one redo; after each, the model's records and which nodes are joined equal those before and after the change. Verified by VER-002.
- **AC-004** — On a test model where the person has made a change, then the assistant has made several changes for one request, then several changes for a second, later request: one of the assistant's changes of the later request is undone on its own; the later request's changes are then undone together by one act, and the earlier request's changes and the person's change remain as they were. Verified by VER-003.
- **AC-005** — The change history is held in MOD-09 on the native side: the history tests drive undo, redo and request undo against MOD-09 with no window running, and MOD-09 holds no change awaiting approval. Verified by VER-004.
- **AC-006** — After a simulated crash with unsaved changes by the person and by the assistant, the recovered change history holds the same steps and request groups, and undo and redo on it give the same models they gave before the crash. Verified by VER-006.
- **AC-007** — The work contains none of the acts CLM-003 gives to other pieces of work. Verified by VER-007.

## Production and Verification Method — Praxeology

Choices that define the product:

- The change history is built on IF-08: it reads the author and request
  DEL-05-02 records on each change, and treats what IF-08 applies whole as one
  step. One way of undoing serves every operation kind, whoever made the
  change and however many things it changes (section 14, IF-08 and IF-09).
- P-25c is written again in MOD-09, at `product/crates/operations/`; the
  earlier version's code at P-25c's location is read, not moved (section 11).
- MOD-09 is a part of high consequence (section 13), and IF-09 is stored
  inside the project file (section 14). Under `AGENTS.md`, Verification, the
  author adds VER-001 as the targeted regression check, and the reviewer runs
  VER-005, the decisive comparison, at the reviewed head.

- **VER-001** — Executable check (observes the model's records before each change, after it, after its undo and after its redo, for every operation kind enumerated from the one list, IF-08, each made and undone as the person and as the assistant, with the origin of each value, the assistant's marks, and the author and request of each redone change): the history tests compare the state after undo with that before the change and after redo with that after it, in full, and fail, naming the kind, on any operation kind on the list they cannot undo or redo or have no change to apply for.
- **VER-002** — Executable check (observes the model's records and which nodes are joined before a change of many things applied whole, after it, after one undo and after one redo): a history test applies such a change through IF-08 to a test model with joined nodes and compares.
- **VER-003** — Executable check (observes which changes each undo takes back, read against the author and request IF-08 records): a history test with a person's change followed by several assistant changes for one request and then several for a second request undoes one change of the second request, then the second request's changes by one act, and compares the model after each act with the state it should return to, the first request's changes and the person's change included.
- **VER-004** — Executable check (observes that undo, redo and request undo run against MOD-09 with no window process) and Judgment by the independent reviewer (reads MOD-09's change history for any state held in the window or any change held awaiting approval): the history tests run natively, and the reviewer reads the code.
- **VER-005** — Executable check, run by the independent reviewer at the reviewed head (observes, for every operation kind on the one list, the model's records, the origin of each value and the assistant's marks before a change against those after its undo, and after the change against those after its redo, with the author and request of each redone change): the reviewer runs the decisive comparison and reports any difference.
- **VER-006** — Executable check (observes the change history and the models undo and redo give, before a simulated crash and after recovery, with changes by the person and by the assistant unsaved): where this check is carried, and by which piece of work, is TBD-003.

- **TBD-003** — No piece of work is given the act of checking that the change history survives a crash (REQ-006, "surviving recovery" from P-25c). The check that shows it, a simulated crash that recovers unsaved work and its history, the assistant's included, is DEL-06-02's (crash recovery and backups, phase 4, section 16), while this piece is in phase 2. The accepted decomposition does not yet give this act to a piece of work. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. Pull request 739 of `sgttomas/SWBPIPE` records it as open. What waits on it here: VER-006, and so the examination of AC-006. REQ-006 and AC-006 stand as written meanwhile.
- **VER-007** — Judgment by the independent reviewer (reads the pull request's diff against CLM-003 and names any act that belongs to another piece of work).

## Governing Values and Decisions — Axiology

- **AX-001** — Better is less code for undo: one way of taking a step back and forward, driven by the one list of operations and the records IF-08 keeps, rather than undo written for each operation kind or each author. That may never be gained by an undo that does not return the model exactly to the state it names, identities and the assistant's marks included, or by losing who made a change and for which request.
- **AX-002** — Better is a history the engineer can predict: a step is what was applied as one, and a request's changes go back together. That may never be gained by leaving a change, of any kind or by any author, out of the history.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001, OBJ-005 | REQ-001, CLM-001, TBD-001 | AC-001 | VER-001 | The population is the one list of operations (IF-08), through which every change passes (IF-08, IF-29); it is not a list the test writes out. An implementation missing undo or redo for any listed kind, or refusing one author, fails. A kind on the list with no change for the check to apply fails it by name, so a kind added later through IF-08 cannot pass unexamined. The check shows the history works through MOD-09's calls (IF-09), called as each author. That the window's commands and the assistant's tools reach those calls cannot be examined until TBD-001 is settled, since no piece of work yet adds undo and redo to the capability list; DEL-10-08's, DEL-11-01's and the thin path's checks then observe it. |
| OUT-001 | OBJ-001, OBJ-005 | REQ-002 | AC-002 | VER-001, VER-005 | The expected state is the model's own records before and after the change, which the criterion fixes; an undo that leaves a new identity, a lost source note, a lost assistant's mark or origin, or a lost or altered kept attribute differs from them and fails, and so does a redo that records a different author or request. Where the origin and the assistant's mark are held is undecided (ontology); the check compares them wherever the implementation holds them. The kept attribute is put in the test model's records directly; no importer is needed. VER-005 repeats the comparison independently at the reviewed head. |
| OUT-001 | OBJ-001 | REQ-003, CLM-002 | AC-003 | VER-002 | Before DEL-05-04 lands, the change of many things is a batch applied whole through IF-08; an implementation that undoes a batch in parts, or rejoins nodes differently, fails. Each block edit of DEL-05-04 is shown by DEL-05-04's own check. |
| OUT-001 | OBJ-005 | REQ-004 | AC-004 | VER-003 | The request group is read from the request IF-08 records; two successive requests let the check tell them apart: an implementation that cannot take a request back in one act, or that takes back every consecutive change of the assistant's whatever its request, or also the person's change, fails. Redoing an undone request group is not examined as one act, since how it is redone is undecided (ontology); each change's redo is examined under AC-001. The case where later changes follow the request's is not settled (ontology) and is not examined here. |
| OUT-001 | OBJ-001, OBJ-005 | REQ-005, CLM-001 | AC-005 | VER-004 | A history held in the window cannot be driven with no window running and fails the executable part. Whether anything awaits approval is the reviewer's reading of the code. |
| OUT-001 | OBJ-001, OBJ-005 | REQ-006, CLM-002, TBD-003 | AC-006 | VER-006 | This piece's own history tests cannot show recovery: crash recovery is DEL-06-02's and lands in phase 4. The criterion cannot be examined until TBD-003 settles where VER-006 is carried, and it is not passed meanwhile. |
| OUT-002 | OBJ-001, OBJ-005 | REQ-007, CLM-003, CLM-004 | AC-007 | VER-007 | The owners come from section 15 and `Deliverables.csv`. The reviewer's reading establishes the boundary; no test does. |
