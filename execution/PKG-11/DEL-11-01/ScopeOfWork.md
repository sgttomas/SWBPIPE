---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-11-01
package_id: PKG-11
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-143, SOW-144, SOW-152, SOW-154, SOW-156, SOW-161]
package_objective_refs: [OBJ-001, OBJ-002, OBJ-003, OBJ-004, OBJ-005, OBJ-006, OBJ-012, OBJ-016]
---

# The assistant's tools

## Purpose and Objective Traceability

SWBPIPE has an assistant "that works the model as the engineer can", under
the engineer's eye (`docs/PRD.md` §1, §3 E). This piece of work gives the
assistant its tools. Every capability SWBPIPE has is declared once, on the
one capability list; this piece serves as the assistant's tools every
capability on that list that the assistant may use, so that the assistant
can do whatever the person can with what is open, and goes on being able to
as each capability is added. The tools act directly on the open model, each
change recorded as the assistant's for the request it was made in. They
reach only what the person has open, make no file, and let the assistant
read the model and its results with the names it needs to explain them.
They reach a harness through the Chirality Engine's tool path, at a revision
of the Engine SWBPIPE pins, and a scripted client can drive them with no
harness and no provider. The engineer gains an assistant that can do the
work they can, on the model in front of them, and cannot reach or make
anything they did not open or choose to make.

The piece of work is DEL-11-01 in PKG-11, "The assistant", of the
[accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 3, 4, 11, 13 to 16, 18 and 19). It is in phase
2, thin path, and of size L, kept whole ("Keep as one; examined by its own
check"), because it "Widens the tools from seven to every capability by
serving them from one list" (`ContextBudgetQA.csv`). Its description in
`Deliverables.csv`: "SWBPIPE's tools are served from the one capability
list, so the assistant can do whatever the person can as each capability is
added; they reach a harness through the Chirality Engine's tool path at a
newer pinned revision, or, if that path cannot be used without a harness
(UB-03), a scripted client reaches SWBPIPE's tool endpoint directly and the
Engine's path is first shown at DEL-11-03; they act directly, recorded as
the assistant's for the request, reach only what is open, make no file
(preparing what a file will hold, the person making it), and can explain
results; a scripted client drives them with no harness and no provider."

| Scope item | What it asks | What this piece contributes | Objectives |
|---|---|---|---|
| SOW-143 | The assistant can do whatever the person can with what is open in SWBPIPE, as PRD/REQ-070 lists it. | Every capability on the one list that the assistant may use, served as a tool from its declaration there. The operations themselves are DEL-05-02's; the list is DEL-10-01's. | OBJ-001 to OBJ-006 |
| SOW-144 | The assistant acts directly, without waiting for approval of each change. | Each change made through a tool applied when the call is made. | OBJ-005, OBJ-016 |
| SOW-152 | The assistant reaches nothing on the machine but what the person has open; no shell and no file access of its own. | The tools' half: the tools reach only the open model, its results, and the rule packs and libraries the person has opened, and run no program and open no file named in a call. The limits on the harness itself (IF-27) are DEL-11-02's. | OBJ-012 |
| SOW-154 | Acts on files stay with the person; the assistant prepares what a file will hold. | Each file act refused to the assistant, with what a written file would hold prepared through the tools instead. | OBJ-005, OBJ-012 |
| SOW-156 | The assistant can explain the model and its results in words, naming the cases, members and values. | The model and its results read through the tools with the names of their cases, members, nodes and quantities. | OBJ-005 |
| SOW-161 | SWBPIPE supplies the tools the assistant uses on a model and decides what it may reach (PRD/CON-06). | The tools and what they reach. The key, the provider connection and the limits on a harness are DEL-11-02's. | OBJ-005, OBJ-012 |

Each activity objective (OBJ-001 to OBJ-006) is met only when it holds
"whether the person or the assistant does the work", except for the acts on
files PRD/REQ-076 keeps with the person (opening, importing, saving,
exporting, printing, deleting): "there the assistant prepares what the file
will hold, is refused the act itself, and the person makes the file"
(decomposition section 4). OBJ-005's
check is "The scripted client through the tool path for every capability,
then each harness completing a request", carried by DEL-11-01 and DEL-11-03
(section 16). OBJ-012's check is carried by DEL-10-01 and DEL-11-02 (section
16). OBJ-016 lists among the earlier version's refusals "the assistant
acting without each change being approved" (section 4). The decomposition
names among what the earlier version does not have "the assistant acting
directly, with tools covering what the person can do (DEL-05-02,
DEL-11-01)" (section 11).

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with this piece's own:

- The **capability list** is "The one list of everything SWBPIPE can do,
  from which the window's commands and the assistant's tools are served
  (IF-29)" (section 3). It declares each capability once "with which layers
  may serve it (window command, assistant tool); file acts declared for the
  person only" (IF-29, section 14). DEL-10-01 defines it.
