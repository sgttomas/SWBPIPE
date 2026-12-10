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
the assistant did.

This piece of work moves the earlier version's operation engine into the new
structure with its history. It also:

- declares each operation once;
- separates the person's own editing from the approval queue, which the PRD
  does not carry;
- removes the acceptance marker and the acceptance record, as REQ-004 states
  them;
- removes the refusals that kept the assistant from doing what the person can.

The allocation is the DEL-05-02 row of `execution/_Decomposition/Deliverables.csv`
in area of work PKG-05, "The model and how it is changed". Its size is L,
kept whole (`ContextBudgetQA.csv`). Its phase is 2, the thin path. It is one
of the pieces the thin end-to-end path runs through
(`DECOMPOSITION.md` §16), whose step 5 builds the model through SWBPIPE's
tools.

| Scope item | What this piece of work contributes | Objectives | PRD |
|---|---|---|---|
| SOW-143 | One list of operations that add, change and delete anything in the model, the same for the person and the assistant. No operation is refused or changed because of who calls it, except the one difference PRD/REQ-071 makes (REQ-006). Serving the operations as the assistant's tools belongs to DEL-11-01. | OBJ-001 to OBJ-006 | `docs/PRD.md` §4.8, PRD/REQ-070; §3 E |
| SOW-144 | A change, or a batch of changes, applies directly, with no approval to wait for and no acceptance asked for or recorded. | OBJ-005, OBJ-016 | PRD/REQ-070 |
| SOW-145 | Each change records the assistant as its author when the assistant made it. Showing the change as it is made belongs to DEL-11-04. | OBJ-005 | PRD/REQ-071; §3 E |
| SOW-147 | A value the assistant entered stays marked as entered by the assistant until the person changes or confirms it. Showing the mark belongs to DEL-11-04. | OBJ-005, OBJ-011 | PRD/REQ-071 |
| SOW-202 | The operations are moved into the new structure with their history, and are changed only there. | OBJ-017 | PRD/CON-07; PRD/CON-10 |
| SOW-207 | The refusals OBJ-016 names for this piece are taken out: the assistant's changes held for a person's approval, and the assistant barred from entering values only the person was allowed to enter. | OBJ-016 | PRD/CON-09 |
| SOW-208 | The operations that change a model are adapted, not started over. | OBJ-017 | PRD/CON-10 |

How the objectives rest on this piece of work:

- OBJ-001 to OBJ-006 hold only when the work can be done by the person or by
  the assistant (`DECOMPOSITION.md` §4, PRD/REQ-070). This piece supplies the
  operations both of them use.
- OBJ-011 needs a value the assistant entered to stay marked, and no value
  to enter silently. Here every value carries the origin it actually came
  from.
- OBJ-016 needs the overturned refusals shown happening.
- OBJ-017 needs what works carried with its history.

One more obligation is not among this piece's scope items. PRD/REQ-066 says
an attribute a PCF file gives "cannot be changed" (SOW-234). Every change
passes through the operations, so the operations refuse such a change. Which
part holds this rule was settled by Agent 0 (HELP_HUMAN) and recorded in pull
request 739 of `sgttomas/SWBPIPE`; the follow-up to the decomposition writes
it into the decomposition. It serves OBJ-004.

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
- The **origin** of a value is where it came from, as the `Deliverables.csv`
  description lists it:
  - entered;
  - carried from the row above;
  - proposed;
  - from a library file and version;
  - imported;
  - entered by the assistant until confirmed.

  "Imported" covers the values PRD/REQ-066 enters from a PCF file and marks
  as from the file: a bend radius the file states as a length (SOW-227), and
  the four values the file states in their own entries (SOW-232).
- The **assistant's mark** on a value says that the assistant entered it and
  the person has not yet changed or confirmed it (PRD/REQ-071).
