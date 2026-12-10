---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-06-01
package_id: PKG-06
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-103, SOW-163, SOW-164, SOW-165]
package_objective_refs: [OBJ-001, OBJ-006, OBJ-012]
---

# The project file and its history

## Purpose and Objective Traceability

A project is one file the person saves where they choose. It holds the model,
the history of the model's saved states, the solves recorded against them with
their results, the record of each export and the results the person imported,
so that moving or copying the file moves all of it (`docs/PRD.md` §4.9,
PRD/REQ-080). The history lets the person always tell which model gave which
result (PRD/REQ-035). Crash recovery and backups are kept on the machine, not
in the file, and nothing of the project leaves the machine. The engineer gains
a project they can send, move or keep, with the results and their provenance
inside it.

The piece of work is DEL-06-01 in PKG-06, "Projects, history and libraries", of
the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 10, 11, 12, 15, 16 and 19). It is in phase 4,
capability, and of size L, kept whole because it "Writes the project file again
around the carried relationship of states and solves; one decision, how a
project is stored" (`ContextBudgetQA.csv`). Its description in
`Deliverables.csv`: "A project is one file the person saves where they choose.
It holds the model, the history of its saved states, the solves recorded
against them with their results, the record of each export and the imported
results, so that moving or copying the file moves all of it. Crash recovery and
backups are kept on the machine, not in the file, and nothing of the project
leaves the machine."

The form of the file is the owner's decision on what a project file holds,
"Everything in one file (Recommended)", section 12 as written (DL-34; section
19, OI-03).

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-103 | The history of the model's saved states and of the solves recorded against them, each solve tied to the state it was solved from, kept in the project file. | OBJ-001, OBJ-006 | PRD/REQ-035 |
| SOW-163 | The project as a file the person saves where they choose (the model file of DEL-06-04 is the first form; this piece makes it the project file). | OBJ-001 | PRD/REQ-080 |
| SOW-164 | The one file holding the model, the history, the recorded solves with their results, the export records and the imported results; crash recovery and backups kept on the machine and not in it. | OBJ-001, OBJ-012 | PRD/REQ-080 |
| SOW-165 | The project file kept on the machine; the project store sends nothing anywhere and collects no telemetry. | OBJ-012 | PRD/REQ-080 |

OBJ-001 is activity A from start to finish in the real window, by the person
and by the assistant; its check is carried by the integration owner, PKG-10
(section 16). OBJ-006 is the report tied to one exact solve; its check is
DEL-07-03's (section 16). OBJ-012 is that the person's data stays theirs:
nothing leaves the machine except to the chosen model provider, and there is no
telemetry; its check, "Containment checks; no outbound connection from the
application but to the provider", is carried by DEL-10-01 and DEL-11-02
(section 16). This piece contributes to each and carries none of those checks.

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with this piece's own:

- A **project** (project file) is "A file the person saves where they choose,
  holding the model, its history, recorded solves with results, export records
  and imported results" (section 3).
- A **model state** is the model as it was at a moment: when it was solved,
  when an export was made from it, or when it was saved; not only a saved one
  (section 3).
- The **history** here is the history of the model's saved states and of the
  solves recorded against them (PRD/REQ-035). It is not the **change history**
  of undo and redo (IF-09), which is DEL-05-03's. The decomposition keeps the
  two apart, and so do DEL-05-03's scope and this one.
- A **recorded solve** is a solve recorded against a state, with its results:
  the outcome of each case, its values and its support states (PRD/REQ-031;
  PRD/REQ-035; PRD/REQ-080).
- An **export record** is the record of an export against the state of the
  model it was made from (PRD/REQ-064). An **imported result** is a set of
  CAEPIPE results the person imported, with the state it is compared with and
  whether the person chose that state (PRD/REQ-063; PRD/REQ-064; PRD/REQ-065).
- A **label** of a state or recorded solve is its name, tags and notes, which
  can change; the record itself cannot (P-26b).
- The **project store** is MOD-14, the part that hides where and how a project
  is stored (section 13).

Outputs:

- **OUT-001** — The project file in MOD-14, the project store: one single database file (SQLite) holding the model, the history of its states, the solves recorded against them with their results stored as numbers, the record of each export and the imported results, and the library and rule-pack file and version recorded for each value and outcome; IF-15 changed from the model file to the project file. Planned code location: `product/crates/project-store/` (`execution/PRODUCT_STRUCTURE.md` §13, Locations). Serves SOW-103, SOW-163, SOW-164 and SOW-165.
- **OUT-002** — The project's capabilities added to the one capability list of MOD-19, the application core, through IF-29: saving and opening a project, which are file acts for the person only, and reading the history. Planned code location: `product/app/`. Serves SOW-103, SOW-163 and SOW-164.
- **OUT-003** — The history panel and the project page added to MOD-25, the window shell, through IF-28, each with its real-window step file. Planned code locations: `product/window/shell/` for the panels and `product/checks/real-window/steps/` for the step files ("Each capability's step file is under `steps/` there, written by the piece of work that adds the capability", `execution/PRODUCT_STRUCTURE.md` §13). Serves SOW-103 and SOW-163.
- **OUT-004** — The project store's tests: the round trip of a project through save, move, copy and reopen; the history's rules; PRD/CON-01's comparison and the expected values run through the project file; and the measurement of file size and memory on the committed rack. They are this piece's targeted regression check. Planned location: with the part, `product/crates/project-store/` ("A part's tests live with the part", `execution/PRODUCT_STRUCTURE.md` §13). Serves SOW-103, SOW-163, SOW-164 and SOW-165.