- A **tool** is a capability served to the assistant. The **tool endpoint**
  is IF-25, "The tool endpoint a harness, or a scripted client, calls"
  (section 14). A tool is **offered** when the endpoint lists it to its
  caller.
- The **tool path** is the Chirality Engine's tool path, "a session-bound
  loopback endpoint with a bearer secret" (section 18, UB-03), the means by
  which SWBPIPE's tools reach a harness (PRD/CON-06). Under the fallback of
  section 16, a scripted client calls the tool endpoint directly.
- A **harness** is the program the assistant runs in; the Engine offers
  three (section 3). A **provider** is the service the assistant's model
  runs on (section 3).
- The **scripted client** calls SWBPIPE's tools as a harness would, with no
  harness and no provider (section 16, the thin path). Whether it is the
  scripted client of DEL-01-04 or a second one is not settled (see "Not
  settled by the sources").
- **What the person has open** is "the model, its results, and the rule
  packs and libraries the person has opened" (PRD/REQ-074).
- A **file act** is opening, importing, saving, exporting, printing or
  deleting a file of any kind (PRD/REQ-076). Saving, exporting and printing
  **write** a file; opening and importing **read** one; deleting **removes**
  one.
- A **request** is what the person asks the assistant in one go; "the whole
  of what it did in answer to one request" is undone together
  (PRD/REQ-071).
- The **pinned revision** is the one revision of the Chirality Engine
  SWBPIPE builds against (IF-24).
- A **native session** is the application core with an open model and no
  window process, as DEL-10-01's scope uses the term.

Outputs:

- **OUT-001** — The assistant's tools, MOD-21: the tool endpoint (IF-25), serving as tools the capabilities of the one capability list that the assistant may use, dispatched on the native side against the open model, and refusing file acts. The earlier version's tool catalogue and dispatch (account row P-58) moved into it with their history and adapted; the window's part of a tool call (account row P-58b) written again on the native side. Planned code location: `product/crates/assistant-tools/` (`execution/PRODUCT_STRUCTURE.md` §13, Locations). Serves SOW-143, SOW-144, SOW-152, SOW-154, SOW-156 and SOW-161.
- **OUT-002** — The pinned revision of the Chirality Engine (MOD-20, IF-24): one revision, newer than the earlier version's, chosen when this piece starts. Serves SOW-161.
- **OUT-003** — The tests of this piece: the scripted client's session through the tool path, and the checks of reach, of file acts, of attribution, of the pin and of history. They are its targeted regression check. Planned location: with the part ("A part's tests live with the part", `execution/PRODUCT_STRUCTURE.md` §13, Locations). Serves SOW-143, SOW-144, SOW-152, SOW-154 and SOW-156.

Claims:

- **CLM-001** — Where the work lands (section 15, Allocation; kept current in `execution/PRODUCT_STRUCTURE.md` §15): "MOD-21 adds, defines IF-25; MOD-20 changes (the pinned revision)". MOD-21, assistant tools, "Serves the tools a harness may call from the one capability list, acting on the open model", hides "Which capabilities the assistant may use, and their limits", depends on MOD-19 (application core) and MOD-20 (Chirality Engine), is PKG-11's, runs native, is high consequence and is built from P-58 (section 13). No other piece lands in MOD-21. MOD-20, the Chirality Engine, "Supplies the harnesses, their install and launch, and the path by which SWBPIPE's tools reach them"; it belongs to another project, PKG-11 "answers for the pinned revision", and SWBPIPE holds only the pinned revision (section 13; `execution/PRODUCT_STRUCTURE.md` §13, Locations). The entry this piece defines (section 14): IF-25, MOD-21, "process and trust boundary", giving "The tool endpoint a harness, or a scripted client, calls"; what must hold: "Reaches only what the person has open; makes no file; every change recorded as the assistant's, for its request"; how it may change: free. It changes the revision of IF-24, "The Engine's embedding and tool path at a pinned revision", whose rule is "SWBPIPE pins one revision and changes it deliberately" (in step; its definer "The pinned Engine revision (TBD, OI-07)"). It removes no departure from the order (D-1 to D-9 each name another piece, section 13).
- **CLM-002** — When the work may start, and what waits on it. It is in phase 2 (section 10); the build starts on the owner's word (section 1). "MOD-20 order: DEL-11-01 > DEL-11-03" (section 15): this piece changes the pinned revision first, and DEL-11-03 changes it after. The order orders changes to MOD-20; the sources say no more of when this piece may start than its phase. It is not held by the external hold on the Engine: "The tools (DEL-11-01) and the scripted client are not held", and "The revision to pin is chosen when DEL-11-01 starts" (section 19, OI-07). It uses what other pieces of phase 2 define, with no order between them and this piece beyond the phase: IF-29 and IF-22 (DEL-10-01), IF-08 (DEL-05-02), IF-09 (DEL-05-03), IF-06 (DEL-03-01), IF-04 (DEL-07-01) and the scripted client of DEL-01-04. What relies on it: the thin end-to-end path, whose step 5 is the cantilever "built and solved by a scripted client calling SWBPIPE's tools through the Chirality Engine's tool path, with no harness and no provider, and one of its changes undone", carried by the integration owner, PKG-10 (section 16); OBJ-005's check (section 16); DEL-11-02, whose part MOD-22 depends on MOD-21 (section 13); DEL-11-03 and DEL-11-04 (section 16); and the pieces that declare needs on IF-25: DEL-01-04, DEL-01-06, DEL-05-04, DEL-05-05, DEL-06-01, DEL-06-02, DEL-06-03, DEL-07-03, DEL-08-01, DEL-08-02, DEL-09-01, DEL-09-02, DEL-09-03 and DEL-09-04.
- **CLM-003** — What is carried from the earlier version (`EarlierVersionAccount.csv`). Row P-58, "The assistant's tools: catalogue and dispatch", is adapted by this piece alone ("moved with its history, then changed as the row says", section 11), serving PRD/REQ-070, PRD/REQ-071, PRD/REQ-074, PRD/REQ-077 and PRD/CON-06. Its location at `a47e75ffc9`: `apps/desktop/src-tauri/resources/agent-capability-catalog.json` and, in `apps/desktop/src-tauri/src/embedded_agent/`, `catalog.rs`, `dispatcher.rs`, `live_host.rs`, `protocol.rs` and `numeric.rs`. What changes, in the row's words: "Generated from the one list of operations, covering what the person can do; tools act directly, marked with their author and request, against the native model; they reach a harness through the Chirality Engine's tool path." Row P-58b, "The window's part of tool calls" (`apps/desktop/src-tauri/src/embedded_agent/webview_bridge.rs`; `apps/desktop/src/services/embeddedAgentSession.ts`, `embeddedAgentBridge.ts`), is written again by this piece: "Dispatch moves to the native side; the window only shows the change." The old files of P-58b are left where they are and removed by DEL-01-06 once nothing new depends on them. At `a47e75ffc9` the catalogue declares seven tools (`agent-capability-catalog.json`, its `tools`, lines 2128 to 2248; the same seven in `catalog.rs:20-39` and `embeddedAgentBridge.ts:6-9`), and its tool `swbpipe_propose_operations` is declared to "Queue operations as one atomic batch for the person's review; never applies them" (`agent-capability-catalog.json:2189`). The earlier version pins the Engine at revision `9f2e3906628793b84bc79c06a1f4ad7e28ea328c` (`apps/desktop/src-tauri/Cargo.toml:22`).
- **CLM-004** — PRD/CON-01's comparison does not travel with this piece. Section 15 lists the parts and paths with which it travels (MOD-02 to MOD-07, the solve process, the project file and hanger sizing); MOD-21 and MOD-20 are not among them, and a result the tools read reaches the assistant, not the person, by a path this piece adds and no recorded result's path to the person changes. No reference set's criterion bears on it, and it sets no tolerance or threshold. Any tolerance or threshold, including those for the reference sets' criteria and for PRD/CON-01's comparison, is the owner's, to be set to engineering practice on a proposal Agent 0 owes the owner; until the owner decides, every reference criterion stays as its reference set states it and PRD/CON-01's test stays as `docs/PRD.md` has it (section 19, "Tolerances").
- **CLM-005** — What neighbouring pieces own, which a builder might take for this piece's. The one capability list (IF-29) itself, the boundary between window and native side (IF-22), holding the open model with its revision, putting on the list each operation, solving and reading results, and making every file act the person asks for in the application core are `DEL-10-01`'s. The operations, their one list (IF-08), applying a change whole, recording its author, request and origin, the assistant's mark on a value, and refusing a change to a kept attribute are `DEL-05-02`'s. Undo, redo and the change history (IF-09) are `DEL-05-03`'s. Each capability that section 15 gives another piece to add through IF-29 is that piece's: `DEL-03-03`, `DEL-03-10`, `DEL-06-01`, `DEL-06-02`, `DEL-06-03`, `DEL-06-04`, `DEL-07-03`, `DEL-08-01`, `DEL-09-01`, `DEL-09-02`, `DEL-09-03` and `DEL-09-04`. The real-window runner and its scripted client are `DEL-01-04`'s. The key in the keychain, the connection to the provider, and the limits on a harness, IF-26 and IF-27, with the harness's own lack of shell, file access and network, are `DEL-11-02`'s. The three harnesses, the choice between them, their install and update through the Engine, each harness completing a tool call, and the later change of the pinned revision are `DEL-11-03`'s. Showing each change as it is made with the assistant's mark, undo of a change or a request from the conversation panel, stopping the assistant, and telling the person why a session ended are `DEL-11-04`'s. Showing the assistant's changes in the window's tables and view is `DEL-10-08`'s. The containment checks of OBJ-012 are `DEL-10-01`'s and `DEL-11-02`'s. The history check over every carried part, and removing the earlier version's code once nothing new depends on it, are `DEL-01-06`'s. The thin path's run is the integration owner's, `PKG-10`'s. The Engine itself, its harnesses and its tool path belong to another project (MOD-20). Sources: section 13; section 14; section 15, Allocation; section 16; section 19; `Deliverables.csv`; `EarlierVersionAccount.csv`.

Not allocated by the decomposition:

- **TBD-001** — Putting on the capability list capabilities that PRD/REQ-070 asks the assistant to have and that section 15 gives no piece of work to add through IF-29: undo and redo (DEL-05-03/TBD-001 and DEL-10-01/TBD-001 state it the same way); reading the setup step's items and totals (DEL-05-05/TBD-002); and writing or changing a rule pack (DEL-08-02/TBD-001). The accepted decomposition does not yet give this act to a piece of work. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. What waits on it here: the part of REQ-002 and AC-002 that concerns these capabilities, and in REQ-003 and AC-005 the undo made through the tool path. Once they are on the list, AC-001 serves them with no change to MOD-21. AC-002 is not passed for them meanwhile, and AC-005 is examined meanwhile with the undo made by the change history's own call (IF-09).
- **TBD-002** — Moving into the tools the call admission and the stop handling of the earlier version's harness session. Account row P-61, "Harness launch and session", is left, "Replaced by the Engine's install, launch and contained session; call admission and stop handling move to the tools", and names DEL-11-03 to do it; section 15 lands DEL-11-03 in MOD-22, MOD-20 and MOD-25 and not in MOD-21, the tools, and this piece's description in `Deliverables.csv` does not name it. The decomposition disagrees with itself here (the account's row P-61 against section 15, Allocation). It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, say which piece does it and in which part; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. No requirement, criterion or check of this scope includes it meanwhile, and REQ-010 does not give it to another piece.

Not settled by the sources, and stated here as such:

- Whether the "scripted client" among this piece's anticipated artifacts
  (`Deliverables.csv`) is DEL-01-04's scripted client or a second one.
  DEL-01-04's scope says the same (DEL-01-04/CLM-004). This scope's checks
  use "the scripted client" and pass whichever it is.
- How the tool path tells one request from another, for a harness and for
  the scripted client. PRD/REQ-071 and IF-25 require each change to be
  recorded for its request; the sources do not say how the request reaches
  the tool endpoint. AC-004 passes however it does.
- Who chooses the Engine revision to pin, and where in the new structure the
  pin is held. Section 19 says it "is chosen when DEL-11-01 starts";
  `execution/PRODUCT_STRUCTURE.md` gives MOD-20 no location ("SWBPIPE holds
  only the pinned revision (IF-24)"). AC-010 examines the pin wherever the
  new structure names the Engine.
- What "newer" means of the pinned revision: later in the Engine's history
  (the earlier pin an ancestor of it), or later in date. AC-010's check
  passes the first outright, and puts the second to the reviewer.
- Whether choosing "what a table of results shows" (PRD/REQ-070) is the
  reading of results with its choices of case, axes, order and filter, or a
  capability of its own on the list. AC-002 is passed by either, as the
  reviewer reads the list.
- Whether a change sent through the tool endpoint names the revision it
  expects (DEL-10-01's scope states the same point). No criterion here
  depends on it.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The tools are served from the one capability list: every capability on the list that the assistant may use is offered at the tool endpoint as a tool from its one declaration there, never declared again; a capability added to the list through IF-29 is offered with no change to MOD-21; a capability not on the list cannot be called. Source: `Deliverables.csv`, DEL-11-01 ("served from the one capability list, so the assistant can do whatever the person can as each capability is added"); section 13, MOD-21; section 14, IF-29 ("Commands and tools are served from the list, never declared again; a capability not on the list cannot be called"); `EarlierVersionAccount.csv`, P-58 ("Generated from the one list of operations"); SOW-143.
- **REQ-002** — The assistant can do whatever the person can with what is open in SWBPIPE: read the model; add, change and delete anything in it; enter engineering data; work through the setup step; define and mark cases; solve; size and select hangers; read results; read, write and evaluate rule packs; use libraries; and choose what a report or a table of results shows. So every capability on the list that acts on what the person has open, and is not a file act, may be used by the assistant and is offered as a tool. A capability that serves one of these activities and is added by a later piece is offered when it is added (REQ-001); those of TBD-001 wait on it. Source: PRD/REQ-070; SOW-143; OBJ-001 to OBJ-006; section 4; section 16 (DEL-11-01, "every capability the assistant may use").
- **REQ-003** — Each tool does what its call asks, on the open model: a change is applied directly, when the call is made, without waiting for approval of each change, and is recorded as the assistant's, for the request it was made in; a read or a solve gives the answer the person gets from the same capability. A change made through a tool can be undone; the undo is made through the tool path once undo is on the list (TBD-001). Source: PRD/REQ-070 ("It acts directly, without waiting for approval of each change"); PRD/REQ-071; section 14, IF-25 ("every change recorded as the assistant's, for its request"); section 16, DEL-11-01 ("a change applied directly, attributed to its request, and undone"); `EarlierVersionAccount.csv`, P-58 ("tools act directly, marked with their author and request, against the native model"); SOW-144; OBJ-016.
- **REQ-004** — The tools reach nothing on the machine but what the person has open in SWBPIPE: the model, its results, and the rule packs and libraries the person has opened. No tool runs a program, and no tool opens, reads or writes a file named or found through a call. Source: PRD/REQ-074; PRD/CON-06 ("SWBPIPE supplies the tools the assistant uses on a model, decides what it may reach"); section 14, IF-25 ("Reaches only what the person has open"); SOW-152; SOW-161.
- **REQ-005** — Acts on files stay with the person. Each file act is refused to the assistant, and its content is prepared instead: the assistant can prepare, through the tools, what a file the person writes will hold, and the person makes the file. The tools make no file. For each kind: an act that writes a file (saving, exporting, printing) is refused with no file made or changed, and what the file would hold can be prepared through the tools, so that the file the person then makes holds it; an act that reads a file (opening, importing) is refused with the model and the file unchanged; deleting is refused with the file left as it was. Source: PRD/REQ-076; SOW-154; section 4; section 14, IF-25 ("makes no file") and IF-29 ("file acts declared for the person only"); section 16, DEL-11-01 ("each file act is refused and its content prepared instead"); `Deliverables.csv`, DEL-11-01.
- **REQ-006** — The assistant can explain the model and its results to the person in words, naming the cases, members and values it refers to. What the tools give for this: every value read through them comes with the name of its case or combination, the label of the member, node or support it belongs to, its quantity and its unit, as the person gives them. Source: PRD/REQ-077; SOW-156; `Deliverables.csv`, DEL-11-01 ("can explain results"); `EarlierVersionAccount.csv`, P-58 (serves PRD/REQ-077).
- **REQ-007** — The tools reach a harness through the Chirality Engine's tool path at the pinned revision, and a scripted client drives them with no harness and no provider. This piece's first check tries whether the scripted client can call them through the Engine's tool path with no harness and no provider (UB-03). If that path cannot be used without a harness, the scripted client calls the tool endpoint (IF-25) directly, and the Engine's path is first shown at DEL-11-03. A harness completing a tool call is shown at DEL-11-03. Source: `Deliverables.csv`, DEL-11-01; PRD/CON-06; section 16 (DEL-11-01's row; the thin path, step 5, and its fallback); section 18, UB-03; section 19 (UB-03, "DEL-11-01's first check tries it"; DL-41, "DEL-11-01 carries the fallback of section 16"); SOW-161.
- **REQ-008** — SWBPIPE pins one revision of the Chirality Engine, newer than the earlier version's, chosen when this piece starts, and changes it deliberately. Source: `Deliverables.csv`, DEL-11-01 ("at a newer pinned revision"); section 14, IF-24 ("SWBPIPE pins one revision and changes it deliberately"); section 15 ("MOD-20 changes (the pinned revision)"; "MOD-20 order: DEL-11-01 > DEL-11-03"); section 19, OI-07; NI-09 (section 7).
- **REQ-009** — Account row P-58 is moved into MOD-21 with its history and changed only there, as the row says (CLM-003); the earlier version's code is not edited where it stands. Row P-58b is written again: a tool call is dispatched on the native side, against the open model there, and the window only shows the change. Source: PRD/CON-07; PRD/CON-10; section 11 ("Adapted: moved with its history, then changed as the row says"; "Written again"); `EarlierVersionAccount.csv`, P-58 and P-58b; the need DEL-01-06 declares on this piece.
- **REQ-010** — DEL-11-01 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-005 belong to `DEL-10-01`, `DEL-05-02`, `DEL-05-03`, `DEL-03-03`, `DEL-03-10`, `DEL-06-01`, `DEL-06-02`, `DEL-06-03`, `DEL-06-04`, `DEL-07-03`, `DEL-08-01`, `DEL-09-01`, `DEL-09-02`, `DEL-09-03`, `DEL-09-04`, `DEL-01-04`, `DEL-11-02`, `DEL-11-03`, `DEL-11-04`, `DEL-10-08`, `DEL-01-06` and the integration owner `PKG-10`; each is cited to its owner in CLM-005. The acts of TBD-001 and TBD-002 are not taken by this piece until they are settled. Source: CLM-005; decomposition section 15, Allocation; section 16; `Deliverables.csv`; `EarlierVersionAccount.csv`.

Acceptance criteria:

- **AC-001** — The tools offered at the tool endpoint are exactly the capabilities on the one capability list whose layers include the assistant tool, each from its declaration on the list; a capability added through IF-29 in a file of its own, with no change to any file of MOD-21, is then offered and can be called with its expected result, and is not offered before it is added; a call naming a tool not on the list is refused with the model unchanged; no capability is declared again in MOD-21 or elsewhere outside the list. Source: REQ-001. Verified by VER-001.
- **AC-002** — Every capability on the list at the reviewed head that is served as a window command and acts on what the person has open, and is not a file act, is offered as a tool; and for each activity PRD/REQ-070 lists, each capability on the list that serves it is offered as a tool, and an activity with no capability on the list yet is named with the piece of work section 15 gives its addition to, or with TBD-001. Source: REQ-002. Verified by VER-002.
- **AC-003** — For every tool offered, a call by the scripted client through the tool path does what it asks, on a model built for it: a change is applied, not refused, and the model then holds what was asked (an added record is present with the values given; a changed field holds the value given; a deleted record is absent); a read or a solve gives the case and place the call names; and the outcome is the one the same capability gives when called as a window command with the same arguments on an identical model. Source: REQ-003; REQ-002. Verified by VER-003.
- **AC-004** — Each change made through a tool is in the model as soon as its call returns, with no approval, acceptance or other act of the person; it is recorded as the assistant's, whatever the call's arguments say of its author, and for the request it was made in; the changes of two requests are recorded each with its own request, and a change the person makes between them is recorded as the person's. Source: REQ-003. Verified by VER-004.
- **AC-005** — A change made through a tool, and recorded as the assistant's, is undone: the model is then as it was before that change, and an earlier change stands. Through the tool path once undo is on the list (TBD-001); meanwhile by the change history's own call (IF-09). Source: REQ-003. Verified by VER-005.
- **AC-006** — No file act is offered as a tool, and a call naming one is refused: for an act that writes a file, no file is made or changed, and what the file would hold can be prepared through the tools, and the file the person then makes holds it; for an act that reads a file, the model and the file are unchanged; for deleting, the file is left as it was; this holds for each of the six kinds PRD/REQ-076 names and for every file act on the list at the reviewed head; and across the scripted client's whole session no file is made, changed or removed except what SWBPIPE itself keeps for crash recovery and backups (PRD/REQ-081). Source: REQ-005. Verified by VER-006.
- **AC-007** — The tools give nothing of anything the person has not opened: a call naming, by its path or its name, a model file that is not open or any other file on the machine is refused or answered without any of its content, for every tool and every argument of a call that takes text; once the person opens that model, the same read through the tools gives its content; no tool runs a program or opens a file named or found through a call. Source: REQ-004. Verified by VER-007.
- **AC-008** — Every value of the model and its results read through the tools comes with the name of its case or combination, the label of its member, node or support, its quantity and its unit, each as the person gave or reads them. Source: REQ-006. Verified by VER-008.
- **AC-009** — With no harness on the machine, no provider key, and no outbound connection but loopback, the scripted client calls the tools through the Chirality Engine's tool path at the pinned revision; or, if that path cannot be used without a harness, it calls the tool endpoint directly, and the pull request records the attempt and what prevented it. Source: REQ-007. Verified by VER-009.
- **AC-010** — Every manifest and lockfile of the new structure that names the Chirality Engine names one and the same revision, as a full commit and not a branch, tag or range; the pull request names it; and it is newer than `9f2e3906628793b84bc79c06a1f4ad7e28ea328c`. Source: REQ-008. Verified by VER-010.
- **AC-011** — Each of the six files of account row P-58 at `a47e75ffc9` (CLM-003) is reached by `git log --follow` from a file in the new structure, and each was moved, not written afresh, before it was changed. Source: REQ-009. Verified by VER-011.
- **AC-012** — A tool call is dispatched and completed on the native side: the scripted client's whole session of VER-003 completes with no window process running, and no code of the window takes part in a tool call. Source: REQ-009. Verified by VER-012.
- **AC-013** — The work contains no act that REQ-010 assigns to another piece of work, nor the acts of TBD-001 and TBD-002. Source: REQ-010; CLM-005. Verified by VER-013.

## Production and Verification Method — Praxeology

Choices that define the product:

- The tools are not a second list. They are served from the one capability
  list, so a capability added to it reaches the assistant with no change to
  MOD-21 (IF-29; P-58).
- The earlier catalogue and dispatch are moved with their history and then
  adapted, not written again (PRD/CON-10; P-58). The window's part of a tool
  call is written again on the native side (P-58b).
- Whether a change applies depends on what it does to the model, never on
  who makes it; the operations are the same for the person and the
  assistant (PRD/REQ-070; DEL-05-02's scope).
- This piece is high consequence (MOD-21, section 13): it sets what the
  assistant may reach and what crosses a trust boundary. Under `AGENTS.md`
  ("Verification"), its author adds VER-004, VER-006 and VER-007 as the
  targeted regression check, and the reviewer runs them at the reviewed head
  as the decisive comparison.
- The checks are cheap and run on every change (section 16, "Cheap": yes).
  What they observe: tool calls and the change history (section 16). The
  scripted client's session runs against a native session, with a test
  client in the window's place where a check compares with the window
  command layer.

Verification:

- **VER-001** — Executable check (observes the tools the endpoint offers against the list's assistant layer, both ways, and the outcome of calls) and Judgment by the independent reviewer (reads MOD-21 and the product for a capability or tool declared outside the list): the offered set equals the assistant layer; a synthetic capability with a known answer is not offered, then is added through IF-29 in a test file with no file of MOD-21 changed, then is offered and called and gives its answer; a call naming a tool on no list is refused and the model's revision is unchanged.
- **VER-002** — Executable check (observes the window-command layer and the tool layer of the list at the head) and Judgment by the independent reviewer (reads the list against PRD/REQ-070's eleven activities and section 15's additions through IF-29): every window command that is not offered as a tool is either declared a file act or named in the pull request as not acting on what the person has open, and the reviewer confirms each against PRD/REQ-070, PRD/REQ-073 and PRD/REQ-076; for each activity the reviewer names the capability offered for it, or the piece of work section 15 gives its addition to, or TBD-001.
- **VER-003** — Executable check (observes each tool's outcome on a model built for it, against the outcome of the same capability called as a window command with the same arguments on an identical model): the model is the cantilever of the thin path with two load cases of different force and labels the check gives; every tool offered at the head is called through the tool path; a change must be applied and not refused, and the model then holds what was asked, by its kind (added, changed or deleted), read through the window's layer; a read names the case and place the call named, at the tip and at the anchor, and differs from the other case's; models are compared without their authorship records; a tool offered for which the check has no call fails by name.
- **VER-004** — Executable check (observes the model through the window's layer after each tool call, and the change history): in request A two changes and in request B one change are made through the tool path, with a change made by the person as a window command between them, and one of A's calls carries an argument naming the person as its author; each tool change is read in the model before any further call or act; the history shows A's two changes as the assistant's under one request, B's under another, and the person's change as the person's.
- **VER-005** — Executable check (observes the model before and after the undo): two changes are made through the tool path and the second is undone, through the tool path once undo is on the list and meanwhile by the change history's own call (IF-09); the model after the undo must equal the model before the second change and differ from the model before the first.
- **VER-006** — Executable check (observes calls, the model, and a listing with contents of a watched directory tree: a temporary home, the working directory and the fixture's folder, before and after) and Judgment by the independent reviewer (confirms that each file left in the tree is crash-recovery data or a backup SWBPIPE keeps): for each of the six kinds of PRD/REQ-076 a synthetic file act is added through IF-29 for the person only, with a synthetic preparation capability for each writing kind, and with every file act on the list at the head each is checked not offered and its call refused, with the kind's postcondition; as control the person's window command for each act makes, reads or removes its file; for saving the model file the assistant's changes are in the file the person then saves, and for each writing synthetic the file the person makes equals what the preparation gave.
- **VER-007** — Executable check (observes every tool's answers for a sentinel text) and Judgment by the independent reviewer (reads MOD-21 for any call that starts a program or opens a file): a model file holding a unique sentinel text, not open, and a plain file holding a second one, sit in the fixture's folder; every tool is called with each one's path, and the model's name, in every argument that takes text; neither sentinel appears in any answer; as control the person opens the model and a read through the tools then gives its sentinel.
- **VER-008** — Executable check (observes the names that come with each value read through the tools, against the labels the fixture gave; a proxy, since the explanation in words needs a harness and is not observed here): on the model of VER-003, with case names and member, node and support labels chosen by the check and unlike any identity SWBPIPE assigns, each value read names its case or combination, its member, node or support by those labels, its quantity and its unit.
- **VER-009** — Executable check (observes the environment, which endpoint the scripted client's calls reach, the Engine revision that endpoint runs at against the pin of AC-010, and that the calls reach the tools) and Judgment by the independent reviewer (reproduces the attempt at the pinned revision where the fallback is taken): the check confirms no harness executable is installed or started, no provider key is in the keychain, and only loopback connections are allowed; it reports the route; as control, with the tools not served the client's call fails.
- **VER-010** — Executable check (observes every manifest and lockfile of the new structure that names the Engine's repository or packages, found by searching the whole new structure) and Judgment by the independent reviewer (judges "newer" where the earlier pin is not an ancestor): one revision, a full commit, named in the pull request; in the Engine's history the check tests whether `9f2e3906628793b84bc79c06a1f4ad7e28ea328c` is an ancestor of it and differs from it, and otherwise reports both commits' dates; as control a throwaway copy naming a second revision fails.
- **VER-011** — Executable check (observes Git history) and Judgment by the independent reviewer (reads each move commit's diff): for each of the six paths of row P-58 at `a47e75ffc9`, taken from the account and not from the new structure, `git log --follow` from a file in the new structure reaches it, and the commit that first places it in the new structure records it as a rename; as control, a throwaway copy in which one of them is replaced by a copy with no history fails by name.
- **VER-012** — Executable check (observes the processes running during VER-003's session) and Judgment by the independent reviewer (reads MOD-21 for any dependency on window code): VER-003's session runs in a native session, and the check confirms no window process ran during it.
- **VER-013** — Judgment by the independent reviewer of the pull request, who examines the diff against REQ-010 and CLM-005 and names any act that belongs to another piece of work or to TBD-001 or TBD-002.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is one declaration: each capability declared once, on the one list, and served to the assistant from there, so that what the assistant can do grows with what SWBPIPE can do and needs no code of its own to keep up; less code in MOD-21, and none that names a capability, is better. That may never be gained by the assistant reaching anything the person has not opened, making a file, or making a change that is not recorded as its own for its request.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001, OBJ-002, OBJ-003, OBJ-004, OBJ-005, OBJ-006 | REQ-001, CLM-001 | AC-001 | VER-001 | A hand-declared set of tools that matches today's list fails the synthetic addition, which is not on the list until the check adds it; the control is that it is not offered before. A server that offers person-only entries, or extra hand-made tools, fails the two-way comparison. A tool declared outside the list but also served from it passes the comparison; the reviewer's reading finds it. |
| OUT-001 | OBJ-001, OBJ-002, OBJ-003, OBJ-004, OBJ-005, OBJ-006 | REQ-002, CLM-002, TBD-001 | AC-002 | VER-002 | A capability left out of the assistant layer only fails the layer comparison. A capability missing from the list for both layers agrees with itself there; the reviewer's reading from PRD/REQ-070's own list of activities finds it. Exemptions the pull request names are each confirmed by the reviewer against the PRD, so a capability excused as "not on what is open" is not passed on the author's word. The capabilities of TBD-001 cannot be examined until it is settled and are not passed meanwhile. |
| OUT-001 | OBJ-001, OBJ-005 | REQ-003, REQ-002 | AC-003 | VER-003 | A tool that answers without acting leaves the model unchanged and fails; a tool refused through both layers fails, because the change must be applied. Two cases of different force, read at two places, fail a read that returns the wrong case or place. A tool with no call in the check fails by name, so a tool added later cannot pass unexamined. The person's layer is the comparison, after the result is shown to be the one asked for. |
| OUT-001 | OBJ-005, OBJ-016 | REQ-003 | AC-004 | VER-004 | A change held for approval, or applied only on a later call, is not in the model when read and fails. Marking every change as the assistant's fails on the person's change; one request for every change fails on B; taking the author from the arguments fails on the call that names the person. This is a targeted regression check under `AGENTS.md`. |
| OUT-001 | OBJ-005 | REQ-003, TBD-001 | AC-005 | VER-005 | An undo that does nothing leaves the model unequal to its state before the second change; an undo of everything makes it equal to the state before the first; both fail. Through the tool path it cannot be examined until TBD-001 is settled, and that part is not passed meanwhile. |
| OUT-001 | OBJ-005, OBJ-012 | REQ-005 | AC-006 | VER-006 | The kinds come from PRD/REQ-076, not from the list, so a kind with no file act on the list yet is still examined through its synthetic act. A file act offered as a tool fails, as does one refused after writing its file, which the directory listing shows. A refusal caused by a broken act is caught by the person's control. Content prepared but not what the person's file holds fails the equality. This is a targeted regression check under `AGENTS.md`. |
| OUT-001 | OBJ-012 | REQ-004 | AC-007 | VER-007 | A tool that reads a file by a path or name in its arguments returns its sentinel and fails. The control shows the check finds the sentinel when it is reachable, so a check blind to it cannot pass. A tool that reads a file and returns no content is not seen by the executable part; the reviewer's reading finds it. This is a targeted regression check under `AGENTS.md`. |
| OUT-001 | OBJ-005 | REQ-006 | AC-008 | VER-008 | Labels unlike any assigned identity fail a tool that names values by identity or position. It observes a proxy: whether the assistant explains in words is not observed without a harness. |
| OUT-001 | OBJ-005 | REQ-007, CLM-002 | AC-009 | VER-009 | A client that reaches a harness or a provider fails the environment check. A route reported as the Engine's that goes elsewhere is found by the endpoint observed. A fallback taken without cause is found by the reviewer's own attempt at the pinned revision, so the route is not passed on the author's report. The control shows the check depends on the tools being served. |
| OUT-002 | OBJ-005 | REQ-008, CLM-001 | AC-010 | VER-010 | The manifests come from a search of the whole new structure, so a second place naming another revision fails; a branch or range fails; the earlier revision itself fails. The control shows a second revision is caught. Where "newer" is read by date, the reviewer judges it. |
| OUT-001 | OBJ-005 | REQ-009, CLM-003 | AC-011 | VER-011 | The six paths come from the account, so moving one file and writing the rest afresh fails by file; the control shows a file with no history fails. A move commit that also rewrites a file is found by the reviewer. |
| OUT-001 | OBJ-005 | REQ-009, CLM-003 | AC-012 | VER-012 | A dispatch that goes through the window fails with no window process running. A window dependency in MOD-21 that VER-003's calls do not exercise is found by the reviewer. |
| OUT-003 | OBJ-005 | REQ-010, CLM-005, TBD-001, TBD-002 | AC-013 | VER-013 | The owners come from decomposition sections 13 to 16 and the registers. A diff that writes another piece's act, or takes TBD-001's or TBD-002's, fails review. |
