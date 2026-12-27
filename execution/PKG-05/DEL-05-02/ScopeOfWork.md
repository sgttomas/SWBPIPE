---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-05-02
package_id: PKG-05
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-012, SOW-027, SOW-143, SOW-144, SOW-145, SOW-147, SOW-202, SOW-207, SOW-208, SOW-234]
package_objective_refs: [OBJ-001, OBJ-002, OBJ-003, OBJ-004, OBJ-005, OBJ-006, OBJ-011, OBJ-016, OBJ-017]
---

# One list of operations, acting directly

## Purpose and Objective Traceability

Everything that changes a model, whether the person or the assistant makes
the change, goes through one list of operations. The person and the assistant
use the same operations, and both apply directly. Each change records who made
it, which request it was made for, and where each of its values came from.
SWBPIPE then supplies nothing silently, and the person can see and undo what
the assistant did. The same list accepts changes to the open rule pack
when DEL-08-01 adds them. It gives neither actor a file operation.

This piece moves the earlier operation engine with its history. It declares
each operation once and supplies its test example. Both actors can edit
source notes and labels, change up and choose a weight basis. The carried
split and transform operations keep attachments and loads.

Separate direct editing from the approval queue. Remove the acceptance
marker and record (REQ-004) and the refusals that singled out the assistant.
Have every model change checked by the records' validator (DEL-05-01).
Leave the engine's on-demand checks to the audit (DEL-05-05). Record
library apply's paths under D-7 when moving them. Refuse a change to a
kept attribute from either actor.

The allocation is the DEL-05-02 row of `execution/_Decomposition/Deliverables.csv`
in area of work PKG-05, "The model and how it is changed". Its size is L,
kept whole (`ContextBudgetQA.csv`). Its phase is 2, the thin path. It is one
of the pieces the thin end-to-end path runs through
(`DECOMPOSITION.md` §16), whose step 5 builds the model through SWBPIPE's
tools.

| Scope item | What this piece of work contributes | Objectives | PRD |
|---|---|---|---|
| SOW-012 | Either actor can give otherwise equal values distinct source notes. | OBJ-006 | PRD/REQ-002, PRD/REQ-082 |
| SOW-027 | Both actors can edit node, line and support labels while identities stay fixed. | OBJ-001 | PRD/REQ-091 |
| SOW-143 | One list of operations that add, change and delete anything in the model, the same for the person and the assistant. No operation is refused or changed because of who calls it, except the one difference PRD/REQ-071 makes (REQ-006). Serving the operations as the assistant's tools belongs to DEL-11-01. | OBJ-001 to OBJ-006 | `docs/PRD.md` §4.8, PRD/REQ-070; §3 E |
| SOW-144 | A change, or a batch of changes, applies directly, with no approval to wait for and no acceptance asked for or recorded. | OBJ-005, OBJ-016 | PRD/REQ-070 |
| SOW-145 | Each change records the assistant as its author when the assistant made it. Showing the change as it is made belongs to DEL-11-04. | OBJ-005 | PRD/REQ-071; §3 E |
| SOW-147 | A value the assistant entered stays marked as entered by the assistant until the person changes or confirms it. DEL-10-04, DEL-10-08 and DEL-11-04 show the mark. | OBJ-005, OBJ-011 | PRD/REQ-071 |
| SOW-202 | The operations are moved into the new structure with their history, and are changed only there. | OBJ-017 | PRD/CON-07; PRD/CON-10 |
| SOW-207 | The refusals OBJ-016 names for this piece are taken out: the assistant's changes held for a person's approval, and the assistant barred from entering values only the person was allowed to enter. | OBJ-016 | PRD/CON-09 |
| SOW-208 | The operations that change a model are adapted, not started over. | OBJ-017 | PRD/CON-10 |
| SOW-234 | Refusing a change to a kept attribute, whoever asks. The records define the attribute as kept and unchangeable (DEL-05-01); DEL-05-04 and DEL-10-04 show the refusal. | OBJ-004 | PRD/REQ-066 |

How the objectives rest on this piece of work:

- OBJ-001 to OBJ-006 hold only when the work can be done by the person or by
  the assistant (`DECOMPOSITION.md` §4, PRD/REQ-070). This piece supplies the
  operations both of them use.
- OBJ-011 needs a value the assistant entered to stay marked, and no value
  to enter silently. Here every value carries the origin it actually came
  from.
- OBJ-016 needs the overturned refusals shown happening.
- OBJ-017 needs what works carried with its history.
- OBJ-004 needs an attribute kept from an imported file to stay as the file
  wrote it.

## Deliverable Definition — Ontology

Terms, in the decomposition's words (`DECOMPOSITION.md` §3, §13, §14):

- An **operation** is a declared kind of change to the model or open pack: adding,
  changing or deleting something in it (PRD/REQ-070).
- **The one list of operations** is IF-08, the published entry of MOD-09,
  operations and history. It is an extension point: other work adds
  operations to it in files of its own.
- A **change** is one application of an operation. A **batch** is several
  changes applied as one, whole or not at all.
- The **author** of a change is the person or the assistant. The
  **request** is the one the change was made for (PRD/REQ-071; IF-08).
- The **origin** of a value is where it came from, as the `Deliverables.csv`
  description lists it: "entered, carried from the row above, proposed, from
  a library file and version, imported, or entered by the assistant".

  "Imported" covers the values PRD/REQ-066 enters from a PCF file and marks
  as from the file: a bend radius the file states as a length (SOW-227), and
  the four values the file states in their own entries (SOW-232).
- The **assistant's mark** is held beside the origin, not as an origin: "a
  value the assistant entered also carries its mark until the person changes
  or confirms it" (`Deliverables.csv`, DEL-05-02; PRD/REQ-071).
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
  on the native side. Each caller moves to that route when carried
  (`DECOMPOSITION.md` §11).

Outputs:

