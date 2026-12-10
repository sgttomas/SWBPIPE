---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-05-01
package_id: PKG-05
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-004, SOW-005, SOW-006, SOW-007, SOW-008, SOW-009, SOW-010, SOW-011, SOW-012, SOW-014, SOW-017, SOW-023, SOW-027, SOW-052]
package_objective_refs: [OBJ-001, OBJ-003, OBJ-006, OBJ-011]
---

# The model's records

## Purpose and Objective Traceability

The records of a model are taken out of the solver into a part of their own,
with one definition from which the window's types and the tool schemas are
generated. Every element, support, snubber, load, case and combination has an
identity, labels apart from that identity, a unit on every quantity, and a
source note on each entered value. A default is held as a default until
someone puts it in. Every exact-route model gives identical results before and
after. (`Deliverables.csv`, DEL-05-01.)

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

The piece serves four objectives of decomposition §4: OBJ-001, activity A from
start to finish (the person can model the system and set up its cases);
OBJ-003, activity C (a result, a report and a recorded change each say exactly
what they refer to, through exchange); OBJ-006, the report (each entered value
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

Outputs:

- **OUT-001** — The record definition: one definition of every record of a model, with its identity, labels, units and source notes, in MOD-02, model records (planned location `product/crates/model-records/`). It defines IF-02, the model's records. Serves SOW-004 to SOW-012, SOW-014, SOW-017, SOW-023, SOW-027 and SOW-052.
- **OUT-002** — The generated projections: the window's types and the tool schemas, generated from OUT-001 together with the means that generates them. The generated files are kept in the model records' root, `product/crates/model-records/`, with their generator, where the parts that use them read them; they are never written by hand (`execution/PRODUCT_STRUCTURE.md` §13, Locations). So they exist when this piece lands, before the window's parts do. Serves SOW-023 and the use of every other scope item by the window and the assistant.
- **OUT-003** — MOD-07, case solving (planned location `product/crates/case-solving/`), changed so that it defines no model record and reads the records from MOD-02. This removes departure D-1. Serves SOW-004 to SOW-010, SOW-017 and SOW-052.
- **OUT-004** — The record tests, and the before-and-after comparisons that show the extraction changed no result. Serves every scope item above.

Claims:

- **CLM-001** — Where the records are, at commit `a47e75ffc9`, as moved by DEL-03-01. They are defined inside the mechanics adapter as `PreviewModel` (`core/product_physics/src/lib.rs:231`), departure D-1 of decomposition §13. Its wire form refuses any key it does not declare (`lib.rs:309-311`). The solver's readers of the model are `core/product_physics/src/model_fields.rs`, `model_format.rs`, `document_members.rs` and `model_settings.rs`; `model_fields.rs` refuses an undeclared key by name before anything is solved (`model_fields.rs:1-18`). The model document schema is `schemas/model.schema.yaml`; the unit and load-reference schemas are `schemas/units.schema.yaml` and `schemas/load_reference_state.schema.json`; canonical JSON and hashing is `core/serialization/canonical_json/`. The hashing used for the store's state records is the sorted-compact serializer in `apps/desktop/src-tauri/src/model_states.rs` (lines 18-24 and 146-160), not that crate.
- **CLM-002** — What the accepted account (`EarlierVersionAccount.csv`) says is to change, for the rows that name this piece. P-21a, the model document schema, is adapted: each entered value gets its own source note; lining and coating are added; options used only by the pressure-free route go; spectra stay as data for later. P-21b, the solver's readers of the model, is adapted by this piece and DEL-03-11: they read the revised records, and their pressure-free branches go. P-21c, the unit and load-reference schemas, is moved unchanged. P-24, canonical JSON and hashing, is adapted: the second hashing form used for state records leaves with the store. Each is moved with its history (PRD/CON-07).
- **CLM-003** — What neighbouring pieces of work own that a builder might take for this piece's. Solving the elements, supports and loads these records hold belongs to `DEL-03-01`, which moves the kept solver; solving each case with its support behaviour belongs to `DEL-03-03`; the snubber's two-step solve to `DEL-03-05`; generating wind, lining and coating loads to `DEL-03-07`; removing the pressure-free route from case solving to `DEL-03-11`. Forming combinations belongs to `DEL-04-01`, envelopes to `DEL-04-02`, categories and proposed cases to `DEL-04-03`. The operations that change records, and the record of who made each change, for which request and from what source, belong to `DEL-05-02`; undo and redo to `DEL-05-03`; the setup step's list of missing values, and raising and marking findings, to `DEL-05-05`. Which piece writes the report of a missing value in place, in the layout table and the forms, is undecided and with Agent 0; it is given to no piece. A kept attribute cannot be changed: this piece defines the field as kept and unchangeable; refusing a change to it belongs to `DEL-05-02`, through whose operations every change passes; `DEL-05-04`'s check shows a kept attribute left unchanged by a change chosen by it and by a find-and-change (whether a find-and-change that meets a kept attribute passes it over or is refused whole is undecided in that piece's scope); `DEL-10-04`'s check shows a change to a kept attribute refused where the model is listed by kind (which part holds the rule: settled by Agent 0 (HELP_HUMAN) and recorded in pull request 739 of `sgttomas/SWBPIPE`; the follow-up to the decomposition writes it into the decomposition). Reading a PCF file and entering what it brings in, the kept attributes and the values marked as from the file included, belongs to `DEL-09-04`. Saving and reopening the model file belongs to `DEL-06-04`, and the project file with its state records and their hashing to `DEL-06-01`. Showing a default in the place a value is entered belongs to `DEL-10-05` for cases and loads and to `DEL-10-02` for the layout table, which also enters rows and carried values. Printing source notes in the report belongs to `DEL-07-03`. Serving the tools from the capability list belongs to `DEL-10-01` and `DEL-11-01`. Identity through exchange with CAEPIPE is shown by `DEL-09-01` and `DEL-09-02`. Recording the earlier version's results and owning the translator that turns each captured request into a model belongs to `DEL-02-01`; carrying the reference packages and benchmark models with their independent expected values belongs to `DEL-02-02`; the new expected values to `DEL-02-03` and `DEL-02-04`. The generator comparison that fails a stale generated file belongs to `DEL-01-02`, and the build-order check to `DEL-01-03`.
- **CLM-004** — The order this piece sits in (decomposition §15). MOD-02 order: DEL-03-01 > DEL-05-01. MOD-07 order: DEL-03-01 > DEL-05-01 > DEL-03-11 > DEL-03-13 > DEL-03-02 > DEL-03-12 > DEL-03-09 > DEL-03-03 > DEL-03-07 > DEL-03-08 > DEL-04-01 > DEL-03-04 > DEL-03-05 > DEL-03-06 > DEL-05-05. So DEL-03-01 has landed before this piece, and DEL-03-11 waits on it. The earlier version's results are recorded by DEL-02-01 before any piece of work that changes solver code (DL-14). The generator comparison (DEL-01-02) and the build-order check that honours a recorded departure until its removal (DEL-01-03) are phase-1 work (§10, §16). After this piece, later pieces use the fields it defines and do not add them. Four rely on the fields for the import of a layout: DEL-09-04 enters them on import; DEL-05-05 shows an unclassified component and an undefined support each preventing a solve, and one weight repeated across unlike components, marked as from a file, raised as a finding; DEL-05-04 shows a kept attribute left unchanged by a change chosen by it and by a find-and-change; DEL-10-04 shows a kept attribute read where the model is listed by kind and a change to it there refused. The checks of DEL-05-04, DEL-05-05 and DEL-10-04 run on model records that carry these fields, with no importer (§16; DL-48), so the fields exist from this piece on. A field found wrong by a later piece is changed by it, one such change at a time in the order of the phases, each carrying PRD/CON-01's comparison and the expected values (§15).
- **CLM-005** — IF-02, the model's records (decomposition §14, kept current in `execution/PRODUCT_STRUCTURE.md` §14): in-process; stored inside the project file; generated into the window's types and the tool schemas. What it gives: the model's records, including every field the requirements name. What must hold: identities never change through edits, saving and exchange; a default is held as a default; each entered value can carry its source; the projections are generated, never written by hand. How it may change: free until the first release and versioned from it; a later change follows MOD-02's order.
- **CLM-006** — Reserved to the owner: any tolerance or threshold, including those for the reference sets' criteria and for PRD/CON-01's comparison, which the owner decides on a proposal Agent 0 owes; changes to `docs/PRD.md` and to the decomposition; and accepting a risk (`AGENTS.md`, "The owner's"; decomposition §19).

Outside the product, and outside this piece: what `docs/PRD.md` §5 leaves
out of the first release, among them mitre bends as a modelled kind, rod
hangers, cold spring and a support attached to another node of the piping.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Every record of a model is defined once, in MOD-02, and nowhere else. The window's types and the tool schemas are generated from that definition and are never written by hand; each generated file is checked against its generator. MOD-02 depends on MOD-01, units, and on no other part. Source: `Deliverables.csv` DEL-05-01; decomposition §13 (MOD-02) and §14 (IF-02, CLM-005); PRD/CON-04.
- **REQ-002** — The definition holds every field the requirements of `docs/PRD.md` §4 name (IF-02). These include: nodes and the elements of PRD/REQ-001 (straight pipes, bends, tees and branches, reducers, valves, flanges, expansion joints and rigid elements), with whether a valve or flange is given a pipe section (PRD/REQ-044); supports, hangers and snubbers, each acting along a direction the person chooses (PRD/REQ-001, PRD/REQ-020, PRD/REQ-021); loads (PRD/REQ-010); load cases as any set of loads the person puts together, with no fixed kinds (PRD/REQ-011); and combinations. They include the fields decomposition §15 lists for MOD-02: per-case support behaviour; marking a case for snubbers and the loads a snubber resists; a wind profile, and lining and coating; combination factors and kinds, envelopes and categories; findings marked as intended; and source notes and labels. They include the fields PRD/REQ-066 names for an imported layout, which the decomposition gives to DEL-09-04's scope items and which this piece defines (DL-48): an end's nominal size held as a label (SOW-142); a value marked as from the file, a bend radius among them (SOW-227, SOW-232); a component not yet classified, with each of its ends (SOW-229); a support with the name and symbol the file gives it and no restraint, an end named as connected to equipment or as a nozzle with no restraint, and a closed end (SOW-231); a component or support not yet defined (SOW-236); and a kept attribute, with the line, component or support it belongs to (SOW-234). Whether a value's origin (where a change's values came from, which the operations record under IF-08) and the mark on a value the assistant entered (PRD/REQ-071) are fields of the model's records, and so saved with the model, or are held only with the change history, is undecided; the register gives this piece a source note on each entered value and gives the operations where a change's values came from. Source: decomposition §3 ("kept attribute"), §14 (IF-02), §15 (MOD-02's treatment), §16 (DEL-05-04, DEL-05-05, DEL-10-04), DL-30, DL-48; SOW-004 to SOW-010, SOW-052; `docs/PRD.md` §4.
- **REQ-003** — Everything in the model has an identity that stays the same through edits, saving and exchange, so that a result, a report and a recorded change each say exactly what they refer to. Source: PRD/REQ-008; SOW-023; IF-02.
- **REQ-004** — Nodes, lines and supports carry the numbers, names and tags the person gives them, and the person can rename them. These are labels, held apart from identity: an identity does not change when a label does. Source: PRD/REQ-091; SOW-027.
- **REQ-005** — Every quantity in the records carries its unit. A model can hold SI and US customary quantities together. Source: PRD/REQ-005; SOW-017; IF-01 ("every quantity carries its unit").
- **REQ-006** — Each entered value can carry a note of where it came from. Source: PRD/REQ-002; SOW-012; IF-02; P-21a (CLM-002).
- **REQ-007** — Where SWBPIPE offers a default, the records hold it as a default, apart from an entered value, and it becomes an entered value only when the person or the assistant puts it there. This covers the support behaviour offered as acting as designed (PRD/REQ-016). Source: PRD/REQ-003; SOW-014; IF-02; PRD/CON-10 ("Not carried: … anything that supplies a value silently").
- **REQ-008** — Pipe dimensions, material properties, flexibility factors and stress intensification factors come from the person, or from the assistant at the person's request. The record definition supplies none of them and takes none from a published standard. Source: PRD/REQ-002; SOW-011; `docs/PRD.md` §5.
- **REQ-009** — The records are taken out of case solving. MOD-07 defines no model record and reads the records from MOD-02, so departure D-1 is removed and the build-order check no longer honours it. The parts CLM-002 names are moved with their history into the new structure and changed there as CLM-002 says. Which of the options used only by the pressure-free route go at this piece, and which go with DEL-03-11's removal of that route, the sources do not settle. Source: decomposition §13 (D-1), §15 (Allocation: MOD-02 changes, defines IF-02; MOD-07 changes, the records move out); `EarlierVersionAccount.csv` P-21a, P-21b, P-21c, P-24; PRD/CON-07; DL-26.
- **REQ-010** — The extraction changes no result. Every exact-route model of the evidence gives identical results, byte for byte, before and after (PRD/REQ-034). Model records (MOD-02) are among the parts whose change carries the comparison with the earlier version's recorded results, so this piece carries PRD/CON-01's comparison: the results the rebuilt solver gives through the changed records are compared with the results that DEL-02-01, the piece that records the earlier version's results, records for the bound set (the groups G1 to G3 of decomposition §11), on every recorded case, by PRD/CON-01's test as `docs/PRD.md` states it (PRD/CON-01). Combinations are not part of that test. This piece changes nothing a requirement asks to be computed differently, so it releases no recorded result. The tolerances for the reference sets' criteria and for PRD/CON-01's comparison are to be set to engineering practice on a proposal Agent 0 owes the owner; until the owner decides, every reference criterion stays as its reference set states it and PRD/CON-01's test stays as `docs/PRD.md` has it. Source: `Deliverables.csv` DEL-05-01; decomposition §15 ("CON-01 travels with consequence", "What CON-01 releases"), §16 (DEL-05-01; OBJ-008), §19 ("Tolerances").
- **REQ-011** — Where the revised records change the form of a model, this piece updates DEL-02-01's translator, at `product/reference/translator/`, so that each reference model is generated again from its captured request; no captured request and no recorded result is captured again. Source: decomposition §15 ("Shared things outside the product": "A change to the model records updates the translator, not every package"; "capturing them again is a change to reference data"); `execution/PRODUCT_STRUCTURE.md` §13, Locations ("A piece of work that changes the form of the model's records updates it").
- **REQ-012** — This piece shall perform no act owned by another deliverable; each act is cited to its owner in CLM-003 and CLM-006. It solves nothing new (`DEL-03-01`, `DEL-03-03`, `DEL-03-05`, `DEL-03-07`), removes no solve route (`DEL-03-11`), forms no combination or envelope and proposes nothing (`DEL-04-01`, `DEL-04-02`, `DEL-04-03`), adds no operation or change history and refuses no change through one (`DEL-05-02`, `DEL-05-03`), does not show a kept attribute left unchanged by a block edit (`DEL-05-04`) or a change to one refused where the model is listed by kind (`DEL-10-04`), raises no finding and lists no missing value (`DEL-05-05`), writes no report of a missing value in place (given to no piece yet, CLM-003), carries and writes no expected values (`DEL-02-02`, `DEL-02-03`, `DEL-02-04`), reads no PCF file (`DEL-09-04`), writes no model or project file and no state-record hashing (`DEL-06-04`, `DEL-06-01`), builds no form, table or report (`DEL-10-02`, `DEL-10-05`, `DEL-07-03`), serves no tool or capability (`DEL-10-01`, `DEL-11-01`), changes no exchange format (`DEL-09-01`, `DEL-09-02`), records no result and owns no translator (`DEL-02-01`), and builds no generator comparison or build-order check (`DEL-01-02`, `DEL-01-03`). It sets no tolerance or threshold and changes neither `docs/PRD.md` nor the decomposition, which are the owner's. Source: decomposition §15 (Allocation); CLM-003; CLM-006.
- **REQ-013** — The record definition defines a kept attribute as kept and unchangeable: it holds the attribute exactly as the file wrote it, with the line, component or support it belongs to, and marks it so that every change to it is refused where changes are applied (by DEL-05-02's operations) and the projections carry the same mark. Source: PRD/REQ-066 ("kept with it as the file wrote it and cannot be changed"); SOW-234; decomposition §3 ("kept attribute"); which part holds the rule: settled by Agent 0 (HELP_HUMAN) and recorded in pull request 739 of `sgttomas/SWBPIPE`; the follow-up to the decomposition writes it into the decomposition.
- **REQ-014** — The comparison with independent expected values stands beside PRD/CON-01's test and is not replaced by it. After the extraction, every carried reference package and benchmark model that is solvable when this piece lands, the ones DEL-02-02 carries, meets its independent expected values, each by its own criterion as its reference set states it. This holds the requests outside the bound set that solve then: the G4 requests, on the exact route, and the requests that declare no pressure treatment, which still solve on the second route inside case solving until DEL-03-11 removes it (D-4; DEL-03-11 follows this piece in MOD-07's order). A package not yet solvable is run by the piece that first makes it solvable. The new expected values (DEL-02-03, DEL-02-04) come in phase 3, after this piece, and are not a condition of it. No threshold is copied here; the tolerances stay as REQ-010 says. Source: PRD/CON-01 ("The comparison with independent expected values (CON-02) stands beside this test and is not replaced by it"); PRD/CON-02; decomposition §15 ("CON-01 travels with consequence": "together with the carried and new expected values"), §10 (phases), §11 (the bound set), §13 (D-4), §16 (DEL-02-02).

- **AC-001** — The window's types and the tool schemas are generated from the record definition, and generating them again reproduces the committed files byte for byte. A projection edited by hand, or left as it was after a change to the definition, fails the check. No second definition of a model record exists in the product. Verified by VER-001.
- **AC-002** — An inventory of fields, built from the requirements of `docs/PRD.md` §4 and the list in decomposition §15 without reference to the definition, finds every field it names in the record definition, among them each kind REQ-002 lists. Verified by VER-002.
- **AC-003** — Every record kind of the definition, written to its stored form and read back, comes back with every field, identity, label, unit and source note unchanged. Verified by VER-003.
- **AC-004** — Every record of every kind has an identity, unique within its model. A change to any other field of a record, and writing and reading the model, leave its identity unchanged. Verified by VER-004.
- **AC-005** — Renaming a node, a line and a support (number, name and tag) leaves each one's identity, and every reference to it from another record, unchanged. Verified by VER-005.
- **AC-006** — Every quantity field of the definition carries its unit, and a quantity without one is refused. A model that holds quantities in SI and in US customary units together round-trips with each quantity's unit kept. Verified by VER-006.
- **AC-007** — Every field of the definition that holds an entered value can carry a source note, and the note round-trips with the value. Verified by VER-007.
- **AC-008** — A default offered for a field is held as a default and is distinguishable from an entered value. A model in which a default was offered and not put there holds no entered value for that field; once the person or the assistant puts it there, it is an entered value. The support behaviour offered as acting as designed in a case is held this way. Verified by VER-008.
- **AC-009** — Neither the record definition nor anything generated from it holds a value of pipe dimensions, material properties, flexibility factors or stress intensification factors. Verified by VER-009.
- **AC-010** — Case solving defines no model record and reads the records from MOD-02. D-1 is no longer among the recorded departures, and the build-order check passes with MOD-02 depending on MOD-01 alone. Verified by VER-010.
- **AC-011** — Each part CLM-002 names is in the new structure with its history reaching its location at `a47e75ffc9`. The unit and load-reference schemas are unchanged. The definition holds lining and coating and holds spectra as data no solve reads. The hashing form used for state records is not in model records. Verified by VER-011.
- **AC-012** — Every exact-route model of the evidence gives identical result bytes before and after the extraction. Verified by VER-012.
- **AC-013** — On every recorded case of the bound set (G1 to G3), solved through the changed records, PRD/CON-01's test as `docs/PRD.md` states it holds against DEL-02-01's recorded results, and no recorded result is released. Verified by VER-013.
- **AC-014** — Each reference model affected by the revised records is generated again by DEL-02-01's translator from its captured request and matches its generator; no captured request and no recorded result changed. Verified by VER-014.
- **AC-015** — The pull request that carries this piece makes no change that CLM-003 or CLM-006 gives to another owner. Verified by VER-015.
- **AC-016** — A kept attribute, numbered or free-text, one holding a wall thickness among them, held with a line, a component and a support, is written and read back byte for byte as given. The definition marks the field as kept and unchangeable, and each generated projection carries that mark. Verified by VER-016.
- **AC-017** — After the extraction, every carried reference package and benchmark model that is solvable when this piece lands meets its independent expected values, each by its own criterion as its reference set states it, the requests that still solve on the second route included. Each package not yet solvable is named with the piece that first makes it solvable. Verified by VER-017.
- **AC-018** — A load case is any set of loads the person puts together: one case holding every kind of load the definition has is a valid record and round-trips, and no field of a case fixes it to a kind that limits which loads it may hold. Verified by VER-018.

## Production and Verification Method — Praxeology

Choices that define the product:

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
  round trip (VER-003) and the comparisons after the extraction (VER-012,
  VER-013 and VER-017) are the targeted regression checks the author adds; the
  reviewer of the pull request runs VER-012, VER-013 and VER-017 again at the
  reviewed head as the decisive comparison.
- An expected value is never changed to make a comparison pass, and no
  recorded result is captured again (REQ-011).

- **VER-001** — Executable check (observes the projections against the generator's output; DEL-01-02's generator comparison): generate the window's types and the tool schemas from the definition and compare byte for byte with the committed files; a hand edit or a stale file fails; a search of the product finds no other definition of a model record.
- **VER-002** — Judgment by an independent reviewer agent that did not write the definition: builds a field inventory from each requirement of `docs/PRD.md` §4 and from decomposition §15's MOD-02 list, then finds each field in the definition and names any missing.
- **VER-003** — Executable check (observes each record kind after a write and read): for every record kind in the definition, a record with every field filled, identity, labels, units and source notes included, is written to its stored form, read back and compared equal.
- **VER-004** — Executable check (observes identities): on a test model holding every record kind, every record has an identity and none repeats; changing each other field of a record, and writing and reading the model, leaves every identity unchanged.
- **VER-005** — Executable check (observes identities and references): renames the number, name and tag of a node, a line and a support, and compares every identity and every reference to them before and after.
- **VER-006** — Executable check (observes the definition's quantity fields and a mixed-unit model): every quantity field requires a unit; a quantity without one is refused; a model mixing SI and US customary quantities round-trips with each unit kept.
- **VER-007** — Executable check (observes every entered-value field of the definition): each accepts a source note, and the note survives a round trip with its value.
- **VER-008** — Executable check (observes how each defaulted field is held): for every field the definition gives a default, the population taken from the definition, per-case support behaviour among them, a model in which the default was offered and not put there holds the offered value marked as a default and no entered value, before anyone puts it in; after it is put there, the field holds an entered value and no default.
- **VER-009** — Executable check (observes the definition and its projections): a search finds no default or fixed value on any field of pipe dimensions, material properties, flexibility factors or stress intensification factors.
- **VER-010** — Executable check (observes the build graph and the source; DEL-01-03's build-order check): MOD-02 depends on MOD-01 alone; D-1 is absent from the recorded departures and the check passes; a search of case solving finds no model record defined there.
- **VER-011** — Executable check (observes history and content): for each part CLM-002 names, the history of its new location reaches its location at `a47e75ffc9`; the unit and load-reference schemas compare equal to those at `a47e75ffc9`; the definition holds lining, coating and spectra; a model with spectra and the same model without them give identical result bytes, and a search of the parts that solve finds no read of the spectra; no state-record hashing is in model records.
- **VER-012** — Comparison with a named reference (the result bytes the solver gives at this piece's base commit, before the extraction): every exact-route model of the evidence solved before and after, results compared byte for byte; run by the author and again by the reviewer at the reviewed head.
- **VER-013** — Comparison with a named reference (DEL-02-01's recorded results of the earlier version at `a47e75ffc9`, for the bound set G1 to G3): every recorded case solved through the changed records and held to PRD/CON-01's four clauses as `docs/PRD.md` states them; run by the author and again by the reviewer at the reviewed head.
- **VER-014** — Executable check (observes the regenerated reference models and the reference data): DEL-02-01's translator generates each affected reference model again and the generator comparison passes; a diff shows no captured request or recorded result changed.
- **VER-015** — Judgment by the pull request's independent reviewer: reads the diff against CLM-003 and CLM-006 and names any change that belongs to another owner.
- **VER-016** — Executable check (observes the definition, its projections and test records, with no importer): a numbered and a free-text kept attribute, one holding a wall thickness, held with a line, a component and a support, round-trip byte for byte; the definition and each generated projection mark the field kept and unchangeable. A change to it refused is observed by DEL-05-02's check and, where the model is listed by kind, DEL-10-04's; the attribute left unchanged by a block edit, by DEL-05-04's.
- **VER-017** — Comparison with a named reference (the independent expected values of the reference packages and benchmark models DEL-02-02 carries, in `product/reference/`): every one solvable when this piece lands is solved through the changed records and compared by its own criterion as its reference set states it, on whichever route it solves; each not yet solvable is listed with the piece that first makes it solvable; run by the author and again by the reviewer at the reviewed head.
- **VER-018** — Executable check (observes the definition and a test model): a case holding every kind of load the definition has is accepted as a valid record and round-trips; no field of the case record takes a value that restricts which loads the case may hold.

## Governing Values and Decisions — Axiology

- **AX-001** — One definition is better than several kept in step. Better is fewer places that define what a model is: one record definition, with every projection generated and every hand-written copy deleted. That may never be gained by changing a result, by losing a field the requirements name, or by an identity that changes when a label or another field does.
- **AX-002** — The engineer's data stays the engineer's. Better is more of the model's values traceable to who entered them and from what source, with every default visibly a default. That may never be gained by supplying a value silently or by taking one from a published standard.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-002 | OBJ-001, OBJ-003 | REQ-001, CLM-005 | AC-001 | VER-001 | The generator's own output is the reference. A projection written by hand, or not regenerated after a change to the definition, differs from it and fails. A second record definition left in the product is found by the search. |
| OUT-001 | OBJ-001, OBJ-003, OBJ-006, OBJ-011 | REQ-002, CLM-005 | AC-002 | VER-002 | The population comes from `docs/PRD.md` §4 and decomposition §15, not from the definition, so a field the definition lacks is found missing; a round trip over existing kinds alone could not show this. The inventory is a reading and can miss a field the reviewer does not see in a requirement. |
| OUT-001 | OBJ-001, OBJ-003 | REQ-002, REQ-003, REQ-006 | AC-003 | VER-003 | A field dropped or altered by writing or reading fails the comparison. It covers the kinds in the definition; AC-002 establishes that those are all. |
| OUT-001 | OBJ-001, OBJ-003 | REQ-003, CLM-005 | AC-004 | VER-004 | An identity derived from position, from a label or from another field changes under the edit and fails. Identity through the operations and through the model file is shown again by DEL-05-02 and DEL-06-04. |
| OUT-001 | OBJ-001 | REQ-004 | AC-005 | VER-005 | An identity taken from a number, name or tag changes on renaming and fails; a reference that follows the label breaks and fails. |
| OUT-001 | OBJ-001 | REQ-005 | AC-006 | VER-006 | A quantity field without a unit, or a model-wide unit that converts a mixed model on reading, fails. |
| OUT-001 | OBJ-006 | REQ-006, CLM-005 | AC-007 | VER-007 | An entered-value field with no place for a note fails. Whether the report prints the note is DEL-07-03's check. |
| OUT-001 | OBJ-011 | REQ-007, CLM-005 | AC-008 | VER-008 | A default written into the model as if entered is found as an entered value nobody put there, and fails; a default thrown away, not held, is found missing before anyone puts it in, and fails. The population is every defaulted field of the definition, so a field missed by the check is not sampled away. Whether the window shows it as a default is DEL-10-02's and DEL-10-05's check. |
| OUT-001 | OBJ-011 | REQ-008 | AC-009 | VER-009 | A default dimension, property or factor in the definition or a projection is found by the search. It does not judge values entered into example models, which DEL-12-02 owns. |
| OUT-003 | OBJ-001 | REQ-009, CLM-001, CLM-004 | AC-010 | VER-010 | A record type left in case solving, or a dependency of MOD-02 on another part, fails the build-order check once D-1 is no longer honoured. |
| OUT-001 | OBJ-001 | REQ-009, CLM-002 | AC-011 | VER-011 | A part copied without its history, a changed unit or load-reference schema, or a missing field the account adds fails; a solve that reads the spectra changes its result bytes when they are removed, or is found by the search, and fails. The timing of the pressure-free-only options is not settled, so this check does not test their absence. |
| OUT-004 | OBJ-001 | REQ-010 | AC-012 | VER-012 | Any changed byte in any result of an exact-route model fails. Agreement with the base commit shows that nothing changed, not that the results are right; the expected values do that elsewhere. |
| OUT-004 | OBJ-001, OBJ-003 | REQ-010, CLM-004, CLM-006 | AC-013 | VER-013 | A recorded case that no longer solves, loses a value, ends in another support state, or differs beyond PRD/CON-01's test fails. Requests outside the bound set are not compared with recorded results: those on the exact route are held byte for byte by VER-012, and those that solve on the second route are held only to their expected values by VER-017. |
| OUT-004 | OBJ-001 | REQ-011 | AC-014 | VER-014 | A reference model edited by hand, left in the old form, or a recorded result captured again shows in the generator comparison or the diff. |
| OUT-001 | OBJ-001 | REQ-012, CLM-003, CLM-006 | AC-015 | VER-015 | Read against the allocation of decomposition §15. A change that another piece owns is named; the reviewer may miss what the diff does not make visible. |
| OUT-001 | OBJ-001 | REQ-013, REQ-002, CLM-003 | AC-016 | VER-016 | An attribute normalised, trimmed or parsed on writing fails the byte comparison; a field or projection without the kept mark fails. The mark alone does not show a change refused: that is shown where changes are applied, by DEL-05-02 and DEL-10-04, and the attribute left unchanged by a block edit by DEL-05-04. |
| OUT-004 | OBJ-001 | REQ-014, CLM-003, CLM-006 | AC-017 | VER-017 | The expected values were produced without product code (PRD/CON-02), so an extraction that stops a model solving, or moves its results beyond its set's criterion, on either route, fails, on the requests VER-012 and VER-013 do not reach. A change within a set's criterion is not detected there (decomposition §19, R-1). A package the work cannot yet solve is not run, only listed with its piece; the new expected values of DEL-02-03 and DEL-02-04 do not exist yet and are not part of it. |
| OUT-001 | OBJ-001 | REQ-002 | AC-018 | VER-018 | A case record that admits only some loads, or carries a fixed kind that limits them, refuses the all-loads case or is found by the reading of the case record, and fails. A category is a label the person gives and limits nothing (PRD/REQ-014), so it does not fail the check. |
