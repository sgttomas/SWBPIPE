---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-05-02
package_id: PKG-05
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-143, SOW-144, SOW-145, SOW-147, SOW-202, SOW-207, SOW-208]
package_objective_refs: [OBJ-001, OBJ-002, OBJ-003, OBJ-004, OBJ-005, OBJ-006, OBJ-011, OBJ-016, OBJ-017]
---

# One list of operations, acting directly

## Purpose and Objective Traceability

Everything that changes a model, whether the person or the assistant makes
the change, goes through one list of operations. The person and the assistant
use the same operations, and both apply directly. Each change records who made
it, which request it was made for, and where each of its values came from.
SWBPIPE then supplies nothing silently, and the person can see and undo what
the assistant did. This piece of work moves the earlier version's operation
engine into the new structure with its history. It declares each operation
once, takes out the approval queue's hold on every change, and removes the
refusals that kept the assistant from doing what the person can.

The allocation is the DEL-05-02 row of `execution/_Decomposition/Deliverables.csv`
in area of work PKG-05, "The model and how it is changed". Its size is L,
kept whole (`ContextBudgetQA.csv`). Its phase is 2, the thin path. It is one
of the pieces the thin end-to-end path runs through
(`DECOMPOSITION.md` §16), whose step 5 builds the model through SWBPIPE's
tools.

| Scope item | What this piece of work contributes | Objectives | PRD |
|---|---|---|---|
| SOW-143 | One list of operations that add, change and delete anything in the model, the same for the person and the assistant, with no operation refused or changed because of who calls it. Serving the operations as the assistant's tools belongs to DEL-11-01. | OBJ-001 to OBJ-006 | `docs/PRD.md` §4.8, PRD/REQ-070; §3 E |
| SOW-144 | A change, or a batch of changes, applies directly, with no approval to wait for. | OBJ-005, OBJ-016 | PRD/REQ-070 |
| SOW-145 | Each change records the assistant as its author when the assistant made it. Showing the change as it is made belongs to DEL-11-04. | OBJ-005 | PRD/REQ-071; §3 E |
| SOW-147 | A value the assistant entered keeps its origin, "entered by the assistant", until the person changes or confirms it. Showing the mark belongs to DEL-11-04. | OBJ-005, OBJ-011 | PRD/REQ-071 |
| SOW-202 | The operations are moved into the new structure with their history, and are changed only there. | OBJ-017 | PRD/CON-07; PRD/CON-10 |
| SOW-207 | Each refusal the earlier engine made against a requirement is taken out: a change waiting for approval, and the assistant barred from entering values only the person was allowed to enter. | OBJ-016 | PRD/CON-09 |
| SOW-208 | The operations that change a model are adapted, not started over. | OBJ-017 | PRD/CON-10 |

How the objectives rest on this piece of work: OBJ-001 to OBJ-006 hold only
when the work can be done by the person or by the assistant
(`DECOMPOSITION.md` §4, PRD/REQ-070). This piece supplies the operations both
of them use. OBJ-011 needs a value the assistant entered to stay marked, and
needs no value to enter silently: here, every value carries its origin.
OBJ-016 needs the overturned refusals shown happening. OBJ-017 needs what
works carried with its history.

One more obligation is not among this piece's scope items. PRD/REQ-066 says
an attribute a PCF file gives "cannot be changed" (SOW-234), and every change
passes through the operations, so the operations refuse such a change. Which
part holds this rule was settled by Agent 0, and the follow-up to the
decomposition records it. It serves OBJ-004.

## Deliverable Definition — Ontology

Terms, in the decomposition's words (`DECOMPOSITION.md` §3, §13, §14):

- An **operation** is a declared kind of change to the model: adding,
  changing or deleting something in it (PRD/REQ-070).
- **The one list of operations** is IF-08, the published entry of MOD-09,
  operations and history. It is an extension point: other work adds
  operations to it in files of its own.
- A **change** is one application of an operation. A **batch** is several
  changes applied as one, whole or not at all.
- The **author** of a change is the person or the assistant. The
  **request** is the one the change was made for (PRD/REQ-071; IF-08).
- The **origin** of a value is where it came from. It is one of the six that
  the `Deliverables.csv` description names: entered; carried from the row
  above; proposed; from a library file and version; imported; or entered by
  the assistant until confirmed. "Imported" covers the values PRD/REQ-066
  enters from a PCF file and marks as from the file: a bend radius the file
  states as a length (SOW-227), and the four values the file states in their
  own entries (SOW-232).