- **OUT-001** — The operations, moved from `core/model_operations/operation_applier/` into MOD-09, operations and history, at the planned location `product/crates/operations/`, with their history, and adapted as the accepted account's row P-22 states. Serves SOW-202, SOW-208.
- **OUT-002** — IF-08, the one list of operations, defined by this piece of work: "Declared once; applied whole or not at all; each change records author, request and the origin of its values" (`DECOMPOSITION.md` §14). Its operations refuse a change to a kept attribute. Serves SOW-012, SOW-027, SOW-143, SOW-144 and SOW-234. Includes discoverable examples, notes and label edits, explicit up and weight choices, and the carried split and transform operations.
- **OUT-003** — The record of each change's author and request, and of the origin and separate pending mark of each value it enters. This is the earlier version's recording of who made a change, written again natively (account row P-25b). Serves SOW-145, SOW-147.
- **OUT-004** — Direct application with the approval queue separated out. The person's batches and the assistant's changes apply directly through the native operations, with no acceptance marker or acceptance record, and without the refusals against the assistant. Serves SOW-144, SOW-207.
- **OUT-005** — MOD-09's dependencies and what it leaves, set at the move:
  - the dependency on the report-standing crate, which is left, is detached, together with the result-reader exports that use it;
  - the engine's on-demand model checks are not carried;
  - library apply stays in MOD-09 only under departure D-7, whose record, naming the paths of library apply, this piece makes when it moves them.

  Serves SOW-202, SOW-208.
- **OUT-006** — Every model change checked by the records' validator (DEL-05-01). Serves SOW-143, SOW-208.

Claims that define the piece of work and its boundary:

- **CLM-001** — Where the work lands (`DECOMPOSITION.md` §13 to §15). This piece adds MOD-09, operations and history, and defines IF-08. MOD-09 depends on MOD-01, units; MOD-02, model records; MOD-03, the solver kernel; and MOD-07, case solving. It is marked high consequence. DEL-03-01 first adds the parts MOD-09 depends on. This piece also needs the model's records (DEL-05-01): the operations are moved onto the records' definition after it lands. In MOD-09's order this piece comes first: DEL-05-02 > DEL-05-03 > DEL-10-09 > DEL-05-04 > DEL-06-03. DEL-05-04 extends the transform to every kind of component and lets an operation expand into others on the list (DL-76). The operation tests compare changed records and loads directly. Any numerical change affecting solved values, states or their interpretation also carries both comparisons under §15.
- **CLM-002** — What waits on this piece of work (`DECOMPOSITION.md` §11, §13, §15, §20; `EarlierVersionAccount.csv`):
  - DEL-05-03, undo and redo, comes next in MOD-09's order and defines IF-09, the change history.
  - DEL-10-09 follows in phase 2. Once the operation engine moves, the window's browser copy of the core stops building, and the window cannot apply an edit until DEL-10-09 answers it natively.
  - DEL-10-01, the native side holds the open model, follows this piece because the native side holds the operations (§16 and DL-49 (C)).
  - DEL-06-03 moves library apply out to MOD-11, libraries, and removes D-7's record that this piece makes (REQ-015) with the paths it names.
  - DEL-10-02, DEL-10-03 and DEL-10-04 move layout, view and kind-table callers. DEL-10-08 moves the rest and removes the screens when the moved callers pass. DEL-06-03 and DEL-03-10 arrive queue-free. Each demonstrates direct apply and undo in the real window at its move. DEL-01-06 checks the complete inventory before retirement.
  - DEL-11-01 serves tools from the assistant layer of IF-29 with IF-02 schemas, including IF-08 operations (P-58).
  - These add operations through IF-08: DEL-03-03, DEL-03-05, DEL-03-06, DEL-03-07, DEL-03-10, DEL-04-01, DEL-04-02, DEL-04-03, DEL-05-04, DEL-05-05, DEL-08-01 and DEL-09-04. DEL-09-04 adds classifying an imported component and defining an imported support. Removing an imported support is the ordinary delete, which this piece carries (§21, DL-49 (E)).
