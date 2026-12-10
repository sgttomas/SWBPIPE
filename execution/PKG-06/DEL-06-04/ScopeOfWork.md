---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-06-04
package_id: PKG-06
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-163]
package_objective_refs: [OBJ-001]
---

# Opening and saving a model file

## Purpose and Objective Traceability

The person saves the open model to a file in a folder and under a name they
choose, and opens it again, and it comes back as it was. The save is atomic:
the file at the chosen place is either the whole new file or what was there
before. Before it writes, the save applies the checks the open applies, so
every file it writes opens again. It gives the hash of what it wrote. Later
the project file takes the model file's place (`Deliverables.csv`, DEL-06-04:
"The person opens and saves a model file in the rebuilt format where they
choose, with the atomic write and the re-open check carried from the earlier
version; the project file later takes its place").

The piece of work is DEL-06-04 in PKG-06, "Projects, history and libraries",
of the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md). It is
in phase 2, the thin path, and of size S. It was split out early so that the
thin path can be used in the window (section 21, DL-32): the cantilever the
owner first sees working is "Saved and reopened" at step 4 of the thin
end-to-end path (section 16).

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-163 | "A project is a file the person saves where they choose." This piece gives the person the model file, saved where they choose and opened again. DEL-06-01 shares the item: it changes the model file into the project file, which holds what PRD/REQ-080 names. | OBJ-001: activity A from start to finish in the real window; the step it serves is saving the model and opening it again. Opening and saving are file acts kept with the person (section 4, preamble; PRD/REQ-076). | PRD/REQ-080 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with three of this piece's
own:

