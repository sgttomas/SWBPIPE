---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-06-03
package_id: PKG-06
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-024, SOW-086, SOW-226]
package_objective_refs: [OBJ-001, OBJ-002, OBJ-011]
---

# Library files

## Purpose and Objective Traceability

The engineer keeps their own materials, pipe sections, components and hanger
hardware in library files they control, and uses them in any project. A value
applied from a library carries its source, and the project records which
library file, and which version of it, the value came from
(`Deliverables.csv`, DEL-06-03; PRD/REQ-009; PRD/REQ-080). A library value
enters a model only when the person or the assistant applies it, and SWBPIPE
supplies none of it (PRD/REQ-002; PRD/REQ-003).

The piece of work is DEL-06-03 in PKG-06, "Projects, history and libraries", of the
[accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 13 to 16). It is in phase 4, capability, and of
size M.

| Scope item | What this piece contributes | Objectives | PRD |
|---|---|---|---|
| SOW-024 | Library files of the four kinds, which the person controls and opens in any project, read, checked and applied. | OBJ-001 (activity A, by the person and by the assistant) | PRD/REQ-009 |
| SOW-086 | Hanger hardware held in a library file, from which a selection can be made. DEL-03-10 shares the item: it makes the selection, places it, solves with it in place and shows the variation in load beside the limit. | OBJ-001 | PRD/REQ-022 |
| SOW-226 | For each value taken from a library, its source, and the library file and version it came from, recorded. DEL-08-02 shares the item for rule pack outcomes. | OBJ-002, OBJ-011 | PRD/REQ-080; PRD/REQ-009; PRD/REQ-050 |

OBJ-002 (activity B) reaches this piece only through SOW-226's statement that
libraries and rule packs are both files of their own with file and version
recorded; the rule pack half is DEL-08-02's (decomposition §21, DL-40).
OBJ-011 (no value supplied silently; nothing taken from a published standard)
bears on how a library value enters a model.

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), and this piece's own:

- A **library** is, in section 3's words, "The person's own files of
  materials, pipe sections, components and hanger hardware" (PRD/REQ-009). These four are
  **the four kinds** throughout this scope.
- A **library file** is one file in the format IF-11 defines. A **record** is
  one material, pipe section, component or piece of hanger hardware in it.
- **Hanger hardware** is, for a hanger, "what is selected for it from a
  library" (section 3).
- **Opening** a library file is an act on a file, which stays with the person
  (PRD/REQ-076). **Applying** a record writes values it holds into the model
  (account row P-34c). Selecting hanger hardware and placing it is DEL-03-10's
  (account row P-34d).