- A **kept attribute** is anything a PCF file says of a line, a component or
  a support beyond the layout and those four values. It is kept as the file
  wrote it, cannot be changed, and is not interpreted (PRD/REQ-066;
  SOW-234; `DECOMPOSITION.md` §3).
- **The approval queue** is the earlier version's route through which every
  change waited for a person to accept it. It carried the person's own batches
  as well as the assistant's proposals (`DECOMPOSITION.md` §5, "Where a kept
  part shares a location with something not carried"). PRD/CON-10 does not
  carry it.

Outputs:

- **OUT-001** — The operations, moved from `core/model_operations/operation_applier/` into MOD-09, operations and history, at the planned location `product/crates/operations/`, with their history, and adapted as the accepted account's row P-22 states. Serves SOW-202, SOW-208.
- **OUT-002** — IF-08, the one list of operations, defined by this piece of work: "Declared once; applied whole or not at all; each change records author, request and the origin of its values" (`DECOMPOSITION.md` §14). Its operations refuse a change to a kept attribute. Serves SOW-143, SOW-144, and SOW-234 for the refusal.
- **OUT-003** — The record, kept natively, of each change's author and request and of the origin of each value it enters. This is the earlier version's recording of who made a change, written again (account row P-25b). Serves SOW-145, SOW-147.
- **OUT-004** — Direct application with the approval queue separated out. The person's batches and the assistant's changes apply directly through the native operations. The queue's acceptance requirement and the refusals against the assistant are gone. Serves SOW-144, SOW-207.
- **OUT-005** — MOD-09's dependencies, set at the move: the dependency on the report-standing crate, which is left, is detached, together with the result-reader exports that use it; the test that uses the rules (MOD-12) is detached; library apply and the test that uses library import remain only as the recorded departures D-7 and D-9. Serves SOW-202, SOW-208.

Claims that define the piece of work and its boundary:

- **CLM-001** — Where the work lands (`DECOMPOSITION.md` §13 to §15). This piece adds MOD-09, operations and history, and defines IF-08. MOD-09 depends on MOD-01, units; MOD-02, model records; MOD-03, the solver kernel; and MOD-07, case solving. It is marked high consequence. DEL-03-01 first adds the parts MOD-09 depends on. In MOD-09's order this piece comes first: DEL-05-02 > DEL-05-03 > DEL-10-09 > DEL-06-03. The work does not change MOD-02 to MOD-07, the solve process, the project file or hanger sizing, so PRD/CON-01's comparison does not travel with it (§15, "CON-01 travels with consequence"). It sets no numerical tolerance, and no reference set's criterion bears on it.
- **CLM-002** — What waits on this piece of work (`DECOMPOSITION.md` §11, §13, §15, §20; `EarlierVersionAccount.csv`). DEL-05-03, undo and redo, comes next in MOD-09's order and defines IF-09, the change history. DEL-10-09 follows in phase 2: once the operation engine moves, the window's browser copy of the core stops building, and the window cannot apply an edit until DEL-10-09 answers it natively. DEL-06-03 moves library apply out to MOD-11, libraries, and so removes departure D-7. Among the libraries' tests it also moves the operations test that uses library import, removing departure D-9. DEL-08-01 restores among the rules' tests the vocabulary test this piece detaches. DEL-10-08 moves the window's callers of the queue to direct application, then leaves the queue screens. DEL-11-01 serves the assistant's tools, generated from the one list (account row P-58). These add operations through IF-08: DEL-03-03, DEL-03-05, DEL-03-06, DEL-03-07, DEL-03-10, DEL-04-01, DEL-04-03, DEL-05-04 and DEL-05-05.
- **CLM-003** — What neighbouring pieces own:
  - `DEL-05-01`: the model's records (IF-02), including the fields that hold a value's source and a default, and the field for a kept attribute, defined as kept and unchangeable.
  - `DEL-05-03`: undo, redo and the change history, with one request's changes undone together (IF-09).
  - `DEL-05-04`: the operations that change many things at once, choosing what a change applies to by a kept attribute, and showing in its own check that a find-and-change leaves the attribute unchanged.
  - `DEL-10-04`: reading a kept attribute in the table that lists the model by kind and through the tool path, and showing in its own check that a change to it there is refused. The refusal itself is this piece's (REQ-013).
  - The operations each adds through IF-08: `DEL-03-03`, `DEL-03-05`, `DEL-03-06`, `DEL-03-07`, `DEL-03-10`, `DEL-04-01`, `DEL-04-03`, `DEL-05-05`.
  - `DEL-10-01`: holding the open model in the application with its revision, refusing an operation sent against a stale revision, and the one capability list (IF-29), from which the window's commands and the assistant's tools are served.
  - `DEL-10-08`: the window's callers of the queue, the operation routing in the window, and the queue screens.
  - `DEL-10-09`: the browser build of the operation engine and its loaders, and native answers to what the window computed with it.
  - `DEL-11-01`: the assistant's tools and their endpoint (IF-25), which mark each change as the assistant's for its request.
  - `DEL-11-04`: showing each change as it is made, with the assistant's mark.
  - `DEL-06-03`: library apply and library files.
  - `DEL-08-01`: the rules and their vocabulary test.
  - `DEL-07-01`: reading results, and the support-state tags written again in place of the report-standing crate.
  - `DEL-10-02`: carrying values from the row above in the layout table.
  - `DEL-09-02`: bringing in imported values from a CAEPIPE model; `DEL-09-04` from a PCF file, with the values marked as from the file and the kept attributes.
  - `DEL-01-03`: the build's order check, which honours a recorded departure.
  - `DEL-01-06`: removing what is left of the earlier version, including the operation helpers (account row P-23) and the constraint, equipment-interface and assumption records, which are left with their operations (account row P-30; `DECOMPOSITION.md` §21, DL-22).

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Each operation is declared once, in the one list (IF-08). The operations are served from that declaration, and no operation is declared a second time anywhere else. Source: IF-08; `Deliverables.csv` DEL-05-02 ("declared once"); account row P-22 ("one declared list of operations").
- **REQ-002** — The list holds every kind of change the earlier engine accepts at `a47e75ffc9`. Those kinds are named in `check_kinds` in `src/lib.rs` (lines 3032 to 3069) and in the change kinds of `model_data_authoring.rs`, `model_settings_authoring.rs`, `project_units_authoring.rs` and `condition_set_authoring.rs`, 55 in all. The exception is the 9 operations on constraint, equipment-interface and assumption records. The decomposition leaves those records "with their operations" (DL-22; account row P-30), so the list holds none of them. Source: SOW-208; account rows P-22 and P-30; OBJ-017; `DECOMPOSITION.md` §21, DL-22.
- **REQ-003** — Other work adds an operation through IF-08 in files of its own. The addition needs no change to the operations already on the list. Source: `DECOMPOSITION.md` §3 ("extension point") and §15 ("the piece of work that defines it shows a second, synthetic addition in its own check").
- **REQ-004** — A change applies directly, and a batch applies whole or not at all: if any of its operations is refused, the model is left as it was. Nothing in MOD-09 requires, waits for or records a person's acceptance of a change. The required user-acceptance marker goes (`atomic_batch.rs:429-431` and the outcome's `requires_user_acceptance` at `src/lib.rs:2911`, at `a47e75ffc9`). The person's own batches and single changes apply through the same direct route as the assistant's. Checking an operation without applying it stays available: a form's own preview before a reconnect or a bend insertion uses it, and it is not an approval. Source: SOW-144; PRD/REQ-070; IF-08; account row P-22; `DECOMPOSITION.md` §11 (the approval queue is separated by DEL-05-02, direct apply, native) and §21, DL-23.
- **REQ-005** — Each change records its author (the person or the assistant), the request it was made for, and, for each value it enters, one of the six origins: entered; carried from the row above; proposed; from a library file and version; imported; or entered by the assistant until confirmed. "Imported" includes the values PRD/REQ-066 marks as from the file. The record is kept natively. Source: IF-08; `Deliverables.csv` DEL-05-02; SOW-145; PRD/REQ-071; account row P-25b; PRD/REQ-066, SOW-227 and SOW-232 (the values marked as from the file).
- **REQ-006** — A value the assistant entered keeps the origin "entered by the assistant" until the person changes it or confirms it. Nothing else removes that origin, including a further change by the assistant. The person can confirm such a value by an operation of the list. Source: SOW-147; PRD/REQ-071; MOD-09 ("the one list of operations that change a model").
- **REQ-007** — An edit by any operation leaves the identity of what it edits unchanged. Source: PRD/REQ-008; IF-02 ("Identities never change through edits"); `DECOMPOSITION.md` §16, DEL-05-02 ("identity unchanged through an edit").
- **REQ-008** — The assistant can make, through the list, every change the person can. No operation is refused, or gives a different result, because of who calls it; only the recorded author and origin differ. An operation may still be refused for what the change would do to the model, such as a change to a kept attribute (REQ-013). Such a refusal applies to the person and the assistant alike. The refusals the earlier engine and its window made against this go:
  - the bar on an assistant-authored operation writing the bend flexibility factor k, a SIF, or another component modifier or its source (`src/lib.rs:1724-1759` at `a47e75ffc9`), on every route it covered, library apply among them;
  - the refusal of a value only the person may enter, in operations the window stamped as the assistant's (`apps/desktop/src/services/operationAuthorship.ts`, account row P-25b).

  Source: SOW-143; SOW-207; PRD/REQ-070; PRD/REQ-002 (engineering data comes from the person, "or from the assistant at the person's request"); PRD/CON-09; account rows P-22 and P-25b; OBJ-016.