- The **model file** is the file this piece saves and opens. It holds the
  model in the rebuilt format, the model's records (IF-02, defined by
  DEL-05-01). It is the first form of IF-15, whose second form is the
  **project file** (section 14, IF-15: "The model file, then the project file
  (DEL-06-01 changes it to the project file)").
- **Reopened unchanged** means that the model opened from the file equals the
  model that was saved in every record and every field: identity, labels,
  units, every value, source notes, and a default held as a default (IF-02).
- The **atomic write**, the **re-open check** and the **file hash** are the
  three things the account keeps from the earlier version's opening and
  saving (`EarlierVersionAccount.csv`, P-27). Where they are today is CLM-006.

Outputs:

- **OUT-001** — The model file's reading and writing: IF-15 in its first form, with the atomic write, the re-open check and the file hash, in MOD-14, the project store (planned location `product/crates/project-store/`), built from P-27's native files moved with their history; with its tests (the round trip, the failed save, the re-open check and the file hash), which are this piece's targeted regression check (`AGENTS.md`, Verification: persistence). Serves SOW-163.
- **OUT-002** — Opening and saving a model file as capabilities on the one capability list (IF-29), declared for the person only, in MOD-19, the application core (planned location `product/app/`), with their real-window step file under `product/checks/real-window/steps/` (`execution/PRODUCT_STRUCTURE.md` §13, Locations). Serves SOW-163.

Claims:

- **CLM-001** — Where the work lands (section 15, kept current in `execution/PRODUCT_STRUCTURE.md` §15): "MOD-14 adds, defines IF-15; MOD-19 adds (through IF-29)". MOD-14, the project store, "Keeps the model file, then the project file: states, recorded solves, exports, imported results; recovery and backups beside it"; it hides "Where and how a project is stored (OQ-5)", depends on MOD-02 (model records), MOD-04 (result records and reader) and MOD-09 (operations and history), and is high consequence (section 13). MOD-19, the application core, "makes every file act the person asks for" and is high consequence. IF-15 as the register gives it: part MOD-14; kind, stored format; what it gives, "The model file, then the project file (DEL-06-01 changes it to the project file)"; what must hold, "Reopens to the same model and results", and that it holds what PRD/REQ-080 says; defined by DEL-06-04; how it may change, "free; versioned from the first release" (section 14). Before the first release no files outside the project exist (`docs/PRD.md` §5), so IF-15 is free while this piece builds it. This piece defines IF-15 in its first form and makes true of it that it reopens to the same model; whether the model file also holds results is stated as not settled below. IF-29, through which this piece adds, is the one capability list, defined by DEL-10-01: "each capability declared once with which layers may serve it (window command, assistant tool); file acts declared for the person only"; what must hold: "Commands and tools are served from the list, never declared again; a capability not on the list cannot be called" (section 14). Adding through an extension point is not contention (section 15). This piece removes no departure from the order (D-1 to D-9, section 13).
- **CLM-002** — When the work may start, and in what order. It is in phase 2 (section 10). MOD-14's order is DEL-06-04 > DEL-06-01 > DEL-06-02 > DEL-09-01 > DEL-09-03 (section 15): this piece is the first to change MOD-14, and DEL-06-01, which changes the model file into the project file, comes after it. That order is of changes to MOD-14. This piece also uses the model's records (IF-02, DEL-05-01, phase 2) and adds through the capability list (IF-29, DEL-10-01, phase 2); the sources name no order between this piece and those two beyond its use of what they define, and say no more of when it may start.
- **CLM-003** — What relies on this piece. The thin end-to-end path, step 4, "Saved and reopened", carried by the integration owner PKG-10 with DEL-01-04's runner (section 16). DEL-06-01, next in MOD-14's order, changes IF-15 to the project file. DEL-01-06's history check reads P-27, whose `DoneBy` names this piece (`EarlierVersionAccount.csv`; the need DEL-01-06 declares on this piece). DEL-05-01's scope says identity through the model file is shown again by this piece. The second path, in phase 3, is a pressurised run "opened from a file" (section 16), and DEL-10-07 "opens the committed rack (DEL-02-05)"; the sources do not say whether either opens through this piece.
- **CLM-004** — What neighbouring pieces own, which a builder might take for this piece's. Changing the model file into the project file, and everything the project file holds beyond the model (the history of saved states and their hashing, recorded solves with their results, export records, imported results, which library or rule pack file and version a value or outcome came from, moving or copying the file with all of it), is `DEL-06-01`'s (`Deliverables.csv`; section 16). Crash recovery, and keeping a backup of a file when it is overwritten, are `DEL-06-02`'s, which also moves the atomic writer's file (P-28b, `apps/desktop/src-tauri/src/atomic_report_package_save.rs`) with its history (`EarlierVersionAccount.csv`); how the atomic write reaches the model file before that is TBD-002. The model's records, their identities and their stored form are `DEL-05-01`'s. The native side holding the open model, the one capability list (IF-29) and the window's commands served from it, the close guard (P-28c) and the check that nothing leaves the application but the provider connection are `DEL-10-01`'s. Showing that each file act is refused to the assistant, with its content prepared instead, is `DEL-11-01`'s (section 16). The real-window runner and its scripted client are `DEL-01-04`'s. Library files are `DEL-06-03`'s. Export to CAEPIPE 15.10's model file, import of one, and CAEPIPE's results side by side are `DEL-09-01`'s, `DEL-09-02`'s and `DEL-09-03`'s. The translator that turns each captured request into a model in the rebuilt format is `DEL-02-01`'s, and the committed rack `DEL-02-05`'s. The history check over every carried part, and removing what is left of the earlier version, are `DEL-01-06`'s. Running the thin path end to end is the integration owner's, PKG-10 (section 16).
- **CLM-005** — PRD/CON-01's comparison (the kept solver's results against the earlier version's recorded results) does not travel with this piece: section 15, "CON-01 travels with consequence", names for the project store "the project file, which saves and reads results (MOD-14; DEL-06-01)", and section 16's row for this piece names no comparison and no reference package. A model's values reach any solve through this file unchanged, as AC-001 requires. This piece sets no tolerance or threshold. Reserved to the owner: any tolerance or threshold, including those for the reference sets' criteria and for PRD/CON-01's comparison, which the owner decides on a proposal Agent 0 owes; until then every reference criterion stays as its set states it and PRD/CON-01's test as `docs/PRD.md` has it (section 19); changes to `docs/PRD.md` and to the decomposition; and accepting a risk (`AGENTS.md`, "The owner's").
- **CLM-006** — The earlier version's part, and what is to change in it. P-27, "Opening and saving a model file", is at `apps/desktop/src-tauri/src/model_document_*.rs` (four files: `model_document_file.rs`, `model_document_save.rs`, `model_document_shape.rs`, `model_document_version.rs`) and `apps/desktop/src/features/model-file/`, at `a47e75ffc9`. Its disposition is adapted: "Becomes the project file; the atomic write, the re-open check and the file hash are kept; screening of library dispositions goes" (`EarlierVersionAccount.csv`). Adapted means moved with its history, then changed as the row says (section 11). At `a47e75ffc9`: the save writes through the atomic writer (`model_document_save.rs:413-425`), which writes a temporary file in the same folder, flushes and syncs it, renames it over the destination and syncs the folder (`atomic_report_package_save.rs:1-3`), and that file is P-28b's; before writing, the save applies the open's document checks and the shape check "so every written file re-opens" (`model_document_save.rs:346-379`; `model_document_file.rs:115-118`); the saved bytes have no trailing newline, "so the file's SHA-256 is the model hash", and the save returns the SHA-256 of the bytes written (`model_document_save.rs:5-8`, `:420`); and the save screens the dispositions of every provenance record and rule pack reference in the model, and of every library reference, resolved against the local library store (`model_document_save.rs:24-38`, `:281`). The rebuilt product need not open files the earlier version wrote (`docs/PRD.md` §5).

Not allocated by the decomposition:

- **TBD-001** — Moving the window half of P-27, `apps/desktop/src/features/model-file/`, into the new structure with its history. The account gives P-27 to DEL-06-04 and DEL-06-01 together (`DoneBy`: "DEL-06-04; DEL-06-01") and does not say which moves which location; section 15 places this piece in no part of the window (it lands in MOD-14 and MOD-19 only). The accepted decomposition does not yet give this act to a piece of work. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. What waits on it: the part of REQ-008 that concerns that location, and DEL-01-06's criterion that each location of a carried part is reached by history (DEL-01-06/AC-007). This scope's AC-009 is about the native half and does not wait.
- **TBD-002** — How the atomic write reaches the model file in phase 2. This piece must carry the atomic write (`Deliverables.csv`, DEL-06-04; P-27). The atomic writer's file is P-28b, adapted by DEL-06-02 in phase 4, after this piece and DEL-06-01 in MOD-14's order (section 15). The new structure may not import the earlier version's code (section 16, DEL-01-06), and what works is adapted, not written again (PRD/CON-10), with its history (PRD/CON-07). The sources do not say whether this piece moves P-28b's writer with its history ahead of DEL-06-02, or the write reaches the model file another way. The decomposition does not settle this act between the two pieces. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, say which piece moves the writer and when; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. What waits on it: which code provides REQ-003. REQ-003, AC-004 and VER-003 do not wait: the property is required and examined whichever piece moves the writer.

Not settled by the sources, and stated here as such:

- Whether the model file holds results before DEL-06-01 changes it to the
  project file. IF-15's "What must hold" names "the same model and results"
  and that it holds what PRD/REQ-080 says; section 16 asks of this piece "A model saved where
  chosen and reopened unchanged; identity unchanged through saving", and
  section 15 names DEL-06-01's project file as the one "which saves and reads
  results". This scope requires the model in the model file, and requires no results there.
- What the file hash is of beyond the bytes written. At `a47e75ffc9` the
  file's hash was also the model's hash (CLM-006). The account says only that
  the file hash is kept; this scope requires the hash of the bytes written.
- What the open refuses, and how it says so. The sources do not say; this
  scope requires only that the save writes nothing the open would refuse.
- Whether "the rebuilt format" of the models DEL-02-01's translator writes and
  of the committed rack (DEL-02-05) is the model file of IF-15, so that they
  open through this piece.
- Whether the mark on a value the assistant entered (PRD/REQ-071) and the
  origin recorded for each value are fields of the model's records, and so
  saved with the model; DEL-05-03's scope states this as not settled.
- What becomes of the model file once the project file takes its place:
  whether the project file's open also opens a model file.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The person can save the open model to a model file in a folder and under a name they choose, and can open a model file, which becomes the open model. The file holds the model in the rebuilt format, the model's records (IF-02). Source: `Deliverables.csv`, DEL-06-04; PRD/REQ-080 ("A project is a file the person saves where they choose"); SOW-163; section 16, DEL-06-04 ("A model saved where chosen").
- **REQ-002** — A model saved and opened again is unchanged: every record and every field of it, values, units, labels, source notes and defaults held as defaults included, and every identity stays the same through saving. Source: section 16, DEL-06-04 ("reopened unchanged; identity unchanged through saving"); PRD/REQ-008; IF-15 ("Reopens to the same model"); IF-02 ("Identities never change through edits, saving and exchange; a default is held as a default").
- **REQ-003** — The atomic write is kept: a save puts the whole new file at the chosen place, or, if it fails, leaves there what was there before (no file, or the earlier file as it was). Source: `Deliverables.csv`, DEL-06-04 ("with the atomic write ... carried from the earlier version"); P-27 ("the atomic write ... kept"); PRD/REQ-081 ("Work is not lost"); TBD-002.
- **REQ-004** — The re-open check is kept: before it writes, the save applies to the model the checks the open applies, so that every file it writes opens again; a model the open would refuse is refused by the save, with the reason, and nothing is written. Source: `Deliverables.csv`, DEL-06-04 ("the re-open check carried from the earlier version"); P-27.
- **REQ-005** — The file hash is kept: a save gives the hash of the bytes it wrote. Source: P-27 ("the file hash [is] kept"); CLM-006.
- **REQ-006** — The screening of library dispositions goes: saving a model file screens no disposition of a library, rule pack or provenance record, and reads no library to save. Source: P-27 ("screening of library dispositions goes"); P-39b (export controls and redaction, left); section 13 (MOD-14 does not depend on MOD-11, libraries).
- **REQ-007** — Opening and saving a model file are capabilities on the one capability list, declared for the person only: the window serves them as commands and the assistant's tools do not offer them. Source: PRD/REQ-076 (acts on files stay with the person); section 4, preamble; IF-29 ("file acts declared for the person only"); section 15 ("MOD-19 adds (through IF-29)").
- **REQ-008** — P-27 is moved into the new structure with its history and then changed there as the account says; the earlier version's code is not edited where it stands. The native half, `apps/desktop/src-tauri/src/model_document_*.rs`, is this piece's; the window half is TBD-001. Source: P-27 (adapted); section 11 (adapted: "moved with its history, then changed as the row says"); PRD/CON-07; PRD/CON-10; the need DEL-01-06 declares on this piece.
- **REQ-009** — Opening and saving are shown in the real application window by a step file under `steps/`, written by this piece, which adds the capabilities. Source: section 15, "Shared things outside the product" ("each capability adds its own step file"); `execution/PRODUCT_STRUCTURE.md` §13, Locations; `docs/PRD.md` §7 ("Each requirement is shown by using the product, in the real application window, on a model built for the purpose"); section 16, thin path step 4.
- **REQ-010** — DEL-06-04 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-004 belong to `DEL-06-01`, `DEL-06-02`, `DEL-05-01`, `DEL-10-01`, `DEL-11-01`, `DEL-01-04`, `DEL-06-03`, `DEL-09-01`, `DEL-09-02`, `DEL-09-03`, `DEL-02-01`, `DEL-02-05`, `DEL-01-06` and the integration owner `PKG-10`, and the choices in CLM-005 to the owner; each is cited to its owner in CLM-004 and CLM-005. Source: decomposition section 15, Allocation; section 16; `Deliverables.csv`; `EarlierVersionAccount.csv`.

- **AC-001** — A test model holding at least one record of every record kind of DEL-05-01's definition, with every field filled (values in SI and in US customary units, labels, source notes, and at least one default held as a default), is saved to a folder and file name chosen for the test, which are not a default folder or a suggested name. The file is at exactly that path, and the model opened from it equals, in every record and field and in every number exactly, the model held before the save. Verified by VER-001 and VER-010.
- **AC-002** — In AC-001's round trip every identity of the reopened model equals the identity the same record had before the save, on a test model whose identities are not those a fresh numbering would give (records deleted and added before the save). Verified by VER-001 and VER-010.
- **AC-003** — In the real application window, a model built for the purpose is saved to a folder and name chosen in the window and opened again from there, and the layout table then shows the same rows, with the same labels and values, as before the save. Verified by VER-002.
- **AC-004** — A save that fails at any stage before the new file takes its place leaves the chosen path as it was: absent where there was no file, and byte for byte the earlier file where there was one. The same save with no failure puts exactly the new bytes there, over an earlier file as well as at a new path. Verified by VER-003 and VER-010.
- **AC-005** — A model the open would refuse, given to the save, is refused with the reason; nothing is written at the chosen path, and an earlier file there is left byte for byte. The same model with that one reason removed saves and opens again. Every file the save writes in AC-001 and AC-004 opens. Verified by VER-004.
- **AC-006** — The hash a save gives equals the SHA-256 computed afterwards from the file on disk. Verified by VER-005.
- **AC-007** — Saving a model file screens no library, rule pack or provenance disposition and reads no library: MOD-14 does not depend on MOD-11, and the save capability calls nothing that reads a library or screens a disposition. Verified by VER-006.
- **AC-008** — On the one capability list, opening and saving a model file are each declared once and for the person only: the window's commands include them and the assistant's tools, served from the same list, do not. Verified by VER-007.
- **AC-009** — The code that opens and saves the model file is in files of the new structure whose history (`git log --follow`) reaches `apps/desktop/src-tauri/src/model_document_file.rs` and `apps/desktop/src-tauri/src/model_document_save.rs` at `a47e75ffc9`, and the only changes this piece makes under `apps/` are those files moving out of it: nothing there is edited where it stands. Verified by VER-008.
- **AC-010** — The work contains none of the acts CLM-004 gives to other pieces of work. Verified by VER-009.

## Production and Verification Method — Praxeology

Choices that define the product:

- P-27's native files are moved with their history into the parts this piece
  lands in and changed there as the account says: what screens library
  dispositions is taken out, and the atomic write, the re-open check and the
  file hash stay (section 11; P-27). The window half waits on TBD-001.
- The model file holds the model's records as DEL-05-01 defines them, read and
  written in MOD-14; opening and saving reach the person through the one
  capability list in MOD-19 (section 15; IF-02; IF-29).
- MOD-14 and MOD-19 are high consequence, and this piece is a change to
  persistence (`AGENTS.md`, Verification). The author adds OUT-001's tests (VER-001,
  VER-003, VER-004 and VER-005) as the targeted regression check, and the
  reviewer runs VER-010, the decisive comparison, at the reviewed head.