- A value's **source** is what the library file says of where that value came
  from (IF-11, "values keep their source"; PRD/REQ-002, "Each entered value
  can carry a note of where it came from"). It is distinct from the **library
  file and version** the project records for the applied value (PRD/REQ-080).

Outputs:

- **OUT-001** — MOD-11, libraries ("Reads and checks the person's library files, including hanger hardware, and applies their values with their source", section 13), added at its planned location `product/crates/libraries/` (`execution/PRODUCT_STRUCTURE.md`, Locations). It holds the reading and checking of a library file, adapted from account row P-34a, and applying a record, adapted from account row P-34c and moved out of MOD-09, operations and history. Serves SOW-024, SOW-086, SOW-226.
- **OUT-002** — IF-11, the library file, hanger hardware included, defined by this piece: kind, stored format; what must hold, "A file the person controls; values keep their source"; how it may change, "free; versioned from the first release" (section 14). The hanger schema of account row P-34d is part of it. Serves SOW-024, SOW-086, SOW-226.
- **OUT-003** — The change to MOD-09, operations and history (`product/crates/operations/`): library apply and the operations test that uses library import move out, and the departures D-7 and D-9 are removed from the record. Serves SOW-024.
- **OUT-004** — The library capabilities added to MOD-19, the application core (`product/app/`), through IF-29, the one capability list; and the library panel added to MOD-25, the window shell (`product/window/shell/`), through IF-28, adding a panel to the window, with its step file for the real-window runner in its own folder, `product/checks/real-window/steps/DEL-06-03/` (`execution/PRODUCT_STRUCTURE.md`, Locations; section 15, "The real-window runner"). Serves SOW-024, SOW-086, SOW-226.
- **OUT-005** — The libraries' tests, including the two-project check of section 16, which is this piece's targeted regression check. Serves SOW-024, SOW-226.

Claims that define the piece of work and its boundary:

- **CLM-001** — Where the work lands (section 15): "MOD-11 adds, defines IF-11; MOD-09 changes (library apply moves out); MOD-19 adds (through IF-29); MOD-25 adds (through IF-28)". MOD-11 depends on MOD-01, units; MOD-02, model records; and MOD-09, operations and history; it is not marked high consequence. MOD-09 is high consequence (section 13). IF-11 changes freely until the first release and is versioned from it, when older versions stay readable: "Before the first release no files outside the project exist (PRD 5), so SWBPIPE's own stored formats are free until then and versioned from it" (section 14).
- **CLM-002** — The departures this piece removes (section 13). D-7: "Operations (MOD-09) hold library apply, which belongs to libraries (MOD-11)", removed by "DEL-06-03 (library apply)". D-9: "a test of operations (MOD-09) uses library import (MOD-11)", removed by "DEL-06-03 (the library test, among the libraries' tests)". At `a47e75ffc9`, library apply is `core/model_operations/operation_applier/src/library_apply.rs`, and the test is `vocabularies_match_their_owning_crates` in `core/model_operations/operation_applier/src/document_validator_tests.rs:291-293`, which takes `LibraryKind` and `REQUIRED_PROVENANCE_FIELDS` from the library import crate, a test-only dependency of the operations crate (`core/model_operations/operation_applier/Cargo.toml:43`). DEL-05-02 moves both into MOD-09 as the recorded departures (`DEL-05-02/REQ-011`).
- **CLM-003** — What is carried, and what the accepted account says is to change (`EarlierVersionAccount.csv`):
  - P-34a, "Library import check", `core/library_import/library_import_document/`, adapted: "Checks a file the person opens instead of admitting into a store." At `a47e75ffc9` a library is held as a row of the application's database table `local_libraries`, keyed by project (`apps/desktop/src-tauri/src/lib.rs:880-888`).
  - P-34c, "Applying a library record", `core/model_operations/operation_applier/src/library_apply.rs` and `apps/desktop/src/features/library/`, adapted: "Applied directly as one undoable change; the bar on k and SIFs goes; libraries become files."
  - P-34d, "Hanger hardware selection", `apps/desktop/src/features/hanger-selection/` and `schemas/hanger.schema.yaml`, adapted: "The hanger library is a file the person keeps; selection applies directly." Done by "DEL-06-03 (hanger schema, in the library file); DEL-03-10 (selection)". At `a47e75ffc9` the import check embeds that schema (`core/library_import/library_import_document/src/lib.rs:846`).
  - P-34b, "Python twin of the import check", `core/library_import/provenance_checker.py`, is left (DEL-01-06): "The Python twin of the MBF engine, the Python import check and the browser copy of the core are left, so each responsibility has one part" (section 13). At `a47e75ffc9` the import crate's parity tests run `python3` on that module (`tests/provenance_parity.rs:209-219` and `314-324`).
  - The bar on k and SIFs is in the operations' check at `core/model_operations/operation_applier/src/lib.rs:1724-1759`, which reads `library_apply::writes_flexibility` and `writes_modifiers` (`library_apply.rs:470-490`). DEL-05-02 removes it from MOD-09 on every route, library apply among them (`DEL-05-02/REQ-008`).
- **CLM-004** — When the work may start, and what waits on it. The sources place this piece in phase 4 (section 10). MOD-09's order is DEL-05-02 > DEL-05-03 > DEL-10-09 > DEL-06-03: this piece's change to MOD-09 comes after the other three have landed there. The order is of changes to MOD-09, and the sources say no more of when the work may start. What it builds on is defined in phase 2: IF-08, the one list of operations (DEL-05-02); IF-09, the change history (DEL-05-03); IF-29 (DEL-10-01); IF-28 (DEL-10-06); MOD-01 and MOD-02 (DEL-03-01, DEL-05-01). What relies on it: DEL-03-10, whose part MOD-13, hanger sizing, depends on MOD-11 (section 13) and whose selection reads hanger hardware from a library file; DEL-06-01, whose check reopens a project with "the file and version behind a library value" (section 16); DEL-07-03, whose report shows where each value came from (PRD/REQ-082; account row P-38a); DEL-01-03, whose record loses D-7 and D-9; DEL-01-06, whose history check reads P-34a, P-34c and P-34d. Section 15 gives no order between this piece and DEL-03-10 or DEL-06-01. AC-014, which takes the recorded file and version through the project file by the real route, cannot be examined until DEL-06-01 has landed.
- **CLM-005** — This piece carries no comparison under PRD/CON-01 (the kept solver's results against its recorded results): section 15 does not name MOD-09, MOD-11, MOD-19 or MOD-25 among the parts that comparison travels with, nor this piece among the paths, and section 16 gives it none. It uses no reference package (`ReferenceClassification.csv`), sets no numerical tolerance and no reference set's criterion bears on it.
- **CLM-006** — What neighbouring pieces own, which a builder might take for this piece's:
  - `DEL-03-10`: sizing a spring hanger, criteria entered or taken from library hardware, selecting hanger hardware from an opened library, placing it in the model, solving with it in place, showing the variation in load beside the limit, and the hanger schedule; the hanger selection panel (account row P-34d, selection).
  - `DEL-05-02`: the one list of operations (IF-08); recording each change's author, request and the origin of each value, "from a library file and version" among them; and removing from MOD-09 the bar on the assistant writing k, a SIF or another component modifier.
  - `DEL-05-03`: undo, redo and the change history (IF-09).
  - `DEL-05-01`: the model's records (IF-02), including the source note an entered value can carry.
  - `DEL-06-01`: the project file (IF-15), which keeps and reopens the file and version behind a library value, and the replacement of the application's project database (account row P-26a).
  - `DEL-08-02`: rule pack files, and the file and version recorded for each rule outcome.
  - `DEL-10-01`: the one capability list (IF-29) itself.
  - `DEL-10-06`: the window shell and its extension point (IF-28).
  - `DEL-11-01`: serving the list's capabilities to the assistant as tools, and refusing it the acts on files.
  - `DEL-07-03`: the report and the source it shows for each value.
  - `DEL-10-09`: the native answers that replace the window's browser copy of the core.
  - `DEL-01-03`: the build's order check and the record of departures it reads.
  - `DEL-01-04`: the real-window runner.
  - `DEL-01-05`: the scans for protected content.
  - `DEL-01-06`: removing what is left of the earlier version, the Python import check (P-34b) among it, and the history check of every carried part.

Not allocated by the decomposition:

- **TBD-001** — Asking for a library file a project refers to when it is not found. Section 12, as the owner accepted it (DL-34), says: "A project that refers to a library or a rule pack file shows that file's name and version, and asks for it if it is not found." Showing the name and version on reopening is in DEL-06-01's check (section 16). Asking for the file when it is not found is in no piece of work's description, allocation or check. The accepted decomposition gives this act to no piece of work. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. No requirement, criterion or check of this scope covers it, and none passes for it.
- **TBD-002** — Placing the library import check in the new structure before this piece. D-9 records that a test of operations uses library import (MOD-11) from the time DEL-05-02 moves the operations, in phase 2 (`DEL-05-02/REQ-011`), but section 15 adds MOD-11 only with this piece, in phase 4, and the account gives the move of P-34a to this piece alone. Between the two, where the library import check is, and who puts it there, the accepted decomposition does not say: section 13 (D-9) and section 15 (the allocation of MOD-11) disagree on it. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give the act to a piece of work; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. What waits on it here: whether REQ-010's move of P-34a is still to be made when this piece starts. REQ-010 and AC-011 stand as written either way: the history must reach the old location.

Not settled by the sources, and stated here as such:

- What identifies "which version" of a library file. PRD/REQ-080 asks that
  it be recorded, and section 12 that it be shown; neither says whether it is
  a version the file states, a fingerprint of its content, or something else.
- How "which file" is identified: section 12 says the project shows the
  file's name; whether the record holds its name, its location or both is not
  said.
- Where the recorded file and version are held: as fields of the model's
  records or only with the change history. `DEL-05-02/REQ-005` records the
  same point as undecided.
- Whether the readable records of a library file are usable when another
  part of it cannot be read, and whether a value without a source in the
  file can be applied.
- What the check on opening a file does with the dispositions the earlier
  import check judged (redistribution, review, protected-content
  quarantine). The account says only that it "Checks a file the person opens
  instead of admitting into a store" (P-34a). This scope requires them
  neither kept nor removed.
- Whether SWBPIPE writes or edits library files. PRD/REQ-009 asks that the
  person keep them and use them; no source asks SWBPIPE to write them, and
  this scope requires no editor.
- Whether applying may hold a library value in another unit than the one
  the record gives it. PRD/REQ-005 says every quantity carries its unit and
  units can be mixed; it does not say. The checks (AC-002, VER-001) compare
  each applied value with the record's as a quantity, its unit taken into
  account, so neither reading fails them.
- Which sizing criteria a hanger hardware record holds beyond "the variation
  in load allowed" that PRD/REQ-022 gives as an example, and whether one
  library file may hold records of several kinds. The checks (AC-001,
  AC-002, VER-001, VER-002) use whatever files the format allows, so neither
  reading fails them.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — A library file holds records of the four kinds: materials, pipe sections, components and hanger hardware. It is a file the person controls, kept where they keep it, and it can be opened and used in any project. It is read from that file each time it is opened, not admitted into a store held by SWBPIPE or by one project. Source: PRD/REQ-009; SOW-024; IF-11 ("A file the person controls"); account rows P-34a ("instead of admitting into a store") and P-34c ("libraries become files"); decomposition section 12 (libraries are "files of their own, which the person controls").
- **REQ-002** — Opening a library file is the person's act. When it is opened, the file is read and checked; what in it cannot be read is listed by name, and nothing in it is filled in or guessed. Opening a library changes nothing in the model. Source: PRD/REQ-076; IF-29 ("file acts declared for the person only"); decomposition section 5, S-02 ("Files from outside (MBF, CAEPIPE results, PCF, libraries, rule packs): what cannot be read is listed by name"); PRD/REQ-003; account row P-34a; MOD-11 ("Reads and checks the person's library files").
- **REQ-003** — Applying a record of a material, a pipe section or a component writes the values it holds into the model directly, as one change made through the one list of operations (IF-08), which one undo takes back. The person and the assistant apply alike, the k and SIFs of a component included: nothing bars the assistant from applying them. Each value enters with its unit. SWBPIPE supplies no value the record does not hold. Source: account row P-34c ("Applied directly as one undoable change; the bar on k and SIFs goes"); PRD/REQ-007; PRD/REQ-070 ("use libraries"); PRD/REQ-002 (engineering data comes from the person, "or from the assistant at the person's request"); PRD/REQ-003; PRD/REQ-005; PRD/CON-09; IF-08; IF-09.
- **REQ-004** — Each value applied from a library carries its source, the source the library file gives for it, and the project records which library file and which version of it the value came from. The record is part of the project: when the project is saved, moved and opened again, each such value still shows the source, file name and version it was applied with. Holding it in the project file is DEL-06-01's (`DEL-06-01/REQ-002`); this piece's apply is what hands it there. Source: PRD/REQ-080 ("so that moving or copying the file moves all of it"); decomposition section 12 ("A project that refers to a library or a rule pack file shows that file's name and version"); `Deliverables.csv`, DEL-06-03; SOW-226; PRD/REQ-080; PRD/REQ-002; IF-11 ("values keep their source"); MOD-11 ("applies their values with their source"); section 16, DEL-06-03's row.
- **REQ-005** — A value applied from a library changes only through a change made through the one list of operations. Changing, replacing or removing the library file changes nothing in a model its values were applied to. Source: MOD-09 ("The one list of operations that change a model"); IF-08 ("each change records author, request and the origin of its values"); PRD/REQ-080 (the version a value came from is recorded).
- **REQ-006** — A library file can hold hanger hardware, with the sizing criteria PRD/REQ-022 lets the person take "from the hardware in their library", such as the variation in load allowed, each with its unit and source. MOD-11 reads it for DEL-03-10's selection. The hanger schema of account row P-34d becomes part of the library file format. Source: SOW-086; PRD/REQ-022; IF-11 ("hanger hardware included"); MOD-11 ("including hanger hardware"); account row P-34d ("DEL-06-03 (hanger schema, in the library file)"; "The hanger library is a file the person keeps").
- **REQ-007** — The library capabilities are declared once on the one capability list (IF-29): opening a library file, declared for the person only; reading the records of a library the person has opened, and applying a record, for the person and for the assistant. The assistant reaches no library the person has not opened. Source: IF-29 ("file acts declared for the person only"; "a capability not on the list cannot be called"); `Deliverables.csv`, DEL-10-01 ("opening a library" among the capabilities); PRD/REQ-070; PRD/REQ-074 ("the rule packs and libraries the person has opened"); PRD/REQ-076; decomposition section 4 (each activity holds whether the person or the assistant does the work, except the acts on files).
- **REQ-008** — The person opens a library file, reads its records and applies one in the real window, in a panel added through IF-28 with no change to the shell, and sees each applied value with its source and the library file and version it came from. The panel is adapted from `apps/desktop/src/features/library/` (account row P-34c). Source: section 15 ("MOD-25 adds (through IF-28)"); IF-28 ("A new panel needs no change to the shell"); `docs/PRD.md` §7 (each requirement is shown in the real application window); OBJ-001.
- **REQ-009** — Library apply is in MOD-11, not MOD-09, and the operations test that uses library import is among the libraries' tests. MOD-09 then holds no library apply and has no dependency on MOD-11, by its code or its tests, and D-7 and D-9 are removed from the record of departures, section 13 of `execution/PRODUCT_STRUCTURE.md`. MOD-11 depends on MOD-01, MOD-02 and MOD-09 and on no other part of the product. Source: section 13 (D-7, D-9; MOD-11's "Depends on"); section 15 ("MOD-09 changes (library apply moves out)"); `DEL-01-03/CLM-004` (the piece named removes its departure from the record).
- **REQ-010** — What is carried is moved with its history and changed only in the new structure: P-34a's `core/library_import/library_import_document/`; P-34c's `library_apply.rs` (through MOD-09, where DEL-05-02 moves it) and `apps/desktop/src/features/library/`; and P-34d's `schemas/hanger.schema.yaml`; for a folder, each file it held at `a47e75ffc9`. The earlier version's code is not edited where it stands. Source: PRD/CON-07; account rows P-34a, P-34c and P-34d (adapted: "moved with its history, then changed as the row says", section 11).
- **REQ-011** — MOD-11 has one implementation. Nothing in it, its tests included, calls or depends on the Python import check, which is left. Source: section 13 ("One implementation"); account row P-34b (left).
- **REQ-012** — Every library file in the product and its tests holds invented values only. SWBPIPE ships no library that reproduces a published code or standard. Source: PRD/REQ-002 ("SWBPIPE takes no such value from a published standard"); `docs/PRD.md` §5 (it does not ship or reproduce published codes and standards); PRD/CON-05; OBJ-011.
- **REQ-013** — DEL-06-03 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-006 belong to `DEL-03-10`, `DEL-05-02`, `DEL-05-03`, `DEL-05-01`, `DEL-06-01`, `DEL-08-02`, `DEL-10-01`, `DEL-10-06`, `DEL-11-01`, `DEL-07-03`, `DEL-10-09`, `DEL-01-03`, `DEL-01-04`, `DEL-01-05` and `DEL-01-06`; each is cited to its owner in CLM-006. Source: decomposition section 15, Allocation; `Deliverables.csv`.

- **AC-001** — Test library files, one or several as the format allows, whose records together cover the four kinds, among them a record whose values the file gives different sources, are opened through MOD-11, and the records read equal the test's own definition of the files: the same records, no more and no fewer, each value with its unit and the source the file gives for that value. Verified by VER-002.
- **AC-002** — Library files, one or several as the format allows, kept outside both of two projects and together holding a material, a pipe section and a component record, are opened in each, and a record of each of the three kinds is applied in each. In each project every applied value, taken with its unit, is the same quantity as the record's value with the unit the record gives, carries the source the file gives for that value, where one record's values have different sources as well as where they share one, and is recorded with that library file and the version of it that was opened. Verified by VER-001 and VER-012.
- **AC-003** — When the library file is then changed to a new version, opening it again shows the new content in either project, and a record applied from it in the second project records the new version while the first project's values, sources and recorded version are unchanged. Removing the file changes neither project's model. Verified by VER-001 and VER-012.
- **AC-004** — Opening a library file changes nothing in the model. A test file with one record that cannot be read lists that record by name and supplies no value for it; the same file with that one defect removed opens with nothing listed and the record read. A file that cannot be read at all is listed by name. Verified by VER-003.
- **AC-005** — Applying a record is one change on the one list: applied as the person and as the assistant, it records its author and request, and one undo takes back all its values. A component record holding k and a SIF applies as the assistant with the library's values. A record lacking a value, applied to a target that lacks it too, leaves that value missing in the model. Verified by VER-004.
- **AC-006** — A hanger hardware record holding a variation in load allowed is read with that criterion, its unit and its source, equal to the test's own definition of the file. Verified by VER-002.
- **AC-007** — Through the tool path, the scripted client reads a library the person has opened and applies a record from it, and the change is recorded as the assistant's for its request, with the library file and version; its call to open a library file is refused; a library the person has not opened cannot be reached. Verified by VER-005 and VER-012.
- **AC-008** — In the real window the person opens a test library file, applies a record, and the value shown, with its label, unit and source, and the file and version shown with it, equal those in the file. The panel is added with no change to the shell. Verified by VER-006.
- **AC-009** — MOD-09 holds no library apply, under any name, and has no dependency on MOD-11; D-7 and D-9 are gone from the record, and the build's order check passes; the vocabulary test runs and passes among MOD-11's tests; MOD-11 depends on no part but MOD-01, MOD-02 and MOD-09. Verified by VER-007.
- **AC-010** — MOD-11's build and tests pass with the earlier version's code absent, the Python import check included. Verified by VER-008.
- **AC-011** — Each file that a location of REQ-010 held at `a47e75ffc9` was moved into the new structure, with its history: Git's history from the new structure reaches it, whether the moved file is still there or was changed or removed after the move. Verified by VER-009.
- **AC-012** — Every library file in the product and its tests holds invented values only, and none reproduces a published code or standard. Verified by VER-010.
- **AC-013** — The work contains none of the acts CLM-006 gives to other pieces of work. Verified by VER-011.
- **AC-014** — Once DEL-06-01's project file is in place: in the real window, records from two library files, or two versions of one, are applied by the library panel; the project is saved where chosen, moved to another folder, SWBPIPE is quit and started again, and the moved project is opened; each applied value is then shown with its source and the name and version of the library file it was applied from, equal to the test files'. It cannot be examined until DEL-06-01 has landed, and it is not passed meanwhile. Verified by VER-013.

## Production and Verification Method — Praxeology

Choices that define the product:

- One reader and checker of the library file, and one way of applying a
  record, both in MOD-11; the Python twin is not carried (section 13, "One
  implementation").
- A library value enters a model only by a change on the one list (IF-08),
  so its author, request and origin are recorded by DEL-05-02's machinery and
  undone by DEL-05-03's; this piece gives the change the library file and
  version.
- This piece changes MOD-09, a part of high consequence (section 13), and
  what the assistant may reach (PRD/REQ-074, PRD/REQ-076). Under `AGENTS.md`,
  Verification, the author adds VER-001, VER-005 and VER-013 as the
  targeted regression checks, and the reviewer runs VER-012, the decisive comparison,
  at the reviewed head.

- **VER-001** — Executable check (observes, in two projects, each applied value with its unit, its source and the library file and version recorded for it, against the test library file, before and after the file is changed to a new version and after it is removed): two projects are held open side by side in the test and neither is saved or reopened between steps; invented library files, one or several as the format allows, kept outside both, together holding a material, a pipe section and a component record, the component record giving two of its values different sources, are opened in project A and a record of each kind applied; the file holding the material record is changed to a new version with one value changed, reopened in A, then opened in project B and the same records applied; then removed; the check fails if A shows the old content on reopening, if a value carries a source other than the one the file gives for that value, if either project's recorded version is not the one opened, or if A's values change.
- **VER-002** — Executable check (observes every record MOD-11 reads from a test library file against the test's own definition of those files, held in the test and not obtained by reading the file with MOD-11): the test writes the files from its definition, one or several as the format allows, with two records of each of the four kinds among them, one record whose values have different sources and a hanger hardware record with a variation in load allowed; the check takes the kinds from PRD/REQ-009's list and fails, naming the kind, if the definition holds none of one, fails on a count of records read, file by file, that differs from the definition, and fails, naming the record, on any value, unit or source that differs from it.
- **VER-003** — Executable check (observes the model before and after opening, and the list of what could not be read): a test file with one unreadable record, its control with that defect removed, and an unreadable file are opened in turn; the check fails if the model changes, if the record is not listed by name, if a value is supplied for it, if the wholly unreadable file is not listed by its file name, or if the control lists anything or does not read the record.
- **VER-004** — Executable check (observes each change's author, request and values, and the model after one undo): material, pipe section and component records are applied through IF-08 as the person and as the assistant, a component record with k and a SIF as the assistant, and a record lacking a value onto a target lacking it; each must apply, and one undo must restore the model as it was before.
- **VER-005** — Executable check (observes the scripted client's calls through the tool path and the change history): with one library opened by the person and another not, the client reads and applies from the first, is refused opening a library file, and cannot reach the second; the change must be recorded as the assistant's for its request, with that file and version.
- **VER-006** — Executable check (observes the window through DEL-01-04's runner, comparing the shown value, label, unit, source, file and version with the test file): this piece's step file, in `product/checks/real-window/steps/DEL-06-03/`, opens a test library in the real window and applies a record; the shell's files are unchanged by the panel's addition.
- **VER-007** — Executable check (observes MOD-09's and MOD-11's build graphs, the record of departures, the operations MOD-09 offers when built and tested without MOD-11, and the history of MOD-09's files) and Judgment by the independent reviewer (reads MOD-09 for code that applies a library record, under any name): the build and DEL-01-03's order check pass with D-7 and D-9 removed from section 13 of `execution/PRODUCT_STRUCTURE.md`; MOD-09 without MOD-11 offers no operation that applies a library record; no file in MOD-09 has history (`git log --follow`) reaching `core/model_operations/operation_applier/src/library_apply.rs`; the vocabulary test passes among MOD-11's tests.
- **VER-008** — Executable check (observes MOD-11's build and test run in a copy of the repository from which every location of the earlier version's code, `core/` included, has been removed): the build and every MOD-11 test must pass.
- **VER-009** — Executable check (observes Git's history of the new structure, file by file): it lists with `git ls-tree` at `a47e75ffc9` every file under `core/library_import/library_import_document/` and `apps/desktop/src/features/library/`, and the files `core/model_operations/operation_applier/src/library_apply.rs` and `schemas/hanger.schema.yaml`, and for each requires a move into the new structure that `git log --follow` reaches, from the moved file or from its last path before a later change or removal; it fails, naming the file, for each it does not reach.
- **VER-010** — Judgment by the independent reviewer (reads every library file in the product and its tests and names any value that is not invented or that comes from a published code or standard), with DEL-01-05's scans run on the change.
- **VER-011** — Judgment by the independent reviewer (reads the pull request's diff against CLM-006 and names any act that belongs to another piece of work).
- **VER-012** — Executable check, run by the independent reviewer at the reviewed head (observes the comparisons of VER-001 and VER-005: applied values, units, sources and recorded file and versions against the test file, and the assistant's calls): the reviewer runs both and reports any difference.
- **VER-013** — Executable check (observes the window through DEL-01-04's runner after save, move, restart and reopen, comparing each applied value's shown source, library file name and version with the test files): this piece's step file in `product/checks/real-window/steps/DEL-06-03/` opens two library files, or two versions of one, applies a record from each through the library panel, saves the project through the person's save, moves the project file to another folder, quits SWBPIPE, starts it again and opens the moved file; it fails, naming the value, where the source, file name or version is missing or differs, and it runs once DEL-06-01 has landed.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is fewer places that know the library file: one reader and checker and one way of applying, in MOD-11, with the store, the Python twin and the separate hanger library gone. That may never be gained by losing a value's source, or the library file and version it came from.
- **AX-002** — Better is a library the engineer can rely on not to act on its own: a value enters a model only when the person or the assistant applies it, and stays as applied. That may never be gained by supplying or filling in a value the library file does not hold.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001, OBJ-011 | REQ-001, REQ-004, REQ-005, CLM-003 | AC-002, AC-003 | VER-001, VER-012 | Section 16's check. The expected values, sources, file and version are the test file's own. A library copied into a store on first opening fails when the first project, reopening the changed file, shows the old content; a constant or missing version fails because the two versions must record differently; values that follow the file fail when the first project's values change after the file does. A record whose values have different sources fails an implementation that gives every value its record's source, or one source for the whole file. The two projects are held open together, so the check rests on no saving or reopening of a project; survival through saving, moving and reopening by the real route is AC-014's. Files of one kind or of several, as the format allows, pass alike. |
| OUT-002 | OBJ-001 | REQ-001, REQ-006, CLM-001 | AC-001, AC-006 | VER-002 | The kinds come from PRD/REQ-009, and the expected records from the test's own definition, not from a reading of the file: a reader compared with its own parse cannot pass, a reader missing a kind fails by name whether the kinds are in one file or several, and a reader that skips the second record of a kind fails the count. A reader that drops a source or a unit, gives every value its record's source where the file gives values different ones, or reads a hanger record without its criterion, differs from the definition and fails. Which criteria beyond the variation in load allowed a hanger record holds is undecided (ontology), and only that one is examined. |
| OUT-001 | OBJ-001, OBJ-011 | REQ-002 | AC-004 | VER-003 | The control shows the listing comes from the one defect: an implementation refusing the file for another reason fails the control. An empty listing for the wholly unreadable file fails on its file name. A model that changes on opening fails. Whether the rest of a partly unreadable file is usable is undecided (ontology) and is not examined. |
| OUT-001 | OBJ-001, OBJ-011 | REQ-003, CLM-003 | AC-005 | VER-004 | Each author applies, so a bar on the assistant's k or SIF fails; one undo must restore every value, so an apply split into several changes fails; a value present where the record had none fails. |
| OUT-004 | OBJ-001, OBJ-011 | REQ-007 | AC-007 | VER-005, VER-012 | The second, unopened library and the refused open tell the person's act from the assistant's: an assistant that can open a file or reach an unopened library fails, and so does one that cannot apply. |
| OUT-004 | OBJ-001 | REQ-008 | AC-008 | VER-006 | What is shown, with its label, is compared with the file; that a panel appears is not enough. A shell file changed to add the panel fails. |
| OUT-001 | OBJ-001, OBJ-011 | REQ-004, CLM-004 | AC-014 | VER-013 | The values are applied by this piece's apply in the window, not written into the store by the test, so a file name and version shown in the session but never handed to the project store fails; quitting and restarting fails one kept only in the session's memory, and two files or versions fail one file and version kept for the whole project. Where the record is held is undecided (ontology) and either passes if it survives. It cannot be examined until DEL-06-01 has landed, since before then the model file holds the model's records only (`DEL-06-04/REQ-002`), whose fields do not name it; it is not passed meanwhile. |
| OUT-003 | OBJ-001 | REQ-009, CLM-002 | AC-009 | VER-007 | With D-9 gone from the record, a remaining test dependency of MOD-09 on MOD-11 fails the order check. D-7 brings no dependency for the order check to see (`DEL-05-02/TBD-001`); here it is observed instead by what MOD-09 offers without MOD-11, so a copy of library apply left in MOD-09 under another name fails, by the history of MOD-09's files, so a moved copy fails, and by the reviewer's reading for one written afresh. A dependency of MOD-11 on any part beyond its three fails the order check. |
| OUT-005 | OBJ-001 | REQ-011, CLM-003 | AC-010 | VER-008 | With the earlier version's code absent, a test still calling the Python import check fails to run. |
| OUT-001 | OBJ-001 | REQ-010, CLM-003, TBD-002 | AC-011 | VER-009 | The population is each file the locations held at `a47e75ffc9`, taken from Git at that commit: moving one file of a folder and writing the rest afresh fails, naming each file not reached. The selection half of P-34d (`apps/desktop/src/features/hanger-selection/`) is DEL-03-10's and is not examined here. |
| OUT-005 | OBJ-011 | REQ-012 | AC-012 | VER-010 | The reviewer's reading establishes where each value came from; DEL-01-05's scans catch planted protected text. |
| OUT-005 | OBJ-001 | REQ-013, CLM-006 | AC-013 | VER-011 | The owners come from section 15 and `Deliverables.csv`. The reviewer's reading establishes the boundary; no test does. |