- **REQ-009** — Operations act on the open model held natively, not on a model document passed in with every call. Source: account row P-22 ("Holds the open model instead of receiving it with every call").
- **REQ-010** — The moved code is moved with its history and changed only in the new structure. The earlier version's code is not edited where it stands. Source: SOW-202; PRD/CON-07; account row P-22.
- **REQ-011** — MOD-09 does not depend on the report-standing crate. The result-reader exports go from the operations. These are the retained-precision, numerical-health, reader dispatch, report-standing, validation, transport, row-semantics and recorded-run readers, at `src/lib.rs:990-1170` at `a47e75ffc9`, which include the uses of report standing at lines 1027 and 1075-1082. The operations' test that uses the rules (the rule-pack checksum vocabulary in `document_validator_tests.rs:294`) is detached at the move. Library apply (`src/library_apply.rs`) stays in MOD-09 only as departure D-7, and the test that uses library import (`document_validator_tests.rs:293`) only as departure D-9, both until DEL-06-03. Source: `DECOMPOSITION.md` §13, D-7 and D-9; §21, DL-40; account row P-22 ("the result-reader exports go"); `Deliverables.csv` DEL-05-02.
- **REQ-012** — This piece of work shall perform no act owned by another deliverable. Each act and its owner is named in CLM-003: the model's records; undo, redo and the change history; the operations other pieces add; holding the open model with its revision and the capability list; the window's callers, routing and queue screens; the browser build and its native replacements; the assistant's tools and their endpoint; showing changes and the assistant's mark; library apply and library files; the rules' tests; reading results; carrying values in the layout table; importing models and layouts; the build's order check; and removing what is left of the earlier version. Source: CLM-003; `DECOMPOSITION.md` §15.
- **REQ-013** — Every operation on the list, including one added later through IF-08, refuses a change to a kept attribute. The refusal applies whoever makes the change, the person and the assistant alike, and it leaves the model as it was. The refusal is for what the change would do, not for who makes it. A change to anything else on the same line, component or support is not refused because the attribute is there, since the person can choose by the attribute what a change applies to. Source: PRD/REQ-066 ("kept with it as the file wrote it and cannot be changed"); SOW-234; which part holds the rule: settled by Agent 0; the follow-up to the decomposition records it.