- **VER-001** — Executable check (observes the model opened from a file saved at a chosen path, against the model held before the save, record by record and field by field, identities included): the record kinds are enumerated from DEL-05-01's definition and the check fails, naming the kind, for a kind with no record in the test model; the test model's identities are not those a fresh numbering would give; the file is looked for at exactly the chosen path, and the reopened model is compared with the model held before the save, not with the file.
- **VER-002** — Executable check (observes the real application window through DEL-01-04's runner): a step file saves a model built for the purpose to a folder and name chosen in the window, then changes the open model, then opens that file, and reads back each row of the layout table with its label and values against the values the step entered before the save.
- **VER-003** — Executable check (observes the bytes at the chosen path after saves made to fail at each stage before the new file takes its place, with no earlier file and with one): each failure leaves the path absent or the earlier file byte for byte, and the control saves with no failure leave exactly the new bytes, at a new path and over an earlier file.
- **VER-004** — Executable check (observes the save's outcome and the chosen path for a model built so that the open refuses it for one reason, and for the same model with that reason removed): the first is refused with the reason and nothing is written, an earlier file left byte for byte; the control saves and opens again; and every file written in VER-001 and VER-003 is opened.
- **VER-005** — Executable check (observes the hash a save gives against SHA-256 computed from the file read back from disk): equal for every file saved in VER-001, and a hash computed from anything but the bytes written (the model before serialising, or a different serialisation) fails.
- **VER-006** — Executable check (observes MOD-14's dependencies through DEL-01-03's build-order check, and, as a proxy, the calls the save capability makes): MOD-14 depending on MOD-11 fails the build, and a search of the save's code in MOD-14 and MOD-19 finds no call that reads a library or screens a disposition; the search is a proxy and is read by the reviewer.
- **VER-007** — Executable check (observes the capability list and what is served from it): the entries for opening and saving a model file each appear once, declared for the person only; the window's commands include both and the list of the assistant's tools includes neither.
- **VER-008** — Executable check (observes `git log --follow` of the files that open and save the model file in the new structure, and the diff under `apps/`): their history reaches `model_document_file.rs` and `model_document_save.rs` at `a47e75ffc9`, a copy with no history fails it, and the diff under `apps/` holds only moves out of it, no edit.
- **VER-009** — Judgment by the independent reviewer (reads the pull request's diff against CLM-004 and names any act that belongs to another piece of work).
- **VER-010** — Executable check, run by the independent reviewer at the reviewed head (observes the decisive comparison for persistence): the reviewer runs VER-001's round trip, comparing the reopened model with the model before the save in every record, field and identity, and VER-003's failed and successful saves, comparing the bytes at the chosen path with those before and with the new bytes.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is less code: the earlier version's open and save adapted, with what screened library dispositions deleted and the order between parts left to the build's own check, rather than a new reader and writer. That may never be gained by a model that comes back changed in any field or identity, or by a file left half written.
- **AX-002** — Better is a save the person can rely on without looking: the file is where they chose, whole, opens again, and its hash names its bytes. That may never be gained by writing a file the open refuses.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001 | REQ-001, REQ-002, CLM-001 | AC-001 | VER-001, VER-010 | The population is DEL-05-01's definition, not the records the test happens to build, so a kind left out of the test model fails by name. A writer that drops or rounds a field, or turns a default into an entered value, gives a model unequal to the one held before the save and fails. A save that ignores the chosen folder or name leaves no file at the path and fails. Comparing with the model held before the save, not with the file, catches a field the writer never wrote. |
| OUT-001 | OBJ-001 | REQ-002, CLM-001 | AC-002 | VER-001, VER-010 | An open that assigns identities afresh, from position or order, gives identities unequal to those of a model whose records were deleted and added before the save, and fails. |
| OUT-002 | OBJ-001 | REQ-001, REQ-009, CLM-003 | AC-003 | VER-002 | What is shown in the window, with its label, is compared with what the step entered before the save. The step changes the open model before it opens the file, so a window that goes on showing the model in memory, rather than the one opened from the file, shows the change and fails. |
| OUT-001 | OBJ-001 | REQ-003, TBD-002 | AC-004 | VER-003, VER-010 | A save that writes in place leaves a partial or emptied file when made to fail, and fails. The controls show the save is not passing by writing nothing. Which code provides the write waits on TBD-002; the property does not. |
| OUT-001 | OBJ-001 | REQ-004 | AC-005 | VER-004 | A save without the re-open check writes the refused model and fails. The control shows the refusal is for that one reason and not for any other. What the open refuses is not settled by the sources (ontology); the check uses one reason the open has. |
| OUT-001 | OBJ-001 | REQ-005 | AC-006 | VER-005 | The hash is recomputed from the file on disk, independently of the save; a hash of anything but the bytes written fails. |
| OUT-001 | OBJ-001 | REQ-006 | AC-007 | VER-006 | The build-order check fails MOD-14 depending on libraries by the build's own rule. The search of the save's code is a proxy and can miss a screen written under other names; the reviewer reads it. |
| OUT-002 | OBJ-001 | REQ-007, CLM-001 | AC-008 | VER-007 | Declaring either capability for the assistant, or declaring it twice, fails. That a tool call to open or save is refused, with its content prepared, is shown by DEL-11-01's check, not here. |
| OUT-001 | OBJ-001 | REQ-008, CLM-006, TBD-001 | AC-009 | VER-008 | A fresh rewrite has no history reaching the earlier files and fails, and so does an edit of the earlier code where it stands. The window half's location cannot be examined until TBD-001 is settled, and it is not passed meanwhile. |
| OUT-001 | OBJ-001 | REQ-010, CLM-004, CLM-005 | AC-010 | VER-009 | The acts and their owners come from section 15, section 16, `Deliverables.csv` and the account; the reviewer reads the diff against them. |
