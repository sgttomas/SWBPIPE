---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-11-04
package_id: PKG-11
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-145, SOW-146, SOW-147, SOW-148, SOW-149, SOW-150, SOW-153]
package_objective_refs: [OBJ-005, OBJ-011, OBJ-012]
---

# The conversation panel

## Purpose and Objective Traceability

The person configures the provider and key on first use, sends requests,
sees each change as it is made and can undo one change or a whole request.
The panel marks values until the person changes or confirms them. Stop
reaches the named session and request even across model revisions. The
native tools refuse subsequent calls for that request. The panel explains
each session ending, including the scripted client's (`Deliverables.csv`).

This is the person's side of activity E, "Work with the assistant"
(`docs/PRD.md` §3): "The engineer sees every change as it is made, can stop it
at any moment, and can undo one change or everything it did for one request."
The assistant acts directly, without waiting for approval of each change
(PRD/REQ-070); this piece is where the person keeps it under their eye. The
piece is DEL-11-04 in PKG-11, "The assistant", phase 4, capability
(`Deliverables.csv`; decomposition §10).

It serves three objectives of decomposition §4. OBJ-005: activity E works from
start to finish, on each of the three harnesses, and the person sees each
change as it is made, can stop it, and can undo one change or everything done
for one request. OBJ-011: the engineer stays responsible and informed, and "A
value the assistant entered stays marked." OBJ-012 keeps provider setup
and key custody under the person's control.

| Scope item | What this piece contributes | Objectives | PRD |
|---|---|---|---|
| SOW-145 | Each change the assistant makes is shown to the person as it is made, as the assistant's. DEL-05-02 records it. DEL-08-01 applies this to pack edits. | OBJ-005 | PRD/REQ-071; §3 E |
| SOW-146 | From the panel the person undoes one change of the assistant's, or the whole of what it did for one request. The change history that does it, and undo and redo offered in the one capability list, are DEL-05-03's (the item is shared). | OBJ-005 | PRD/REQ-071 |
| SOW-147 | A value the assistant entered is shown as entered by the assistant until the person changes or confirms it. Holding the mark with the value in the model's records is DEL-05-01's; DEL-05-02 implements confirmation, DEL-10-08 shows marks in editable views and DEL-08-01 covers pack values. | OBJ-005, OBJ-011 | PRD/REQ-071 |
| SOW-148 | The person can stop the assistant at any moment, and what it had completed up to then stands and is shown. | OBJ-005 | PRD/REQ-072 |
| SOW-149 | From empty settings the person chooses and configures a supported provider using DEL-11-02's commands. | OBJ-005 | PRD/REQ-073, PRD/REQ-078 |
| SOW-150 | Only the person enters the provider key, sent to DEL-11-02's keychain service and kept from the assistant. | OBJ-012 | PRD/REQ-073, PRD/CON-06 |
| SOW-153 | When the assistant's session ends for any reason, the person is told why, in words, and the model is left consistent. | OBJ-005 | PRD/REQ-075 |

## Deliverable Definition — Ontology