- **AC-001** — Every operation on the list is declared exactly once, in IF-08, and a test caller is served each operation from that declaration. Verified by VER-001.
- **AC-002** — The list holds each of the 55 change kinds the earlier engine accepts at `a47e75ffc9`, as named in REQ-002, except the operations on constraint, equipment-interface and assumption records. It holds none of those. Verified by VER-002.
- **AC-003** — A synthetic second operation, added through IF-08 in a file of its own, is declared, served and applied with no change to the operations already on the list. Verified by VER-003.
- **AC-004** — A batch with one refused operation leaves the model exactly as it was. A batch with none refused applies every change. A single change by the person and one by the assistant each apply directly, with no acceptance asked for, read or recorded. An operation can still be checked without being applied. Verified by VER-004.
- **AC-005** — For each of the six origins, a change records its author, its request and that origin for the value it enters, for a change by the person and for one by the assistant. Verified by VER-005.
- **AC-006** — A value the assistant entered still has the origin "entered by the assistant" after other changes, including a further change by the assistant. It loses that origin when the person changes it, and when the person confirms it. Verified by VER-006.
- **AC-007** — After an edit by each operation on the list, the identity of what it edited is unchanged. Verified by VER-007.
- **AC-008** — Each operation on the list, applied once as the person and once as the assistant to the same model, gives the same model, apart from the recorded author and origin. This includes writing k, a SIF and another component modifier and its source, directly and through library apply. It also includes a change carrying a value that only the person could enter before. Verified by VER-008.
- **AC-009** — The operations live at `product/crates/operations/`, and the history of each moved file reaches its location under `core/model_operations/operation_applier/` at `a47e75ffc9`. Each file there at `a47e75ffc9` has either been moved or is unchanged: none was edited where it stood. Verified by VER-009.
- **AC-010** — MOD-09 builds with no dependency on the report-standing crate and no test dependency on the rules. It holds no result-reader export. Library apply and the library-import test are present only as the recorded departures D-7 and D-9, which the build's order check honours. Verified by VER-010.
- **AC-011** — An operation is applied to the open model held natively, with no model document passed in the call. Verified by VER-011.
- **AC-012** — The work contains none of the acts CLM-003 assigns to another piece of work. Verified by VER-012.
- **AC-013** — On a model whose records carry a kept attribute, every operation on the list that can address it refuses a change to that attribute. This includes the synthetic operation of AC-003, and the refusal holds when the change comes from the person, from the assistant, or inside a batch. Each refusal leaves the model exactly as it was. A change to another value of the same record applies, and leaves the attribute as the file wrote it. Verified by VER-013.

## Production and Verification Method — Praxeology

Choices that define the product:

- The earlier engine is moved with its history and then adapted; it is not
  written again (PRD/CON-10; account row P-22). Recording who made a change is
  written again natively (account row P-25b).
- Whether a change applies depends on what it does to the model, never on
  who makes it (PRD/REQ-070).
- This piece of work removes permissions: the earlier engine refused the
  assistant certain values and held every change for approval. Under
  `AGENTS.md` ("Verification"), its author adds VER-008 as the targeted
  regression check. The reviewer runs VER-008, and VER-004's direct-apply
  cases, at the reviewed head as the decisive comparison.
- The check is cheap and runs on every change (`DECOMPOSITION.md` §16). What
  it observes is the operation tests.

