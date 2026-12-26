---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-05-03
package_id: PKG-05
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-022, SOW-032, SOW-146, SOW-234]
package_objective_refs: [OBJ-001, OBJ-004, OBJ-005]
---

# Undo and redo for every change

## Purpose and Objective Traceability

Every change to a model or open rule pack can be undone and redone,
whoever made it. A change of many things at once is one step. Everything
the assistant did for one request can be undone together across both
documents while preserving unrelated edits. A single change can also be
undone on its own. This lets the engineer "change a support, solve again, and keep
the change or undo it" (`docs/PRD.md` §3, activity A step 5), and lets them
undo one change of the assistant's or everything it did for one request
(`docs/PRD.md` §3, activity E). Undo and redo are offered in the one
capability list, to the assistant as to the person (`Deliverables.csv`,
DEL-05-03).

The piece of work is DEL-05-03 in PKG-05, "The model and how it is changed",
of the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 14 to 16). It is in phase 2, the thin path, and
of size M.

| Scope item | What this piece contributes | Objectives | PRD |
|---|---|---|---|
| SOW-022 | Every change can be undone and redone, whoever made it. DEL-10-08 shares the item: the window's tables, tree, inspector and forms commit each change directly. | OBJ-001 (activity A, by the person and by the assistant); OBJ-005 (activity E) | PRD/REQ-007 |
| SOW-032 | A change of many things at once is undone as one change, and what is joined stays joined. DEL-05-04 shares the item: it makes the changes of many things. | OBJ-001 | PRD/REQ-092 |
| SOW-234 | Restore deleted records with exact kept attributes and source associations. | OBJ-004 | PRD/REQ-066 |
| SOW-146 | Every change the assistant makes can be undone, singly or as the whole of what it did in answer to one request. DEL-08-01 adds pack edits. DEL-11-04 gives the person this in the conversation panel. | OBJ-005 (activity E: undo one change or everything done for one request) | PRD/REQ-071 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with three of this piece's
own:

- A **change** is one application of an operation from the one list of
  operations that change a model or open pack (IF-08, the one list of operations, defined
  by DEL-05-02), applied whole or not at all, with the author, the request and
  the origin of its values recorded on it (IF-08). The author is the person or
  the assistant.
- A **step** is what one undo takes back and one redo restores. A change of
  many things at once, applied whole, is one step (PRD/REQ-092; IF-08).
- A **request group** is the set of changes recorded for one request of the
  assistant's, across affected documents even when unrelated edits intervene
  (PRD/REQ-071, IF-08 records the request).
- The **change history** (IF-09) is this piece's: the record of steps that
  undo and redo move through. It is not the **history of the model's saved
  states** and the solves recorded against them (PRD/REQ-035), which belongs
  to the project file (DEL-06-01). The decomposition keeps the two apart, and
  so does this scope.

Outputs:

- **OUT-001** — Native IF-09 change history in MOD-09 at `product/crates/operations/`. Undo, redo and request groups across documents retain attribution and restore deleted records with kept attributes. Serves SOW-022, SOW-032, SOW-146 and SOW-234.
- **OUT-002** — The history tests that show every operation kind undone and redone, a change of many things undone as one step, and one request's changes undone together, and that serve as this piece's targeted regression check. Serves SOW-022, SOW-032 and SOW-146. Includes the interleaved request and restoration of kept attributes (SOW-234).
- **OUT-003** — Undo and redo added to the one capability list (IF-29, defined by DEL-10-01: "each capability declared once with which layers may serve it (window command, assistant tool)"), declared for the window and for the assistant, landing in MOD-19, the application core, through IF-29. Serves SOW-022 and SOW-146.

Claims:

- **CLM-001** — Where the work lands (section 15): "MOD-09 changes, defines IF-09; MOD-19 adds (through IF-29)". DEL-05-03 changes MOD-09, operations and history, and defines IF-09, the change history; it adds undo and redo to the one capability list (IF-29) in MOD-19, the application core, which is an addition through an extension point, not contention. IF-09 as the register gives it: kind, "in-process; kept through crash recovery (DEL-06-02)"; what it gives, the change history: undo, redo, groups for one request; what must hold, every change can be undone, whoever made it, and one request's changes undo together across model and open pack with author, origin and pending marks; how it may change, free (section 14). Nothing stores the change history in the project file: the project file holds the history of saved states (PRD/REQ-035, PRD/REQ-080), which is different (DL-49 (5)). MOD-09 is high consequence (section 13). MOD-09's order is DEL-05-02 > DEL-05-03 > DEL-10-09 > DEL-05-04 > DEL-06-03: DEL-05-02, which moves the operations, declares them once and records author, request and origin (IF-08), lands before this piece; DEL-10-09, which removes MOD-09's browser build, DEL-05-04, which lets an operation expand into existing ones and gives such a step its own name and values in the history (DL-76), and DEL-06-03, which moves library apply out of MOD-09, land after it. Phase 2's path through undo is "DEL-03-01 > DEL-05-01 > DEL-05-02 > DEL-10-01 > DEL-05-03 > DEL-10-09": DEL-10-01, the native side holds the open model, which defines the capability list this piece adds to, lands before this piece (§16 and DL-49 (C)). This piece removes no departure from the order (section 13). The part comes from P-25c of `EarlierVersionAccount.csv`, "Undo, redo and the queue state", at `apps/desktop/src/features/workspace/operationsSessionState.ts`, `apps/desktop/src/features/workspace/sessionModel.ts` and the undo and queue parts of `apps/desktop/src/features/workspace/workspaceSession.ts` at `a47e75ffc9`. Its disposition is written again: that code is read for what it learned, and new code in MOD-09 replaces it. What changes: "Undo per change, grouped by request, held natively (DEL-05-03), and kept through crash recovery (DEL-06-02, P-28a)" (P-25c, done by DEL-05-03 and DEL-06-02, serving PRD/REQ-007, PRD/REQ-071 and PRD/REQ-081; DL-49 (6)).
- **CLM-002** — What relies on this piece. The thin end-to-end path (section 16) runs through it: in step 5 a scripted client builds and solves the cantilever through SWBPIPE's tools and one of its changes is undone. DEL-05-04's check undoes each block edit as one change; DEL-06-02 keeps the change history through crash recovery (IF-09's kind) and its check recovers unsaved work and its change history, the assistant's included; each window caller demonstrates direct application and undo at its move (§11); DEL-11-01's check undoes a change applied through a tool; DEL-11-04's check undoes a request from the conversation panel (section 16). DEL-08-01 adds pack edits through IF-08 and IF-29. Repeat the mixed request on real documents there, with recovery at DEL-06-02 and Stop at DEL-11-04 as each path becomes available.
- **CLM-003** — What neighbouring pieces own, which a builder might take for this piece's: the operations themselves, their declaration in one list, applying a change whole, and recording its author, request and origin are `DEL-05-02`'s; the changes of many things at once (generating a run or repeating a pattern, copying, mirroring, rotating, splitting, renumbering, finding and changing a value over a range) are `DEL-05-04`'s; the model's records and the identities that stay the same through edits are `DEL-05-01`'s; the one capability list (IF-29) itself, through which the window's commands and the assistant's tools are served (this piece adds undo and redo to it, OUT-003), the revision a call expects, and never presenting a result as current after a change to the model (PRD/REQ-032), an undo included, are `DEL-10-01`'s; the window adapters are each caller's at its move, the remaining adapters `DEL-10-08`'s, and actual pack operations `DEL-08-01`'s; serving the list's capabilities as tools to a harness or scripted client is `DEL-11-01`'s; the scripted client is `DEL-01-04`'s; showing the assistant's changes and offering undo of a change or a request in the conversation panel is `DEL-11-04`'s; recovering unsaved work and its change history after a crash, keeping the change history through crash recovery and checking that it survives one are `DEL-06-02`'s; the project file and the history of saved states are `DEL-06-01`'s; moving library apply out of MOD-09 is `DEL-06-03`'s; removing MOD-09's browser build is `DEL-10-09`'s; removing the earlier version's code at P-25c's location once nothing new depends on it is `DEL-01-06`'s (`docs/PRD.md` §6, the condition on one repository; section 11).
- **CLM-004** — This piece carries no comparison under PRD/CON-01 (the kept solver's results against its recorded results): section 15 does not name MOD-09 among the parts that comparison travels with, and section 16 gives this piece none. It uses no reference package.

Each applied change must remain undoable. The sources do not prescribe how
to redo an undone request group, whether undo or redo adds its own history
step, or whether a matching earlier solve is made available again. IF-22
requires separate revisions and forbids showing an old result as current.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Every change to the model or open rule pack can be undone and redone, whoever made it: every operation kind declared on the one list of operations (IF-08), whether the person or the assistant made the change. Undo and redo can be called for the person and for the assistant, since the assistant can do whatever the person can. Source: PRD/REQ-007; PRD/REQ-070; `docs/PRD.md` §3 activity A step 5; SOW-022; IF-09 (section 14); decomposition section 4 (each activity holds whether the person or the assistant does the work); section 16, DEL-05-03's row.
- **REQ-002** — Undo and redo restore affected data to its exact before and after state, preserving independent edits. Compare all identities, references, labels, units, source notes, origins, authors, requests, pending marks and confirmations. Restore a deleted line, component or support with its exact kept attributes and source association. Source: PRD/REQ-007; PRD/REQ-008 (an identity stays the same through edits); PRD/REQ-071 (every change the assistant makes is recorded as the assistant's; a value the assistant entered stays marked until the person changes or confirms it); PRD/REQ-066 and SOW-234 (a kept attribute is kept as the file wrote it and cannot be changed); decomposition section 3 ("kept attribute"); IF-02 and IF-08, what must hold (section 14); section 15, MOD-02's treatment, and DL-49 (B) (origin and mark held with the value and saved with the model).
- **REQ-003** — A change of many things at once, applied whole, is one step: one undo takes all of it back and one redo restores all of it. After the undo, what was joined before the change is joined as it was; after the redo, as it was after the change. Source: PRD/REQ-092; SOW-032; IF-08 (applied whole or not at all); `Deliverables.csv`, DEL-05-03 ("a change of many things is one step").
- **REQ-004** — Each assistant change is independently undoable and redoable. Undo the whole of one request across open documents in one act using IF-08's request identity. Keep intervening and later independent edits. Report an incompatible dependency and leave both documents and history untouched until the conflict is resolved. Do not require removing unrelated edits. The form of group redo is unspecified. Source: PRD/REQ-071, PRD/REQ-007, `docs/PRD.md` §3 activity E, SOW-146, IF-09 and §16.
- **REQ-005** — The change history is held on the native side, in MOD-09, and the window holds none of it. It holds changes that have been applied; nothing of the earlier version's queue state is carried, and no change waits in it for approval. Source: P-25c ("held natively"); decomposition section 17 (one native authority holds the open model, its history and its results); PRD/CON-10 (not carried: the queue in which a person approved each of the assistant's changes).
- **REQ-006** — What this piece gives crash recovery is the change history held natively (REQ-005), which crash recovery keeps and restores: keeping it through a crash, so that after recovery it holds the same changes and request groups and undo and redo work on it as before, and checking that it does, are DEL-06-02's. Source: IF-09's kind, "in-process; kept through crash recovery (DEL-06-02)" (section 14); P-25c, done by DEL-05-03 and DEL-06-02; DL-49 (5) and (6); PRD/REQ-081; PRD/REQ-076 (unsaved work held for crash recovery includes the assistant's).
- **REQ-007** — DEL-05-03 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-003 belong to `DEL-05-02`, `DEL-05-04`, `DEL-05-01`, `DEL-10-01`, `DEL-10-08`, `DEL-08-01`, `DEL-11-01`, `DEL-11-04`, `DEL-06-02`, `DEL-06-01`, `DEL-06-03`, `DEL-10-09`, `DEL-01-04` and `DEL-01-06`; each is cited to its owner in CLM-003. Source: decomposition section 15, Allocation; `Deliverables.csv`.
- **REQ-008** — Undo and redo are offered in the one capability list, to the assistant as to the person: each is declared once on the list for the window and for the assistant, so that the window's commands and the assistant's tools are served from that one declaration, and the scripted client uses them. An undo of one request's changes together is offered on the list with undo and redo. The panel needs request undo and IF-29 allows calls only to listed capabilities. Source: `Deliverables.csv`, DEL-05-03; section 15, Allocation ("MOD-19 adds (through IF-29)"); section 16, DEL-05-03's row ("undo and redo offered in the one capability list and used by the scripted client"); IF-29, what must hold ("a capability not on the list cannot be called"); DL-49 (4); PRD/REQ-070; PRD/REQ-071.

- **AC-001** — For every operation kind declared on the one list (IF-08) when the check runs, a change of that kind made as the person and one made as the assistant are each undone and then redone, by calls made as the person and as the assistant. The check takes the kinds from the list itself: a kind on the list that cannot be undone or redone fails it, and so does a kind on the list for which the check has no change to apply, named by the failure, so that a kind added later through IF-08 fails the check until a change of that kind is given to it. Verified by VER-001.
- **AC-002** — After each undo in AC-001 the affected document's records equal the records before the change, and after each redo they equal the records after it, compared in full: identities, labels, units, source notes, confirmations, kept attributes and sources included. Restore complete deleted records and each attributed value. The origin of each value and the assistant's marks, held in the records (IF-02) and compared with them, equal those before the change after the undo and those after it after the redo, and a redone change carries the same author and request it carried before its undo. Verified by VER-001 and VER-005.
- **AC-003** — A change of many things applied whole, on a test model with joined nodes, is taken back by one undo and restored by one redo; after each, the model's records and which nodes are joined equal those before and after the change. Verified by VER-002.
- **AC-004** — On a test model where the person has made a change, then the assistant has made several changes for one request, then several changes for a second, later request: one of the assistant's changes of the later request is undone on its own; the later request's changes are then undone together by one act, and the earlier request's changes and the person's change remain as they were. Verified by VER-003.
- **AC-005** — The change history is held in MOD-09 on the native side: the history tests drive undo, redo and request undo against MOD-09 with no window running, and MOD-09 holds no change awaiting approval. Verified by VER-004.
- **AC-007** — The work contains none of the acts CLM-003 gives to other pieces of work. Verified by VER-007.
- **AC-008** — Undo and redo, an undo of one request's changes together among them, are each declared once on the one capability list, for the window and for the assistant; the scripted client, calling them from the list as the assistant, undoes a change it made, redoes it, and undoes one request's changes together, and the model after each call is the one IF-09 gives for that act. Verified by VER-008.
- **AC-009** — One act undoes the request across two independently revised documents, retaining unrelated earlier, intervening and later edits, authors, requests, origins, confirmations and pending marks. An incompatible dependent edit or stale affected revision leaves both documents, revisions and history untouched with the reason given. Verified by VER-009.

## Production and Verification Method — Praxeology

Choices that define the product:

- The change history is built on IF-08: it reads the author and request
  DEL-05-02 records on each change, and treats what IF-08 applies whole as one
  step. One way of undoing serves every operation kind, whoever made the
  change and however many things it changes (section 14, IF-08 and IF-09).
- P-25c is written again in MOD-09, at `product/crates/operations/`; the
  earlier version's code at P-25c's location is read, not moved (section 11).
- An edit that turns a pipe also corrects the explicit weights on it
  (DEL-05-02 REQ-017). Undo works those corrections out again, so a
  correction alone never makes one step depend on another.
- Two steps depend on each other when one enters, changes, replaces or
  deletes an explicit weight that relies on a pipe's axes, and the other sets
  the local Y or ends of that pipe or the position of a node it then ends on.
  This holds whatever the model holds now. A bare force in model axes relies
  on none, and a note or a confirmation on a weight is no edit of it.
  An entry that changes a straight component's centre of gravity to a nonzero
  offset also depends on an earlier turn if reversing or restoring it would
  change how that offset sits on the component, or leave its direction
  uncertain. Name the component and the steps in conflict. An offset carried
  by the turn itself is not an entry.
  Refuse to undo a step while a later step that depends on it is applied.
  Refuse to redo a step in that case too, or while an earlier step it depends
  on is not as it was when the step was made. A request undone or redone
  whole follows the same rule against the steps outside it. Name the weight,
  the pipe and the steps to undo or redo first, in an order that works. Where
  finding that order would take much longer than the undo itself or the
  search cannot establish an order in which the steps apply, name one
  pair and a way that is sure to work. For an undo, say to undo from the
  newest step back. For a redo, name the step to undo back to, if any,
  and the steps to redo in order, the refused one last, so that each
  earlier step is again as it was when that step was made. For a request
  undone whole, restore the steps applied just before it was undone.
  Undo in order from the newest step is never refused, so the opening
  can always be reached.
- An undo or a redo starts from the present state if no step at or after the
  first one that changes is applied. Otherwise it starts from the nearest kept
  state before that step, or from the opening if none is kept. It runs the
  applied steps from there. The history keeps the state of both documents
  after an applied step while the estimated size of the records in the kept
  states stays within 256 MiB and they hold no more than 32 copies of the
  second document besides the opening one. The oldest go first. Count a record
  or a copy that several states share once. What is kept changes the time and
  nothing else: the result and every refusal are those of a replay from the
  opening.
- MOD-09 is a part of high consequence (section 13). Under `AGENTS.md`, Verification, the
  author adds VER-001 as the targeted regression check, and the reviewer runs
  VER-005 and VER-009, the decisive comparisons, at the reviewed head.

- **VER-001** — Executable check (observes each affected document's records before each change, after it, after its undo and after its redo, for every operation kind enumerated from the one list, IF-08, each made and undone as the person and as the assistant, with the origin of each value, the assistant's marks, and the author and request of each redone change): the history tests compare the state after undo with that before the change and after redo with that after it, in full, and fail, naming the kind, on any operation kind on the list they cannot undo or redo or have no change to apply for. Discover each IF-08 addition's own example. Exercise deletion of a line, component and support with kept attributes, equal values with distinct notes, renaming, assistant-applied library and proposed values and personal confirmation. Check exact source associations, references and marks after each act.
- **VER-002** — Executable check (observes the model's records and which nodes are joined before a change of many things applied whole, after it, after one undo and after one redo): a history test applies such a change through IF-08 to a test model with joined nodes and compares.
- **VER-003** — Executable check (observes which changes each undo takes back, read against the author and request IF-08 records): a history test with a person's change followed by several assistant changes for one request and then several for a second request undoes one change of the second request, then the second request's changes by one act, and compares the model after each act with the state it should return to, the first request's changes and the person's change included.
- **VER-004** — Executable check (observes that undo, redo and request undo run against MOD-09 with no window process) and Judgment by the independent reviewer (reads MOD-09's change history for any state held in the window or any change held awaiting approval): the history tests run natively, and the reviewer reads the code.
- **VER-005** — Executable check, run by the independent reviewer at the reviewed head (observes, for every operation kind on the one list, the affected document's records, the origin of each value and the assistant's marks before a change against those after its undo, and after the change against those after its redo, with the author and request of each redone change): the reviewer runs the decisive comparison and reports any difference. Include deleted records and confirmed and pending values of VER-001.
- **VER-007** — Judgment by the independent reviewer (reads the pull request's diff against CLM-003 and names any act that belongs to another piece of work).
- **VER-008** — Executable check (observes the capability list's declarations of undo and redo, and the model after each call the scripted client makes from the list as the assistant, against the model before the change, after it, and before the request's first change): the scripted client makes changes for two requests, undoes its last change, redoes it, then undoes the later request's changes together. Exercise native dispatch through both layers at landing. Repeat with the scripted client at DEL-11-01 using its tool path under UB-03. Do not count that part before the repeat.
- **VER-009** — Executable check of IF-09 through IF-22 with a second document standing in for the pack. The assistant changes a load, the person edits an unrelated value, and the assistant changes a rule for the same request. Include a later independent edit. Simulate Stop after acknowledgement, reconstruct the acknowledged native history in memory and compare single undo, redo and whole-request undo with independently constructed states including untouched edits, authors, marks, confirmations, origins and request identities. Check that each document's revision advances only on change and no stale revision is reused. Repeat with a stale affected revision and with an intervening edit dependent on the load. Check atomic refusal, resolve the dependency and retry. Do the same for an explicit weight and a turn of its pipe, in either order, singly and for a whole request. Compare random histories with models built without the undone steps. Check that every weight keeps the direction it was entered in and that undo in order always reaches the opening. Follow every direction that a refusal gives, including where the search for an order stops, and require the refused act to succeed. Turn a valve with zero offset, enter an offset, and try to undo the turn alone and by request. Repeat with the turn undone: redo the offset alone, and, when an offset was entered while the turn was undone, try to restore the turn. Check the generated force and moment, unchanged history on refusal, and independent edits. A shift of both ends is no turn. Repeat on the actual draft at DEL-08-01, including a limit changed from 100 to 80 for a result of 90. With DEL-06-02 and DEL-11-04, Stop, kill after acknowledgement, recover the history and both documents, then undo the request. Repeat recovery with only the pack still dirty. Undo grants no file access and does not save the pack. The stand-in establishes neither real recovery nor Stop.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is less code for undo: one way of taking a step back and forward, driven by the one list of operations and the records IF-08 keeps, rather than undo written for each operation kind or each author. That may never be gained by an undo that does not return the model exactly to the state it names, identities and the assistant's marks included, or by losing who made a change and for which request.
- **AX-002** — Better is a history the engineer can predict: a step is what was applied as one, and a request's changes go back together. That may never be gained by leaving a change, of any kind or by any author, out of the history.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001, OBJ-005 | REQ-001, CLM-001 | AC-001 | VER-001 | The population is the one list of operations (IF-08), including each added pack edit; it is not a list the test writes out. An implementation missing undo or redo for any listed kind, or refusing one author, fails. A kind on the list with no change for the check to apply fails it by name, so a kind added later through IF-08 cannot pass unexamined. The check shows the history works through MOD-09's calls (IF-09), called as each author; AC-008 examines undo and redo reached through the one capability list. |
| OUT-001 | OBJ-001, OBJ-004, OBJ-005 | REQ-002 | AC-002 | VER-001, VER-005 | For isolated edits the expected state is the document's own records before and after the change, which the criterion fixes; an undo that leaves a new identity, a lost source note, a lost assistant's mark or origin, or a lost or altered kept attribute differs from them and fails, and so does a redo that records a different author or request. The origin and the assistant's mark are held with the value in the records (IF-02), so the comparison includes them rather than exempting them: an undo is to give back the origin and mark the value had before the change. The kept attribute is put in the test model's records directly; no importer is needed. VER-005 repeats the comparison independently at the reviewed head. |
| OUT-001 | OBJ-001 | REQ-003, CLM-002 | AC-003 | VER-002 | Before DEL-05-04 lands, the change of many things is a batch applied whole through IF-08; an implementation that undoes a batch in parts, or rejoins nodes differently, fails. Each block edit of DEL-05-04 is shown by DEL-05-04's own check. |
| OUT-001 | OBJ-005 | REQ-004 | AC-004 | VER-003 | The request group is read from the request IF-08 records; two successive requests let the check tell them apart: an implementation that cannot take a request back in one act, or that takes back every consecutive change of the assistant's whatever its request, or also the person's change, fails. Redoing an undone request group is not examined as one act, since how it is redone is undecided (ontology); each change's redo is examined under AC-001. AC-009 checks the interleaved case. |
| OUT-001 | OBJ-001, OBJ-005 | REQ-005, REQ-006, CLM-001 | AC-005 | VER-004 | A history held in the window cannot be driven with no window running and fails the executable part. Whether anything awaits approval is the reviewer's reading of the code. That the history held natively is kept through a crash is not examined here: DEL-06-02 keeps it and its check shows it (CLM-002). |
| OUT-002 | OBJ-001, OBJ-005 | REQ-007, CLM-003, CLM-004 | AC-007 | VER-007 | The owners come from section 15 and `Deliverables.csv`. The reviewer's reading establishes the boundary; no test does. |
| OUT-003 | OBJ-001, OBJ-005 | REQ-008, CLM-001 | AC-008 | VER-008 | Undo or redo not on the list cannot be called by the scripted client (IF-29), and fails; so does one declared for the window only, which the assistant cannot call, or for the assistant only, read from the declaration; an undo from the list that takes back more or less than the act asks gives the wrong model, and fails. How the scripted client reaches the list is its own and the tool path's. |
| OUT-002 | OBJ-001, OBJ-005 | REQ-001, REQ-002, REQ-004, REQ-006, CLM-002 | AC-009 | VER-009 | Undo by position, rollback of unrelated work, loss of attribution or partial refusal fails. Real pack, Stop and crash checks run with their providers and retain the same expected states. |