Words, as decomposition §3 uses them: **the person**, **the assistant** (works
the model by the same changes the person makes, under the person's eye),
**harness** (the program the assistant runs in; the Chirality Engine offers
Codex, Claude Code and Antigravity), **model provider**, **capability list**
(IF-29), and **identity / label**. Further words of this scope:

- The **scripted client** is DEL-01-04's: it calls SWBPIPE's tools through the
  tool path as a harness would, with no harness and no provider
  (`Deliverables.csv`, DEL-01-04; IF-25).
- A **request** is one thing the person asks the assistant to do. Each change
  the assistant makes is recorded for its request (IF-08, IF-25). The
  **changes of a request** are the changes recorded for it.
- The **session** is the assistant's session, from its start to its ending.
  Its start and its ending, with the reason it ended, reach the window across
  IF-22 (`execution/PKG-10/DEL-10-01/ScopeOfWork.md`, DEL-10-01/REQ-003).
- The **mark** is what says a value was entered by the assistant. It is held
  with the value in the model's records until the person changes or confirms
  the value (IF-02: "a value the assistant entered carries the assistant's
  mark until the person changes or confirms it"); on confirmation "the mark
  goes and the origin is kept, with the confirmation recorded beside it"
  (`Deliverables.csv`, DEL-05-01).
- **Stop** is the person's act of stopping the assistant (PRD/REQ-072).
  Stop targets the native session and request even if the model revision
  has advanced. It may end the session or only that request. In either
  case the stopped request cannot use a later request's authority.
- An **open pack** has its own revision. A request can edit it and the
  model. Their changes share the request's identity in IF-09 even when
  the person makes unrelated edits between them.

Outputs:

- **OUT-001** — The conversation panel, added to MOD-25, window shell, through
  IF-28, adding a panel to the window. MOD-25 "Arranges the panels, holds the
  shared selection and gives it to the view and the tables, holds the
  conversation panel, and adds panels through one extension point" (section
  13). Planned code location: `product/window/shell/`
  (`execution/PRODUCT_STRUCTURE.md` §13, Locations). It is the earlier
  version's panel of account row P-62, moved with its history and adapted
  (CLM-001). Its tests live with it, and its real-window step files, which
  exercise it with the scripted client, are under
  `product/checks/real-window/steps/DEL-11-04/`, run by DEL-01-04's runner
  ("Each capability's step files are under `steps/` there, in a folder named
  for the piece of work that adds the capability and writes them
  (`steps/DEL-nn-nn/`), so that a change to a step file is traced to its
  piece.", `execution/PRODUCT_STRUCTURE.md` §13). Each step file names the
  requirements of `docs/PRD.md` it shows (`Deliverables.csv`, DEL-01-04:
  "Each later capability adds its own step file, which names the requirements
  it shows"). Serves
  SOW-145, SOW-146, SOW-147, SOW-148, SOW-149, SOW-150 and SOW-153.
- **OUT-002** — Window-only Send and Stop commands through IF-29 in `product/app/`, with native admission, revocation and session endings in `product/crates/assistant-tools/`, including scripted sessions. Serves SOW-145, SOW-148 and SOW-153.

Claims:

- **CLM-001** — What is carried, and from where (`EarlierVersionAccount.csv`).
  Row P-62, "Conversation panel", at `apps/desktop/src/features/embedded-agent/`
  and `apps/desktop/src/features/workspace/shell/AgentStrip.tsx`, adapted,
  serving PRD/REQ-071, PRD/REQ-072, PRD/REQ-075 and PRD/REQ-078, done by
  "DEL-11-04; DEL-11-03". What changes: "Adds the choice of harness and
  provider, changes shown as made, undo per request; the queue text and button
  go; the ending messages are kept." Adapted means moved with its history, then
  changed as the row says (decomposition §11); what the row does not change is
  carried as it is. At `a47e75ffc9` the location holds five files:
  `EmbeddedAgentPanel.tsx`, `EmbeddedAgentPanel.test.tsx`,
  `EmbeddedAgentPanel.endings.test.tsx` and `CodexInstallation.tsx` in
  `features/embedded-agent/`, and `AgentStrip.tsx`. In
  `EmbeddedAgentPanel.tsx` there:
  - the queue text is line 112, "Changes enter Batch review for your explicit
    Apply; sending a message does not apply them.", and the queue button is
    line 139, "Open Batch review", which `App.tsx:657` wires to the review
    tab;
  - the ending messages are the function `failureText`, lines 39 to 53: a
    sentence for each of nine reasons (`stale_runtime_scope`, `observation`,
    `supplier_tool_offer_mismatch`, `supplier_remote_control`,
    `supplier_tool_report`, `supplier_request_too_large`,
    `supplier_tool_unrecognised`, `message_limit`, `protocol`) and one for any
    other reason;
  - the provider settings are the form at lines 116 to 133 (endpoint, model,
    context window, and an API-key field at line 127), the line naming the
    saved provider at 134, and the code within lines 6 to 38 and 64 to 94 that
    serves them;
  - starting a session needs a saved provider and a runnable Codex
    installation: `start`, lines 95 to 107, and the start button at line 136,
    with the installation shown at lines 59 to 63 and 114 from
    `CodexInstallation.tsx`.

  What this piece carries of `EmbeddedAgentPanel.tsx` is the rest: the
  conversation and its message form (lines 146 to 152), the "Interrupt turn"
  and "Stop agent" controls (137 and 138), the session's status line (141),
  the ending messages (39 to 53, shown at 142), and the panel's heading and
  text other than the queue text. The provider settings are carried in the
  move, with their key field. Preserve the panel's start code with its
  history for DEL-11-03 to adapt. Do not require an installed Codex or
  import an unmoved component to use the scripted panel or provider form.

  `EmbeddedAgentPanel.endings.test.tsx` checks six of the nine sentences
  (lines 14 to 21). DEL-11-03 moves `CodexInstallation.tsx` and
  changes session start for the chosen harness. This piece binds the form
  to DEL-11-02's provider commands. Row P-58b gives the
  window's part of tool calls to DEL-11-01: "Dispatch moves to the native side;
  the window only shows the change." Row X-09, the queue screens, is left by
  DEL-10-08.
- **CLM-002** — In phase 4, after DEL-11-01, extend MOD-21 for call admission, Stop and session endings (P-61). Add window-only commands to MOD-19 through IF-29 and the conversation panel to MOD-25 through IF-28. DEL-11-03 changes session start in that panel afterwards (MOD-21 and MOD-25 orders, sections 14 and 15). Run with DEL-01-04's scripted client through IF-25 before the live harness trials. OI-07 still holds DEL-11-03 and the per-harness limits of DEL-11-02.
- **CLM-003** — DEL-01-06 checks P-62 move history. DEL-11-03 builds on the scripted panel and repeats the checks through each harness. The live conversation and endings of AC-001 and AC-011 run at that integration and stay unmet until demonstrated. They do not gate the scripted panel.
- **CLM-004** — MOD-19 and MOD-21 are high consequence. This work changes permissions, with targeted regression checks VER-005, VER-007, VER-012 and VER-013 and the persistence comparison VER-014 when available. The independent reviewer repeats the decisive checks at the reviewed head. The panel computes no results. It invokes IF-09 for undo and relies on DEL-06-02 for recovery. UB-08 remains a live-harness question for DEL-11-03.

- **CLM-005** — What neighbouring pieces own, which a builder might take for
  this piece's:
  - `DEL-05-01`: the model's records (IF-02), in which each entered value's
    origin, and the assistant's mark on a value it entered, are held with the
    value and saved with the model.
  - `DEL-05-02`: the operations, applying a change whole or not at all, and
    recording each change's author, request and origin (IF-08); confirming a
    value as the person clears its mark, preserves origin and records confirmation.
  - `DEL-05-03`: undo, redo and the change history, with one request's changes
    undone together (IF-09), and undo and redo offered in the one capability
    list, to the person as to the assistant (section 15: "MOD-19 adds
    (through IF-29)").
  - `DEL-10-01`: the native side holding the open model; IF-22, which carries
    the assistant's changes as they are made, with author and request, and the
    start and ending of the session with its reason; the capability list
    (IF-29).
  - `DEL-10-06`: the window shell and IF-28, and offering the window's commands
    from the capability list.
  - `DEL-10-08`: marks in editable tables, forms, inspector and selection details without a permanent 3D overlay, the window's undo and redo commands, and leaving the queue
    screens (X-09).
  - `DEL-11-01`: the assistant's tools and the tool endpoint (IF-25), the
    Engine pin, the scripted client's path, the window's part of tool calls
    (P-58b), refusing the assistant the acts on files, and its explanations in
    words (SOW-156).
  - `DEL-11-02`: the IF-29 provider and key commands and OS keychain service, the provider connection and the limits on a harness.
  - `DEL-11-03`: the choice of harness, showing which are present and the
    providers each supports, offering the Engine's install and update, the
    installation component and real harness session start (P-61 and P-62), and every PRD §4.8 requirement
    holding whichever harness is chosen (SOW-157).
  - `DEL-01-04`: the real-window runner and the scripted client.
  - `DEL-08-01`: reading, editing and evaluating the working pack, with its history and pending marks.
  - `DEL-06-02`: unsaved work held for crash recovery, the assistant's included
    (SOW-155).
  - `DEL-01-06`: removing the earlier version's code at P-62's location once
    nothing new depends on it, and the history check over every carried part.
- **CLM-006** — Credentials, thresholds, lifting OI-07 and changes to the PRD or decomposition remain the owner's. Use invented data and keys for these checks.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The person writes a request to the assistant in the panel, and
  reads there the assistant's words, each shown as the person's or the
  assistant's, in order. Source: `Deliverables.csv`, DEL-11-04 ("The person
  talks to the assistant"); `docs/PRD.md` §3 E ("The engineer asks it to do any
  part of the work above"); PRD/REQ-077.
- **REQ-002** — Each change the assistant makes is shown in the panel as it is
  made: before the assistant's next change, naming the thing it changed by
  the labels the person gave it or its nodes, and what was done to it (added;
  changed, with the new value in the units the person works in; deleted),
  marked as the assistant's, with the request it was made for. A
  change the person makes is not shown as the assistant's. The panel shows what
  reaches it across IF-22 and holds no model of its own. Source: SOW-145;
  PRD/REQ-071; `docs/PRD.md` §3 E ("sees every change as it is made");
  PRD/REQ-008 (a recorded change says exactly what it refers to);
  PRD/REQ-091 (labels); PRD/REQ-005 ("The person can work in SI or US
  customary units and can mix them"); row P-62 ("changes shown as made"); row P-58b ("the window only
  shows the change"); IF-22 ("The window holds no model of its own").
- **REQ-003** — A value the assistant entered is shown as entered by the
  assistant for as long as the person has neither changed nor confirmed it,
  and is not shown so once the person has done either. A further change by the
  assistant, or the assistant confirming the value, leaves it shown as the
  assistant's. The mark is shown in the panel, from what the native side holds,
  so that it is shown the same after the window is opened again. The person
  confirms a value through the window. Keep the origin distinct from both
  authorship and the pending mark. Confirmation preserves origin. Show
  the same status for the working pack and the model (SOW-147,
  PRD/REQ-071, IF-02, IF-08, IF-22 and section 15).
- **REQ-004** — From the panel the person undoes one change of the
  assistant's, and the whole of what it did for one request by one act, through
  the change history (IF-09), calling undo as the capability list offers it.
  Group the model and open pack under one request. Preserve unrelated edits, including intervening personal changes. Never silently discard a dependent edit or apply a partial undo. The panel agrees with both documents. Source: SOW-146;
  PRD/REQ-071; `docs/PRD.md` §3 E; row P-62 ("undo per request"); section 16
  ("undo of a request"); `Deliverables.csv`, DEL-05-03 ("undo and redo are
  offered in the one capability list, to the assistant as to the person");
  section 15 (DEL-05-03: "MOD-19 adds (through IF-29)").
- **REQ-005** — The person can stop the assistant from the panel at any
  moment: before its first change, between two changes, and while a call is in
  progress. After Stop the assistant makes no further change for the request
  stopped. What it had completed up to then stands, and is shown. A change in
  progress when Stop comes is in the model whole or not at all (IF-08), and is
  shown if and only if it is in the model. Source: SOW-148; PRD/REQ-072;
  `docs/PRD.md` §3 E; section 16 ("stop"); IF-08 ("applied whole or not at
  all"). Stop reaches the native session and request through IF-22
  regardless of model revision. MOD-21 refuses new reads and writes under
  the stopped authority even after the next request starts (section 16).
- **REQ-006** — When the session ends, for any reason, the panel tells the
  person why, in words, from the reason that reaches it across IF-22: each
  reason is told in words that say that reason, not in a sentence for any
  reason the panel does not know. The
  ending messages of the earlier panel are kept: for each of the nine reasons
  of CLM-001 the sentence is the one at `a47e75ffc9`, except that where it
  names Codex and the session ran on another harness it names that harness:
  a sentence that gives Codex as the cause of an ending on another harness
  does not tell the person why (PRD/REQ-075, "the person is told why"), and
  "Every requirement in this section holds whichever is chosen"
  (PRD/REQ-078). Among the reasons are
  those the sources name a session's ending for: Stop, where it ends the
  session (PRD/REQ-072); the assistant's side ending its session or its
  connection being lost; the provider refusing the key or not being reached
  (PRD/REQ-073); the offer check refusing a request (row P-59; the kept reason
  `supplier_tool_offer_mismatch`); the harness's process ending (UB-08); and
  the message limit (the kept reason `message_limit`). Source: SOW-153;
  PRD/REQ-075 ("the person is told why, in words"); row P-62 ("the ending
  messages are kept"); section 16 ("the ending explained").
- **REQ-007** — After the session ends, the model is left consistent: it holds
  the changes the change history records as the assistant's for the session,
  each whole, and nothing of a change that is not; every change the assistant
  was told was applied is among them; and the panel shows exactly those
  changes. Apply this also to open rule pack changes. Source: SOW-153 ("the model is left consistent"); PRD/REQ-075;
  IF-08; PRD/REQ-072 ("what it had completed up to then stands and is shown").
- **REQ-008** — The panel neither says nor implies that the assistant's
  changes wait for the person's approval, and offers no control to approve,
  apply or review them before they take effect. The queue text and button of
  CLM-001 are not carried. Source: row P-62 ("the queue text and button go");
  PRD/REQ-070 ("It acts directly, without waiting for approval of each
  change"); PRD/CON-10 (not carried: "the queue in which a person approved each
  of the assistant's changes").
- **REQ-009** — The panel is added through IF-28 in files of its own, and
  needs no change to the shell. Source: section 15, Allocation; section 14,
  IF-28; CLM-002.
- **REQ-010** — The files of row P-62 that this piece carries are moved into
  the new structure with their history and changed only there, as the row
  says. They are `EmbeddedAgentPanel.tsx`,
  `EmbeddedAgentPanel.test.tsx`, `EmbeddedAgentPanel.endings.test.tsx` and
  `AgentStrip.tsx`. The provider settings in `EmbeddedAgentPanel.tsx` are
  carried in the move (CLM-001). DEL-11-03 moves `CodexInstallation.tsx`
  and adapts session start in the moved panel. Source:
  PRD/CON-07; PRD/CON-10; row P-62; decomposition §11 ("Adapted: moved with its
  history, then changed as the row says"); DEL-01-06's need on this piece.
- **REQ-011** — DEL-11-04 shall perform no act owned by another deliverable,
  and shall perform no act owned by another package: the acts named in CLM-005
  belong to `DEL-05-01`, `DEL-05-02`, `DEL-05-03`, `DEL-10-01`, `DEL-10-06`, `DEL-10-08`,
  `DEL-11-01`, `DEL-11-02`, `DEL-11-03`, `DEL-01-04`, `DEL-08-01`, `DEL-06-02` and
  `DEL-01-06`; each is cited to its owner in CLM-005. Source: decomposition section
  15, Allocation; `Deliverables.csv`; `EarlierVersionAccount.csv`.

- **REQ-012** — On first use the person chooses and configures the provider and supplies its key through DEL-11-02's window-only commands. Never expose the key to the assistant (SOW-149, SOW-150, PRD/REQ-073, IF-29).
- **REQ-013** — Offer Send and Stop only through the window layer of IF-29. Bind the native session through the host at startup. Each real-window step names the PRD requirements and IN items it shows, observes the outcome and fails when it is falsified (sections 14 to 16).

Acceptance criteria:

- **AC-001** — With a harness running in SWBPIPE, two requests the person types in the panel reach the session as the person's, and the assistant's replies are shown in the panel as the assistant's, in order with the person's requests; it cannot be examined until a harness runs in SWBPIPE (DEL-11-03), and is not passed meanwhile. Verified by VER-001.
- **AC-002** — For two requests of several changes each, with a change of the person's between them, on a model whose labels match no identity SWBPIPE assigns and whose person works in units other than those the assistant sends, the panel shows each of the assistant's changes before the assistant's next call, naming the thing changed by its labels and what was done (with the new value in the person's units for a changed value), marked as the assistant's and with its request; the person's change is not shown as the assistant's, and the two requests are told apart. Verified by VER-002.
- **AC-003** — Of five values the assistant entered, the panel, opened again in a fresh window over the same native session, shows as the assistant's the one after another change elsewhere, the one the assistant changed again and the one the assistant confirmed, and shows as the assistant's neither the one the person changed nor the one the person confirmed through the window. Verified by VER-003. Check origin and pending status independently in the panel and corresponding editable views, after undo and reopening, for model and open pack values as each becomes available.
- **AC-004** — After a change of the person's and two requests of the assistant's, from the panel the person undoes one change of the later request, then the later request's changes by one act; the earlier request's changes and the person's change remain, and the panel shows which changes stand. Verified by VER-004.
- **AC-005** — Stopped from the panel before its first change, between two changes, and while a call is in progress, the assistant makes no further change for the request stopped; the changes completed before Stop stand and are shown; a call in progress is in the model whole or not at all and shown if and only if it is. Refuse subsequent calls for that request, including reads and writes delayed until a new request. An outdated model revision cannot prevent Stop. Verified by VER-005.
- **AC-006** — For each of the nine reasons of CLM-001 the panel shows the sentence `failureText` gives it at `a47e75ffc9`, naming, where that sentence names Codex, the harness the session ran on, and for every reason the native side can send across IF-22 for a session's ending the panel shows words of that reason's own. Verified by VER-006.
- **AC-007** — When the scripted client's session ends after some changes, by the client ending it, by its connection being lost in the middle of a request, and by Stop where Stop ends the session, the panel tells why in words that are not the sentence for an unknown reason and that no other of these causes shows, and the model, the change history and the panel agree as REQ-007 says. Verified by VER-007.
- **AC-008** — During and after a request, the panel shows no text and offers no control to approve, apply or review the assistant's changes, and each change is in the model before the person does anything. Verified by VER-008.
- **AC-009** — The panel is added through IF-28, and the pull request modifies or deletes no file of the shell. Verified by VER-009.
- **AC-010** — Each of `EmbeddedAgentPanel.tsx`, `EmbeddedAgentPanel.test.tsx`, `EmbeddedAgentPanel.endings.test.tsx` and `AgentStrip.tsx` at `a47e75ffc9` is reached by the history of a file under `product/window/shell/`, moved and then changed as row P-62 says, not written afresh; the provider settings in `EmbeddedAgentPanel.tsx`, with their key field, are carried in the move. Keep the panel's session start code for DEL-11-03, which moves `CodexInstallation.tsx`. Verified by VER-010.
- **AC-011** — With a harness running in SWBPIPE, when the session ends because the provider refuses the key, because the provider cannot be reached, because the offer check refuses a request, because the harness's process is ended from outside, and because the message limit is reached, the panel tells why in words that are not the sentence for an unknown reason and that no other of these causes, nor any cause of AC-007, shows, and the model, the change history and the panel agree as REQ-007 says; it cannot be examined until a harness runs in SWBPIPE (DEL-11-03) and is not passed meanwhile. Verified by VER-011.

- **AC-012** — From empty configuration a person chooses a supported provider, enters an invented key, saves and returns to the chosen provider. The key stays out of displayed settings, history and tool results. Unsupported choices fail. Verified by VER-012.
- **AC-013** — Send and Stop reach the intended native session and request from the window alone, using one set of IF-29 bindings across the compiled targets. Every real-window step demonstrates its assigned outcome. Verified by VER-013.
- **AC-014** — After Stop and a crash, recover the completed changes of a request spanning the model and open pack, including attribution, origins, marks, independent revisions and undo. The old request cannot resume. Undoing the request preserves an unrelated intervening personal edit and leaves the person's files untouched. Redo restores the request as a whole. Verified by VER-014.

## Production and Verification Method — Praxeology

Choices that define the product:

- The panel is the earlier version's, moved with its history and adapted in the
  new structure (PRD/CON-07, PRD/CON-10; CLM-001). It is not written again.
- The panel shows what crosses IF-22: the assistant's changes with their author
  and request, the session's start and ending with its reason
  (`execution/PKG-10/DEL-10-01/ScopeOfWork.md`, DEL-10-01/REQ-003). It holds no model of
  its own (IF-22), and every act it offers is a capability of the one list
  (IF-29).
- What the checks observe is the model as the native side holds it, read by the
  scripted client or through IF-22's read-only view, and what the window draws,
  read by DEL-01-04's runner, each compared with the step's own record of what
  it asked for. The panel's own state is never the expected value.
- The real-window steps run through DEL-01-04's runner on invented models. With
  harnesses, Stop and the ending rest on UB-08 (CLM-004).

Verification:

- **VER-001** — Executable check (real-window steps through DEL-01-04's runner, with a harness that DEL-11-03 runs in SWBPIPE and a provider, on an invented model): the step types two requests whose text it generates when it runs, then compares the request texts the session received, read from the session as the native side holds it, and the replies the session produced, with what the panel shows, with its labels and in order; a request that did not reach the session, a reply shown that the session did not produce, or a label or order that differs fails; it cannot run until a harness runs in SWBPIPE.
- **VER-002** — Executable check (real-window steps with the scripted client; compares what the panel shows, read by the runner with its labels after each call and before the next, with the scripted client's own record of each call it made and the answer it received, the labels the step gave and the person's units): on an invented model whose nodes and supports carry labels the step generates when it runs, unlike any identity SWBPIPE assigns, and whose person works in US customary units for lengths through the window, the client, sending SI units, makes for one request an added element, a changed length whose value is a whole number of feet or inches and a deleted support, the person then changes a value of their own through the window, and the client makes two more changes for a second request; a change not shown before the next call, an entry naming a thing by its identity or by another label, a value not in the person's units or not the whole number expected, an entry of the assistant's not marked as the assistant's, the person's change shown as the assistant's, the two requests not told apart, or a count of shown changes differing from the client's count of applied calls fails.
- **VER-003** — Executable check (real-window steps with the scripted client; compares whether the panel shows each value, as it now stands, as entered by the assistant, found by the value's label, with the mark the sequence of acts calls for, not with the model's record; the panel's record of the change that entered a value, which REQ-002 keeps showing as the assistant's, is not the value's mark): the client enters five values; the person changes something else; the client changes the second again and confirms the third; the person changes the fourth and confirms the fifth through the window; the window is then closed and opened again, with its own storage cleared, over the same native session; any of the first three not shown as now entered by the assistant, or the fourth or fifth still shown so, fails, and a control run read before the window is opened again gives the same answers. Compare the panel with the applicable editable tables, forms, inspector and selection details. Check carried rows, imported sources, library versions and proposals where available, including assistant use, personal confirmation, undo and reopening. Verify unchanged origin on confirmation and historical authorship independently of the pending mark. Repeat on open pack edits with DEL-08-01. Require no permanent overlay.
- **VER-004** — Executable check (real-window steps with the scripted client; compares the model as the native side holds it after each act, read by the client, with the state the step's own record calls for, and what the panel shows with that model): the person changes a value; the client makes three changes for one request and three for a second; the person undoes, from the panel, one change of the second request, then the second request by one act; a first act that takes back more or less than that change, a second that leaves any of the second request's changes or takes back any of the first request's or the person's, or a panel that shows an undone change as standing, fails.
- **VER-005** — Executable check (real-window steps with the scripted client; observes native revisions, history, model and panel through IF-22 after Stop, independently of the stopped client, against the client's own record of each call and answer): a request scripted to make five changes is stopped from the panel in three runs, after the request begins and before its first call, between its second and third calls, and after a call is sent and before its answer is read; in each, every later call the script makes, with no new request from the person, must make no change, the changes answered as applied before Stop must be in the model and shown, and the change in progress must be in the model whole or not at all and shown if and only if it is; a control run of the same script without Stop makes and shows all five changes. Advance the model before Stop so the panel sends a stale revision. Observe Stop by the actual session and request, then replay delayed reads and writes before and after a new request starts, even with current revisions. Require refusal without disclosure, mutation or history change. Confirm the new request succeeds and an old or misdirected Stop cannot cancel it. Repeat from the compiled host with each harness at DEL-11-03.
- **VER-006** — Executable check (a test of the panel as the window builds it, fed each session ending in the form IF-22 gives it, once for a session on Codex and once for a session on another harness) with Judgment by the independent reviewer (compares the nine reasons and sentences in the test with `EmbeddedAgentPanel.tsx:39-53` at `a47e75ffc9`, lists the reasons from the native side's own declaration of a session's ending at the reviewed head, not from the panel, and reads the words shown for each as saying why): for each of the nine the panel must show the sentence at `a47e75ffc9` for the session on Codex, and for the session on the other harness the same sentence with that harness named wherever it names Codex, and for each declared reason it must show words that are not the sentence for an unknown reason and that no other declared reason shows, unless the reviewer finds the two reasons the same; a control adding a declared reason with no words of its own, in a scratch change, fails the test.
- **VER-007** — Executable check (real-window steps with the scripted client; observes what the panel shows, the model read through IF-22's read-only view, and the change history, against the client's own record of each call and answer) with Judgment by the independent reviewer (reads the words shown after each run as saying why that session ended, and, where two causes show the same words, reads the native side to confirm it cannot tell them apart): after two changes the client ends its session; in a second run the client's process is ended after a call is sent and before its answer is read; in a third, the person presses Stop, and if the session ends the run is counted as an ending; each ending must show in the panel words that are not the sentence for an unknown reason and that no other run shows unless the reviewer so confirms, and the model must equal the starting model with exactly the changes the history records as the assistant's applied whole, by the same operations to a copy, compared record by record, each value's origin and the assistant's mark compared with what the history records of the change that set the value, with every change the client was answered as applied among them and the panel showing exactly those. Check each session ending invalidates the old tool authority, including against a new session.
- **VER-008** — Executable check (real-window steps with the scripted client: the runner lists every text and control the panel draws during and after a request, and the client reads the model after each call before the runner acts) with Judgment by the independent reviewer (reads the panel's files for any route by which a change waits for the person): a change not in the model before the person acts, the text "Batch review" or "explicit Apply", or a control that approves, applies or reviews the assistant's changes fails; the reviewer names any other wording or route that does.
- **VER-009** — Executable check (observes the pull request's diff against its base, taken from Git and not from the work's account of itself, and DEL-10-06's shell test): no file under `product/window/shell/` at the base commit is modified or deleted; and DEL-10-06's shell test passes unchanged.
- **VER-010** — Executable check (takes the population from `git ls-tree -r a47e75ffc9` over P-62's two locations, not from the new location, and runs `git log --follow` from each file under `product/window/shell/`) with Judgment by the independent reviewer (reads each carried file's diff against its text at `a47e75ffc9` for a move followed by the row's changes, not a replacement, reads the moved `EmbeddedAgentPanel.tsx` for the provider settings with their key field, and checks preservation of the session start code for DEL-11-03): each of the four files of AC-010 not reached fails by name, an early move of `CodexInstallation.tsx` fails, and a control in a throwaway clone with one of the four replaced by a copy with no history is shown to fail; the reviewer names any file whose content was replaced while its name was moved, and a move that leaves out the provider settings or their key field.
- **VER-011** — Executable check (real-window steps with a harness that DEL-11-03 runs in SWBPIPE and a provider endpoint the check controls; the causes are the five written here, taken from PRD/REQ-073, row P-59, UB-08 and the kept reasons, not from the native side's declaration; observes what the panel shows and the model, the change history and the scripted record as VER-007 does) with Judgment by the independent reviewer (as VER-007's): the check makes the provider refuse the key, closes the provider's endpoint, sends a request the offer check refuses, ends the harness's process from outside, and drives the session to its message limit, one run each; each ending must show words that are not the sentence for an unknown reason and that neither another of the five nor a cause of VER-007 shows unless the reviewer confirms the native side cannot tell them apart, and the model, history and panel must agree as VER-007 requires; it cannot run until a harness runs in SWBPIPE.

- **VER-012** — Executable check in the compiled host with DEL-11-02, an empty configuration, an invented key and a controlled provider. Before DEL-11-03, supply the selected harness identity through a stand-in and exercise the real settings form without an installed harness. Open settings before any session, configure a supported pairing and observe the saved selection after restart. Repeat with the actual chooser at DEL-11-03. Confirm the relay authenticates at the chosen endpoint. Reject unsupported configuration and direct tool calls to provider and key commands. Search window readback, session data and tool results for the secret. Test a planted leak. The window run does not establish OS custody. DEL-11-02/VER-001 checks that separately with the production backend.
- **VER-013** — Executable check of the real panel, resolved targets and IF-22 events. Start the compiled host using MOD-21 and MOD-19 with DEL-01-04's scripted client on IF-25. Run through the Engine path or the documented UB-03 fallback. Send two distinct requests through IF-29. Check receipt of the texts in order, the native session and request IDs, and the scripted tool edits against that session's revisions. Make a personal edit, read the same revision through IF-25 and reject an edit naming the earlier one. AC-001 checks actual harness replies later. Exercise Stop as VER-005 specifies. Attempt both commands from the assistant layer with forged actor and request fields. Require absence from the offer and refusal without disclosure or side effects. Fail missing bindings, a separate document session or a reverse dependency from MOD-19 to MOD-21 or MOD-22. Repeat through MOD-22 with provider setup and later with each harness. Have the runner verify the named requirements and IN items of each step and fail on a falsified observation.
- **VER-014** — Executable check through IF-22, IF-25 and IF-09 as the inputs land. With DEL-08-01, one request changes a load, the person makes an unrelated edit, then that request changes a rule in the open pack. Verify independent model and pack revisions, authors, request binding, origins, confirmations and pending marks. Stop the request. Undo it in one act, preserving the person's change and restoring both prior values and marks. With DEL-06-02 repeat, killing the process immediately after acknowledgement of Stop, before any further recovery write, and recovering before undo. Redo after the grouped undo and compare both documents again. Also kill immediately after the edit acknowledgement before Stop. Compare recovered documents and history against the independent action sequence. Reject pre-crash calls and stale or missing revisions on either document. Compare files byte for byte without a personal save. Falsify the recovered mark and request binding separately and require failure. Repeat with a dependent personal edit. Require explicit handling of the conflict without silent loss or partial application. Separately, with a clean model and result 90, change only the open pack's limit from 100 to 80, keeping its name and version. Check the model revision stays current. Recover the unsaved draft and history, including acknowledged imports, exports and recorded solves as they become available. Verify their identities and preserve unrelated work. After the person saves, reopen the project alone offline and distinguish both outcomes and exact source versions, including draft status. No assistant file act is admitted. Backup testing stays separate.

## Governing Values and Decisions — Axiology

- **AX-001** — The person keeps the assistant under their eye. Better is less
  that the assistant does without the person seeing it as it happens, and
  plainer words for why it stopped. That may never be gained by holding the
  assistant's changes for approval, or by showing a change the model does not
  hold.
- **AX-002** — Carry what works. Better is less new window code: the earlier
  panel moved and adapted, the queue text and button deleted, the panel showing
  what IF-22 sends rather than keeping state of its own. That may never be
  gained by changing the shell, or by dropping a kept ending message.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-005 | REQ-001, CLM-002 | AC-001 | VER-001 | A panel that shows the typed request without sending it leaves the session without it and fails; one that shows replies of its own making fails, since the replies are read from the session; texts generated at run time cannot be built in. It needs a harness, which the scripted client is not, so section 16's cheap check does not cover it; it is not passed until a harness runs in SWBPIPE. |
| OUT-001 | OBJ-005 | REQ-002 | AC-002 | VER-002 | A panel that draws changes only when a request ends fails the read before the next call; one that lists every change in the history without its author shows the person's change as the assistant's and fails; one request alone could not tell grouping apart, so two are made; three kinds of change find an entry that names the wrong thing. Labels unlike any identity fail a panel that names things by identity, and a person working in US customary units while the client sends SI fails a panel that shows the client's units; whole numbers in the person's units need no criterion of agreement. The expected values are the client's own calls and the step's labels and units, not the panel or the history. |
| OUT-001 | OBJ-005, OBJ-011 | REQ-003 | AC-003 | VER-003 | Five values end in five different situations, so a mark never removed fails the fourth and fifth, a mark removed by the assistant's own change or confirm fails the second or third, and a mark kept after the person confirms fails the fifth. The expected mark comes from the sequence, not from the model, so a model that loses the mark also fails. Opening the window again with its storage cleared fails a panel that works the mark out from the changes it watched and never reads what the native side holds; the control read before reopening shows the run itself was right. Compare the panel with editable views and recovered history. The panel's record of past changes is kept apart from the mark, so a correct panel that keeps listing the change that entered a value does not fail. |
| OUT-001 | OBJ-005 | REQ-004 | AC-004 | VER-004 | Two requests and a person's change let the check tell a request from a run of the assistant's changes: an undo that takes back every consecutive change of the assistant's, or the person's, fails. VER-014 adds an intervening personal edit and a second document. |
| OUT-001 | OBJ-005 | REQ-005 | AC-005 | VER-005 | Stop that only hides the panel's view leaves later calls applied and fails; the later calls come with no new request from the person, so either reading of what Stop ends passes; Stop that undoes what was completed fails; a half-applied call, or one shown but not in the model, fails. The control run shows the script makes changes when not stopped, so a client that never changed anything cannot pass. A stale Stop must still revoke the targeted request. Replaying old calls after a fresh request exposes surviving authority. |
| OUT-001 | OBJ-005 | REQ-006 | AC-006 | VER-006 | The nine sentences come from `a47e75ffc9`, not from the new panel, so a dropped or reworded message fails; the declared reasons come from the native side, not from the panel's list, so a reason the panel does not know shows the unknown-reason sentence and fails; the control shows a reason without words of its own fails. A native side that declares one coarse reason for many causes passes this entry; VER-007 and VER-011 produce the causes from a list written in the check and fail it. A panel that keeps Codex in every sentence fails the session on the other harness, and one that names the harness but rewords the rest fails the comparison with `a47e75ffc9`; a panel that names the harness the session ran on in each sentence that names Codex passes both sessions. |
| OUT-001 | OBJ-005 | REQ-006, REQ-007 | AC-007 | VER-007 | The causes are produced by the check, not read from the native side's declaration, so one coarse reason sent for every ending shows the same words for different causes and fails unless the reviewer finds, in the native code, that the causes cannot be told apart; the unknown-reason sentence fails; Stop that does not end the session adds no ending, so either reading of Stop passes. A session cut mid-call that leaves part of a change, a change answered as applied but missing, or a panel listing a change the model lacks fails the comparison, whose expected model is built by applying the recorded changes to a copy, not read from the model under test. Each value's origin and the assistant's mark are compared with what the history records of the change that set the value, so the copy's own author for those changes does not fail a correct model. |
| OUT-001 | OBJ-005 | REQ-008 | AC-008 | VER-008 | A panel that holds a change until the person acts fails the read before the person acts; the carried queue text or button fails the search; other approval wording is found by the reviewer, since a fixed search cannot list it. |
| OUT-001 | OBJ-005 | REQ-009, CLM-002 | AC-009 | VER-009 | Fitting the panel in by editing the shell's layout modifies a shell file and fails; the files changed come from Git, not from the pull request's own list. |
| OUT-001 | OBJ-005 | REQ-010 | AC-010 | VER-010 | The population is the files at `a47e75ffc9`, so moving one file and writing the rest afresh fails for each rewritten file; a file whose content is replaced while its name is moved has history and is found by the reviewer's reading of its diff. The control shows a file without history fails. A move that takes the provider settings or their key field out of the panel is found by the reviewer. DEL-11-03 takes the installation component and adapts the existing panel start. |
| OUT-001 | OBJ-005 | REQ-006, REQ-007 | AC-011 | VER-011 | The five causes are written in the check from the sources, not taken from the native side's declaration, so a native side that sends one coarse reason for a refused key, an unreachable provider, a refused offer, an ended harness and the message limit shows the same words for different causes and fails, unless the reviewer finds in the native code that two cannot be told apart; the unknown-reason sentence fails; a half-applied change fails as in VER-007. It needs a harness, so it is not passed until a harness runs in SWBPIPE. |
| OUT-001 | OBJ-005, OBJ-012 | REQ-012, CLM-001 | AC-012 | VER-012 | A setup that needs prior settings, accepts an unsupported pairing or leaks the key fails. The relay checks actual use. |
| OUT-002 | OBJ-005, OBJ-012 | REQ-005, REQ-013, CLM-002 | AC-013 | VER-013 | A bypass around window authority or separate scripted session fails even if the panel looks correct. |
| OUT-001 | OBJ-005, OBJ-011 | REQ-003, REQ-004, REQ-005, REQ-007 | AC-014 | VER-014 | Undo by contiguous edits, model-only recovery, a partial rollback or loss of the intervening edit fails. |