- A **kept attribute** is anything a PCF file says of a line, a component or
  a support beyond the layout and those four values. It is kept as the file
  wrote it, cannot be changed, and is not interpreted (PRD/REQ-066;
  SOW-234; `DECOMPOSITION.md` §3).
- **The approval queue** is the earlier version's queue screens and the
  batch service in which a proposed batch was reviewed and applied (account
  row X-09; `operationBatchService.ts`). It carried the person's own batches
  as well as the assistant's proposals, and the layout table sent its rows
  through it (`DECOMPOSITION.md` §5, "Where a kept part shares a location
  with something not carried"). PRD/CON-10 does not carry it. About 34
  callers in the window use it. This piece applies their changes directly
  on the native side, and DEL-10-08 moves the callers to that route
  (`DECOMPOSITION.md` §11).

Outputs:

- **OUT-001** — The operations, moved from `core/model_operations/operation_applier/` into MOD-09, operations and history, at the planned location `product/crates/operations/`, with their history, and adapted as the accepted account's row P-22 states. Serves SOW-202, SOW-208.
- **OUT-002** — IF-08, the one list of operations, defined by this piece of work: "Declared once; applied whole or not at all; each change records author, request and the origin of its values" (`DECOMPOSITION.md` §14). Its operations refuse a change to a kept attribute. Serves SOW-143, SOW-144, and SOW-234 for the refusal.
- **OUT-003** — The record of each change's author and request, and of the origin of each value it enters with the assistant's mark. This is the earlier version's recording of who made a change, written again natively (account row P-25b). Serves SOW-145, SOW-147.
- **OUT-004** — Direct application with the approval queue separated out. The person's batches and the assistant's changes apply directly through the native operations, with no acceptance marker or acceptance record, and without the refusals against the assistant. Serves SOW-144, SOW-207.
- **OUT-005** — MOD-09's dependencies, set at the move:
  - the dependency on the report-standing crate, which is left, is detached, together with the result-reader exports that use it;
  - the test that uses the rules (MOD-12) is detached;
  - library apply and the test that uses library import remain only as the recorded departures D-7 and D-9.

  Serves SOW-202, SOW-208.

Claims that define the piece of work and its boundary:

- **CLM-001** — Where the work lands (`DECOMPOSITION.md` §13 to §15). This piece adds MOD-09, operations and history, and defines IF-08. MOD-09 depends on MOD-01, units; MOD-02, model records; MOD-03, the solver kernel; and MOD-07, case solving. It is marked high consequence. DEL-03-01 first adds the parts MOD-09 depends on. In MOD-09's order this piece comes first: DEL-05-02 > DEL-05-03 > DEL-10-09 > DEL-06-03. The work does not change MOD-02 to MOD-07, the solve process, the project file or hanger sizing, so PRD/CON-01's comparison does not travel with it (§15, "CON-01 travels with consequence"). It sets no numerical tolerance, and no reference set's criterion bears on it.
- **CLM-002** — What waits on this piece of work (`DECOMPOSITION.md` §11, §13, §15, §20; `EarlierVersionAccount.csv`):
  - DEL-05-03, undo and redo, comes next in MOD-09's order and defines IF-09, the change history.
  - DEL-10-09 follows in phase 2. Once the operation engine moves, the window's browser copy of the core stops building, and the window cannot apply an edit until DEL-10-09 answers it natively.
  - DEL-06-03 moves library apply out to MOD-11, libraries, and so removes departure D-7. Among the libraries' tests it also moves the operations test that uses library import, removing departure D-9.
  - DEL-08-01 restores among the rules' tests the vocabulary test this piece detaches.
  - DEL-10-08 moves the window's callers of the queue to direct application, then leaves the queue screens.
  - DEL-11-01 serves the assistant's tools, generated from the one list (account row P-58).
  - These add operations through IF-08: DEL-03-03, DEL-03-05, DEL-03-06, DEL-03-07, DEL-03-10, DEL-04-01, DEL-04-03, DEL-05-04 and DEL-05-05.
- **CLM-003** — What neighbouring pieces own:
  - `DEL-05-01`: the model's records (IF-02), including the source note an entered value can carry (PRD/REQ-002), a default held as a default, and the field for a kept attribute, defined as kept and unchangeable.
  - `DEL-05-03`: undo, redo and the change history, with one request's changes undone together (IF-09).
  - `DEL-05-04`: the operations that change many things at once, choosing what a change applies to by a kept attribute, and showing in its own check that a find-and-change leaves the attribute unchanged.
  - `DEL-10-04`: reading a kept attribute in the table that lists the model by kind and through the tool path, and showing in its own check that a change to it there is refused. The refusal itself is this piece's (REQ-013).
  - The operations each adds through IF-08: `DEL-03-03`, `DEL-03-05`, `DEL-03-06`, `DEL-03-07`, `DEL-03-10`, `DEL-04-01`, `DEL-04-03`, `DEL-05-05`.
  - `DEL-10-01`: holding the open model in the application with its revision, refusing an operation sent against a stale revision, and the one capability list (IF-29), from which the window's commands and the assistant's tools are served.
  - `DEL-10-08`: the window's callers of the queue, the operation routing in the window, and the queue screens.
  - `DEL-10-09`: the browser build of the operation engine and its loaders, and native answers to what the window computed with it.
  - `DEL-11-01`: the assistant's tools and their endpoint (IF-25), which mark each change as the assistant's for its request, and which refuse the assistant the acts on files.
  - `DEL-11-04`: showing each change as it is made, with the assistant's mark.
  - `DEL-06-03`: library apply and library files.
  - `DEL-08-01`: the rules and their vocabulary test.
  - `DEL-07-01`: reading results, and the support-state tags written again in place of the report-standing crate.
  - `DEL-10-02`: carrying values from the row above in the layout table.
  - `DEL-09-02`: bringing in imported values from a CAEPIPE model.
  - `DEL-09-04`: bringing in a layout from a PCF file, with the values marked as from the file and the kept attributes.
  - `DEL-01-03`: the build's order check, which honours a recorded departure.
  - `DEL-01-06`: removing what is left of the earlier version. This includes the operation helpers (account row P-23), and the constraint, equipment-interface and assumption records, which are left with their operations (account row P-30; `DECOMPOSITION.md` §21, DL-22).

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Each operation is declared once, in the one list (IF-08). The operations are served from that declaration, and no operation is declared a second time anywhere else. Source: IF-08; `Deliverables.csv` DEL-05-02 ("declared once"); account row P-22 ("one declared list of operations").
- **REQ-002** — The list holds every kind of change the earlier engine accepts at `a47e75ffc9`, except 9. The 55 kinds are named in `check_kinds` in `src/lib.rs` (lines 3032 to 3069) and in the change kinds of `model_data_authoring.rs`, `model_settings_authoring.rs`, `project_units_authoring.rs` and `condition_set_authoring.rs`. The 9 left out are the operations on constraint, equipment-interface and assumption records. The decomposition leaves those records "with their operations" (DL-22; account row P-30), so the list holds none of them. Source: SOW-208; account rows P-22 and P-30; OBJ-017; `DECOMPOSITION.md` §21, DL-22.
- **REQ-003** — Other work adds an operation through IF-08 in files of its own. The addition needs no change to the operations already on the list. Source: `DECOMPOSITION.md` §3 ("extension point") and §15 ("the piece of work that defines it shows a second, synthetic addition in its own check").
- **REQ-004** — A change applies directly, and a batch applies whole or not at all: if any of its operations is refused, the model is left as it was.
  - Nothing an operation is given, nothing an apply returns, and nothing it records asks for, waits for or records a person's acceptance of a change.
  - What goes from the earlier engine at `a47e75ffc9`:
    - the acceptance marker, `requires_user_acceptance`, which each operation of a batch had to carry (`atomic_batch.rs:416-431`) and every outcome stated (`src/lib.rs:2908-2914`; `atomic_batch.rs:204-209`);
    - the acceptance record each apply returned, which named every applied change as "user_initiated_apply_in_local_session" (`src/lib.rs:2865-2877`; `atomic_batch.rs:194-198`).
  - The person's own batches and single changes apply by the same direct route as the assistant's.
  - Checking an operation without applying it stays available. A form's own preview before a reconnect or a bend insertion uses it, and it is not an approval.

  Source: SOW-144; PRD/REQ-070; PRD/REQ-071 (a change records who made it); IF-08; account row P-22 ("the required user-acceptance marker" goes); `DECOMPOSITION.md` §11 (the approval queue is separated by DEL-05-02, direct apply, native) and §21, DL-23.
- **REQ-005** — Each change records its author, the request it was made for, and, for each value it enters, the origin that value actually has. "Actually has" means:
  - "entered" only where the person entered it;
  - "entered by the assistant" only where the assistant did;
  - "carried from the row above" only where the layout table carried it;
  - "proposed" only where a proposal SWBPIPE offered was put in;
  - "from a library file and version" only where the value was taken from a library, recorded with that file and that version;
  - "imported" only where an import brought it in. That includes the values PRD/REQ-066 marks as from the file. An assistant's change never records it, because importing is the person's act.

  A caller cannot set the origin to one the change did not have. A value the assistant puts in carries its mark (REQ-006) whatever else its origin is.

  Two points are undecided:
  - **One origin or two.** For a value the assistant takes from a library or a proposal, the sources do not settle whether the record holds the mark and that origin as one origin or as two.
  - **Where the record is held.** The sources do not settle whether a value's origin and the assistant's mark are fields of the model's records, and so saved with the model, or are held only with the change history. IF-08 says each change records the origin of its values; the fields `DECOMPOSITION.md` §15 lists for the model's records (MOD-02) name neither.

  Source: IF-08; `Deliverables.csv` DEL-05-02; SOW-145; PRD/REQ-071; PRD/REQ-090 (carried values); PRD/REQ-003 (a default enters only when the person or the assistant puts it there); PRD/REQ-080 (each value from a library records its file and version); PRD/REQ-076 (importing stays with the person); PRD/REQ-066, SOW-227 and SOW-232 (the values marked as from the file); account row P-25b.
- **REQ-006** — A value the assistant entered keeps the assistant's mark until the person changes it or confirms it. Nothing else removes the mark: not a further change by the assistant, and not the assistant confirming the value.
  - Confirming is an operation of the list. It is the one operation whose effect on the model's record depends on who calls it, beyond recording the author and the origin that follows from it, because PRD/REQ-071 says so: confirming by the person removes the mark, and confirming by the assistant leaves it.
  - What a value's origin becomes once the person confirms it is undecided.

  Source: SOW-147; PRD/REQ-071 ("stays marked as entered by the assistant until the person changes or confirms it"); MOD-09 ("the one list of operations that change a model").
- **REQ-007** — An edit by any operation leaves the identity of what it edits unchanged. Source: PRD/REQ-008; IF-02 ("Identities never change through edits"); `DECOMPOSITION.md` §16, DEL-05-02 ("identity unchanged through an edit").
- **REQ-008** — The assistant can make, through the list, every change the person can. No operation is refused, or gives a different result, because of who calls it. The only differences are the recorded author, the origin that follows from it (REQ-005), and the one difference PRD/REQ-071 makes for confirming (REQ-006). An operation may still be refused for what the change would do to the model, such as a change to a kept attribute (REQ-013); such a refusal applies to the person and the assistant alike. The refusals the earlier engine and its window made against this go, and the changes they refused are applied with the value requested:
  - the bar on an assistant-authored operation writing the bend flexibility factor k, a SIF, or another component modifier or its source (`src/lib.rs:1724-1759` at `a47e75ffc9`), on every route it covered, library apply among them;
  - the refusal of a value only the person may enter, in operations the window stamped as the assistant's (`apps/desktop/src/services/operationAuthorship.ts`, account row P-25b).

  Source: SOW-143; SOW-207; PRD/REQ-070; PRD/REQ-002 (engineering data comes from the person, "or from the assistant at the person's request"); PRD/CON-09; account rows P-22 and P-25b; OBJ-016.
- **REQ-009** — Operations act on the open model held natively, not on a model document passed in with every call. Source: account row P-22 ("Holds the open model instead of receiving it with every call").
- **REQ-010** — The moved code is moved with its history and changed only in the new structure. The earlier version's code is not edited where it stands. Source: SOW-202; PRD/CON-07; account row P-22.
- **REQ-011** — MOD-09 does not depend on the report-standing crate.
  - The result-reader exports go from the operations. These are the retained-precision, numerical-health, reader dispatch, report-standing, validation, transport, row-semantics and recorded-run readers, at `src/lib.rs:990-1170` at `a47e75ffc9`, which include the uses of report standing at lines 1027 and 1075-1082.
  - The operations' test that uses the rules (the rule-pack checksum vocabulary in `document_validator_tests.rs:294`) is detached at the move.
  - Library apply (`src/library_apply.rs`) stays in MOD-09 only as departure D-7, and the test that uses library import (`document_validator_tests.rs:293`) only as departure D-9, both until DEL-06-03.

  Source: `DECOMPOSITION.md` §13, D-7 and D-9; §21, DL-40; account row P-22 ("the result-reader exports go"); `Deliverables.csv` DEL-05-02.
- **TBD-001** — How a recorded departure that adds no dependency is held is given to no check by the accepted decomposition. D-7 puts library apply in MOD-09, where it does not belong, without making MOD-09 depend on the libraries (MOD-11): at `a47e75ffc9`, `core/model_operations/operation_applier/Cargo.toml` names the library crates as test dependencies only, and the order forbids MOD-09 depending on MOD-11. The order check is read from the build graphs (section 16, DEL-01-03) and sees a departure only through a dependency it brings, so nothing fails when D-7 is removed from the record. The same holds of D-1, D-4 and D-6. It is settled when the decomposition says how such a departure is detected; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. Waiting on it: the part of AC-010 and VER-010 that concerns D-7.
- **REQ-012** — This piece of work shall perform no act owned by another deliverable. Each act and its owner is named in CLM-003: the model's records; undo, redo and the change history; the operations other pieces add; holding the open model with its revision and the capability list; the window's callers, routing and queue screens; the browser build and its native replacements; the assistant's tools and their endpoint; showing changes and the assistant's mark; library apply and library files; the rules' tests; reading results; carrying values in the layout table; importing models and layouts; the build's order check; and removing what is left of the earlier version. Source: CLM-003; `DECOMPOSITION.md` §15.
- **REQ-013** — Every operation on the list, including one added later through IF-08, refuses a change to a kept attribute.
  - The refusal applies whoever makes the change, the person and the assistant alike, and it leaves the model as it was. It is for what the change would do, not for who makes it.
  - A change to anything else on the same line, component or support is not refused because the attribute is there, since the person can choose by the attribute what a change applies to.
  - PRD/REQ-066 has the person define or remove an imported support, so removing a support is not refused for the attributes kept with it.
  - PRD/REQ-066 does not say whether these are a change to a kept attribute, and that is undecided:
    - deleting another record that carries one, such as an imported component or line;
    - creating or copying a record that carries one.

  Source: PRD/REQ-066 ("kept with it as the file wrote it and cannot be changed"; "an imported support neither defined nor removed"); SOW-234; which part holds the rule: settled by Agent 0 (HELP_HUMAN) and recorded in pull request 739 of `sgttomas/SWBPIPE`; the follow-up to the decomposition writes it into the decomposition.

- **AC-001** — Every operation on the list is declared exactly once, in IF-08, and a test caller is served each operation from that declaration. Verified by VER-001.
- **AC-002** — The list holds each of the 46 change kinds that remain when the 9 operations on constraint, equipment-interface and assumption records are taken from the 55 the earlier engine accepts at `a47e75ffc9` (REQ-002). It holds none of those 9. Verified by VER-002.
- **AC-003** — A synthetic second operation, added through IF-08 in a file of its own, is declared, served and applied with no change to the operations already on the list. Verified by VER-003.
- **AC-004** — A batch with one refused operation leaves the model exactly as it was. A batch with none refused applies every change. A single change by the person and one by the assistant each apply directly. Nothing either call is given asks for an acceptance, and nothing it returns or records asks for or records one. An operation can still be checked without being applied. Verified by VER-004.
- **AC-005** — The recorded origin of each value is the one the change actually gave it, as REQ-005 lists. "Entered" is recorded only for the person's value and "entered by the assistant" only for the assistant's. A value from a library records the file and version it was taken from. No assistant's change records "imported". A caller's claim of another origin is not recorded. Each change records its author and request. Verified by VER-005.
- **AC-006** — A value the assistant entered keeps the assistant's mark after other changes, after a further change by the assistant, and after the assistant confirms it. It loses the mark when the person changes it, and, separately, when the person confirms it. Verified by VER-006.
- **AC-007** — After an edit by each operation on the list, the identity of what it edited is unchanged. Verified by VER-007.
- **AC-008** — Each operation on the list applies for the person and for the assistant, and the model then holds what the operation asked for: the value requested, in the field an operation writes; the record present, for an operation that adds one; the record gone, for an operation that deletes one. Apart from the recorded author, the origin that follows from it and the assistant's mark, the two models are the same. This includes writing k, a SIF and another component modifier and its source, directly and through library apply, and a change carrying a value that only the person could enter before. Verified by VER-008.
- **AC-009** — The operations live at `product/crates/operations/`, and the history of each moved file reaches its location under `core/model_operations/operation_applier/` at `a47e75ffc9`. Each file there at `a47e75ffc9` has either been moved or is unchanged: none was edited where it stood. Verified by VER-009.
- **AC-010** — MOD-09 builds with no dependency on the report-standing crate and no test dependency on the rules. It holds no result-reader export. Library apply and the library-import test are present only as the recorded departures D-7 and D-9. The build's order check honours D-9, the test's dependency on library import, and fails once D-9 is removed from the record while the dependency stays. D-7 adds no dependency for that check to see, and how it is held waits on TBD-001. Verified by VER-010.
- **AC-011** — An operation is applied to the open model held natively, with no model document passed in the call. Verified by VER-011.
- **AC-012** — The work contains none of the acts CLM-003 assigns to another piece of work. Verified by VER-012.
- **AC-013** — On a model whose records carry a kept attribute, every operation on the list that can address it refuses a change to that attribute. This includes the synthetic operation of AC-003, and the refusal holds when the change comes from the person, from the assistant, or inside a batch. Each refusal leaves the model exactly as it was. A change to another value of the same record applies and leaves the attribute as the file wrote it. Removing a support that carries a kept attribute is not refused for it. Verified by VER-013.

## Production and Verification Method — Praxeology

Choices that define the product:

- The earlier engine is moved with its history and then adapted; it is not
  written again (PRD/CON-10; account row P-22). Recording who made a change is
  written again natively (account row P-25b).
- Whether a change applies depends on what it does to the model, never on
  who makes it (PRD/REQ-070). What confirming does to the assistant's mark is
  the one effect that depends on the author (PRD/REQ-071; REQ-006).
- This piece of work changes permissions. It removes the earlier engine's
  bar on the assistant writing k, SIFs and other component modifiers, and the
  acceptance marker and acceptance record, as REQ-004 states them. Under `AGENTS.md` ("Verification"), its author adds VER-008 as
  the targeted regression check. The reviewer runs VER-008, and VER-004's
  direct-apply cases, at the reviewed head as the decisive comparison.
- The check is cheap and runs on every change (`DECOMPOSITION.md` §16). What
  it observes is the operation tests.

- **VER-001** — Executable check (observes the operation tests' test caller and the list): each operation is obtained from its one declaration in IF-08. A search of the product for each operation's kind name finds it declared nowhere else.
- **VER-002** — Comparison with a named reference (the change kinds accepted at `a47e75ffc9` by `check_kinds` in `core/model_operations/operation_applier/src/lib.rs` and by the four authoring modules named in REQ-002, less P-30's records): each of the 46 kinds that remain is on the list, and none of the 9 on P-30's records is on it.
- **VER-003** — Executable check (observes a synthetic operation added in its own file): it is declared, served to the test caller and applied, and the diff touches no file of an existing operation.
- **VER-004** — Executable check (observes the model before and after, the inputs each call reads, and everything each apply returns and records): a batch with one operation built to be refused leaves the model byte-identical. A batch with none refused applies all its changes. A person's change and an assistant's change apply with no acceptance input, and no field of the outcome, the change record or the history asks for or records an acceptance. A check without applying returns its finding and leaves the model unchanged.
- **VER-005** — Executable check (observes the recorded origin against what each test change did): changes that enter a value as the person and as the assistant, carry one from the row above, put a proposal in, take one from a test library file of known name and version, and bring one in by the import route, each record the origin of REQ-005. A library value records that file's name and version. The same changes with a caller's claim of another origin, "entered" for the assistant's or "entered by the assistant" for the person's among them, record the actual origin. An assistant's change records no "imported". Each change records its author and its request.
- **VER-006** — Executable check (observes a value's mark across a sequence of changes): a value the assistant entered keeps the mark through another change, a further change by the assistant and the assistant's confirm. It loses the mark after the person changes it and, on a fresh value, after the person confirms it.
- **VER-007** — Executable check (observes identities before and after): for each operation on the list, the identity of every record it edits is unchanged by the edit.
- **VER-008** — Executable check (observes, for each author, whether the change applied and the value of the field it writes, then the two models compared): each operation on the list is applied once as the person and once as the assistant. Each application must apply, and the model must hold what the operation asked for: the value requested in the field an operation writes (for library apply, the library's value), the record present for an operation that adds one, and the record gone for an operation that deletes one. The writes of k, a SIF and another component modifier and its source are included, directly and through library apply. The two resulting models must then be equal apart from author, origin and the assistant's mark.
- **VER-009** — Executable check (observes Git history and the tree): `git log --follow` on each moved file reaches its path at `a47e75ffc9`. In the move commit, each file under `core/model_operations/operation_applier/` is a rename with no content change, or is left unchanged.
- **VER-010** — Executable check (observes MOD-09's build graph and its exports): the build and DEL-01-03's order check pass with no dependency on the report-standing crate or test dependency on the rules. Removing D-9 from the recorded departures, with the test's dependency on library import left in, makes the order check fail. For D-7 the check observes only that library apply brings no dependency on the libraries (TBD-001). No result-reader export is present.
- **VER-011** — Executable check (observes the call surface of IF-08): no call that applies or checks an operation takes a model document.
- **VER-012** — Judgment by the reviewer of the pull request (an agent that did not write it): reads the diff against CLM-003 and names any act there assigned to another piece of work.
- **VER-013** — Executable check (observes the model and each outcome, on test records carrying a kept attribute, no importer needed): each operation on the list that can address the attribute, the synthetic one of VER-003 included, is applied to change it as the person, as the assistant and inside a batch, and each is refused with the model byte-identical; a change to another value of the same record applies, and the attribute stays byte-identical to what the record held; removing a support that carries a kept attribute applies.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is fewer places where an operation is named, and less code in MOD-09 than was moved: the acceptance marker and record, the bar on the assistant, the result-reader exports and the report-standing dependency go. That may never be traded for an operation applied in part, a change that loses its author, request or origin, or an identity that changes through an edit.
- **AX-002** — Better is the person and the assistant differing in nothing but what PRD/REQ-071 makes them differ in: the recorded author, the origin that follows from it, and the mark only the person clears. That may never be gained by dropping a check that refuses an operation for what it would do to the model. Such a check applies equally whoever makes the change.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-002 | OBJ-001, OBJ-002, OBJ-003, OBJ-004, OBJ-005, OBJ-006 | REQ-001, CLM-001 | AC-001 | VER-001 | The test caller alone cannot show "declared once"; the search for a second declaration can. A list served correctly while a kind is declared again elsewhere fails the search. |
| OUT-001 | OBJ-017 | REQ-002, CLM-003 | AC-002 | VER-002 | The population comes from the earlier engine at `a47e75ffc9` and the account, not from the new list. A kind missing from the list fails, and so does a P-30 kind present in it. |
| OUT-002 | OBJ-001, OBJ-005 | REQ-003, CLM-002 | AC-003 | VER-003 | An extension point that needs an edit to existing operations to accept the addition fails on the diff. |
| OUT-004 | OBJ-005, OBJ-016 | REQ-004 | AC-004 | VER-004 | A partial batch fails the byte comparison. An acceptance asked for in the input fails, and so does one stamped on the outcome, the change record or the history whatever the input. Removing the check-only mode fails its case. |
| OUT-003 | OBJ-005, OBJ-011 | REQ-005 | AC-005 | VER-005 | The expected origin is what the test change did, not what the caller or the test asks to be recorded. False provenance fails its case: "entered by the assistant" on the person's value, "entered" on the assistant's, "imported" on the assistant's, or a library value with the wrong file or version or none. The library file and version come from the test file, independent of the record. |
| OUT-003 | OBJ-005, OBJ-011 | REQ-006 | AC-006 | VER-006 | A mark cleared by the assistant's own change or by its confirm fails the sequence. So does a mark kept after the person changes or confirms the value. A confirm that acts the same whoever calls it fails one of the two cases. |
| OUT-002 | OBJ-001 | REQ-007 | AC-007 | VER-007 | Each operation on the list is exercised. An operation that re-creates a record under a new identity fails. |
| OUT-004 | OBJ-001, OBJ-005, OBJ-016 | REQ-008 | AC-008 | VER-008 | Each author's application is checked on its own against the value requested, so a refusal kept for both authors fails even though the two models would agree. The comparison then catches any other difference by author. This is the targeted regression check for the change of permissions, and the reviewer's decisive comparison. |
| OUT-001 | OBJ-017 | REQ-010 | AC-009 | VER-009 | A copy without history, or an edit at the old location, fails. |
| OUT-005 | OBJ-017 | REQ-011, CLM-001 | AC-010 | VER-010 | The build graph shows the dependencies. A remaining report-standing or rules dependency, or an unrecorded library dependency, fails the order check. |
| OUT-001 | OBJ-001, OBJ-005 | REQ-009 | AC-011 | VER-011 | It observes the call surface, a proxy for where the model is held. Which part holds the open model in the session is DEL-10-01's, and is checked there. |
| OUT-001 | OBJ-017 | REQ-012, CLM-003 | AC-012 | VER-012 | The owners come from `DECOMPOSITION.md` §15 and the account. The reviewer's reading is the only examination; no check derives it. |
| OUT-002 | OBJ-004 | REQ-013, REQ-008 | AC-013 | VER-013 | The population is every operation on the list, not only those built to change attributes. Including the synthetic operation shows that the rule is held by the list, not by each operation. A change let through for either author or inside a batch fails. So do a refusal that leaves any trace in the model, a record made unchangeable as a whole, and a support that cannot be removed. The undecided cases of REQ-013 are not examined. |
