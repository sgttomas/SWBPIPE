---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-05-01
package_id: PKG-05
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-004, SOW-005, SOW-006, SOW-007, SOW-008, SOW-009, SOW-010, SOW-011, SOW-012, SOW-014, SOW-017, SOW-023, SOW-027, SOW-052, SOW-147, SOW-234]
package_objective_refs: [OBJ-001, OBJ-003, OBJ-004, OBJ-005, OBJ-006, OBJ-011]
---

# The model's records

## Purpose and Objective Traceability

The records of a model are taken out of the solver into a part of their own,
with one definition from which the window's types and the tool schemas are
generated. Every element, support, snubber, load, case and combination has an
identity, labels apart from that identity, a unit on every quantity, and a
place for a source note on each entered value. The records hold the signed
up axis, the bare-weight basis, independent test inputs and each bend's
flexibility in each plane. They use one canonical form for engineering
numbers, storage and hashing. Origin, author and pending mark are distinct.
Only the person changing or confirming a value clears its mark. Confirmation
is saved beside the value with its origin intact. An offered default enters
only by choice. An attribute kept from
an imported file is held as kept and unchangeable; an imported component the
import could not classify is held as unclassified, and an imported support as
not yet defined, until the person classifies the one, or defines or removes
the other. The one validator of what a valid model is, the earlier version's
document validator in its operation engine, is placed with the records, and
every opening and every change calls it. Every exact-route model gives
identical results before and after. Original pressure-free requests remain
readable for test replay through measurement. (`Deliverables.csv`, DEL-05-01.)

Most parts of the product read this definition. Result records, loads, stress
recovery, case solving, combinations, operations, the audit, libraries, rules,
hanger sizing, the project store, CAEPIPE exchange, PCF import, the report and
the application core depend on it (MOD-04 to MOD-17, and MOD-19); the window's parts and the assistant's tools read its
generated projections. Units (MOD-01) and the solver kernel (MOD-03) do not
read it (`execution/PRODUCT_STRUCTURE.md` §13). It is defined once, up front, with every field the
requirements name, so that later pieces of work use the fields and do not each
add them (decomposition §15, MOD-02's treatment; DL-30). The piece is in
phase 2 and lies on the thin end-to-end path of decomposition §16: the
cantilever the owner first sees working is held in these records.

The piece serves six objectives of decomposition §4: OBJ-001, activity A from
start to finish (the person can model the system and set up its cases);
OBJ-003, activity C (a result, a report and a recorded change each say exactly
what they refer to, through exchange); OBJ-004, activity D (an imported
layout's kept attributes, unclassified components and supports not yet
defined are held in the records); OBJ-005, activity E (a value the assistant
entered stays marked); OBJ-006, the report (each entered value
can carry where it came from); and OBJ-011, the engineer stays responsible and
informed (no default enters silently, and nothing is taken from a published
standard).

| Scope item | What this piece contributes | Objectives | PRD |
|---|---|---|---|
| SOW-004 | Records for nodes joined by straight pipes and bends | OBJ-001 | PRD/REQ-001 |
| SOW-005 | Records for tees and branches | OBJ-001 | PRD/REQ-001 |
| SOW-006 | Records for reducers | OBJ-001 | PRD/REQ-001 |
| SOW-007 | Records for valves and flanges, with the person's choice of whether one is given a pipe section | OBJ-001 | PRD/REQ-001, PRD/REQ-044 |
| SOW-008 | Records for expansion joints | OBJ-001 | PRD/REQ-001 |
| SOW-009 | Records for rigid elements | OBJ-001 | PRD/REQ-001 |
| SOW-010 | Records for supports, hangers and snubbers placed on the model | OBJ-001 | PRD/REQ-001 |
| SOW-011 | Fields for pipe dimensions, material properties, flexibility factors and stress intensification factors, entered and never supplied from a published standard | OBJ-001, OBJ-011 | PRD/REQ-002, `docs/PRD.md` §5 |
| SOW-012 | A source note on each entered value, which the report can show | OBJ-006 | PRD/REQ-002, PRD/REQ-082 |
| SOW-014 | A default held as a default until the person or the assistant puts it in | OBJ-011 | PRD/REQ-003 |
| SOW-017 | A unit on every quantity, SI and US customary mixed in one model | OBJ-001 | PRD/REQ-005 |
| SOW-023 | An identity on everything in the model that stays the same through edits, saving and exchange | OBJ-001, OBJ-003 | PRD/REQ-008 |
| SOW-027 | Numbers, names and tags on nodes, lines and supports, held as labels apart from identity | OBJ-001 | PRD/REQ-091 |
| SOW-052 | Load cases as any set of loads the person puts together, with no fixed kinds | OBJ-001 | PRD/REQ-011 |
| SOW-147 | Each entered value's origin, and the assistant's mark on a value it entered, held with the value and saved with the model until the person changes or confirms it | OBJ-005, OBJ-011 | PRD/REQ-071 |
| SOW-234 | A kept attribute held with its line, component or support as the file wrote it, defined as kept and unchangeable | OBJ-004 | PRD/REQ-066 |

Several of these items are shared. This piece makes the model able to hold
each thing; the mechanics that solve it, the layout table that enters it, the
place a default is shown and the report that prints a source belong to the
pieces named in CLM-003.

## Deliverable Definition — Ontology

Words, as decomposition §3 uses them:

- A **record** is one thing the model holds: a node, an element, a support, a
  snubber, a load, a load case, a combination, an operating condition, a
  material, a section, a line, and the others the requirements name.
- An **identity** stays the same through edits, saving and exchange
  (PRD/REQ-008). A **label** is a number, name or tag the person gives and can
  change (PRD/REQ-091). The two are kept apart.
- An **entered value** is engineering data the person, or the assistant at the
  person's request, puts in (PRD/REQ-002). A **source note** says where an
  entered value came from.
- A **default** is a value SWBPIPE offers. It is held and shown as a default and
  is not an entered value until the person or the assistant puts it there
  (PRD/REQ-003).
- A **projection** is a file generated from the record definition: the window's
  types and the tool schemas (MOD-02).
- A **kept attribute** is whatever a PCF file says of a line, a component or a
  support beyond what is brought in as the layout and the four values: kept as
  the file wrote it, unchangeable and not interpreted (decomposition §3;
  PRD/REQ-066).
- An entered value's **origin** is where it came from (the operations name
  the origins: entered, carried from the row above, proposed, from a library
  file and version, imported, or entered by the assistant; `Deliverables.csv`,
  DEL-05-02). The **author** is who put it there, even when
  the source is a proposal or a library. The **assistant's mark** stays
  on a value the assistant entered until the person changes or confirms it (PRD/REQ-071).
- The **records' validator** is the one validator of what a valid model is:
  the earlier version's document validator, moved from its operation engine
  into the records (DL-49 (A)). Its **vocabulary test** checks that the
  validator shares one vocabulary with library import and with the rules; it
  has a **library half** and a **rules half** (D-9).
- An **exact-route model of the evidence** is a representable request in
  DEL-02-01's inventory that declares a pressure treatment, including refusals.
  This covers G1 to G4, solved in sparse
  mode, together with each representable declaring request listed as publishing
  no result in sparse mode (as DEL-03-01 defines the term). The **bound set**
  is G1 to G3 (decomposition §11). Declaring nonfinite refusal controls
  are additional typed inputs from DEL-02-01 and have no JSON model.

Outputs:

- **OUT-001** — The record definition: one definition of every record of a model, with its identity, labels, units and source notes, in MOD-02, model records (planned location `product/crates/model-records/`). It defines IF-02, the model's records. Serves SOW-004 to SOW-012, SOW-014, SOW-017, SOW-023, SOW-027 and SOW-052. IF-02 includes the canonical encoding and hashing of model data and the validator vocabularies.
- **OUT-002** — The generated projections: the window's types and the tool schemas, generated from OUT-001 together with the means that generates them. The generator is kept with the model records, in `product/crates/model-records/`. Each generated file is kept in the part that uses it, in a folder named `generated/`, so that no part reads another part's files against the order; they are never written by hand (`execution/PRODUCT_STRUCTURE.md` §13, Locations). DEL-01-01 makes each part's build unit at its location, empty, with its declared dependencies (same section), so each part that uses a projection has its unit when this piece lands. Serves SOW-023 and the use of every other scope item by the window and the assistant.
- **OUT-003** — MOD-07, case solving (planned location `product/crates/case-solving/`), changed so that it defines no model record and reads the records from MOD-02. This removes departure D-1. Serves SOW-004 to SOW-010, SOW-017 and SOW-052.
- **OUT-004** — The record tests, and the before-and-after comparisons that show the extraction changed no result. Serves every scope item above.
- **OUT-005** — The records' validator, in MOD-02 (`product/crates/model-records/`), moved with its history from the operation engine with its own tests, called on every opening and every change; and its vocabulary test, detached at the move, its library half and its rules half each kept at a moved path of its own out of the build, each with a departure record of its own (D-9). Serves every scope item above, by deciding what a valid model holding it is.

Claims:

- **CLM-001** — Where the records are, at commit `a47e75ffc9`, as moved by DEL-03-01. They are defined inside the mechanics adapter as `PreviewModel` (`core/product_physics/src/lib.rs:231`), departure D-1 of decomposition §13. Its wire form refuses any key it does not declare (`lib.rs:309-311`). The solver's readers of the model are `core/product_physics/src/model_fields.rs`, `model_format.rs`, `document_members.rs` and `model_settings.rs`; `model_fields.rs` refuses an undeclared key by name before anything is solved (`model_fields.rs:1-18`). The model document schema is `schemas/model.schema.yaml`; the unit and load-reference schemas are `schemas/units.schema.yaml` and `schemas/load_reference_state.schema.json`; canonical JSON and hashing is `core/serialization/canonical_json/`. The hashing used for the store's state records is the sorted-compact serializer in `apps/desktop/src-tauri/src/model_states.rs` (lines 18-24 and 146-160), not that crate. The document validator is `core/model_operations/operation_applier/src/document_validator.rs` (`validate_model_document`, line 219), with its tests in `src/document_validator_tests.rs`, compiled as part of it (`document_validator.rs:1086`). Its vocabulary test is one test function, `vocabularies_match_their_owning_crates` (`document_validator_tests.rs:291-341`): it takes library import's provenance fields and kinds and the rule pack's checksum from those crates (lines 293-294, which the engine declares as test-only dependencies, `Cargo.toml:43-44`); lines 296-299 compare the library vocabulary, lines 300-327 the rule pack's, and lines 329-340 the constraint vocabulary against `schemas/constraint.schema.json`, using neither crate.
- **CLM-002** — The carried sources in `EarlierVersionAccount.csv` move with history (PRD/CON-07). Adapt P-21a with per-value notes, lining, coating, signed up and independent test inputs. Keep spectra as data. Omit pressure-free-only options from the product schema while retaining original inputs for tests. Adapt P-21b to read the records and preserve replay (D-4). Move P-21c unchanged. Adapt P-24's binary64 form for model, storage and hashing. P-22's validator and tests move here. Its on-demand checks do not carry, as DEL-05-05 gives that reading.
- **CLM-003** — What neighbouring pieces of work own that a builder might take for this piece's. Solving the elements, supports and loads these records hold belongs to `DEL-03-01`, which moves the kept solver; solving each case with its support behaviour belongs to `DEL-03-03`; the snubber's two-step solve to `DEL-03-05`; generating wind, lining and coating loads to `DEL-03-07`; isolating the pressure-free route to `DEL-03-11`, preserving its replay through `DEL-03-13` and removing it after measurement to `DEL-03-02`. Forming combinations belongs to `DEL-04-01`, envelopes to `DEL-04-02`, categories and proposed cases to `DEL-04-03`. The operations that change records, and the record of who made each change, for which request and from what source, belong to `DEL-05-02`, and so do calling the records' validator on every change ("every change checked by the records' validator", §16) and confirming a value the assistant entered, which "removes its mark, keeps its origin and is recorded as the person's change" (§16); showing the assistant's mark belongs to `DEL-10-04`, `DEL-10-08` and `DEL-11-04` (SOW-147); opening a model file, whose open calls the records' validator and refuses a model it finds malformed, to `DEL-06-04`. Undo and redo belong to `DEL-05-03`; the setup step's list of missing values, and raising and marking findings, to `DEL-05-05`. The solver's refusal of a model holding a component not yet classified or a support not yet defined belongs to `DEL-03-14`; the operations that classify an imported component and define an imported support belong to `DEL-09-04` (DL-49 (E)); the setup step lists them (`DEL-05-05`). Restoring the vocabulary test's library half among the libraries' tests belongs to `DEL-06-03`, and its rules half among the rules' tests to `DEL-08-01`, each removing its own departure record (D-9). DEL-05-05 shows missing values in place in the layout table and forms. A kept attribute cannot be changed: this piece defines the field as kept and unchangeable; refusing a change to it belongs to `DEL-05-02`, through whose operations every change passes; `DEL-05-04`'s check shows a change applied to the elements chosen by a kept attribute, and "a find-and-change that would change the attribute refused and reported as refused, the attribute left unchanged" (§16); `DEL-10-04`'s check shows a change to a kept attribute refused where the model is listed by kind (IF-02: "an attribute kept from an imported file cannot be changed"; §15, MOD-02's treatment; DL-49 (2)). Reading a PCF file and entering what it brings in, the kept attributes and the values marked as from the file included, belongs to `DEL-09-04`. Saving and reopening the model file belongs to `DEL-06-04`, and the project file with its state records and their hashing to `DEL-06-01`. Showing a default in the place a value is entered belongs to `DEL-10-08` at the move, `DEL-10-05` for cases and loads and to `DEL-10-02` for the layout table, which also enters rows and carried values. Printing source notes in the report belongs to `DEL-07-03`. Serving the tools from the capability list belongs to `DEL-10-01` and `DEL-11-01`. Identity through exchange with CAEPIPE is shown by `DEL-09-01` and `DEL-09-02`. Recording the earlier version's results and owning the translator that turns each captured request into a model belongs to `DEL-02-01`; carrying the reference packages and benchmark models with their independent expected values belongs to `DEL-02-02`; the new expected values to `DEL-02-03` and `DEL-02-04`. The generator comparison that fails a stale generated file belongs to `DEL-01-02`, and the build-order check, which fails a departure record removed while a path it names still exists and a live record whose paths are gone, to `DEL-01-03`.
- **CLM-004** — The order this piece sits in (decomposition §15). MOD-02 order: DEL-03-01 > DEL-05-01 > DEL-03-11 > DEL-03-02 > DEL-04-01. The last step removes any interim sum adapter without changing the records. MOD-07 order: DEL-03-01 > DEL-05-01 > DEL-03-11 > DEL-03-13 > DEL-03-02 > DEL-03-12 > DEL-03-09 > DEL-03-03 > DEL-03-07 > DEL-03-08 > DEL-04-01 > DEL-03-04 > DEL-03-05 > DEL-03-06 > DEL-03-14 > DEL-05-05. So DEL-03-01 has landed before this piece, and DEL-03-11 waits on it. The operations (DEL-05-02) need this piece ("a need, not an order", DL-49 (C)), and the path through undo is DEL-03-01 > DEL-05-01 > DEL-05-02 > DEL-10-01 > DEL-05-03 > DEL-10-09 (§16). The earlier version's results are recorded by DEL-02-01 before any piece of work that changes solver code (DL-14). The generator comparison (DEL-01-02) and the build-order check that honours a recorded departure until its removal (DEL-01-03) are phase-1 work (§10, §16). After this piece, later pieces use the fields it defines and do not add them. Five rely on the fields for the import of a layout: DEL-09-04 enters them on import; DEL-03-14 makes the solver refuse a model with an unclassified component or an undefined support; DEL-05-05 lists each as preventing a solve, "as the solver's admission check refuses them (DEL-03-14)", and raises one weight repeated across unlike components, marked as from a file, as a finding; DEL-05-04 shows a change applied to the elements chosen by a kept attribute, and a find-and-change that would change it refused and reported as refused; DEL-10-04 shows a kept attribute read where the model is listed by kind and a change to it there refused. The checks of DEL-03-14, DEL-05-04, DEL-05-05 and DEL-10-04 run on model records that carry these fields, with no importer (§16; DL-48; DL-49 (1)), so the fields exist from this piece on. A field found wrong by a later piece is changed by it, one such change at a time in the order of the phases, each carrying PRD/CON-01's comparison and the expected values (§15).
- **CLM-005** — IF-02, the model's records (decomposition §14, kept current in `execution/PRODUCT_STRUCTURE.md` §14): in-process; stored inside the project file; generated into the window's types and the tool schemas. What it gives: the model's records, including every field the requirements name. One canonical form serves the model, storage and hashing. Identities never change through edits, saving and exchange; a default is held as a default; each entered value can carry its source and carries its origin, and a value the assistant entered carries the assistant's mark until the person changes or confirms it; an attribute kept from an imported file cannot be changed; the one validator of what a valid model is lives here, and every opening and every change calls it; the projections are generated, never written by hand. How it may change: free until the first release and versioned from it; a later change follows MOD-02's order.
- **CLM-006** — Reserved to the owner: any tolerance or threshold, the rule for agreement included, which `docs/PRD.md` states (PRD/CON-01, PRD/CON-02); widening the exception for a reference that asserts no accuracy (PRD/CON-02: "that exception is not widened without the owner"); changes to `docs/PRD.md` and to the decomposition; and accepting a risk (`AGENTS.md`, "The owner's"; decomposition §19).
- **CLM-007** — DEL-02-01 keeps the inherited-miss list with the reference data and reads it in its comparison (§15). Only the owner accepts that risk and adds or removes entries, each with the decision beside it. The list starts empty. An inherited PRD/CON-02 miss is reported by name with both values and stays unmet for the product. It stops the change unless preserved exactly under §15 or listed and no larger. New or larger misses always stop it. PRD/CON-01 stays blocking (AC-013).

Outside the product, and outside this piece: what `docs/PRD.md` §5 leaves
out of the first release, among them mitre bends as a modelled kind, rod
hangers, cold spring and a support attached to another node of the piping.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Every record of a model is defined once, in MOD-02, and nowhere else. The window's types and the tool schemas are generated from that definition and are never written by hand; each generated file is checked against its generator. MOD-02 depends on MOD-01, units, and on no other part. Source: `Deliverables.csv` DEL-05-01; decomposition §13 (MOD-02) and §14 (IF-02, CLM-005); PRD/CON-04.
- **REQ-002** — The definition holds every field the requirements of `docs/PRD.md` §4 name (IF-02). These include: nodes and the elements of PRD/REQ-001 (straight pipes, bends, tees and branches, reducers, valves, flanges, expansion joints and rigid elements), with whether a valve or flange is given a pipe section (PRD/REQ-044); supports, hangers and snubbers, each acting along a direction the person chooses (PRD/REQ-001, PRD/REQ-020, PRD/REQ-021); loads (PRD/REQ-010); load cases as any set of loads the person puts together, with no fixed kinds (PRD/REQ-011); operating conditions, each with its own temperature, pressure and contents, the applicable condition of a case, and independent hydrostatic test inputs (PRD/REQ-012); and combinations. Every field that holds a pressure says what it is measured from: an operating pressure, a test pressure and a pressure load's own pressure are gauge, a pressure region says gauge or absolute in its own record, and a pressure on a surface, such as wind, is neither. They include the fields decomposition §15 lists for MOD-02: the signed up axis (±X, ±Y or ±Z) and the source orientation, pressure treatment and an explicit declaration of no pressure regions in a case distinct from a missing choice (§16), the single bare-pipe weight choice and conversion basis, each bend's flexibility factor in each plane, per-case support behaviour; marking a case for snubbers and the loads a snubber resists; a wind profile, and lining and coating; combination factors and kinds, envelopes and categories; findings marked as intended; and source notes and labels. They include the fields PRD/REQ-066 names for an imported layout, which the decomposition gives to DEL-09-04's scope items and which this piece defines (DL-48): an end's nominal size held as a label (SOW-142); a value marked as from the file, a bend radius among them (SOW-227, SOW-232); an imported component the import could not classify, with each of its ends, held as unclassified until the person classifies it (SOW-229); a support with the name and symbol the file gives it and no restraint, an end named as connected to equipment or as a nozzle with no restraint, and a closed end (SOW-231); an imported support held as not yet defined until the person defines or removes it (SOW-236); and a kept attribute, with the line, component or support it belongs to (SOW-234). They include each entered value's origin, author and pending mark (REQ-015). Source: `Deliverables.csv`, DEL-05-01; decomposition §3 ("kept attribute"), §14 (IF-02), §15 (MOD-02's treatment), §16 (DEL-03-14, DEL-05-04, DEL-05-05, DEL-10-04), DL-30, DL-48, DL-49; SOW-004 to SOW-010, SOW-052; `docs/PRD.md` §4.
- **REQ-003** — Everything in the model has an identity that stays the same through edits, saving and exchange, so that a result, a report and a recorded change each say exactly what they refer to. Source: PRD/REQ-008; SOW-023; IF-02.
- **REQ-004** — Nodes, lines and supports carry the numbers, names and tags the person gives them, and the person can rename them. These are labels, held apart from identity: an identity does not change when a label does. Source: PRD/REQ-091; SOW-027.
- **REQ-005** — Every quantity in the records carries its unit. A model can hold SI and US customary quantities together. Source: PRD/REQ-005; SOW-017; IF-01 ("every quantity carries its unit").
- **REQ-006** — Each entered value can carry a note of where it came from. Source: PRD/REQ-002; SOW-012; IF-02; P-21a (CLM-002).
- **REQ-007** — Where SWBPIPE offers a default, the records hold it as a default, apart from an entered value, and it becomes an entered value only when the person or the assistant puts it there. This covers the support behaviour offered as acting as designed (PRD/REQ-016). Source: PRD/REQ-003; SOW-014; IF-02; PRD/CON-10 ("Not carried: … anything that supplies a value silently").
- **REQ-008** — Pipe dimensions, material properties, flexibility factors and stress intensification factors come from the person, or from the assistant at the person's request. The record definition supplies none of them and takes none from a published standard. Source: PRD/REQ-002; SOW-011; `docs/PRD.md` §5.
- **REQ-009** — The records are taken out of case solving. MOD-07 defines no model record and reads the records from MOD-02, so departure D-1 is removed and the build-order check no longer honours it. The carried parts CLM-002 names are moved with their history into the new structure and changed there as CLM-002 says. D-1 only places code in the wrong part, so its record names the paths it covers, made by DEL-03-01 at the move; this piece removes the recorded whole files and shared definitions from MOD-07 when it closes D-1. Trim any overlapping departure paths at the move. Keep D-4 live with the paths of the replay readers until removal after measurement. Source: decomposition §13 (D-1; "One that only places code in the wrong part adds none (D-1, …), so each departure names the paths it covers"; "each removing piece of work shows its paths gone and its record removed together"), §15 (Allocation: MOD-02 changes, defines IF-02; MOD-07 changes, the records move out); `EarlierVersionAccount.csv` P-21a, P-21b, P-21c, P-22, P-24; PRD/CON-07; DL-26.
- **REQ-010** — The extraction changes no result. Every exact-route model of the evidence gives identical results, byte for byte, before and after (PRD/REQ-034). Preserve each declaring nonfinite refusal control through the extraction as AC-012 states. Model records (MOD-02) are among the parts whose change carries the comparison with the earlier version's recorded results, so this piece carries PRD/CON-01's comparison: the results the rebuilt solver gives through the changed records are compared with the results that DEL-02-01, the piece that records the earlier version's results, records for the bound set (the groups G1 to G3 of decomposition §11), on every recorded case, by PRD/CON-01's test as `docs/PRD.md` states it (PRD/CON-01), applied through DEL-02-01's one comparison ("One comparison applies CON-01's test to any later solve … every piece of work uses it", `Deliverables.csv`, DEL-02-01). Combinations are not part of that test. This piece changes nothing a requirement asks to be computed differently, so it releases no recorded result. Source: `Deliverables.csv` DEL-05-01 and DEL-02-01; decomposition §15 ("Numerical changes", "What CON-01 releases"), §16 (DEL-05-01; OBJ-008).
- **REQ-011** — Where the revised records change the form of a model, this piece updates DEL-02-01's translator, at `product/reference/translator/`, so that each reference model is generated again from its captured request; no captured request and no recorded result is captured again. Source: decomposition §15 ("Shared things outside the product": "A change to the model records updates the translator, not every package"; "capturing them again is a change to reference data"); `execution/PRODUCT_STRUCTURE.md` §13, Locations ("A piece of work that changes the form of the model's records updates it").
- **REQ-012** — This piece shall perform no act owned by another deliverable; each act is cited to its owner in CLM-003 and CLM-006. It solves nothing new (`DEL-03-01`, `DEL-03-03`, `DEL-03-05`, `DEL-03-07`), neither isolates nor removes a solve route (`DEL-03-11`, `DEL-03-02`), forms no combination or envelope and proposes nothing (`DEL-04-01`, `DEL-04-02`, `DEL-04-03`), adds no operation or change history, refuses no change to a kept attribute and confirms no value the assistant entered (`DEL-05-02`, `DEL-05-03`), shows no assistant's mark (`DEL-10-04`, `DEL-10-08`, `DEL-11-04`), opens no model file (`DEL-06-04`), makes the solver refuse no model (`DEL-03-14`), restores neither half of the vocabulary test (`DEL-06-03`, `DEL-08-01`), does not show a find-and-change that would change a kept attribute refused and reported as refused (`DEL-05-04`) or a change to one refused where the model is listed by kind (`DEL-10-04`), raises no finding and lists no missing value (`DEL-05-05`), writes no report of a missing value in place (`DEL-05-05`), carries and writes no expected values (`DEL-02-02`, `DEL-02-03`, `DEL-02-04`), reads no PCF file (`DEL-09-04`), writes no model or project file and no separate state-record hashing (`DEL-06-04`, `DEL-06-01`), builds no form, table or report (`DEL-10-02`, `DEL-10-05`, `DEL-07-03`), serves no tool or capability (`DEL-10-01`, `DEL-11-01`), changes no exchange format (`DEL-09-01`, `DEL-09-02`), records no result and owns no translator (`DEL-02-01`), and builds no generator comparison or build-order check (`DEL-01-02`, `DEL-01-03`). It sets no tolerance or threshold and changes neither `docs/PRD.md` nor the decomposition, which are the owner's. Source: decomposition §15 (Allocation); CLM-003; CLM-006.
- **REQ-013** — The record definition defines a kept attribute as kept and unchangeable: it holds the attribute exactly as the file wrote it, with the line, component or support it belongs to, and marks it so that every change to it is refused where changes are applied (by DEL-05-02's operations) and the projections carry the same mark. Source: PRD/REQ-066 ("kept with it as the file wrote it and cannot be changed"); SOW-234; decomposition §3 ("kept attribute"), §14 (IF-02: "an attribute kept from an imported file cannot be changed"), §15 (MOD-02's treatment, including the original source association); DL-49 (2).
- **REQ-015** — Each entered value carries its origin, including a carried row, import, proposal or exact library source and version, apart from authorship, any source note and the assistant's pending mark. Save these with the value. Only personal change or confirmation clears the mark. A confirmation retains the original source and is recorded beside it. Source: SOW-147, PRD/REQ-071, IF-02 and §15.
- **REQ-016** — The one validator of what a valid model is, the earlier version's document validator in its operation engine (CLM-001), is moved with its history into the records, with its own tests, and is what decides whether a model is valid: it refuses a malformed document on opening and a change whose result it finds malformed. Every opening and every change calls it; the calls are made by the model file's open (DEL-06-04) and by the operations (DEL-05-02). Source: `Deliverables.csv`, DEL-05-01 and DEL-05-02; `ContextBudgetQA.csv` ("examined by round trip, the validator's own tests and identical results"); IF-02; §15 (Allocation: "with the records' validator, moved from the operation engine"; MOD-02's treatment); §16 (DEL-05-01, DEL-05-02); `EarlierVersionAccount.csv` P-22; DL-49 (A).
- **REQ-017** — The validator's vocabulary test, which uses library import (MOD-11) and the rules (MOD-12), runs against the order, so this piece detaches it at the move: its library half and its rules half are each kept at a moved path of their own, out of the build, and each has a departure record of its own (D-9), made by this piece and live from it, naming that path. At `a47e75ffc9` the two halves are one test function in one file (CLM-001); kept so, the first record to close would name a path that still exists and the order check would fail it, so the sources' rules require each half at a path the other's record does not name. Leave out the third part, which tests the constraint vocabulary (DL-22). Publish the other two vocabularies through IF-02 so the restored tests can read them in dependency order. The library half's record is removed by DEL-06-03 and the rules half's by DEL-08-01, each when it restores its half. MOD-02 then depends on MOD-01 alone. Source: decomposition §13 (D-9: "DEL-05-01 detaches it at the move, its library half and its rules half each with a record of its own"; "The record of a path is made by the piece of work that places the code there, and is live from then"; "A departure that several pieces remove has one record for each of them, each closing with its piece"; "A test detached at a move is kept at its moved path, out of the build, until the piece named restores it, so its record names a path that exists"; the order check "fails a record removed while a path it names still exists"); DL-49 (A).
- **REQ-018** — Adapt P-24's scientific binary64 form for every engineering number including factors, across the model, storage and hashes. Validate declared integer fields against their declarations from the original token before rounding at every ingress. The old 2^53 and parser resource bounds set no product limits. A new limitation goes to the owner under PRD/CON-09. Keep old evidence readable. Retain the earlier receipt path solely for comparison until DEL-03-02 step (b). Source: IF-02, §§15–16, DL-51.
- **REQ-019** — Preserve an established up convention and its source transformation, otherwise leave up missing until chosen. Store one bare-pipe weight basis selected explicitly when imported and section-derived values conflict. Distinguish mass from force per length, recording source, units and conversion including gravity. Hold test pressure and contents independently, temperature when relevant, each reusable explicitly. No implicit operating condition, water, temperature or locking. Source: §15, DL-51.
- **REQ-014** — The comparison with independent expected values stands beside PRD/CON-01's test and is not replaced by it. Every carried reference package and benchmark model that is solvable at this piece's base commit, before the extraction, the ones DEL-02-02 carries, meets its independent expected values after the extraction, held to them by the rule PRD/CON-02 states, applied through DEL-02-01's one comparison, and each run by its own accepted entry point. For a solved result the rule takes the place of any tolerance a reference states and of any criterion resting on machinery PRD/CON-03 excludes; it keeps what PRD/CON-02 keeps: where along a member a stress is greatest "is checked by the criterion its reference states"; "A quantity formed without a solve … and the forming of a combination from given results, keep the criterion their reference states, and take this rule where it states none"; and a reference that "as carried says it asserts no accuracy" is excepted. Entry points: where the earlier version solved a request for a package, the model translated from that request is solved; the packages the earlier version never solved, and the benchmarks that call the solver's parts directly, keep their own inputs and run against the moved parts. The set is fixed before the extraction, so a model that solved before it and does not solve after it fails. This holds the requests outside the bound set that solve then: the G4 requests, on the exact route, and the requests that declare no pressure treatment, which replay through the original readers until DEL-03-02 removes D-4 after measurement. A package not solvable before the extraction is run by the piece that first makes it solvable. The new expected values (DEL-02-03, DEL-02-04) come in phase 3, after this piece, and are not a condition of it. No number of the rule is copied here. Source: PRD/CON-01 ("The comparison with independent expected values (CON-02) stands beside this test and is not replaced by it"); PRD/CON-02; PRD/CON-03 ("CON-02 states it as a rule"); decomposition §3 ("Wherever this decomposition says a piece or a model is held to its expected values, that rule is meant"), §15 ("Numerical changes"), §10 (phases), §11 (the bound set), §13 (D-4), §16 (DEL-02-01, DEL-02-02); DL-50.

- **AC-001** — The window's types and the tool schemas are generated from the record definition, and generating them again reproduces the committed files byte for byte. A projection edited by hand, or left as it was after a change to the definition, fails the check. No second definition of a model record exists in the product. Verified by VER-001.
- **AC-002** — An inventory of fields, built from the requirements of `docs/PRD.md` §4 and the list in decomposition §15 without reference to the definition, finds every field it names in the record definition, among them each kind REQ-002 lists. The inventory includes all six up directions and test inputs. Each field that holds a pressure says that it is gauge, that its record says which, or that it has no such basis. A definition with a pressure field that says none of these is refused. Verified by VER-002.
- **AC-003** — Every record kind of the definition, written to its stored form and read back, comes back with every field, identity, label, unit, source note, origin, authorship, confirmation and pending mark unchanged. Verified by VER-003.
- **AC-004** — Every record of every kind has an identity, unique within its model. A change to any other field of a record, and writing and reading the model, leave its identity unchanged. Verified by VER-004.
- **AC-005** — Renaming a node, a line and a support (number, name and tag) leaves each one's identity, and every reference to it from another record, unchanged. Verified by VER-005.
- **AC-006** — Every quantity field of the definition carries its unit, and a quantity without one is refused. A model that holds quantities in SI and in US customary units together round-trips with each quantity's unit kept. Verified by VER-006.
- **AC-007** — Every field of the definition that holds an entered value can carry a source note, and the note round-trips with the value. Verified by VER-007.
- **AC-008** — A default offered for a field is held as a default and is distinguishable from an entered value. A model in which a default was offered and not put there holds no entered value for that field; once the person or the assistant puts it there, it is an entered value. The support behaviour offered as acting as designed in a case is held this way. Verified by VER-008.
- **AC-009** — Neither the record definition nor anything generated from it holds a value of pipe dimensions, material properties, flexibility factors or stress intensification factors. Verified by VER-009.
- **AC-010** — Case solving defines no model record and reads the records from MOD-02. Close D-1 in the same change that removes its recorded whole files and shared definitions from MOD-07. The crate root can remain. The build-order check passes with MOD-02 depending on MOD-01 alone. Verified by VER-010.
- **AC-011** — Each carried part CLM-002 names, including the validator, is in the new structure with its history reaching its location at `a47e75ffc9`. The unit and load-reference schemas are unchanged. The definition holds lining and coating and holds spectra as data no solve reads. MOD-02 does not carry the separate state-record serializer. No pressure-free-only option is public. Original requests remain executable through test readers, including the held solve and standing. Verified by VER-011.
- **AC-012** — Every exact-route model of the evidence gives identical result bytes before and after the extraction. On each declaring nonfinite refusal control require identical typed refusal bytes in each original mode and no publication. If construction is impossible at either revision, require demonstrated refusal at that boundary and no publication. Verified by VER-012.
- **AC-013** — On every recorded case of the bound set (G1 to G3), solved through the changed records, PRD/CON-01's test as `docs/PRD.md` states it holds against DEL-02-01's recorded results, applied through DEL-02-01's one comparison, and no recorded result is released. Verified by VER-013.
- **AC-014** — Each reference model affected by the revised records is generated again by DEL-02-01's translator from its captured request and matches its generator; no captured request and no recorded result changed. Verified by VER-014.
- **AC-015** — The pull request that carries this piece makes no change that CLM-003 or CLM-006 gives to another owner. Verified by VER-015.
- **AC-016** — A kept attribute, numbered or free-text, one holding a wall thickness among them, held with a line, a component and a support and the exact source association, is written and read back byte for byte as given. The definition marks the field as kept and unchangeable, and each generated projection carries that mark. Verified by VER-016.
- **AC-017** — Every carried reference package and benchmark model that is solvable at this piece's base commit, before the extraction, meets its independent expected values after it by the rule PRD/CON-02 states, applied through DEL-02-01's one comparison, with what that rule keeps (REQ-014), each by its own accepted entry point, the requests that still solve on the second route included: a value met at the base commit and missed after fails, and so does a miss that is larger after; a miss present and no larger at both is reported by name with both values, stays unmet for the product, and fails unless preserved exactly under §15 or on the list of misses the owner has let stand (CLM-007), where a listed miss that grows fails; one that solved before the extraction and does not solve after it fails. Each package not solvable before the extraction is named with the piece that first makes it solvable. Verified by VER-017.
- **AC-018** — A load case is any set of loads the person puts together: one case holding every kind of load the definition has is a valid record and round-trips, and no field of a case fixes it to a kind that limits which loads it may hold. With pressure treatment already specified, a case declaring no pressure regions round-trips distinctly from an unanswered case. Verified by VER-018.
- **AC-019** — For every field of the definition that holds an entered value, a value with each origin the operations name, and a value the assistant entered carrying its mark, written and read back keep origin, author and mark separately even for equal values with distinct notes and for values taken by the assistant from a library or proposal without a note; once the records hold the person's confirmation of such a value, it has no mark, its origin is as it was, and the confirmation is recorded beside it, and that too round-trips. Verified by VER-019.
- **AC-020** — The records' validator is in MOD-02, with its own tests moved with it and passing; it refuses each malformed document its tests name when given it as opened, and a change's result it finds malformed when given that result, and accepts a valid model holding every record kind with each field filled in at least one valid record of its kind (including both a value carrying the assistant's mark and a separately confirmed value carrying the confirmation without the mark); no copy of it is left in another part. Unknown hanger types and conflicting family assignments are invalid at opening, on edit and at the product solve boundary. Make an invalid assignment unrepresentable in validated typed records. Require validation before construction or use, including calls without a window. Neither a guide, an anchor nor a hanger may be silently substituted. Verified by VER-020.
- **AC-021** — The vocabulary test is out of MOD-02's build; its library half and its rules half each exist at a path the other's record does not name, each named by a live departure record of its own (D-9), until the piece REQ-017 names restores that half and closes its record; MOD-02 declares no dependency on library import or the rules, test-only included; the constraint test part is absent, and both remaining vocabularies are readable through IF-02. The build-order check passes. Verified by VER-021.
- **AC-022** — A single canonical representation round-trips engineering numbers on both sides of 2^53 and large factors. Exact integer checks reject tokens outside the declaration even when conversion would round them into range. Preserve earlier canonical bytes and hashes on the common domain and trace every difference through consumers. No unexplained discrepancy, second product encoding or inherited size gate passes. Verified by VER-022.
- **AC-023** — Signed up, missing up, source orientation, bare-weight choices and unresolved conflicts, independent and explicitly reused test values, test support choices and both bend factors round-trip distinctly, without automatic substitution. Verified by VER-023.

## Production and Verification Method — Praxeology

Choices that define the product:

- An editable state can be incomplete. An unanswered field has no entry.
  A case or combination can lack its category, and a term can lack its
  factor. This lets the person save work without supplying an answer for
  them. The five category names and proposal factors of ±1 are offers.
  DEL-04-01 refuses to form a combination that lacks a factor. A category
  changes no calculation.
- Validate a changed state when it is made, and write its canonical text when
  that text is first read. An opened state has its text at once. An operation
  or an undo reads the text before the new state replaces the present one, so
  only the passing states inside one act can go without it.
- References use identities. A reference to a missing record or to the
  wrong kind of record is malformed. The records can hold a cycle of
  references between cases or between combinations so that the person
  can correct it. DEL-03-06 refuses to solve the affected cases and
  DEL-04-01 refuses to form the affected combinations. Each names the
  cycle. A term can identify an existing envelope so DEL-04-01 can
  explain why the combination cannot be formed under PRD/REQ-018.
  No combination rule withholds a case solve (DEL-04-01 AC-006).
- Put the temperature, pressure and contents of an operating condition on
  its assignment to a particular element. A case names the condition it
  uses for each quantity separately. Selecting a temperature cannot
  select a pressure as a side effect. A test has its own assignment per
  element and case. Each explicit reuse points to the operating assignment
  for that element. Reusing contents covers both the name and density.
  Operating and test pressures are gauge. The definition says so once,
  and a reader takes the basis from there without assuming it.
- A direct load and a condition remain identifiable separately. The records
  give neither precedence over the other. Resolve the actual targets at
  case solving (DEL-03-03). A list of no pressure regions is an answer.
  Omitting it leaves the question open.
- A case identifies its use of added weight and wind exposure separately.
  Keep the signed axis and force per length of an added weight. A wind
  load can identify whole elements and multiple exposed spans on a single
  element, with start and end fractions measured from its start. Preserve
  the difference between no choice and an explicitly empty list. A uniform
  wind pressure and a profile are alternative inputs. Keep the entered
  shape factor, without assuming a pressure or an elevation.
- Keep an already quantified weight distinct from an ordinary applied
  force or moment. On a point or distributed action, `is_weight` true
  carries that meaning. False and absence retain the ordinary action.
  No setting generates an action or supplies a missing quantity. The
  load editor belongs to DEL-05-02. Generated weight remains separate.
- The ordinary static projection carries entered quantities into the
  existing case solver. It adds no mechanics. In a pressurised study,
  preserve the member sequence and the indicated wall transfer at each
  closed end. Keep thermal interval separate from the temperature used
  to select the modulus. Preserve a bend's two flexibility factors and
  pass an entered angle to the solver to check against the chord and
  radius. A component id in a solved result identifies the original
  member for reading its name and inputs. Edits use the member's own id.
- Only an explicit `whole_bend` intensification pair applies along the
  arc and at both ends. It stops at the ends. It requires a bend, takes
  no distance and cannot overlap any other pair on it. Retain local
  pairs at the places entered. Even identical pairs at the two ends
  supply no factor between them. The current solver can apply only one
  pair across the arc. Until DEL-03-08 can withhold only the affected
  stress, stop the projection and identify the local pair. An absent
  pair gives no intensified stress.
- The two nodes set the span of a valve or flange. Its body length and
  end sizes describe the component, independently of the reference pipe
  section chosen for stiffness and stress. Keep each positive dimension
  as entered. Centres of gravity use model axes relative to the end
  node. The recorded weight is a property. A case applies only the
  actions it names, and an eccentric weight entered as a load already
  includes its stated couple.
- Use the named translation on a support. A one-sided rest specifies
  the sign of its reaction and a gap the sign of its closing displacement.
  A bilateral rest constrains only that translation, including on X or Y.
  A friction restraint identifies its bearing support and a distinct
  orthogonal translation at the same node. Starting iteration states
  belong to the solver. They supply no user input or final state.
- Preserve the material selections used by the earlier solver. A named
  basis identifies one point for each material that uses it. Each point
  has its own identity. This lets different materials share the selection
  without sharing a record identity. A case may instead specify the
  temperature for interpolation. This is separate from a thermal load.
  At a branch, the header and the branch can have distinct intensification
  factors (P-21a and P-22).
- Preserve the expansion joint's two end frames, joint axes, reference
  state, translation and rotation scales and all 21 entries of its
  symmetric work matrix. Six individual rates cannot describe the
  coupling between motions. Keep the pressure model and each tie rod
  with its identity, attachment offsets and source (P-08 and P-21a).
  Recording these inputs supplies no missing coefficient.
- An offered hanger setting is still unanswered. The straight static
  entry can use the existing hanger law only when each applicable case
  explicitly selects it for that hanger. DEL-03-03 owns the other
  behaviours and the separate resolution of cases.
- Keep the bare-weight choice on the element. A shared section must not
  choose a weight for all its uses. The imported and section-derived
  alternatives, their units, the chosen basis and the gravity used for
  conversion stay distinct. The conversion basis describes the source
  quantity. It must agree with the selected weight's unit when both
  are present. An existing section mass basis can use the section
  dimensions and material density without storing a second mass per
  length. A saved section weight keeps its original mass or force unit.
  Neither that choice nor its conversion gravity adds to or rescales
  the explicit case actions. A bend holds both flexibility factors, and
  each intensification record names a place and both planes.
- Keep a mill tolerance as the person entered it. A length gives the
  absolute wall reduction that the earlier solver accepted. A quantity
  with unit `1` gives the fraction of the nominal wall. Recording either
  choice preserves the basis for the reduced section of PRD/REQ-044.
- Locate a point action at a node or by distance along an element from
  its start. Its eccentricity is a separate offset from that point.
  Keep a component's centre of gravity as an offset from its end node
  in model axes so an eccentric weight needs no extra piping node. A reducer's eccentric
  offset in the model axes stays separate from the run's layout offset.
  Both the position and the force matter to the moment in PRD/REQ-094.
- The two lengths for PRD/REQ-093 can hold an offer distinct from an
  entered length. This supplies no starting value. Whether to offer one
  remains with DEL-05-05.
- The project holds the statement that example values are invented in
  `invented_values_statement`. Each external source stays associated with
  the record or value it supplied. A library source includes a digest of
  the file contents because two files can have the same name and version.
  Only a person imports. A proposal or a library source survives application
  by the assistant, with authorship and the pending mark stored separately.
  The source of a carried or proposed value identifies what was used at
  entry. It must survive deletion of the earlier row or expiry of the
  proposal. DEL-05-02 checks the source when applying the change.
- A line orders its elements. An element belongs to at most one line.
  If both sides state membership they must agree. Node positions give
  the geometry. A layout offset keeps the displacement as entered for
  the row (PRD/REQ-006). The layout operation puts the node at the
  previous position plus that displacement in its stated unit
  (DEL-10-02 AC-002). The solver reads a position only once.
- Preserve the identities and order of the ends of an imported component,
  its nominal sizes as labels, and its original attributes and file references.
  Branch connections, instruments and caps retain their kinds. An open
  branch connection and an unclassified component remain distinct. An
  open branch end precludes a claim that its connection is joined. Neither
  an equipment connection nor a nozzle implies a restraint. Ordinary edits
  cannot introduce kept attributes. DEL-05-02 owns their preservation on
  both parts of a split and DEL-05-03 their restoration on undo.
- The window reads model types through the application core's TypeScript
  client. Keep its declaration in `product/app/generated/model/` and the
  tool schema in `product/crates/assistant-tools/generated/model/`.
  Both are generated from the record catalogue and the shared value types.
  The window's type for a kept attribute distinguishes it from ordinary
  data in a read-only snapshot. This adds no field to the saved model.

- One definition, in MOD-02, from which every projection is generated
  (REQ-001). How it is written and how the projections are generated are the
  work's to choose; what is generated is checked against its generator by
  DEL-01-02's check.
- The records are moved with their history from the locations in CLM-001 and
  changed in the new structure only (PRD/CON-07). The earlier version's code is
  not edited where it stands.
- The solver's readers of the model refuse a key they do not declare
  (CLM-001), so a field this piece adds is either read by them or kept out of
  what the solver is given; nothing the solver reads is silently dropped.
- Persistence and numerical meaning (`AGENTS.md`, "Verification"): the record
  round trips (VER-003, VER-019) and the comparisons after the extraction (VER-012,
  VER-013 and VER-017) are the targeted regression checks the author adds; the
  reviewer of the pull request repeats VER-003, VER-011 to VER-013, VER-016,
  VER-017, VER-019, VER-022 and VER-023 at the
  reviewed head as the decisive comparison.
- An expected value is never changed to make a comparison pass, and no
  recorded result is captured again (REQ-011).

- **VER-001** — Executable check (observes the projections against the generator's output; DEL-01-02's generator comparison): generate the window's types and the tool schemas from the definition and compare byte for byte with the committed files; a hand edit or a stale file fails; a search of the product finds no other definition of a model record.
- **VER-002** — Judgment by an independent reviewer agent that did not write the definition: builds a field inventory from each requirement of `docs/PRD.md` §4 and from decomposition §15's MOD-02 list, then finds each field in the definition and names any missing. Check its form, the number of values and how it relates to the other records. A matching name alone is insufficient. Preserve the required forms in executable tests independent of the generator, with the basis of each pressure field, and show that the definition is refused when one says nothing.
- **VER-003** — Executable check (observes each record kind after a write and read): for every record kind in the definition, a set of valid records of that kind in which each field the definition gives that kind is filled in at least one valid record (identity, labels, units, source notes, origins, an unconfirmed value carrying the assistant's mark, and a separately confirmed value carrying the confirmation without the mark included) is written to its stored form, read back and compared equal; a kind with no record, or a field filled in no valid record of its kind, fails by name. Also round-trip every entered-value field unanswered and check that none has acquired a value.
- **VER-004** — Executable check (observes identities): on a test model holding every record kind, every record has an identity and none repeats; changing each other field of a record, and writing and reading the model, leaves every identity unchanged.
- **VER-005** — Executable check (observes identities and references): renames each number, name and tag on every labelled kind, including nodes, lines and supports. Compare every identity and reference before and after.
- **VER-006** — Executable check (observes the definition's quantity fields and a mixed-unit model): every quantity field requires a unit; a quantity without one is refused; a model mixing SI and US customary quantities round-trips with each unit kept.
- **VER-007** — Executable check (observes every entered-value field of the definition): each accepts a source note, and the note survives a round trip with its value.
- **VER-008** — Executable check (observes how each defaulted field is held): for every field the definition gives a default, the population taken from the definition and checked against the offers required by the PRD, including node numbers, per-case support behaviour, resisted loads, categories and proposal factors, a model in which the default was offered and not put there holds the offered value marked as a default and no entered value, before anyone puts it in; after it is put there, the field holds an entered value, distinguishable from any default still offered.
- **VER-009** — Executable check (observes the definition and its projections): a search finds no default or fixed value on any field of pipe dimensions, material properties, flexibility factors or stress intensification factors.
- **VER-010** — Executable check using DEL-01-03’s build-order check and a source search. MOD-02 depends on MOD-01 alone. Every whole file and shared definition recorded for D-1 is gone from MOD-07 when D-1 closes. Leaving a recorded definition in a different file of MOD-07 fails. The source search must find no model record still defined in case solving, even with a changed name.
- **VER-011** — Executable check (observes history and content): for each carried part CLM-002 names, the document validator and its tests included, the history of each carried file reaches its location at `a47e75ffc9`; the unit and load-reference schemas compare equal to those at `a47e75ffc9`; the definition holds lining, coating and spectra; a model with spectra and the same model without them give identical result bytes, and a search of the parts that solve finds no read of the spectra; MOD-02 has no separate state-record serializer. Check schema and projections for excluded options. Comparison with a named reference (the pressure-free route at the extraction base) replays original requests via test readers, observing the held solve and standing against that base. Verify D-4 still names each actual path. A file alone cannot demonstrate replay.
- **VER-012** — Comparison with a named reference (the result bytes the solver gives at this piece's base commit, before the extraction): every exact-route model of the evidence solved before and after, results compared byte for byte; run by the author and again by the reviewer at the reviewed head. Replay each declaring nonfinite refusal control on the original bits in each original mode before and after extraction. Compare typed refusal bytes and require no publication. Where a type prevents construction, identify the input and revision, show rejection there without publication and retain the original typed replay at `a47e75ffc9`. Claim no byte comparison for a call that cannot be made.
- **VER-013** — Comparison with a named reference (DEL-02-01's recorded results of the earlier version at `a47e75ffc9`, for the bound set G1 to G3): every recorded case solved through the changed records and held to PRD/CON-01's four clauses as `docs/PRD.md` states them, through DEL-02-01's one comparison; run by the author and again by the reviewer at the reviewed head.
- **VER-014** — Executable check (observes the regenerated reference models and the reference data): DEL-02-01's translator generates each affected reference model again and the generator comparison passes; a diff shows no captured request or recorded result changed.
- **VER-015** — Judgment by the pull request's independent reviewer: reads the diff against CLM-003 and CLM-006 and names any change that belongs to another owner.
- **VER-016** — Executable check (observes the definition, its projections and test records, with no importer): a numbered and a free-text kept attribute, one holding a wall thickness, held with a line, a component and a support, including their exact source associations, round-trip byte for byte; the definition and each generated projection mark the field kept and unchangeable. A change to it refused is observed by DEL-05-02's check and, where the model is listed by kind, DEL-10-04's; a find-and-change that would change it refused and reported as refused, the attribute left unchanged, by DEL-05-04's.
- **VER-017** — Comparison with a named reference (the independent expected values of the reference packages and benchmark models DEL-02-02 carries, in `product/reference/`): the set solvable at the base commit is fixed before the extraction; after it, each of that set is run by its own accepted entry point (a translated model solved, or a benchmark that calls the solver's parts directly run on its own inputs against the moved parts) and compared at base and head through DEL-02-01's one comparison by the rule PRD/CON-02 states, with what that rule keeps (REQ-014), on whichever route it solves, under CLM-007's rule (a value met at base and missed after, a miss larger after, one of that set that no longer solves, or any inherited miss lacking both exact preservation under §15 and an applicable list decision fails; a miss present and no larger at both is reported by name with both values); each not solvable at the base commit is listed with the piece that first makes it solvable; run by the author and again by the reviewer at the reviewed head.
- **VER-018** — Executable check (observes the definition and a test model): a case holding every kind of load the definition has is accepted as a valid record and round-trips; no field of the case record takes a value that restricts which loads the case may hold. Start with the phase 2 properties and no case. Round-trip the cantilever case with its pressure-region choice missing, then explicitly none. Compare records and projections for the distinction without changing the model's pressure treatment.
- **VER-019** — Executable check (observes test records written and read back, the population of entered-value fields taken from the definition): for each such field, a value with each origin the operations name and an assistant's value with its mark round-trip with both unchanged; a marked value with the person's confirmation put in the records round-trips with no mark, its origin as before and the confirmation beside it. Use equal values with distinct notes, plus note-free assistant applications of a proposal and a versioned library value. Compare author, source and mark separately before and after personal confirmation.
- **VER-020** — Executable check (observes the validator's outcome): the validator's own tests, moved with it, run and pass in MOD-02; each malformed document they name is refused when given as opened, and a change result made malformed is refused, each with its diagnostic; VER-003's valid model holding every record kind with each field filled in at least one valid record of its kind is accepted; a search of the product finds the document validator's code only in MOD-02. Exercise an unknown nonempty type, including the marker U+FEFF in the earlier hanger request beginning `f989b4980985`, against a valid hanger and an explicit guide. Test UZ and six restrained degrees, both an explicit guide and an explicit anchor, and a conflicting variable or constant-effort hanger paired with each rigid family. Check that invalid inputs name the support and field, cannot enter the validated typed records and acquire no restraint law. Exercise opening, editing and direct construction independently. Keep the historical request unchanged for test replay. The earlier guide fallback shown by DEL-03-01 is no model default. Verify the existing `hanger_type` vocabulary from the model schema. A raw historical solve remains reproducible with its original inputs and may not be used as a validated product opening or edit.
- **VER-021** — Executable check (observes the build graph, the departure records and the paths; DEL-01-03's build-order check): MOD-02's build, test-only dependencies included, names neither library import nor the rules; each half of the vocabulary test that is still detached is out of the build, at a path of its own that exists, named by its own live D-9 record and not by the other's; a half whose record is closed has left that path and stands among the tests of the part that restored it; the check passes. Read both vocabularies via IF-02, check the constraint test part is absent and verify the self-weight departure remains intact.
- **VER-022** — Executable check of original text, canonical bytes, hashes and round trips. Exercise values and factors below, at and above 2^53 and at 1e80. Test exact declared bounds, adjacent invalid integers and a fraction just outside a bound that rounds to it. Inspect for inherited parser limits. Comparison with a named reference (P-24 at the move on earlier inputs) checks bytes and hashes over the common domain, records old refusals only as evidence and accounts for each difference. Check identity, result binding and runner reads now, adapting runner bindings and tests in this change where affected. Repeat at each consumer's arrival through operations, model and project reopening, native and window entry, both earlier hash profiles at DEL-10-09, tools and hanger sizing. Use original tokens at every boundary. Keep comparison-only receipt refusals separate from record admission.
- **VER-023** — Executable check of decoded records and projections. Round-trip each signed axis, an unresolved direction, and separately the input orientation of an already transformed import. Use conflicting imported and section-derived bare weights unresolved and then each chosen, with equivalent mass and force per length and explicit conversion. Test a standalone hydrostatic case without operating conditions, then distinct test and operating inputs with each field reused separately. Include missing choices, different support behaviour and unequal bend factors. Compare every source, choice and absence.

## Governing Values and Decisions — Axiology

- **AX-001** — One definition is better than several kept in step. Better is fewer places that define what a model is: one record definition, with every projection generated and every hand-written copy deleted. That may never be gained by changing a result, by losing a field the requirements name, or by an identity that changes when a label or another field does.
- **AX-002** — The engineer's data stays the engineer's. Better is more of the model's values traceable to who entered them and from what source, with every default visibly a default. That may never be gained by supplying a value silently or by taking one from a published standard.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-002 | OBJ-001, OBJ-003 | REQ-001, CLM-005 | AC-001 | VER-001 | The generator's own output is the reference. A projection written by hand, or not regenerated after a change to the definition, differs from it and fails. A second record definition left in the product is found by the search. |
| OUT-001 | OBJ-001, OBJ-003, OBJ-006, OBJ-011 | REQ-002, CLM-005 | AC-002 | VER-002 | The population comes from `docs/PRD.md` §4 and decomposition §15, not from the definition, so a field the definition lacks is found missing; a round trip over existing kinds alone could not show this. The inventory is a reading and can miss a field the reviewer does not see in a requirement. The inventory includes all six up directions and test inputs. |
| OUT-001 | OBJ-001, OBJ-003 | REQ-002, REQ-003, REQ-006, REQ-015 | AC-003 | VER-003 | A field dropped or altered by writing or reading, an origin, an assistant's mark or a confirmation among them, fails the comparison; requiring each field to be filled in at least one valid record of its kind (rather than mutually exclusive fields on one record) covers both an unconfirmed assistant-marked value and a separately confirmed value without the mark. It covers the kinds in the definition; AC-002 establishes that those are all. |
| OUT-001 | OBJ-001, OBJ-003 | REQ-003, CLM-005 | AC-004 | VER-004 | An identity derived from position, from a label or from another field changes under the edit and fails. Identity through the operations and through the model file is shown again by DEL-05-02 and DEL-06-04. |
| OUT-001 | OBJ-001 | REQ-004 | AC-005 | VER-005 | An identity taken from a number, name or tag changes on renaming and fails; a reference that follows the label breaks and fails. |
| OUT-001 | OBJ-001 | REQ-005 | AC-006 | VER-006 | A quantity field without a unit, or a model-wide unit that converts a mixed model on reading, fails. |
| OUT-001 | OBJ-006 | REQ-006, CLM-005 | AC-007 | VER-007 | An entered-value field with no place for a note fails. Whether the report prints the note is DEL-07-03's check. |
| OUT-001 | OBJ-011 | REQ-007, CLM-005 | AC-008 | VER-008 | A default written into the model as if entered is found as an entered value nobody put there, and fails; a default thrown away, not held, is found missing before anyone puts it in, and fails. The population is every defaulted field of the definition, so a field missed by the check is not sampled away. Whether the window shows it as a default is DEL-10-02's and DEL-10-05's check. |
| OUT-001 | OBJ-011 | REQ-008 | AC-009 | VER-009 | A default dimension, property or factor in the definition or a projection is found by the search. It does not judge values entered into example models, which DEL-12-02 owns. |
| OUT-003 | OBJ-001 | REQ-009, CLM-001, CLM-004 | AC-010 | VER-010 | The order check fails on a missing live path, a surviving recorded definition or a dependency of MOD-02 beyond MOD-01. The source search catches a renamed record. |
| OUT-001 | OBJ-001 | REQ-009, REQ-016, CLM-002 | AC-011 | VER-011 | A part copied without its history, the document validator included, a changed unit or load-reference schema, or a missing field the account adds fails; a solve that reads the spectra changes its result bytes when they are removed, or is found by the search, and fails. A public pressure-free-only option or an unreachable held solve also fails. |
| OUT-004 | OBJ-001 | REQ-010 | AC-012 | VER-012 | Any changed byte in any result of an exact-route model fails. A missing declaring control, changed refusal byte, unproved construction failure or publication on a control also fails. Agreement with the base commit shows that nothing changed, not that the results are right; the expected values do that elsewhere. |
| OUT-004 | OBJ-001, OBJ-003 | REQ-010, CLM-004, CLM-006 | AC-013 | VER-013 | A recorded case that no longer solves, loses a value, ends in another support state, or differs beyond PRD/CON-01's test fails. Requests outside the bound set are not compared with recorded results: those on the exact route are held byte for byte by VER-012, and those that solve on the second route are held only to their expected values by VER-017. |
| OUT-004 | OBJ-001 | REQ-011 | AC-014 | VER-014 | A reference model edited by hand, left in the old form, or a recorded result captured again shows in the generator comparison or the diff. |
| OUT-001 | OBJ-001 | REQ-012, CLM-003, CLM-006 | AC-015 | VER-015 | Read against the allocation of decomposition §15. A change that another piece owns is named; the reviewer may miss what the diff does not make visible. |
| OUT-001 | OBJ-001 | REQ-013, REQ-002, CLM-003 | AC-016 | VER-016 | An attribute normalised, trimmed or parsed on writing fails the byte comparison; a field or projection without the kept mark fails. The mark alone does not show a change refused: that is shown where changes are applied, by DEL-05-02 and DEL-10-04, and a find-and-change refused and reported as refused by DEL-05-04. |
| OUT-004 | OBJ-001 | REQ-014, CLM-003, CLM-006, CLM-007 | AC-017 | VER-017 | The expected values were produced without product code (PRD/CON-02), so an extraction that stops a model solving, leaves out a result a requirement asks for, or moves a result beyond what PRD/CON-02's rule allows, on either route, fails, on the requests VER-012 and VER-013 do not reach; a comparison that applied a reference's own tolerance to a solved result in place of the rule would not be DEL-02-01's one comparison. An inherited miss present and no larger at base and head is reported by name with both values and fails unless preserved exactly under §15 or on the owner's list (CLM-007). A change within the rule is not detected there (decomposition §19, R-1). A package not solvable before the extraction is not run, only listed with its piece, and one that solved before it and not after it fails; the new expected values of DEL-02-03 and DEL-02-04 do not exist yet and are not part of it. |
| OUT-001 | OBJ-001 | REQ-002 | AC-018 | VER-018 | A case record that admits only some loads, or carries a fixed kind that limits them, refuses the all-loads case or is found by the reading of the case record, and fails. A category is a label that limits nothing (PRD/REQ-014). Conflating a missing pressure choice with explicit absence fails. |
| OUT-001 | OBJ-005, OBJ-011 | REQ-015, CLM-005 | AC-019 | VER-019 | An origin, author or mark kept only with the change history, and so lost on writing, fails the round trip; a mark read from the origin (so that confirming must change the origin to remove it), or a confirmation that rewrites the origin, fails the confirmed case. Applying the confirmation as an operation, and showing the mark, are DEL-05-02's and the window and conversation checks of DEL-10-04, DEL-10-08 and DEL-11-04. |
| OUT-005 | OBJ-001, OBJ-004 | REQ-016, CLM-001, CLM-002, CLM-005 | AC-020 | VER-020 | A validator rewritten without its tests, one that lets a malformed document or change result through, one that refuses a model using the fields this piece adds, or a copy of it left in another part, fails; a correct move with the tests carried passes. That the model file's open and every operation call it is shown by DEL-06-04 and DEL-05-02. |
| OUT-005 | OBJ-001 | REQ-017, CLM-001, CLM-003 | AC-021 | VER-021 | The cross-crate test left in the build, or its crates kept as test-only dependencies, puts MOD-02 against the order and fails; the test deleted leaves its records naming gone paths and fails; both halves at one path, or one record for both, fails the separate-paths reading. Carrying the constraint test or hiding either required vocabulary fails. |
| OUT-001 | OBJ-001, OBJ-003 | REQ-018, CLM-002 | AC-022 | VER-022 | A rounded invalid integer, discarded large factor, competing serializer or unexplained hash difference fails. Later consumers repeat on their own paths as they land. |
| OUT-001 | OBJ-001, OBJ-011 | REQ-002, REQ-019 | AC-023 | VER-023 | Substituting an axis, a weight basis, a bend factor or an operating value for missing or independently chosen data fails. |