- **CLM-003** — What neighbouring pieces own:
  - `DEL-05-01`: the model's records (IF-02). These include:
    - the source note an entered value can carry (PRD/REQ-002);
    - a default held as a default;
    - the fields that hold each entered value's origin and the assistant's mark, with the confirmation recorded beside the origin;
    - the field for a kept attribute, defined as kept and unchangeable.

    `DEL-05-01` also owns the one validator of what a valid model is, moved there from the operation engine (`document_validator.rs`), and its vocabulary test, which it detaches at its move under both of D-9's records for it (§13, D-9; §21, DL-49 (A)).
  - `DEL-05-03`: undo, redo and the change history, with one request's changes undone together (IF-09).
  - `DEL-05-04`: the block edits built on the carried operations, choosing what a change applies to by a kept attribute, and showing in its own check that a find-and-change leaves the attribute unchanged.
  - `DEL-10-04`: reading a kept attribute in the table that lists the model by kind and through the tool path, and showing in its own check that a change to it there is refused. The refusal itself is this piece's (REQ-013).
  - The operations each adds through IF-08: `DEL-03-03`, `DEL-03-05`, `DEL-03-06`, `DEL-03-07`, `DEL-03-10`, `DEL-04-01`, `DEL-04-02`, `DEL-04-03`, `DEL-05-05`, `DEL-08-01`, `DEL-09-04`.
  - `DEL-05-05`: the audit, which gives the reading of the engine's on-demand model checks that this piece leaves (account row P-22).
  - `DEL-10-01`: holding the open model in the application with its revision, refusing an operation sent against a stale revision, and the one capability list (IF-29), from which the window's commands and the assistant's tools are served.
  - `DEL-10-08`: moving the remaining callers, the window's operation routing and the queue screens. The other callers move with their own pieces (CLM-002).
  - `DEL-10-09`: the browser build of the operation engine and its loaders, and native answers to what the window computed with it.
  - `DEL-11-01`: the assistant's tools and their endpoint (IF-25), which mark each change as the assistant's for its request, and which refuse the assistant the acts on files.
  - `DEL-11-04`: showing each change as it is made, with the assistant's mark.
  - `DEL-06-03`: library apply and library files. It removes the two predicates in library apply that the bar on k and SIFs called (P-34c; §21, DL-49), removes D-7's record with the paths it names, and restores the library half of the validator's vocabulary test (D-9).
  - `DEL-08-01`: the rules, and restoring the rules half of the validator's vocabulary test (D-9).
  - `DEL-07-01`: reading results, and the support-state tags written again in place of the report-standing crate.
  - `DEL-10-02`: carrying values from the row above in the layout table.
  - `DEL-09-02`: bringing in imported values from a CAEPIPE model.
  - `DEL-09-04`: bringing in a layout from a PCF file, with the values marked as from the file and the kept attributes.
  - `DEL-01-03`: the build's order check, which honours a recorded departure.
  - `DEL-01-06`: removing what is left of the earlier version. This includes the operation helpers (account row P-23), and the constraint, equipment-interface and assumption records, which are left with their operations (account row P-30; `DECOMPOSITION.md` §21, DL-22).

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Each operation is declared once, in the one list (IF-08). The operations are served from that declaration, and no operation is declared a second time anywhere else. Source: IF-08; `Deliverables.csv` DEL-05-02 ("declared once"); account row P-22 ("one declared list of operations").
- **REQ-002** — The list holds every kind of change the earlier engine accepts at `a47e75ffc9`, except 9. The 55 kinds are named in `check_kinds` in `src/lib.rs` (lines 3032 to 3069) and in the change kinds of `model_data_authoring.rs`, `model_settings_authoring.rs`, `project_units_authoring.rs` and `condition_set_authoring.rs`. The 9 left out are the operations on constraint, equipment-interface and assumption records. The decomposition leaves those records "with their operations" (DL-22; account row P-30), so the list holds none of them. Source: SOW-208; account rows P-22 and P-30; OBJ-017; `DECOMPOSITION.md` §21, DL-22.
- **REQ-003** — Other work adds an operation through IF-08 in files of its own. Each addition supplies its own discoverable example for application and history tests. No existing provider, registry, import list or other addition needs editing. Preserve independent removal and reproducible generation under PRD/CON-04. Source: `DECOMPOSITION.md` §3 ("extension point") and §15 ("the piece of work that defines it shows a second, synthetic addition in its own check").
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
  - "imported" only where an import brought it in. That includes the values PRD/REQ-066 marks as from the file. Only the person imports. Keeping an existing imported value on an edit preserves that source without claiming a fresh import.

  A caller cannot set the origin to one the change did not have. A value the assistant puts in carries its mark (REQ-006) whatever else its origin is.

  This piece writes the origin and the mark into the fields the model's records hold for them, with the value. They are saved with the model, and this piece also records each change's origin on the change (§15, MOD-02's treatment; IF-02; §21, DL-49 (B)).

  A library value or proposal used by the assistant keeps that source and
  carries the assistant's mark and author separately. A source note never
  substitutes for the origin or confirms the value.

  Source: IF-08; `Deliverables.csv` DEL-05-02; SOW-145; PRD/REQ-071; PRD/REQ-090 (carried values); PRD/REQ-003 (a default enters only when the person or the assistant puts it there); PRD/REQ-080 (each value from a library records its file and version); PRD/REQ-076 (importing stays with the person); PRD/REQ-066, SOW-227 and SOW-232 (the values marked as from the file); account row P-25b.
- **REQ-006** — A value the assistant entered keeps the assistant's mark until the person changes it or confirms it. Nothing else removes the mark: not a further change by the assistant, and not the assistant confirming the value.
  - Confirming is an operation of the list. It is the one operation whose effect on the model's record depends on who calls it, beyond recording the author and the actual origin of the value, because PRD/REQ-071 says so: confirming by the person removes the mark, and confirming by the assistant leaves it.
  - The person's confirm keeps the value's origin as it was, and is recorded as the person's change. The confirmation is recorded beside the origin. This is a matter of precision, settled because PRD/REQ-071 "removes the mark but does not say what the origin then says, and keeping both loses nothing the report could show" under PRD/REQ-002 (§21, DL-49 (B)).

  Source: SOW-147; PRD/REQ-071 ("stays marked as entered by the assistant until the person changes or confirms it"); `Deliverables.csv`, DEL-05-02 ("confirming a value the assistant entered removes its mark, keeps its origin and is recorded as the person's change"); §15, MOD-02's treatment; §16, DEL-05-02's row; MOD-09 ("the one list of operations that change a model or an open pack").
- **REQ-007** — An edit by any operation leaves the identity of what it edits unchanged. Source: PRD/REQ-008; IF-02 ("Identities never change through edits"); `DECOMPOSITION.md` §16, DEL-05-02 ("identity unchanged through an edit").
- **REQ-008** — The assistant can make, through the list, every change the person can. No operation is refused, or gives a different result, because of who calls it. The only differences are attribution, the actual origin (REQ-005), the pending mark and confirmation (REQ-006). An operation may still be refused for what the change would do to the model, such as a change to a kept attribute (REQ-013); such a refusal applies to the person and the assistant alike. The refusals the earlier engine and its window made against this go, and the changes they refused are applied with the value requested:
  - the bar on an assistant-authored operation writing the bend flexibility factor k, a SIF, or another component modifier or its source (`src/lib.rs:1724-1759` at `a47e75ffc9`), on every route it covered, library apply among them;
  - the refusal of a value only the person may enter, in operations the window stamped as the assistant's (`apps/desktop/src/services/operationAuthorship.ts`, account row P-25b).

  Source: SOW-143; SOW-207; PRD/REQ-070; PRD/REQ-002 (engineering data comes from the person, "or from the assistant at the person's request"); PRD/CON-09; account rows P-22 and P-25b; OBJ-016.
- **REQ-009** — Operations act on the open document held natively. No call supplies a replacement model or pack. Source: account row P-22 ("Holds the open model instead of receiving it with every call").
- **REQ-010** — The moved code is moved with its history and changed only in the new structure. The earlier version's code is not edited where it stands. Source: SOW-202; PRD/CON-07; account row P-22.
- **REQ-011** — MOD-09 carries none of what the account leaves of the engine.
  - The result-reader exports go from the operations, and the dependency on the report-standing crate is detached with them. Each of these parses its input and returns what other code computes: the result records' `retained_precision`, `reader_verdict` and `semantic_contract` modules, and the report-standing crate, which this piece detaches but does not remove (P-38f). The report-standing reading only gates on a readability computed there. These exports read or gate on a standing computed elsewhere. The machinery computing it remains available through measurement (§11). At `a47e75ffc9` the exports are:
    - the retained-precision, numerical-health, reader dispatch, report-standing, validation, transport, row-semantics and recorded-run readers at `src/lib.rs:990-1170`, which include the uses of report standing at lines 1027 and 1075-1082;
    - the retained-precision semantics export, `src/retained_semantics_binding.rs`, re-exported at `src/lib.rs:36`;
    - their browser wrappers, at lines 1445-1575;
    - the operations' tests of them: `tests/health_one_rule_mixed.rs`, `numerical_health.rs`, `numerical_reading_corpus.rs`, `reader_verdict_binding.rs`, `report_readability_blocked.rs`, `retained_precision_reader.rs` and `retained_precision_semantics.rs`.
  - The engine's on-demand model checks are not carried. At `a47e75ffc9` these are `src/model_checks.rs`, exported at `src/lib.rs:38-42` and wrapped for the browser at lines 1255-1266, and its test `tests/model_checks.rs`. The audit gives that reading (DEL-05-05).
  - The engine's document validator and its vocabulary test are not this piece's: they go to the records with DEL-05-01.

  Source: `DECOMPOSITION.md` §13, D-7; §21, DL-40 and DL-49 (A); account row P-22 ("the result-reader exports go"; "its on-demand model checks (`model_checks.rs`) are not carried … and its document validator moves to the records (DEL-05-01)"); `Deliverables.csv` DEL-05-02 ("the approval queue is left, and so are the engine's on-demand model checks, whose reading the audit gives (DEL-05-05)").
- **REQ-012** — This piece of work shall perform no act owned by another deliverable. Each act and its owner is named in CLM-003: the model's records, their validator and its vocabulary test; the audit; undo, redo and the change history; the operations other pieces add; holding the open model with its revision and the capability list; the window's callers, routing and queue screens; the browser build and its native replacements; the assistant's tools and their endpoint; showing changes and the assistant's mark; library apply and library files; the rules' tests; reading results; carrying values in the layout table; importing models and layouts; the build's order check; and removing what is left of the earlier version. Source: CLM-003; `DECOMPOSITION.md` §15.
- **REQ-013** — Every operation on the list, including one added later through IF-08, refuses a change to a kept attribute.
  - The refusal applies whoever makes the change, the person and the assistant alike, and it leaves the model as it was. It is for what the change would do, not for who makes it.
  - A change to anything else on the same line, component or support is not refused because the attribute is there, since the person can choose by the attribute what a change applies to.
  - PRD/REQ-066 has the person define or remove an imported support, and removing one is the ordinary delete (§21, DL-49 (E)). So removing a support is not refused for the attributes kept with it.
  - Only import supplies kept attributes. Preserve the bytes and source association on edits in place and on both parts of a split. New, copied and repeated records get none. Deleting a record removes them with it and leaves enough for IF-09 to restore them exactly. Apply this to both actors.

  Source: PRD/REQ-066 ("kept with it as the file wrote it and cannot be changed"; "an imported support neither defined nor removed"); SOW-234; `Deliverables.csv`, DEL-05-02 ("a change to an attribute kept from an imported file is refused, whoever asks"); IF-02 ("an attribute kept from an imported file cannot be changed"); §15, MOD-02's treatment; §16, DEL-05-02's row; §21, DL-49 (2).
- **REQ-014** — Every model change is checked by the records' validator (DEL-05-01). Open pack edits use the same atomic operation contract with their own document checks supplied at DEL-08-01. Validate every affected document, including for later IF-08 additions, alone and in a batch. A change whose result the validator finds malformed is refused, and the model is left as it was. Source: `Deliverables.csv`, DEL-05-02 ("every change is checked by the records' validator (DEL-05-01)"); IF-02 ("every opening and every change calls it"); §16, DEL-05-02's row ("every change checked by the records' validator"); §21, DL-49 (A).
- **REQ-015** — When this piece moves the operations, it makes D-7's record in the record of departures (section 13 of `execution/PRODUCT_STRUCTURE.md`), naming the paths of library apply in MOD-09. At `a47e75ffc9`, library apply's code is `src/library_apply.rs`, with its test `tests/library_apply.rs`. The record is live from the change that places those paths there, and stays until DEL-06-03 removes it with them. Source: `Deliverables.csv`, DEL-05-02 ("the paths of library apply, which still sits in the operations, are recorded as departure D-7 when they move (D-7)"); §13 ("The record of a path is made by the piece of work that places the code there, and is live from then: … DEL-05-02 for D-7's library apply when it moves the operations"); §16, DEL-05-02's row; §21, DL-50 (i).
- **REQ-016** — Both actors can edit a note per value, rename nodes, lines and supports, change up without moving geometry and see the loads affected, and explicitly choose the bare-pipe weight basis. The phase 2 case operation accepts an explicit declaration of no pressure regions apart from the model's pressure treatment (§16). Use IF-02's canonical values and original-token checks for operation inputs. Source: SOW-012, SOW-027, §15 and §16.
- **REQ-017** — Adapt P-22's split and transform to preserve attachments, joins and physical loads. An edit of any kind that turns a pipe or changes its local Y keeps the force of each explicit weight on it fixed in model axes. Retain the original record's identity on an in-place edit and give new records distinct identities. DEL-05-04 builds the block actions on this support. Source: P-22, PRD/REQ-008, PRD/REQ-092, PRD/CON-09.

- **AC-001** — Every operation on the list is declared exactly once, in IF-08, and a test caller is served each operation from that declaration. Verified by VER-001.
- **AC-002** — The list holds each of the 46 change kinds that remain when the 9 operations on constraint, equipment-interface and assumption records are taken from the 55 the earlier engine accepts at `a47e75ffc9` (REQ-002). It holds none of those 9. Verified by VER-002.
- **AC-003** — Two independent synthetic operations and their examples are discovered, served and applied alone and together, from files of their own. Removal drops only the removed contribution in fresh and incremental builds. No existing provider or shared list changes. Duplicate identities, missing examples and stale generated inputs fail. Verified by VER-003.
- **AC-004** — A batch with one refused operation leaves the model exactly as it was. A batch with none refused applies every change. A single change by the person and one by the assistant each apply directly. Nothing either call is given asks for an acceptance, and nothing it returns or records asks for or records one. An operation can still be checked without being applied. Verified by VER-004.
- **AC-005** — The recorded origin of each value is the one the change actually gave it, as REQ-005 lists. "Entered" is recorded only for the person's value and "entered by the assistant" only for the assistant's. A value from a library records the file and version it was taken from. No assistant's entry claims a new import. A caller's claim of another origin is not recorded. Each change records its author and request. A library value or proposal the assistant applies retains that origin alongside the author and mark. Verified by VER-005.
- **AC-006** — A value the assistant entered keeps the assistant's mark after other changes, after a further change by the assistant, and after the assistant confirms it. It loses the mark when the person changes it, and, separately, when the person confirms it. After the person's confirm, the value's origin is the one it had before, and the confirm is recorded with the person as its author. Verified by VER-006.
- **AC-007** — After an edit by each operation on the list, the identity of what it edited is unchanged. Verified by VER-007.
- **AC-008** — Each operation on the list applies for the person and for the assistant, and the affected document then holds what the operation asked for: the value requested, in the field an operation writes; the record present, for an operation that adds one; the record gone, for an operation that deletes one. Apart from the recorded author, actual origin and PRD/REQ-071's mark and confirmation, the two documents are the same. This includes writing k, a SIF and another component modifier and its source, directly and through library apply, and a change carrying a value that only the person could enter before. Verified by VER-008.
- **AC-009** — The operations live at `product/crates/operations/`, and the history of each moved file reaches its location under `core/model_operations/operation_applier/` at `a47e75ffc9`. Each file there at `a47e75ffc9` has either been moved or is unchanged: none was edited where it stood. Verified by VER-009.
- **AC-010** — MOD-09 holds no on-demand model check. Verified by VER-010.
- **AC-011** — A model operation acts on the open model held natively, with no model document passed in the call. A pack operation likewise acts on the open pack. Verified by VER-011.
- **AC-012** — The work contains none of the acts CLM-003 assigns to another piece of work. Verified by VER-012.
- **AC-013** — On a model whose records carry a kept attribute, every operation on the list that can address it refuses a change to that attribute. This includes synthetic operations of AC-003 that address the attribute, and the refusal holds when the change comes from the person, from the assistant, or inside a batch. Each refusal leaves the model exactly as it was. A change to another value of the same record applies and leaves the attribute as the file wrote it. For both actors, all in-place edits and both split segments preserve exact attributes and source. New, copied and repeated records get none, and deletion including support removal takes them with the record. Verified by VER-013.
- **AC-014** — Every model operation, including synthetic additions, alone and in a batch, is checked by the records' validator. A second test document uses its own validation with the same atomicity. A change whose result the validator finds malformed is refused with the model exactly as it was, and no change applied in the operation tests leaves a model the validator finds malformed. Verified by VER-014.
- **AC-015** — The change that moves the operations, placing library apply's paths in MOD-09, adds D-7's record naming each of those paths. With it, DEL-01-03's order check passes. With the record removed and the paths left, the check fails. With any or all paths the record names removed and the record left, the check fails. Verified by VER-015.
- **AC-016** — MOD-09 builds with no dependency on the report-standing crate, and holds none of the result-reader exports REQ-011 names, nor their browser wrappers or tests. Verified by VER-016.
- **AC-017** — Both actors can assign and change distinct notes on equal values, edit numbers, names and tags on nodes, lines and supports, and keep all identities, references, other notes, existing origins and pending marks intact. Verified by VER-017.
- **AC-018** — Both actors can change signed up with unchanged geometry and the affected loads identified, and choose either conflicting bare-weight source, recording mass or force per length and conversion. Both actors can state that a case has no pressure regions. Operation checks and application agree under P-24, including exact integer refusal before rounding. Verified by VER-018.
- **AC-019** — A valid split or connected transform keeps the joints, attachments and physical effect of each load as requested, once, for either actor. Any other edit that turns a pipe or changes its local Y keeps each explicit weight on it as REQ-017 requires, or is refused with the model unchanged. Verified by VER-019.

## Production and Verification Method — Praxeology

Choices that define the product:

- The earlier engine is moved with its history and then adapted; it is not
  written again (PRD/CON-10; account row P-22). Recording who made a change is
  written again natively (account row P-25b).
- Whether a change applies depends on what it does to the model, never on
  who makes it (PRD/REQ-070). What confirming does to the assistant's mark is
  the one effect that depends on the author (PRD/REQ-071; REQ-006).
- Retain an opened bend's plane, chord and radius when its angle has
  not been entered. Check that they define a minor arc and use its
  length to check stations. A change of flexibility supplies no angle.
  Continue to check any entered angle against the geometry.
- An existing section mass choice backed by the member's dimensions
  and material density can be selected again. Never restore an invalidated
  section weight or infer a choice between conflicting sources.
- Changing up identifies generated and explicitly quantified weights,
  including separate couples, without changing any action. The explicit
  designation is what counts. A vertical force alone can be thrust.
  A connected transform carries the application point and eccentricity
  with the run. A quantified weight force stays fixed in model axes.
  Resolve its components in the new local frame when applicable. For a
  stored couple, account for reflection and reversal of the gravity axis.
  Take that axis from the action's own force or, if it has none, from the
  common axis of the explicit weight forces in its load case, never from
  the current up. An attached weight force without a known direction
  leaves no usable evidence of the axis.
  Refuse an ambiguous tilt by action id when the offset along gravity
  needed to find the new moment is unknown. A translation needs no such
  offset.
- A connected transform keeps ordinary local components, with the signs a
  mirror requires, and turns the entered local Y with the member. Compare
  each nonzero local force, distributed force, couple and eccentricity that
  has a direction, and the bow of a defined bend, with the direction the
  move requests. Use the solver’s axes and arc at the stored coordinates.
  Allow at most one millionth of a radian of rounding in each direction, so
  that short members far from the origin can still move. Refuse a larger
  error, naming the action and member or the bend. A missing local Y gives
  no transverse direction.
- A transform moves or copies the selected pipes and components together.
  Each selected component turns with its connections, directions, offsets,
  centre of gravity and attachments. A selected expansion joint carries the
  pipe it replaces. A copy gives each selected member and node a distinct
  new identity, except at an explicitly joined end. To join one end, name
  its source node and the existing target node in both the join and the
  identity map. The source must belong to just one selected member, counting
  an expansion joint and the pipe it replaces as one. The target stays where
  it is. Its position must match the transformed source within DEL-05-04
  REQ-002, exactly when no rotation or unit conversion is involved.
  Coincidence alone never joins nodes. A bend moves with its end, centre and
  tangent nodes, its ends, its directions and what is attached to it. Refuse
  a move that would put a kink between a selected bend and a pipe left out
  where the two were in line, by the limit that inserting a bend uses, and
  name both. Refuse a move that would leave an end or a terminal of a
  selected component behind. Where the two already met at an angle, a larger
  angle is not reported, because a receipt has no place for a warning yet.
- Refuse an in-place rotation or mirror where a selected pipe or component
  meets a component that is left out, or where the turn would move a node or
  an end of one, whatever the component holds, and name it. An unselected
  expansion joint may turn with the pipe that it replaces only if the two
  name two nodes and no end, and neither is in a pressure region. A shift or
  a copy is not refused for this reason.
- Every other edit that changes a pipe's chord or local Y keeps the explicit
  weights on it by one rule. The force stays fixed in model axes. When the
  chord turns, an offset and the arm of a stored couple turn with the pipe.
  Its axes before and after that turn both use the local Y reference it had.
  A new local Y names the axes again and moves neither end, so the force,
  offset and couple all stay fixed in model axes. That holds on a bend too,
  although its arc then bows another way. The receipt names each explicit
  weight with an offset or couple on that bend among the affected loads.
  Read those axes with the solver's own function from coordinates in metres.
  A component that does not change keeps its source, note and pending mark.
  A split keeps the direction on both parts even where the new join rounds.
  Without a local Y there are no axes to correct in. A weight along such a
  pipe may follow the rounding of its nodes by up to one millionth of a
  radian, which moves at most a millionth of its force sideways and lets
  ordinary splits work far from the origin. Refuse a larger turn.
  An entry in local axes and the same entry in model axes give the same
  result. The rule covers node moves, reconnections, components and their
  ends, each step of a batch, unselected pipes beside a connected transform
  and operations added through IF-08. Refuse by action and pipe when a
  direction it needs is unknown before or after the edit, or when a couple
  tilts ambiguously. The first valid local Y gives earlier local components
  their direction and leaves them as entered. Ordinary loads keep their
  components. DEL-05-03 governs undo and redo of these corrections.
- A straight component with two ends carries its centre of gravity with
  its body, like the arm of an eccentric load. Leaving it behind or
  guessing the roll changes the moment of its weight. Keep the offset
  from the to-node in model axes. When an ordinary edit turns the chord,
  including a reversal, keep the offset’s components in the frames defined
  by the old local Y on both chords, using the solver’s axes as above.
  A stretch does not scale it. Changing local Y alone does not turn it.
  A shift that moves one shared node has the same effect as moving that
  node alone. The refusal beside an unselected component on an in-place
  rotation or mirror still holds. An expansion joint that turns with its
  pipe turns only once.
  Without a usable reference, only a zero or axial offset has a unique
  result after a turn. Otherwise refuse the turn, name the component and
  say how to give a usable local Y first. A complete offset supplied with
  the turn takes its place without turning again. Refuse a partial
  replacement or an incomplete offset on a turn and say to enter all
  three values or edit separately. Infer no missing offset. A first
  chord has no earlier direction to preserve.
- This piece of work changes permissions. It removes the earlier engine's
  bar on the assistant writing k, SIFs and other component modifiers, and the
  acceptance marker and acceptance record, as REQ-004 states them. Under `AGENTS.md` ("Verification"), its author adds VER-008 as
  the targeted regression check. The reviewer runs VER-008, and VER-004's
  direct-apply cases, and repeats VER-013 and VER-017 to VER-019 at the
  reviewed head for stored data and numerical meaning.
- The check is cheap and runs on every change (`DECOMPOSITION.md` §16). What
  it observes is the operation tests.

- **VER-001** — Executable check (observes the operation tests' test caller and the list): each operation is obtained from its one declaration in IF-08. A search of the product for each operation's kind name finds it declared nowhere else.
- **VER-002** — Comparison with a named reference (the change kinds accepted at `a47e75ffc9` by `check_kinds` in `core/model_operations/operation_applier/src/lib.rs` and by the four authoring modules named in REQ-002, less P-30's records): each of the 46 kinds that remain is on the list, and none of the 9 on P-30's records is on it.
- **VER-003** — Executable check of actual operation discovery. Add two independent operations, including a placement like a hanger selection, each with its own example. Build and apply each and both. Remove each in turn and rebuild clean and incrementally. Compare lists, example discovery, dispatch and refusal of removed names. Check the diff for any edit to existing provider files, registries, imports or examples. Plant a duplicate identity, omit an example and, wherever generated inputs are used, leave one stale. Each must fail. Repeat on real placement at DEL-03-10/AC-013 through IF-29, IF-28 and IF-09.
- **VER-004** — Executable check (observes the model before and after, the inputs each call reads, and everything each apply returns and records): a batch with one operation built to be refused leaves the model byte-identical. A batch with none refused applies all its changes. A person's change and an assistant's change apply with no acceptance input, and no field of the outcome, the change record or the history asks for or records an acceptance. A check without applying returns its finding and leaves the model unchanged.
- **VER-005** — Executable check (observes the recorded origin against what each test change did): changes that enter a value as the person and as the assistant, and, as the person, carry one from the row above, put a proposal in, take one from a test library file of known name and version, and bring one in by the import route, each record the origin of REQ-005. A library value records that file's name and version. The same changes with a caller's claim of another origin, "entered" for the assistant's or "entered by the assistant" for the person's among them, record the actual origin. An assistant's entry cannot claim an import. Apply proposals and library values also as the assistant and check origin, exact source, authorship and pending mark independently. Use native test inputs for later providers, including distinct library content with equal names and versions. Each change records its author and its request.
- **VER-006** — Executable check (observes a value's mark across a sequence of changes): a value the assistant entered keeps the mark through another change, a further change by the assistant and the assistant's confirm. It loses the mark after the person changes it and, on a fresh value, after the person confirms it. After that confirm the value's origin equals its origin before, and the confirm's change record names the person as author. Repeat for library and proposed values, keeping the source on both confirmation calls and checking who made each.
- **VER-007** — Executable check (observes identities before and after): for each operation on the list, the identity of every record it edits is unchanged by the edit.
- **VER-008** — Executable check (observes, for each author, whether the change applied and the value of the field it writes, then the two documents compared): each operation on the list is applied once as the person and once as the assistant. Each application must apply, and the affected document must hold what the operation asked for: the value requested in the field an operation writes (for library apply, the library's value), the record present for an operation that adds one, and the record gone for an operation that deletes one. The writes of k, a SIF and another component modifier and its source are included, directly and through library apply. The two resulting documents must then be equal apart from author, actual origin, pending mark and the personal confirmation in VER-006.
- **VER-009** — Executable check (observes Git history and the tree): the check examines all merge parents and traces each moved file to its path at `a47e75ffc9`. In the move commit, each file under `core/model_operations/operation_applier/` is a rename with no content change, or is left unchanged.
- **VER-010** — Executable check (observes MOD-09's exports, source tree and tests): no on-demand model check is exported, wrapped or tested in MOD-09, and none of the carried on-demand model-check files or implementations (`model_checks.rs`, `tests/model_checks.rs`, or any copy of them, even unreferenced or uncompiled) is present in MOD-09.
- **VER-011** — Executable check (observes the call surface of IF-08): no call that applies or checks a model operation takes a model document. Check an equivalent second document with the stand-in operation, then the real pack when DEL-08-01 lands.
- **VER-012** — Judgment by the reviewer of the pull request (an agent that did not write it): reads the diff against CLM-003 and names any act there assigned to another piece of work.
- **VER-013** — Executable check (observes the model and each outcome, on test records carrying a kept attribute, no importer needed): each operation on the list that can address the attribute, the synthetic one of VER-003 included, is applied to change it as the person, as the assistant and inside a batch, and each is refused with the model byte-identical; a change to another value of the same record applies, and the attribute stays byte-identical to what the record held; removing a support that carries a kept attribute applies. For each actor try to forge, remove, reassign or copy the attribute. Compare each permitted in-place edit and both split segments with the original bytes and source. Check absence on new and copied records, including multiple copies, and removal with a line, component or support on delete. Repeat for pattern generation at DEL-05-04.
- **VER-014** — Executable check (observes each outcome, the model and the validator's finding on it): the synthetic operation of VER-003, written so that its result is malformed by the records' validator, is refused with the model byte-identical, alone and inside a batch. After every change the operation tests apply, by every operation on the list, the validator finds the model well formed. Give a synthetic second document its own validator through IF-08. Reject malformed edits to it atomically without passing its records to the model validator.
- **VER-015** — Executable check (observes the record of departures and DEL-01-03's order check on the move's change): the change that places library apply's paths in MOD-09 adds D-7's record naming each of them, and the order check passes. With the record removed and the paths left, it fails. Remove each path separately and then all, retaining the record. Each fails.
- **VER-016** — Executable check (observes MOD-09's build graph, its exports and its files): MOD-09 has no dependency on the report-standing crate, and none of REQ-011's result-reader exports, browser wrappers or tests is present.
- **VER-017** — Executable check of IF-08 edits by both actors. Change two notes independently on equal values and rename each label type. Compare identities, references, notes, sources and existing marks, including a pending value without a note. The new changes carry their own author and request. Repeat through IF-09 at DEL-05-03.
- **VER-018** — Executable check of original inputs and resulting records. Change up between signed axes with gravity and elevation-dependent loads and an unaffected fixed load. Compare the affected list and all coordinates. Leave imported and density/section-derived weights in conflict, then choose each independently and verify the source, units and gravity conversion. Check large values and factors across 2^53 and 1e80 against IF-02 bytes and hashes. Refuse an out-of-range integer token that would round into range without mutating the model. Exercise check-only, direct and batch application by each actor. With the model's pressure treatment given, create the cantilever case and declare no pressure regions through IF-08 as each actor. Check that leaving the choice unanswered does not make that declaration.
- **VER-019** — Executable check of a split and a rotation in place by each actor. Split a 10 m straight pipe at 4 m with a 1 kN transverse point load at 7 m. Check exactly one load 3 m into segment two and a 7 kN·m moment about the root by force times distance. Rotate a connected loaded run about a fixed pivot, checking shared nodes, unselected incident pipe, attachments, load point, direction and moment against the requested transformation. A blanket attachment refusal as in `geometry_operations.rs:334–361,430` fails. Move either node of a pipe, change its local Y, reconnect it and reverse it by three reconnections, and move and aim a component, with explicit weights, offsets and couples in local and model axes. Compare the results with statics by hand and with a separate brute-force trial, by each actor, alone, in a batch and through undo and redo. Include nearly parallel local Y, mixed units and coordinates far from the origin. Check that each refusal caused by a weight names the action and pipe and changes nothing. A chord or local Y that is invalid for any pipe is refused by its own check first. Through both callers, move a valve’s end and reconnect it to turn the chord a quarter turn. Compare the generated force and moments with statics by hand. Check a reversal, a stretch, a change of local Y alone, axial and transverse offsets without local Y, and complete and partial replacements with a turn. Shift, rotate, mirror and copy loaded runs with both callers. Check both transverse axes, an expansion joint replacing a pipe, an eccentric force and a couple by statics, and both end tangents of an unloaded bend. Include a reversal, a skew error, errors just below and above one millionth of a radian and a valid near-parallel reference. Check the same invalid chord or local Y with and without a weight.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is fewer places where an operation is named, and less code in MOD-09 than was moved: the acceptance marker and record, the bar on the assistant, the result-reader exports and the report-standing dependency go. That may never be traded for an operation applied in part, a change that loses its author, request or origin, or an identity that changes through an edit.
- **AX-002** — Better is the person and the assistant differing in nothing but what PRD/REQ-071 makes them differ in: the recorded author, the actual origin of the value, and the mark only the person clears. That may never be gained by dropping a check that refuses an operation for what it would do to the model. Such a check applies equally whoever makes the change.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-002 | OBJ-001, OBJ-002, OBJ-003, OBJ-004, OBJ-005, OBJ-006 | REQ-001, CLM-001 | AC-001 | VER-001 | The test caller alone cannot show "declared once"; the search for a second declaration can. A list served correctly while a kind is declared again elsewhere fails the search. |
| OUT-001 | OBJ-017 | REQ-002, CLM-003 | AC-002 | VER-002 | The population comes from the earlier engine at `a47e75ffc9` and the account, not from the new list. A kind missing from the list fails, and so does a P-30 kind present in it. |
| OUT-002 | OBJ-001, OBJ-005 | REQ-003, CLM-002 | AC-003 | VER-003 | A central registration edit, missing or stale example, duplicate or residual operation fails even if a single extension works. The later hanger check confirms the full path when available. |
| OUT-004 | OBJ-005, OBJ-016 | REQ-004 | AC-004 | VER-004 | A partial batch fails the byte comparison. An acceptance asked for in the input fails, and so does one stamped on the outcome, the change record or the history whatever the input. Removing the check-only mode fails its case. |
| OUT-003 | OBJ-005, OBJ-011 | REQ-005 | AC-005 | VER-005 | The expected origin is what the test change did, not what the caller or the test asks to be recorded. False provenance fails its case: "entered by the assistant" on the person's value, "entered" on the assistant's, "imported" on the assistant's, or a library value with the wrong file or version or none. The library file and version come from the test file, independent of the record. |
| OUT-003 | OBJ-005, OBJ-011 | REQ-006 | AC-006 | VER-006 | A mark cleared by the assistant's own change or by its confirm fails the sequence. So does a mark kept after the person changes or confirms the value. A confirm that acts the same whoever calls it fails one of the two cases. A person's confirm that rewrites the origin, or is recorded as anyone's but the person's, fails. |
| OUT-002 | OBJ-001 | REQ-007 | AC-007 | VER-007 | Each operation on the list is exercised. An operation that re-creates a record under a new identity fails. |
| OUT-004 | OBJ-001, OBJ-005, OBJ-016 | REQ-008 | AC-008 | VER-008 | Each author's application is checked on its own against the value requested, so a refusal kept for both authors fails even though the two models would agree. The comparison then catches any other difference by author. This is the targeted regression check for the change of permissions, and the reviewer's decisive comparison. |
| OUT-001 | OBJ-017 | REQ-010 | AC-009 | VER-009 | A copy without history, or an edit at the old location, fails. |
| OUT-005 | OBJ-017 | REQ-011, CLM-001 | AC-010 | VER-010 | A carried on-demand model check left in MOD-09—exported, wrapped, tested, or sitting uncompiled or unreferenced in the tree—fails. |
| OUT-005 | OBJ-017 | REQ-011 | AC-016 | VER-016 | The build graph shows the dependency. A remaining report-standing dependency, or any one of the listed exports, wrappers or tests, fails. The list comes from the engine at `a47e75ffc9`, not from MOD-09. |
| OUT-001 | OBJ-001, OBJ-005 | REQ-009 | AC-011 | VER-011 | It observes the call surface, a proxy for where the model is held. Which part holds the open model in the session is DEL-10-01's, and is checked there. |
| OUT-001 | OBJ-017 | REQ-012, CLM-003 | AC-012 | VER-012 | The owners come from `DECOMPOSITION.md` §15 and the account. The reviewer's reading is the only examination; no check derives it. |
| OUT-002 | OBJ-004 | REQ-013, REQ-008 | AC-013 | VER-013 | The population is every operation on the list, not only those built to change attributes. Including the synthetic operation shows that the rule is held by the list, not by each operation. A change let through for either author or inside a batch fails. So do a refusal that leaves any trace in the model, a record made unchangeable as a whole, and a support that cannot be removed. Lost sources on split, false ones on copies and attributes left behind after deletion fail. |
| OUT-006 | OBJ-017 | REQ-014 | AC-014 | VER-014 | The synthetic model operation shows the validator called by the list, not by each operation: an operation that skips it applies the malformed result and fails, alone or in a batch. The sweep over the operation tests catches an operation whose result the validator would refuse. |
| OUT-005 | OBJ-017 | REQ-015, CLM-002 | AC-015 | VER-015 | The order check is DEL-01-03's. This check shows that the record exists from the move and names the paths. A record missing at the move, a record naming paths library apply does not take, or a live record missing any named path fails. |
| OUT-002 | OBJ-001, OBJ-006 | REQ-016, REQ-007 | AC-017 | VER-017 | A note keyed by magnitude, an implicit confirmation or a reference broken by renaming fails. |
| OUT-002 | OBJ-001, OBJ-011 | REQ-016, REQ-005 | AC-018 | VER-018 | A rotated model, hidden source conflict, implicit pressure choice, double conversion or rounded invalid integer fails. |
| OUT-001 | OBJ-001, OBJ-004 | REQ-017, REQ-013 | AC-019 | VER-019 | A refused connected edit, detached or duplicated load or changed moment arm fails against the requested geometry. |