Claims:

- **CLM-001** — Where the work lands (section 15, Allocation; `execution/PRODUCT_STRUCTURE.md` §15): MOD-14 changes; MOD-19 adds (through IF-29); MOD-25 adds (through IF-28). MOD-14, the project store, "Keeps the model file, then the project file: states, recorded solves, exports, imported results; recovery and backups beside it", hides "Where and how a project is stored", depends on MOD-02 (model records), MOD-04 (result records and reader) and MOD-09 (operations and history), and is high consequence (section 13). This piece defines no published entry. It changes IF-15, which DEL-06-04 defines: kind, stored format; what it gives, "The model file, then the project file (DEL-06-01 changes it to the project file)"; what must hold, it reopens to the same model and results and holds what PRD/REQ-080 says; how it may change, free until the first release and versioned from it (section 14). It adds through IF-29, the one capability list, whose entries are each declared once with the layers that may serve them, file acts declared for the person only; and through IF-28, adding a panel to the window, where "A new panel needs no change to the shell" (section 14). It removes no departure from the order (section 13, D-1 to D-9). It relies on IF-02, the model's records, "stored inside the project file" (DEL-05-01), and on IF-04, pages of result rows that each name the solve and model state they come from, with "No reader parses a whole result" (DEL-07-01) (section 14).
- **CLM-002** — What the accepted account (`EarlierVersionAccount.csv`) says is to change, for the rows that name this piece, at `a47e75ffc9`:
  - P-26a, the app-wide project database (`apps/desktop/src-tauri/src/lib.rs`, `local_projects` and its migrations; the table at `lib.rs:944`, in one store under the application's local data folder, `lib.rs:597-606`), is left: "Replaced by the project file." Removing its code is DEL-01-06's. Files written by the earlier version need not be opened (`docs/PRD.md` §5).
  - P-26b, saved states and recorded solves (`apps/desktop/src-tauri/src/model_states.rs`, `analysis_runs.rs`, `saved_package_entries.rs`), is adapted: "Records that cannot change, the check that a solve's model hashes to its state, and labels outside the hash are kept, stored in the project file; results are stored compactly, not as one text value; the second copy of the model with each solve goes." At `a47e75ffc9` a state or recorded run is refused on update or replacement (`model_states.rs:73-78`, `analysis_runs.rs:95-100`); labels are held in tables of their own (`model_states.rs:67-72`, `analysis_runs.rs:90-94`), outside the record hash (`analysis_runs.rs:30-31`); recording a run whose solved model does not hash to the state's model hash is refused, `ANALYSIS-RUN-STATE-MISMATCH` (`analysis_runs.rs:2383-2393`, `3020-3030`); the result is stored as text in `result_json`, and the input manifest stored with each run carries the solved model at `model_basis.model_payload` (`analysis_runs.rs:22-26`, `81-86`, `712`).
  - P-26c, measuring before writing and memory leases (`apps/desktop/src-tauri/src/native_persistence.rs`, `stored_*.rs`), is adapted: "Kept; results stop being one text value." At `a47e75ffc9` a history command prices its work and takes memory-pool leases before it loads, parses or builds anything (`stored_read.rs:1-12`).
  - P-27, opening and saving a model file (`apps/desktop/src-tauri/src/model_document_*.rs`; `apps/desktop/src/features/model-file/`), is adapted by DEL-06-04 and DEL-06-01: "Becomes the project file; the atomic write, the re-open check and the file hash are kept; screening of library dispositions goes." At `a47e75ffc9` the save writes through the atomic writer (`model_document_save.rs:41-42`, `415`), checks before writing that the saved file re-opens (`model_document_save.rs:20-23`), writes a file whose SHA-256 is the model hash (`model_document_save.rs:7-8`), and screens library dispositions (`model_document_save.rs:24-38`). DEL-06-04 moves its native half (`model_document_*.rs`) and carries the atomic write and the re-open check (`Deliverables.csv`); this piece makes it the project file. Which piece moves its window half (`apps/desktop/src/features/model-file/`) is TBD-003.
  - P-29a, the history panel (`apps/desktop/src/features/history/`), is adapted: "Reads states and recorded solves from the project file."
  - P-55, the checks, missing data, solve, hanger sizing and project panels, is adapted by DEL-05-05, DEL-03-10 and DEL-06-01; this piece's change is "the project page moves to the project file", the project page being at `apps/desktop/src/features/project-storage/`. The panels at P-55's other locations are DEL-05-05's and DEL-03-10's.
  - Adapted means moved with its history, then changed as the row says (section 11; PRD/CON-07; PRD/CON-10).
- **CLM-003** — When the work may start, and what waits on it. It is in phase 4 (section 10); the build starts on the owner's word (section 1). MOD-14 order: DEL-06-04 > DEL-06-01 > DEL-06-02 > DEL-09-01 > DEL-09-03 (section 15). So DEL-06-04, which adds MOD-14 with the model file (phase 2), lands before this piece; DEL-06-02 (crash recovery and backups), DEL-09-01 (export to CAEPIPE, which records each export against its state) and DEL-09-03 (CAEPIPE results side by side) change MOD-14 after it. The order orders changes to MOD-14; the sources say no more of when this piece may start. Additions through IF-28 and IF-29 are not contention (section 15). DEL-06-03 (library files) and DEL-08-02 (rule packs as files), which record the file and version behind a library value and a rule outcome, are in the same phase with no order between them and this piece. Section 16's cheap regression of the rack's solve time and peak memory (DEL-10-07) runs on every change that bears on storage, this one included. DEL-01-06's history check passes only once this piece has moved the parts CLM-002 names (its needs).
- **CLM-004** — PRD/CON-01 travels through this piece. Section 15 names "the project file, which saves and reads results (MOD-14; DEL-06-01)" among the paths a recorded result passes through on its way to the person, so this piece carries the comparison of the rebuilt solver with the earlier version's recorded results: those that DEL-02-01, the piece that records the earlier version's results, records for the bound set (the groups G1 to G3 of section 11), run through the project file, by PRD/CON-01's test as `docs/PRD.md` states it, together with the carried and new expected values. This piece changes nothing a requirement asks to be computed differently, so it releases no recorded result; a result released by a piece already landed stays released as that piece names it, with its case and requirement, and every other value stays held (section 15, "What CON-01 releases"). Requests outside the bound set, the 86 of G4 and the 1,171 that declare no pressure treatment, have nothing recorded and are held to their independent expected values only (section 11; section 19, R-1). Combinations are not part of PRD/CON-01's test (section 15).
- **CLM-005** — What neighbouring pieces own, which a builder might take for this piece's: opening and saving the model file before the project file, carrying the atomic write and the re-open check, and identity through saving are `DEL-06-04`'s; crash recovery with its change history, and the backup kept when a file is overwritten, are `DEL-06-02`'s; library files, and recording on each applied value which library file and version it came from, are `DEL-06-03`'s; rule pack files, and recording which rule pack file and version gave each outcome, are `DEL-08-02`'s, and evaluating rules is `DEL-08-01`'s; exporting to CAEPIPE and recording each export against the model state are `DEL-09-01`'s; importing CAEPIPE's printed results, matching them and showing which state they are compared with are `DEL-09-03`'s; the result records, the reader and the pages that name their solve and state are `DEL-07-01`'s, and the report that identifies its solve is `DEL-07-03`'s; the model's records and identities are `DEL-05-01`'s, the operations and the author, request and origin they record are `DEL-05-02`'s, and undo and redo, the change history, are `DEL-05-03`'s; holding the open model on the native side, never presenting an old result as current, the capability list itself, the close guard and the application's network check are `DEL-10-01`'s, the window working from the native side is `DEL-10-08`'s, and the panel extension point is `DEL-10-06`'s; serving the assistant's tools and refusing file acts to it in general are `DEL-11-01`'s, and the provider connection, through which alone anything leaves the machine, is `DEL-11-02`'s; the recorded results and the comparison are `DEL-02-01`'s, the reference packages `DEL-02-02`'s and the committed rack `DEL-02-05`'s; the rack's probe and regression on the least machine are `DEL-10-07`'s and section 7's final measurement is `DEL-12-05`'s; the panels at P-55's other locations are `DEL-05-05`'s and `DEL-03-10`'s; removing the earlier version's code, P-26a and P-26d among it, once nothing new depends on it is `DEL-01-06`'s. Sources: section 15, Allocation; `Deliverables.csv`; `EarlierVersionAccount.csv`; section 16.
- **CLM-006** — Reserved to the owner: any tolerance or threshold, including those for the reference sets' criteria and for PRD/CON-01's comparison, which are to be set to engineering practice on a proposal Agent 0 owes the owner; until the owner decides, every reference criterion stays as its reference set states it and PRD/CON-01's test stays as `docs/PRD.md` has it (section 19, "Tolerances"; DL-47). Also the owner's: changes to `docs/PRD.md` and to the decomposition, and accepting a risk (`AGENTS.md`, "The owner's"). This scope copies no threshold and invents none.

Not allocated by the decomposition:

- **TBD-001** — No piece of work is given the act of storing the change history (IF-09, undo and redo with groups for one request) in the project file, which IF-09's kind, "stored inside the project file", requires (section 14). This piece's row, its check (section 16) and PRD/REQ-080's list of what the file holds do not name the change history. The accepted decomposition does not yet give this act to a piece of work. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. Pull request 739 of `sgttomas/SWBPIPE` records it as open, and DEL-05-03's scope states it the same way (its TBD-002). What waits on it here: whether REQ-002's list of what the file holds includes the change history; no criterion of this scope is set on it meanwhile, and AC-001 does not examine it.
- **TBD-002** — No piece of work is given the act of asking for a library or rule pack file that a reopened project refers to and that is not found, a consequence of the owner's decision on what a project file holds: "A project that refers to a library or a rule pack file shows that file's name and version, and asks for it if it is not found" (section 12). The rows of DEL-06-01, DEL-06-03 and DEL-08-02 do not name it. The accepted decomposition does not yet give this act to a piece of work. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. What waits on it here: nothing of this scope's criteria; AC-001 examines that the file and version are held and shown after reopening, which section 16 gives this piece, and not the asking.
- **TBD-003** — Moving the window half of P-27, `apps/desktop/src/features/model-file/`, into the new structure with its history. The account gives P-27 to DEL-06-04 and DEL-06-01 together (`DoneBy`: "DEL-06-04; DEL-06-01") and does not say which moves which location; section 15 places DEL-06-04 in no part of the window, and this piece adds to the window only through IF-28. The accepted decomposition does not yet give this act to a piece of work. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. DEL-06-04's scope states it the same way (its TBD-001). What waits on it here: the part of REQ-014 that concerns that location; AC-018 does not examine it meanwhile, and DEL-01-06's history check does not pass for P-27 until it is settled.

Not settled by the sources, and stated here as such:

- Whether a state enters the history when the person saves the project, or by
  an act of its own; and whether every solve is recorded against its state, or
  only one the person records. PRD/REQ-035 asks that the person can always tell
  which model gave which result.
- What "the file hash" that P-27 keeps becomes in a single database file, whose
  bytes are not the model's text. The binding of a recorded solve to its state
  by the model's hash (P-26b) is kept either way (REQ-003).
- Whether combination values are stored with a recorded solve or formed again
  from its cases when read. AC-001 requires every value read after reopening to
  equal the value read before saving, whichever it is.
- Whether a model file in DEL-06-04's format is still opened once the project
  file takes its place.
- Which piece moves P-28b's atomic writer (`atomic_report_package_save.rs`)
  into MOD-14: DEL-06-04's and DEL-06-02's scopes state it as not settled
  (DEL-06-04/TBD-002; DEL-06-02/TBD-002). REQ-006 and AC-008 hold whichever
  piece moves it.
- What file size of the rack's project is acceptable, and what difference in
  peak memory between a project with one recorded solve and one with several
  counts as growth. Section 12 estimates "a few megabytes for each recorded
  solve" and says memory "does not grow with the number of solves recorded";
  neither is given as a criterion of agreement (AC-017).

## Completion and Reliance Basis — Epistemology

- **REQ-001** — A project is one file the person saves where they choose: a single database file (SQLite). Source: PRD/REQ-080; SOW-163; SOW-164; section 12 ("It is a single database file (SQLite)"); section 17 (the project file, a single SQLite database file).
- **REQ-002** — The one project file holds the model, with every record and identity of IF-02; the history of its saved states; the solves recorded against them with their results (each case's outcome, values and support states); the record of each export, with the state it was made from; the results the person imported, with the state each is compared with and whether the person chose it; and, for each value taken from a library and each outcome a rule pack gave, which file it came from and which version of it, as DEL-06-03 and DEL-08-02 record them. Moving or copying the file moves all of it: it reopens to the same model and results (IF-15), with nothing of the project held outside the file. Every recorded solve keeps its results in the file; they are not dropped to be solved again. The project file replaces the app-wide project database (P-26a). Source: PRD/REQ-080; PRD/REQ-064; PRD/REQ-065; PRD/REQ-034; SOW-164; section 12 (DL-34; DL-41); section 14, IF-02 and IF-15; section 16, DEL-06-01's row; `EarlierVersionAccount.csv`, P-26a.
- **REQ-003** — The project keeps a history of the model's saved states and of the solves recorded against them, each recorded solve tied to the state it was solved from, so that the person can always tell which model gave which result. A recorded solve is accepted only if the model it was solved from hashes to its state's model; a state or recorded solve in the history cannot be changed or replaced; its labels can change and are outside its hash; no second copy of the model is stored with a solve. Source: PRD/REQ-035; SOW-103; `EarlierVersionAccount.csv`, P-26b.
- **REQ-004** — A recorded solve's results are stored in the file as numbers, not text, and are read from it in pages, never as a whole, so that memory does not grow with the number of solves recorded. Source: section 12 ("with their results stored as numbers, not text"; "The 8 GiB limit"); `EarlierVersionAccount.csv`, P-26b ("results are stored compactly, not as one text value") and P-26c; section 14, IF-04; PRD/REQ-033.
- **REQ-005** — Before the project store loads or writes anything whose size grows with the project, it measures the memory the act needs and takes it from the application's memory grant; an act whose memory is not granted is refused with nothing loaded. Source: `EarlierVersionAccount.csv`, P-26c ("Kept"); PRD/REQ-033.
- **REQ-006** — Saving the project file keeps P-27's atomic write and its re-open check: the file at the chosen place is either the file as it was or the whole new file, and a save whose file would not re-open is not reported as saved. Saving screens no library dispositions. Source: `EarlierVersionAccount.csv`, P-27; PRD/REQ-080; PRD/REQ-081.
- **REQ-007** — What is held for crash recovery, and backups, are not in the project file; they are kept on the person's machine (by DEL-06-02). Libraries and rule packs are files of their own. Source: PRD/REQ-080; SOW-164; section 12.
- **REQ-008** — Nothing of a project leaves the person's machine through the project store: it makes no network connection and sends nothing anywhere, and it collects no telemetry. Source: PRD/REQ-080; SOW-165; section 4, OBJ-012.
- **REQ-009** — Opening and saving a project are acts on files and stay with the person: on the capability list they are declared for the person only, and the assistant's calls to them are refused. What the assistant changed, solved or recorded reaches the project file only when the person saves it. Source: PRD/REQ-076; SOW-163 ("a file the person saves"); section 14, IF-29.
- **REQ-010** — The capabilities this piece adds are declared once on the one capability list (IF-29); those that are not file acts, reading the history among them, are served to the person and to the assistant alike. The history panel and the project page are added through IF-28 with no change to the shell, and the history panel shows each saved state and each recorded solve with the state it was solved from, read from the project file. Source: section 14, IF-28 and IF-29; PRD/REQ-070; PRD/REQ-035; `EarlierVersionAccount.csv`, P-29a and P-55; section 15, Allocation.
- **REQ-011** — PRD/CON-01's comparison runs through the project file: every recorded case of the bound set, solved, recorded in a project file, saved and reopened, and read through the reader, holds PRD/CON-01's test as `docs/PRD.md` states it against DEL-02-01's recorded results. This piece releases no recorded result. The tolerances for the reference sets' criteria and for PRD/CON-01's comparison are to be set to engineering practice on a proposal Agent 0 owes the owner; until the owner decides, every reference criterion stays as its reference set states it and PRD/CON-01's test stays as `docs/PRD.md` has it. Source: PRD/CON-01; section 15 ("CON-01 travels with consequence"; "What CON-01 releases"); section 16, DEL-06-01's row and OBJ-008's; section 19, "Tolerances".
- **REQ-012** — The comparison with independent expected values stands beside PRD/CON-01's test and is not replaced by it. Every carried and new reference package and benchmark model that is solvable at this piece's base commit meets its independent expected values after the change, each by its own criterion as its reference set states it and each by its own accepted entry point: where the earlier version solved a request for a package, the model translated from it is solved, recorded in a project file, saved, reopened and read through the reader; the packages the earlier version never solved keep their own inputs and are run the same way; the benchmarks that call the solver's parts directly keep their own inputs and run against the moved parts. The set is fixed before the change, so a model that solved before it and does not solve after it fails. Expected values that arrive in a later phase are not a condition of this piece. Source: PRD/CON-01 ("The comparison with independent expected values (CON-02) stands beside this test"); PRD/CON-02; section 15 ("together with the carried and new expected values"; "Shared things outside the product", reference data); section 11; section 19, R-1.
- **REQ-013** — The size of the committed rack's project file and the peak memory of saving, reopening and reading it are measured, and the peak memory stays within the 8 GiB PRD/REQ-033 allows. Source: section 16, DEL-06-01's row ("size and memory measured on the rack"); section 12; PRD/REQ-033.
- **REQ-014** — The parts CLM-002 names as adapted by this piece (P-26b, P-26c, P-29a and the project page of P-55) are moved into the new structure with their history and changed there; P-27's native half, moved by DEL-06-04, keeps its history through this piece's change; P-27's window half waits on TBD-003. Source: PRD/CON-07; PRD/CON-10; section 11; `EarlierVersionAccount.csv`.
- **REQ-015** — DEL-06-01 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-005 belong to `DEL-06-04`, `DEL-06-02`, `DEL-06-03`, `DEL-08-02`, `DEL-08-01`, `DEL-09-01`, `DEL-09-03`, `DEL-07-01`, `DEL-07-03`, `DEL-05-01`, `DEL-05-02`, `DEL-05-03`, `DEL-10-01`, `DEL-10-08`, `DEL-10-06`, `DEL-11-01`, `DEL-11-02`, `DEL-02-01`, `DEL-02-02`, `DEL-02-05`, `DEL-10-07`, `DEL-12-05`, `DEL-05-05`, `DEL-03-10` and `DEL-01-06`; each is cited to its owner in CLM-005. Source: decomposition section 15, Allocation; `Deliverables.csv`.

- **AC-001** — A project holding at least two states, solves recorded against each, two export records made from different states, two sets of imported results (one whose state the person chose), a value taken from a library and a rule outcome, each present with the content the test gave it before the save, is saved where chosen; the file is moved to another folder, and separately copied, and each is opened with SWBPIPE's own data folder empty and no solve run. Each reopens to the same model (every record and identity), the same states, the same recorded solves with every result value identical bit for bit and each case's outcome and support states, the same export records with their states, the same imported results with their states and whether the person chose, and the same library and rule-pack file name and version; the saved file is a single SQLite database. Verified by VER-001.
- **AC-002** — Each recorded solve in a reopened project names the state it was solved from, and that state's model is the model the solve was solved from; recording a solve against a state whose model is different is refused, and nothing is recorded. Verified by VER-002.
- **AC-003** — An attempt through the project store to change or replace a state or a recorded solve already in the history is refused, and the stored record is unchanged byte for byte; a change to its name, tags or notes is accepted and leaves its record and hash unchanged. Verified by VER-003.
- **AC-004** — No recorded solve stores a copy of the model; a state's model is stored once, whatever the number of solves recorded against it. Verified by VER-004.
- **AC-005** — A recorded solve's result values are stored in the file as numbers, and no result value is stored as text. Verified by VER-005.
- **AC-006** — Reading a page of a recorded solve's results from the project file fetches that page's values only, never the whole recorded solve. Verified by VER-006.
- **AC-007** — A read or write of the project store whose memory the grant does not give is refused before anything is loaded; the same act with the memory it needs succeeds. Verified by VER-007.
- **AC-008** — A save interrupted after writing has begun leaves the file at the chosen place exactly as it was, and it reopens; a save whose written file would not re-open is reported as not saved. Verified by VER-008.
- **AC-009** — The save path screens no library dispositions. Verified by VER-009.
- **AC-010** — The project file holds no crash-recovery data and no backup. Verified by VER-010.
- **AC-011** — The project store makes no network connection and sends nothing anywhere. Verified by VER-011.
- **AC-012** — The scripted client's calls to open and to save a project are refused; after the scripted client changes the model, solves it and reads its history, with no save by the person, the project file at its place is unchanged byte for byte; after the person saves, the reopened project holds what the scripted client did. Verified by VER-012.
- **AC-013** — Reading the history is declared once on the capability list and served to both layers: the history the scripted client reads through the tool path equals, state for state and solve for solve, the history the person reads, and both equal the history in the file. Verified by VER-013.
- **AC-014** — In the real window, the history panel of a reopened project shows each saved state and each recorded solve with the label of the state it was solved from, matching the project file's records; the history panel and the project page are added through IF-28 and the pull request changes no file of the shell outside the extension point. Verified by VER-014.
- **AC-015** — On every recorded case of the bound set (G1 to G3), solved, recorded in a project file, saved, reopened and read through the reader, PRD/CON-01's test as `docs/PRD.md` states it holds against DEL-02-01's recorded results, on every recorded value and support state except a single result that a piece already landed has released, named with its case and requirement; no recorded result is released by this piece. Verified by VER-015.
- **AC-016** — Every carried and new reference package and benchmark model solvable at this piece's base commit meets its independent expected values after the change, each by its own criterion as its reference set states it and by its own accepted entry point (REQ-012); one that solved before the change and does not after it fails; each not solvable at the base commit is named with the piece that first makes it solvable. Verified by VER-016.
- **AC-017** — The committed rack's project, with one recorded solve and again with several, is saved, reopened and a page of its results read: the file size and the peak memory of each are measured and reported in the pull request, and each peak memory is within 8 GiB. Verified by VER-017.
- **AC-018** — For each of P-26b, P-26c, P-29a and the project page of P-55 (`apps/desktop/src/features/project-storage/`), and for P-27's native half (`apps/desktop/src-tauri/src/model_document_*.rs`), the history of files in the new structure reaches each location `EarlierVersionAccount.csv` gives at `a47e75ffc9`. Verified by VER-018.
- **AC-019** — The pull request that carries this piece performs none of the acts CLM-005 gives to other pieces of work. Verified by VER-019.

## Production and Verification Method — Praxeology

Choices that define the product:

- The project file is one SQLite database file (section 12; section 17). Its
  form is free until the first release and versioned from it (IF-15).
- The project store keeps P-26b's rules (records that cannot change, a solve
  bound to its state by the model's hash, labels outside the hash) in the
  project file, and stores results as numbers read in pages (section 12;
  P-26b; P-26c).
- The parts CLM-002 names are moved with their history into
  `product/crates/project-store/`, `product/app/` and `product/window/shell/`
  and changed there (section 11; PRD/CON-07).
- Where the piece that makes a kind of record the file must hold has not
  landed (DEL-09-01 and DEL-09-03 change MOD-14 after this piece; DEL-06-03
  and DEL-08-02 are unordered with it), the checks write that record into the
  project's records directly, as section 16's checks of DEL-05-04, DEL-05-05
  and DEL-10-04 do for a kept attribute ("no importer needed").
- MOD-14 is high consequence and its change bears on persistence (section 13;
  `AGENTS.md`, Verification). The author adds VER-001, VER-002, VER-003 and
  VER-008 as the targeted regression check; the reviewer runs VER-001 and
  VER-015, the decisive comparisons, at the reviewed head.

Verification:

- **VER-001** — Executable check (observes the content read back through the project store and the reader after save, move, copy and reopen, against the content the test put in before the save): the test first asserts each kind of record REQ-002 names is present with the content it gave, then saves, moves and copies the file, empties SWBPIPE's own data folder, reopens each with the solve process not started, compares every record and every result value in full, bit for bit, and fails naming the kind of anything missing or different; it also opens the file as a SQLite database.
- **VER-002** — Executable check (observes the state each recorded solve names, and the outcome of recording a solve against another state): on a model solved, changed and solved again between two saves, each reopened solve's state's model is compared with the model the solve was given; a solve of one model recorded against the other's state is refused and the history is unchanged.
- **VER-003** — Executable check (observes the stored state and recorded solve, byte for byte, and their hashes, through the project store's own calls): a change and a replacement under the same identity are each attempted and refused, the record compared with its bytes before; a label change is accepted and the record and hash compared with those before.
- **VER-004** — Judgment by the independent reviewer (reads the project file's schema and every write of the project store for a copy of the model stored with a recorded solve or more than once per state).
- **VER-005** — Executable check (observes the project file opened directly with SQLite, not through SWBPIPE): every value of one recorded case is found stored as its binary64 number, and no column of text type holds a result value.
- **VER-006** — Executable check (observes the result values the project store fetches from the file while a page is read, a proxy for memory): reading one page of the rack's recorded solve fetches the values of that page and no others.
- **VER-007** — Executable check (observes the refusal and what was loaded): a read and a write of the rack's recorded solve are each made under a memory grant smaller than they need and refused with nothing loaded, then made with the grant they need and completed.
- **VER-008** — Executable check (observes the file at the chosen place, byte for byte, and the save's reported outcome): a fault the test injects after writing has begun leaves the previous file there unchanged and reopening; a fault the test injects so that the written file would not re-open makes the save report not saved.
- **VER-009** — Judgment by the independent reviewer (reads the save path of the project store and of the capability that saves for any screening of library dispositions).
- **VER-010** — Judgment by the independent reviewer (reads the project file's schema and every write of the project store for any place where crash-recovery data or a backup is written into the project file).
- **VER-011** — Executable check (observes the project store's build dependencies, a proxy) and Judgment by the independent reviewer (reads the project store for any network connection or sending): the dependency tree of MOD-14's build unit holds no networking library, and the reviewer finds no send; the application's own network check is DEL-10-01's.
- **VER-012** — Executable check (observes the scripted client's results and the project file's bytes; DEL-01-04's runner and DEL-11-01's scripted client): the scripted client's open and save calls are refused; the file's bytes after its changes, solve and history read are compared with those before; the person then saves through the real window and the reopened project is compared with what the scripted client did.
- **VER-013** — Executable check (observes the history read by the scripted client through the tool path and by the person's command, against the history in the file): the capability is found once on the list, and the three histories are compared state for state and solve for solve.
- **VER-014** — Executable check (observes the real window's history panel through DEL-01-04's runner, by this piece's step file) and Judgment by the independent reviewer (reads the diff for any change to the shell outside IF-28): each shown state and recorded solve, with the label of its state, is compared with the project file's records.
- **VER-015** — Comparison with a named reference (DEL-02-01's recorded results of the earlier version at `a47e75ffc9`, for the bound set G1 to G3, and its comparison): every recorded case is solved, recorded in a project file, saved, reopened and read through the reader, and held to PRD/CON-01's four clauses as `docs/PRD.md` states them; run by the author and again by the reviewer at the reviewed head.
- **VER-016** — Comparison with a named reference (the independent expected values of the reference packages and benchmark models DEL-02-02 carries and DEL-02-03 and DEL-02-04 add, in `product/reference/`): the set solvable at the base commit is fixed before the change; after it, each is run by its own accepted entry point, through the project file where it is solved through the product, and compared by its own criterion as its reference set states it; one of the set that no longer solves fails; each not solvable is listed with the piece that first makes it solvable.
- **VER-017** — Executable check (observes the file size and the peak physical footprint of the process saving, reopening and reading the committed rack's project, with one recorded solve and with several): each peak is compared with 8 GiB, and both sizes and peaks are reported in the pull request.
- **VER-018** — Executable check (observes `git log --follow` of the files in the new structure against each location the account gives at `a47e75ffc9` for P-26b, P-26c, P-27's native half, P-29a and P-55's project page): it fails, naming the row, for a location no file's history reaches.
- **VER-019** — Judgment by the independent reviewer (reads the pull request's diff against CLM-005 and names any act that belongs to another piece of work).

## Governing Values and Decisions — Axiology

- **AX-001** — Better is less storage code: one file, one store, one way of keeping states, solves and their results, with the rules that keep the history true held by the store itself rather than by each caller. That may never be gained by leaving anything PRD/REQ-080 names outside the file, by a result that reopens different from the one saved, or by a recorded solve that cannot be traced to its state.
- **AX-002** — Better is a project the person can move without thinking: send the file and the results go with it (section 12, "Why the proposal"). That may never be gained by keeping crash recovery or backups in the file, or by anything of the project leaving the machine.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001, OBJ-012 | REQ-001, REQ-002, CLM-001, CLM-003, TBD-001, TBD-002 | AC-001 | VER-001 | The test asserts each kind of record is present before the save, so a store that drops a kind on both sides cannot pass by comparing two empty sets. Emptying SWBPIPE's data folder fails a store that keeps any of the project beside the file, as the app-wide database did; starting no solve fails a store that drops results and solves again on opening, which PRD/REQ-034's identical results would otherwise hide. Kinds whose piece has not landed are written directly (praxeology). The change history is not examined (TBD-001); asking for a missing library or rule pack file is not examined (TBD-002). |
| OUT-001 | OBJ-001, OBJ-006 | REQ-003 | AC-002 | VER-002 | Two models solved one after the other let the check tell their states apart: a store that ties every solve to the latest state, or records against any state without checking the hash, fails. |
| OUT-001 | OBJ-001, OBJ-006 | REQ-003 | AC-003 | VER-003 | A store that lets a record be updated, or replaced under its identity, fails on the byte comparison; one whose labels are inside the hash fails when the hash changes. |
| OUT-001 | OBJ-001 | REQ-003 | AC-004 | VER-004 | The reviewer's reading establishes it; no test is given, since how the model is stored is the store's design. |
| OUT-001 | OBJ-001 | REQ-004 | AC-005 | VER-005 | Results kept as one text value, as at `a47e75ffc9`, are found in a text column and fail; finding the exact binary64 value of each of one case's values is a proxy for storage as numbers, not a proof for every case. |
| OUT-001 | OBJ-001 | REQ-004 | AC-006 | VER-006 | A store that loads a whole recorded solve to serve a page fetches values outside the page and fails. That memory does not grow with the number of solves is observed only through this proxy and AC-017's measurement; the sources give no criterion of growth (ontology). |
| OUT-001 | OBJ-001 | REQ-005 | AC-007 | VER-007 | The completed act with the needed grant is the control: a store that refuses every read, or refuses for another reason, fails it; one that loads before measuring fails the refusal. |
| OUT-001 | OBJ-001 | REQ-006 | AC-008 | VER-008 | A save that writes in place leaves a partial file and fails; a save that reports success without its re-open check fails the second fault. |
| OUT-001 | OBJ-001 | REQ-006 | AC-009 | VER-009 | The reviewer's reading establishes it. |
| OUT-001 | OBJ-012 | REQ-007 | AC-010 | VER-010 | DEL-06-02 lands after this piece (CLM-003), so no recovery data exists to find when this piece's check runs; the reviewer's reading of the schema and the writes establishes that the file has no place for it. |
| OUT-001 | OBJ-012 | REQ-008, CLM-005 | AC-011 | VER-011 | The dependency tree is a proxy: a send through a library outside it is found only by the reviewer's reading. Product-wide, no outbound connection but the provider's is DEL-10-01's check. |
| OUT-002 | OBJ-001, OBJ-012 | REQ-009 | AC-012 | VER-012 | A store that writes the assistant's work into the person's file as it happens changes the file's bytes and fails; a file act served to the assistant fails the refusal; the person's save is the control, which fails a store that writes nothing. |
| OUT-002 | OBJ-001 | REQ-010 | AC-013 | VER-013 | A history served only to the window, or declared twice, fails; comparing both readings with the file, not only with each other, fails a capability that returns the same wrong history to both. |
| OUT-003 | OBJ-001, OBJ-006 | REQ-010, CLM-002 | AC-014 | VER-014 | That the panel shows something is not enough: each shown state and solve, with its state's label, is compared with the file's records, and a solve shown against the wrong state fails. A change to the shell outside IF-28 is found by the reviewer. |
| OUT-004 | OBJ-001, OBJ-006 | REQ-011, CLM-004, CLM-006 | AC-015 | VER-015 | A recorded case that no longer solves, loses a value or a support state on reopening, or differs beyond PRD/CON-01's test fails. Requests outside the bound set have nothing recorded and are held by VER-016 alone (R-1). |
| OUT-004 | OBJ-001 | REQ-012, CLM-004 | AC-016 | VER-016 | The set is fixed before the change, so a model the change breaks cannot be listed as not yet solvable. Combinations carry their expected values with the pieces that form or read them (section 15); their values on reopening are held identical by AC-001. |
| OUT-004 | OBJ-001 | REQ-013 | AC-017 | VER-017 | A peak above 8 GiB fails. The file size and the difference between the two peaks are reported, not judged: the sources give no criterion for either (ontology). The least-machine measurement is DEL-10-07's and DEL-12-05's. |
| OUT-004 | OBJ-001 | REQ-014, CLM-002, TBD-003 | AC-018 | VER-018 | A part written fresh in its new place, without its history, fails by row; a check that only finds the code in its new place would pass it. P-27's window half is not examined here until TBD-003 is settled. |
| OUT-004 | OBJ-001 | REQ-015, CLM-005 | AC-019 | VER-019 | The owners come from section 15, `Deliverables.csv` and the account. The reviewer's reading establishes the boundary; no test does. |