- **VER-001** — Executable check (observes the operation tests' test caller and the list): each operation is obtained from its one declaration in IF-08. A search of the product for each operation's kind name finds it declared nowhere else.
- **VER-002** — Comparison with a named reference (the change kinds accepted at `a47e75ffc9` by `check_kinds` in `core/model_operations/operation_applier/src/lib.rs` and by the four authoring modules named in REQ-002, less P-30's records): each of the 46 kinds that remain is on the list, and none of the 9 on P-30's records is on it.
- **VER-003** — Executable check (observes a synthetic operation added in its own file): it is declared, served to the test caller and applied, and the diff touches no file of an existing operation.
- **VER-004** — Executable check (observes the model before and after, and the inputs each call reads): a batch with one operation built to be refused leaves the model byte-identical. A batch with none refused applies all its changes. A person's change and an assistant's change apply with no acceptance input. A check without applying returns its finding and leaves the model unchanged.
- **VER-005** — Executable check (observes the change record): one test change for each of the six origins of REQ-005, made once by the person and once by the assistant, records the author, the request and the origin the test sets.
- **VER-006** — Executable check (observes a value's origin across a sequence of changes): it stays "entered by the assistant" through other changes and a further change by the assistant, and loses it after the person changes it and, separately, after the person confirms it.
- **VER-007** — Executable check (observes identities before and after): for each operation on the list, the identity of every record it edits is unchanged by the edit.
- **VER-008** — Executable check (observes the model and the change record, with the person's application as the expected model): each operation on the list, including writes of k, a SIF and another component modifier and its source, directly and through library apply, gives the same model as the assistant as it does as the person, apart from author and origin.
- **VER-009** — Executable check (observes Git history and the tree): `git log --follow` on each moved file reaches its path at `a47e75ffc9`. In the move commit, each file under `core/model_operations/operation_applier/` is a rename with no content change, or is left unchanged.
- **VER-010** — Executable check (observes MOD-09's build graph and its exports): the build and DEL-01-03's order check pass with no dependency on the report-standing crate or test dependency on the rules. Removing D-7 or D-9 from the recorded departures makes the order check fail. No result-reader export is present.
- **VER-011** — Executable check (observes the call surface of IF-08): no call that applies or checks an operation takes a model document.
- **VER-012** — Judgment by the reviewer of the pull request (an agent that did not write it): reads the diff against CLM-003 and names any act there assigned to another piece of work.
- **VER-013** — Executable check (observes the model and each outcome, on test records carrying a kept attribute, no importer needed): each operation on the list that can address the attribute, the synthetic one of VER-003 included, is applied to change it as the person, as the assistant and inside a batch. Each is refused and the model is byte-identical. A change to another value of the same record applies, and the attribute is byte-identical to what the record held.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is fewer places where an operation is named, and less code in MOD-09 than was moved: the acceptance marker, the bar on the assistant, the result-reader exports and the report-standing dependency go. That may never be traded for an operation applied in part, or a change that loses its author, request or origin, or an identity that changes through an edit.
- **AX-002** — Better is the person and the assistant differing in nothing but the recorded author and origin. That may never be gained by dropping a check that refuses an operation for what it would do to the model. Such a check applies equally whoever makes the change.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-002 | OBJ-001, OBJ-002, OBJ-003, OBJ-004, OBJ-005, OBJ-006 | REQ-001, CLM-001 | AC-001 | VER-001 | The test caller alone cannot show "declared once"; the search for a second declaration can. A list served correctly while a kind is declared again elsewhere fails the search. |
| OUT-001 | OBJ-017 | REQ-002, CLM-003 | AC-002 | VER-002 | The population comes from the earlier engine at `a47e75ffc9` and the account, not from the new list. A kind missing from the list fails, and so does a P-30 kind present in it. |
| OUT-002 | OBJ-001, OBJ-005 | REQ-003, CLM-002 | AC-003 | VER-003 | An extension point that needs an edit to existing operations to accept the addition fails on the diff. |
| OUT-004 | OBJ-005, OBJ-016 | REQ-004 | AC-004 | VER-004 | A partial batch fails the byte comparison. A route that still asks for or records acceptance fails on the inputs read. Removing the check-only mode fails its case. |
| OUT-003 | OBJ-005, OBJ-011 | REQ-005 | AC-005 | VER-005 | The six origins come from `Deliverables.csv`, not from the record's own type. A missing origin or author fails its case. |
| OUT-003 | OBJ-005, OBJ-011 | REQ-006 | AC-006 | VER-006 | A mark cleared by the assistant's own change, or kept after the person confirms, fails the sequence. |
| OUT-002 | OBJ-001 | REQ-007 | AC-007 | VER-007 | Each operation on the list is exercised. An operation that re-creates a record under a new identity fails. |
| OUT-004 | OBJ-001, OBJ-005, OBJ-016 | REQ-008 | AC-008 | VER-008 | The person's application is the expected model. Any remaining refusal or difference by author fails. This is the targeted regression check for the change of permissions, and the reviewer's decisive comparison. |
| OUT-001 | OBJ-017 | REQ-010 | AC-009 | VER-009 | A copy without history, or an edit at the old location, fails. |
| OUT-005 | OBJ-017 | REQ-011, CLM-001 | AC-010 | VER-010 | The build graph shows the dependencies. A remaining report-standing or rules dependency, or an unrecorded library dependency, fails the order check. |
| OUT-001 | OBJ-001, OBJ-005 | REQ-009 | AC-011 | VER-011 | It observes the call surface, a proxy for where the model is held. Which part holds the open model in the session is DEL-10-01's, and is checked there. |
| OUT-001 | OBJ-017 | REQ-012, CLM-003 | AC-012 | VER-012 | The owners come from `DECOMPOSITION.md` §15 and the account. The reviewer's reading is the only examination; no check derives it. |
| OUT-002 | OBJ-004 | REQ-013, REQ-008 | AC-013 | VER-013 | The population is every operation on the list, not only those built to change attributes. Including the synthetic operation shows that the rule is held by the list, not by each operation. A change let through for either author, or inside a batch, fails. So does a refusal that leaves any trace in the model, or a record made unchangeable as a whole. |
