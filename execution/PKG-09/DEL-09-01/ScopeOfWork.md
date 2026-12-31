---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-09-01
package_id: PKG-09
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-126, SOW-127, SOW-128, SOW-129, SOW-135, SOW-136, SOW-216, SOW-217]
package_objective_refs: [OBJ-003, OBJ-004, OBJ-011]
---

# Export to CAEPIPE 15.10

## Purpose and Objective Traceability

Activity C of `docs/PRD.md` §3 is how a person other than SWBPIPE's authors
can confirm a result: the engineer exports the model to CAEPIPE's file
format, solves it there, brings CAEPIPE's results back and sees the two sets
side by side. This piece of work is its first step. "The person exports a
model as an MBF of CAEPIPE 15.10 carrying everything the format can hold,
chooses the file's options at export with their effect stated, has entered
factors written or listed, is told that cases are chosen in CAEPIPE, sees
what was not carried by name, and the export is recorded against the model
state" (`Deliverables.csv`, DEL-09-01). The project keeps each export's
mapping of items, ends, axes and units. Check the writer against the frozen
calls and justify each changed output by a requirement and a round trip.

The piece is DEL-09-01 in PKG-09, "Exchange with CAEPIPE, and PCF import", of
the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md). It is in
phase 4, capability, and of size L, kept whole and "examined by its own
check": it "Broadens the carried MBF engine from a few record kinds to
everything the format can hold" (section 10; `ContextBudgetQA.csv`).

| Scope item | What this piece contributes | Objectives | PRD |
|---|---|---|---|
| SOW-126 | The person exports a model as a CAEPIPE model batch file (MBF) that opens in CAEPIPE and can be solved there. | OBJ-003 | PRD/REQ-060 |
| SOW-127 | What cannot be carried is listed at export, by name; the list says that the choice of which load cases to analyse is made in CAEPIPE. | OBJ-003 | PRD/REQ-060 |
| SOW-128 | The file's options, the piping code option among them, are the person's choice at export, shown with which of them the format's documentation gives an effect on the mechanics or on the cases CAEPIPE offers, and with what to confirm in CAEPIPE. | OBJ-003, OBJ-011 | PRD/REQ-060 |
| SOW-129 | The flexibility and stress intensification factors the person entered are written wherever the format and the options chosen can hold them, and each one they cannot is listed. | OBJ-003 | PRD/REQ-060 |
| SOW-135 | Export follows the file format of CAEPIPE 15.10 and covers everything a SWBPIPE model can express that the format can hold. Import is DEL-09-02's. | OBJ-003, OBJ-004 | PRD/REQ-064 |
| SOW-136 | Each export is recorded against the state of the model it was made from. | OBJ-003 | PRD/REQ-064, PRD/REQ-035 |
| SOW-216 | Exchange is shown by round trip through CAEPIPE's file format: this piece's half is the export of invented models and their reading back. | OBJ-003, OBJ-004 | `docs/PRD.md` §7 |
| SOW-217 | The owner opens an exported file of an invented model in CAEPIPE 15.10 and runs there the cases the export listed for choosing. The opening is the owner's act; this piece's work is the invented model and the export (`ScopeLedger.csv`, notes). | OBJ-003 | `docs/PRD.md` §7 |

OBJ-003 is activity C from start to finish; OBJ-004 is activity D, which
shares SOW-135 and SOW-216 with this piece through DEL-09-02; OBJ-011 is
that the engineer stays responsible and informed, with no value, case,
factor or support behaviour supplied silently and nothing taken from a
published standard (section 4). An activity objective is met only when it
holds whether the person or the assistant does the work, except for the acts
on files kept with the person: "there the assistant prepares what the file
will hold, is refused the act itself, and the person makes the file"
(section 4).

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with four of this piece's
own:

- The **MBF** is CAEPIPE's model batch file, as of CAEPIPE 15.10 (section 3).
- The **format documentation** is CAEPIPE 15.10's public documentation of its
  file formats and options, held by CAEPIPE's vendor (section 7, NI-04). It is
  public, and what SWBPIPE takes from it is file-format facts only
  (PRD/REQ-062).
- A **file-format fact** is a fact SWBPIPE's code needs to interoperate with
  CAEPIPE, "cited to the vendor's public manual where it covers the fact, or
  otherwise stated plainly as observed format behaviour"
  (`docs/IP_AND_DATA_BOUNDARY.md` §6.2).
- The **options** are the choices the exported file carries, "the piping code
  option among them" (PRD/REQ-060). Which choices these are is what the
  format documentation says the file holds.
- The **not-carried list** (this piece's term) is what SWBPIPE shows the
  person at export: each thing in the model that cannot be carried across, by
  name, each entered factor the format and the options chosen cannot hold, and
  the statement that the choice of which load cases to analyse is made in
  CAEPIPE, with the cases to choose there (PRD/REQ-060; `docs/PRD.md` §7).
- A **model state** is the model as it was at a moment, among them "when an
  export was made from it"; "Not only a saved one" (section 3). An **export
  record** identifies one export, its state and the losses and correspondence between
  model and file, including each applicable item, end, axis and unit
  (PRD/REQ-064), held in the project file (PRD/REQ-080; DEL-06-01).
- **Entered factors** are the flexibility and stress intensification factors
  the person entered, or the assistant entered at the person's request
  (PRD/REQ-002).
- The **coverage list** (this piece's term) is the work's account of coverage,
  against which completeness is examined: for each record kind and field the
  format documentation gives the MBF, the field of the model's records it
  carries or why none does; and for each record kind and field of the model's
  records (IF-02, DEL-05-01), where the export writes it, or why the format
  cannot hold it. For a written field it gives the meaning, unit, sign and
  axis the documentation gives the place it is written to, and whether the
  file must hold a value there; for each factor field, the option choices
  under which the format holds it; and it names the options the documentation
  says govern how other records are written or read.
- An **invented model** is one built for the purpose with invented values,
  which says so (PRD/REQ-002); it can be committed (`docs/PRD.md` §7).

Outputs:

- **OUT-001** — The MBF writer in MOD-15, CAEPIPE exchange, at
  `product/crates/caepipe-exchange/`: the carried engine (P-41a) moved with
  its history, its writer broadened to everything CAEPIPE 15.10's format can
  hold, writing the rest and listing what it cannot carry instead of
  refusing the whole file. Serves SOW-126, SOW-127, SOW-129 and SOW-135.
- **OUT-002** — The export the person makes: the export capability on the one
  capability list (MOD-19, application core, `product/app/`, through IF-29)
  and the export dialog in the window (MOD-25, window shell,
  `product/window/shell/`, through IF-28), adapted from P-42: the options
  chosen at export with their effect stated, the not-carried list, and the
  atomic exclusive write and read-back, with a prior backup for any
  future safe replacement. Serves SOW-126 to SOW-129.
- **OUT-003** — The record of each export and its mapping against the model
  state, in MOD-14, project store, at `product/crates/project-store/`. Serves SOW-136.
- **OUT-004** — The evidence of exchange: round-trip tests on invented models
  and on the invented MBF files of P-44, with new invented MBF files this
  piece writes where P-44's do not cover what its check needs, and an
  invented model with its export for the owner to open in CAEPIPE 15.10.
  Serves SOW-216 and SOW-217.

Claims:

- **CLM-001** — Where the work lands (section 15, Allocation; kept current in
  `execution/PRODUCT_STRUCTURE.md` §15): MOD-15 adds; MOD-14 changes; MOD-19
  adds (through IF-29); MOD-25 adds (through IF-28). MOD-15 "Writes and reads
  CAEPIPE 15.10 model files, and reads CAEPIPE's printed results for the
  side-by-side", hides "CAEPIPE's formats", depends on MOD-01 (units), MOD-02
  (model records), MOD-04 (result records and reader) and MOD-09 (operations
  and history), and is high consequence. MOD-14 "Keeps the model file, then
  the project file: states, recorded solves, exports, imported results" and
  is high consequence. MOD-19 "makes every file act the person asks for"
  (section 13). Planned locations: MOD-15 `product/crates/caepipe-exchange/`,
  MOD-14 `product/crates/project-store/`, MOD-19 `product/app/`, MOD-25
  `product/window/shell/`; a part's tests live with the part
  (`execution/PRODUCT_STRUCTURE.md`, Locations). This piece defines no
  published entry and removes no departure from the order (D-1 to D-11). It
  writes IF-16, MOD-15's stored format: "CAEPIPE 15.10 model batch file,
  written and read"; what must hold, "Follows CAEPIPE 15.10; what cannot be
  carried is listed by name"; defined by the "CAEPIPE 15.10 format
  documentation (NI-04)"; how it may change, "in step" (section 14). It adds
  through IF-29, the one capability list, where "Commands and tools are served
  from the list, never declared again" and file acts are "declared for the
  person only", and through IF-28, where "A new panel needs no change to the
  shell" (section 14). It records exports in the project file, IF-15, which
  reopens to the same model and results and holds what PRD/REQ-080 says
  (section 14), and relies on IF-02, the model's records (DEL-05-01).
- **CLM-002** — When the work may start, and what waits on it. It is in phase
  4 (section 10); the build starts on the owner's word (section 1). MOD-15
  order: DEL-09-01 > DEL-09-02 > DEL-09-03: this piece adds MOD-15, and
  DEL-09-02 (import of a CAEPIPE model) and DEL-09-03 (CAEPIPE results side by
  side) change it after. MOD-14 order: DEL-06-04 > DEL-06-01 > DEL-06-02 >
  DEL-09-01 > DEL-09-03: DEL-06-01 (the project file, which holds the export
  records) and DEL-06-02 (crash recovery and backups) land in MOD-14 before
  this piece, and DEL-09-03 after it (section 15). Those orders order changes
  to MOD-14 and MOD-15; the sources say no more of when this piece may
  start. Additions through IF-28 and IF-29 are not contention (section 15).
  It uses what phase 2 builds: the model's records (DEL-05-01), the
  capability list (DEL-10-01), the panel extension point (DEL-10-06), the
  assistant's tool path (DEL-11-01), the real-window runner with its
  scripted client (DEL-01-04), pointed at the real tool endpoint by DEL-11-01,
  and the hook through which the runner drives the product's window, which
  DEL-10-01 carries into the product, DEL-10-06's check being the first step
  on it (`Deliverables.csv`, DEL-01-04, DEL-10-01 and DEL-10-06; DL-50). DEL-01-06's history check, in phase 5, passes only once
  this piece has moved the parts it carries (DEL-01-06/CLM-002). The cheap regression of the rack's solve time and peak
  memory (DEL-10-07) runs on every change that bears on storage (section 16),
  this one included.
- **CLM-003** — Where the parts this piece carries are, and what the account
  says is to change in them (`EarlierVersionAccount.csv`; paths read at
  `a47e75ffc9`):
  - P-41a, the MBF reader and writer (Rust), `core/handoff/caepipe_mbf_engine/`,
    adapted by DEL-09-01 and DEL-09-02: "Coverage broadened to everything
    CAEPIPE 15.10's format can hold; import and export carry the rest and
    list what is lost, instead of refusing the whole file; the Python-parity
    layer goes. Its tests replay parity vectors carried as frozen data (P-44);
    the files they were generated from, under
    validation/caepipe_correlation/authored/ and cases/, stay with the
    comparison harness (P-43c). Its round-trip tests take their invented MBF
    files from P-44's fixtures (fixtures/caepipe_mbf/), and DEL-09-01 writes
    new invented files where those do not cover what its check needs." Each piece replays its own calls (P-41a). The
    crate describes itself as "byte-faithful Rust ports" of
    the Python importer and SI writer (`src/lib.rs:1-3`), and the writer's own
    preflight is the crate's importer (`src/lib.rs:17-20`), so the crate moves
    as one. The crate's parity tests, `tests/parity.rs` and
    `tests/writer_parity.rs`, replay the vectors under
    `fixtures/caepipe_mbf/invented/parity/` (`tests/parity.rs:23`;
    `tests/writer_parity.rs:22`), with the support `tests/common/mod.rs`. The
    vectors' generators, `tools/fixtures/caepipe_mbf_import_vectors.py` and
    `tools/fixtures/caepipe_mbf_writer_vectors.py`, read the files under
    `validation/caepipe_correlation/authored/` and `cases/` at `a47e75ffc9`
    (`caepipe_mbf_import_vectors.py:65-66`; `caepipe_mbf_writer_vectors.py:233`)
    and are left (P-44).
  - P-42, desktop MBF export and import,
    `apps/desktop/src-tauri/src/mbf_export.rs`, `mbf_import.rs`,
    `mbf_worker.rs` and `apps/desktop/src/features/caepipe-mbf/`, adapted by
    DEL-09-01 and DEL-09-02: "The file's options are offered at export; each
    export is recorded against the model state; atomic write, backup and
    read-back kept." The sources give P-42 to
    DEL-09-01 and DEL-09-02 together and do not say which of its files each
    moves.
  - P-44, exchange schemas and invented fixtures, at
    `schemas/caepipe_mbf_export.schema.json`, `fixtures/caepipe_mbf/`,
    `schemas/caepipe_external_run.schema.json` and `fixtures/caepipe_external/`,
    adapted by DEL-09-01 alone: "Invented MBF files become round-trip tests;
    the external-run schema is left; the MBF parity vectors carry as frozen
    data, reproducible at a47e75ffc9, where their two generator scripts
    (tools/fixtures/caepipe_mbf_import_vectors.py,
    tools/fixtures/caepipe_mbf_writer_vectors.py) stay in Git: the scripts
    import the Python twin, which is left (P-41b), so they are left with it."
    Adapted is "moved with its history, then
    changed as the row says" (section 11), and this piece moves the following files:
    `schemas/caepipe_mbf_export.schema.json`, the 17 files of
    `fixtures/caepipe_mbf/` (among them the invented MBF files
    `invented/import/units_english.mbf` and `invented/import/units_si.mbf`, and
    the parity vectors under `invented/parity/`, carried as frozen data) and
    the files of `fixtures/caepipe_external/` other than
    `fixtures/caepipe_external/invented/print_to_file_results.csv` and its
    provenance record
    `fixtures/caepipe_external/invented/print_to_file_results.provenance.json`.
    Leave that pair untouched (P-44). A fixture needed in its place is
    invented afresh from permissible public facts. The account prescribes
    no further adaptation of the
    export schema and in `fixtures/caepipe_external/`. The external-run schema
    is removed with what is left (DEL-01-06).
  - P-43c, the comparison harness and records, left and removed by DEL-01-06
    in phase 5: "The files under validation/caepipe_correlation/authored/ and
    cases/, from which the MBF parity vectors were generated, go with the
    harness in phase 5 and stay in Git at a47e75ffc9; nothing carried reads
    them (P-41a, P-44)." This piece carries none of them, and nothing it
    carries or writes reads them (DL-50: "a part is carried for a requirement
    it serves").
- **CLM-004** — What neighbouring pieces own, which a builder might take for
  this piece's. Importing an MBF, broadening what the reader brings in, and
  the import's own check of identity kept through the round trip are
  `DEL-09-02`'s (section 16, DEL-09-02's row; `Deliverables.csv`). Reading
  CAEPIPE's printed results, writing that reader again (P-43a), matching
  them, and showing which state they are compared with are `DEL-09-03`'s. The
  project file, and what it holds, the export records among them, are
  `DEL-06-01`'s; opening and saving the model file before it are
  `DEL-06-04`'s; guarding and recovering acknowledged work and backing up any overwritten file are
  `DEL-06-02`'s. The model's records, their identities
  and the factor fields are `DEL-05-01`'s; the operations are `DEL-05-02`'s;
  listing a missing value in the setup step is `DEL-05-05`'s. The capability
  list itself is `DEL-10-01`'s, the panel extension point `DEL-10-06`'s, and
  serving the assistant's tools and refusing it the acts on files in general
  `DEL-11-01`'s. The real-window runner and its scripted client are `DEL-01-04`'s; pointing
  the client at the real tool endpoint is `DEL-11-01`'s, and carrying the
  runner's hook into the product `DEL-10-01`'s.
  The repository scans that keep anything that evaluates CAEPIPE, and public
  text about how CAEPIPE performs, out of the repository are `DEL-01-05`'s.
  Leaving the Python twin (P-41b) and removing the earlier version's code,
  P-43c's material among it, are `DEL-01-06`'s; leaving the MBF browser build
  (P-41c) is `DEL-10-09`'s. The recorded results and the one comparison,
  which applies PRD/CON-01's test and PRD/CON-02's rule, are `DEL-02-01`'s;
  running the carried packages is `DEL-03-01`'s; the reference packages and expected values are `DEL-02-02`'s,
  `DEL-02-03`'s and `DEL-02-04`'s. Sources: section 15, Allocation; section
  16; `Deliverables.csv`; `EarlierVersionAccount.csv`.
- **CLM-005** — Apply section 15's numerical checks through the path this
  piece changes in MOD-14. Save and reopen projects with export records
  alongside recorded solves. Compare those results with DEL-02-01's
  recordings and with independent expectations. Combinations use independent
  expectations. The MBF carries model data. No recorded result is released.
- **CLM-006** — Reserved to the owner are opening the exported file and
  running the cases in CAEPIPE 15.10 with the owner's licence (section 7,
  NI-03), changes to `docs/PRD.md` and the decomposition, and accepting a
  risk (`AGENTS.md`, "The owner's").
- **CLM-007** — The CAEPIPE boundary. CAEPIPE 15.10, run by the owner, is
  private, and any comparison stays private (section 7, NI-03; `docs/PRD.md`
  §7). Anything that evaluates CAEPIPE "stays in the user's private exchange
  folder and is never committed", and "No public text claims agreement with
  CAEPIPE" (`docs/IP_AND_DATA_BOUNDARY.md` §6.2; PRD/CON-05). SWBPIPE's public
  text "says nothing about how CAEPIPE performs or how closely the two agree.
  It states file-format facts only" (PRD/REQ-062). Nothing under
  `validation/caepipe_*` is opened for this piece beyond file names.
- **CLM-008** — DEL-02-01 keeps the list of inherited misses with the
  reference data and applies it in the one comparison (section 15). Only
  the owner adds or removes entries, with each decision beside its entry,
  because letting a miss stand accepts a risk. An empty list excuses none.
  AC-019 applies this exception only to independent expected values.
  PRD/CON-01 stays binding (AC-018).

## Completion and Reliance Basis — Epistemology

Requirements:

- **REQ-001** — The person can export a model as a CAEPIPE model batch file
  (MBF) of CAEPIPE 15.10, so that it opens there and can be solved there. The
  file follows the format of CAEPIPE 15.10 as its documentation states it
  (IF-16, "in step"), the options chosen among it: each record is written as
  the options the file carries say it is to be read. Source: PRD/REQ-060; PRD/REQ-064; SOW-126; SOW-135;
  section 14, IF-16.
- **REQ-002** — The export covers everything a SWBPIPE model can express that
  the format can hold: each record kind and field of the model's records that
  the format documentation gives a place in the MBF is written there.
  Completeness is examined against the coverage list, taken from the format
  documentation and from the model's records' own definition, not from what
  the export happens to write. Source: PRD/REQ-064; SOW-135; `Deliverables.csv`,
  DEL-09-01 ("carrying everything the format can hold"); the account, P-41a.
- **REQ-003** — What cannot be carried across is listed for the person at
  export, by name, and the rest is written: an item the format cannot hold
  does not stop the file being written. What cannot be carried includes a
  field of an item that is written, where the format has no place for it; it
  is named by item and field, or by field with the items it applies to. Source: PRD/REQ-060; SOW-127; section
  14, IF-16 ("what cannot be carried is listed by name"); the account, P-41a
  ("carry the rest and list what is lost, instead of refusing the whole
  file").
- **REQ-004** — Because the format holds no choice of which load cases to
  analyse, that choice is made in CAEPIPE, and the not-carried list says so and
  names the cases for the person to choose there. Source: PRD/REQ-060; SOW-127;
  `docs/PRD.md` §7 ("the cases the export listed for choosing"); SOW-217.
- **REQ-005** — The options the file carries, the piping code option among
  them, are the person's choice at export. SWBPIPE shows them, says which of
  them the format documentation gives an effect on the mechanics or on the
  cases CAEPIPE offers, citing it, and names what the person should confirm in
  CAEPIPE. The file carries the options chosen. No option is chosen silently:
  where SWBPIPE offers a default it is shown as a default where the option is
  chosen. Source: PRD/REQ-060; SOW-128; PRD/REQ-003; OBJ-011; the account,
  P-42 ("The file's options are offered at export").
- **REQ-006** — The export writes the flexibility and stress intensification
  factors the person entered wherever the format and the options chosen can
  hold them, and lists each one they cannot. It writes no such factor the
  person did not enter, and takes none from a published standard. Source:
  PRD/REQ-060; SOW-129; PRD/REQ-002; OBJ-011.
- **REQ-007** — SWBPIPE records each export against the state of the model
  it was made from, whether or not that state was saved, and the record stays
  in the project file with the state it names. Distinguish repeated exports
  of that state. Keep each file's correspondence to the exact model items
  and ends, case information where present, and the transformations of
  axes and units in force at export. Preserve the signed model up direction
  and any established source convention separately from the file convention.
  Ask when up is needed and missing. For loads combined in a file record,
  retain each contributor's identity, value, direction and association even if they cancel. List by name any
  distinction the MBF cannot carry and keep these losses with the mapping.
  Never infer identity from a label or infer which cases were analysed from the list of cases to choose.
  Source: sections 15 and 16, IF-02 and IF-15, PRD/REQ-064;
  PRD/REQ-035; PRD/REQ-080; SOW-136; section 3 ("model state").
- **REQ-008** — Exporting is an act on a file and stays with the person. The
  export and its preparation are each declared once on IF-29 in their own
  files. Only the person can make the file. The assistant may prepare its
  contents and is refused the act itself. The person exports in the real window through a
  dialog added through IF-28 with no change to the shell, and this piece adds
  its own step file to the real-window runner, in its own folder
  `product/checks/real-window/steps/DEL-09-01/`, which names the requirements
  it shows: PRD/REQ-060, PRD/REQ-064 and PRD/REQ-076. Name the IN
  items each step shows, observe their outcomes and demonstrate failure
  when each outcome is falsified, including what the native side supplies.
  Source: PRD/REQ-076, PRD/REQ-070, sections 4, 14 and 15, DEL-01-04 and
  `docs/PRD.md` §7 ("in the real application window").
- **REQ-009** — Refuse an occupied name and require Save As with new
  names. Under DEL-06-02/REQ-005 and REQ-006 privately stage, flush,
  sync, close and verify every file in the set before placing any of them.
  Place each whole file atomically and exclusively, then perform the
  bounded folder sync and read back what was written before reporting
  completion. On conflict, refusal, cancellation or failure preserve
  the source file, open model and pack, history, unsaved changes and
  clean or changed status, every original destination and any late
  claimant. This includes a failed write or differing read-back on
  any file. If a later placement fails, stop. Identify the complete
  files already placed under new names and any uncertain durability.
  Never remove or restore files by destination name. Never report or
  record success for an incomplete set.
  Any future safe replacement must preserve all earlier files on
  failure, including a blocked backup. Verify exact backups of all
  files to be replaced before replacing any, keep each separately in
  SWBPIPE's own local folder after export and send none anywhere.
  Backup count and retention period remain unsettled.
  Guard and recover the acknowledged export record
  with its mapping even with no unsaved model change (section 15). Source: the
  account, P-42 ("atomic write, backup and read-back kept"); PRD/REQ-081;
  decomposition section 12 ("crash-recovery data and backups: in SWBPIPE's
  own folder on the machine, and never sent anywhere"); DEL-06-02/REQ-005 and
  DEL-06-02/REQ-006.
- **REQ-010** — What the export shows the person about CAEPIPE (each option's
  effect, what to confirm, and the reasons in the not-carried list) is
  file-format facts, each cited to the format documentation where it covers the
  fact or otherwise stated as observed format behaviour; none says how CAEPIPE
  performs or how closely the two programs agree. Source: PRD/REQ-062;
  PRD/CON-05; `docs/IP_AND_DATA_BOUNDARY.md` §6.2; section 7, NI-04.
- **REQ-011** — Exchange is shown by round trip through CAEPIPE's file format:
  invented models are exported and the files read back, and the invented MBF
  files of P-44 become round-trip tests; where those do not cover what the
  round trip needs, this piece writes new invented MBF files, each saying it
  is invented, and the round trip reads no file under `validation/caepipe_*`.
  What the export writes, in the file or
  beside it, carries each item's identity, so that it stays the same through
  exchange. Each file's content is also compared with the format
  documentation independently of the writer. Every value comes back from the
  round trip, those the file's text holds exactly and the others alike. For
  values the file's text cannot hold exactly in fields for which CAEPIPE
  15.10's documentation states decimal places, apply this three-part check. Enumerate
  expected `(item, field, unit)` keys from the source model first. A dropped
  optional non-exact source field during export or re-import fails. (1) Each written raw MBF text field
  equals the independently rounded value — from the source model value, or
  subtracted relative offset for offset fields, converted to the field's unit
  and rounded to the CAEPIPE 15.10 documented places — accepting either rounding
  neighbour when `|pre_rounded - half| <= 64 * 2^-52 * scale`, where the
  pre-rounded value, the exact half and `scale` are all in the **field's unit**
  and computed from the source model independently of the writer
  (`scale = max(|x1|, |x2|)` in the field's unit for a subtracted relative-offset
  field formed from two node coordinates, and `scale = |v|` in the field's unit
  for any non-offset field; `2^-52` is IEEE 754 `binary64` machine epsilon);
  (2) the re-imported model's stored `binary64` value is compared directly
  against the independently decoded sequence of those encoded MBF fields
  (summing encoded relative offsets as the format defines, then converting to
  the model's stored unit), never rounded back to the field's display places:
  exact equality where no unit conversion or multi-offset summation applies, and
  absolute error at most `64 * 2^-52 * scale` where unit conversion or offset
  summation applies, with every `encoded_offset` converted to the **model's
  stored unit** before taking absolute values and summing so both terms share
  the stored unit (`scale = max(|v_decoded|, sum(|encoded_offsets_in_stored_unit|))`
  for summed coordinates, `|v_decoded|` otherwise); and (3) fields for which the
  CAEPIPE 15.10 documentation gives no decimal places are explicitly carved out
  of this check and left to the builder. The reason: enumerating source keys
  catches dropped optional non-exact fields, comparing raw written fields with a
  field-unit `scale` catches truncation, dropped places and wrong units without
  confusing summed relative offsets with a single rounded endpoint coordinate or
  failing valid exact-half offset subtraction order, and comparing re-imported
  stored `binary64` values directly against the decoded sequence with a
  stored-unit `scale` passes valid IEEE 754 unit conversions and multi-segment
  offset sums while catching corruption beyond the admitted `binary64` band.
  Source: SOW-216; PRD/REQ-008
  (identity "stays the same through edits, saving and exchange"; SOW-023,
  among OBJ-003's items; DEL-05-01/CLM-003);
  `docs/PRD.md` §7; section 16, DEL-09-01's row ("Round trip of invented models
  through the MBF format"; "file content"); the account, P-44 and P-41a;
  PRD/REQ-002 ("Example models use invented values and say so"); DL-50.
- **REQ-012** — An invented model, committed, and its export are made for the
  owner to open in CAEPIPE 15.10 and run there the cases the export listed for
  choosing. What the owner observes stays private: nothing of it enters Git or
  a pull request. Whether, and in what words, the owner's word on the
  criterion is recorded is the owner's to say. Source: SOW-217; `docs/PRD.md` §7; section 16, DEL-09-01's row
  ("the owner's observation (private)"); section 7, NI-03; CLM-007.
- **REQ-013** — What the account carries for this piece is moved into the new
  structure with its history and changed only there: P-41a whole (its writer's
  preflight is its importer, CLM-003), P-44's
  `schemas/caepipe_mbf_export.schema.json`, `fixtures/caepipe_mbf/` and
  `fixtures/caepipe_external/` but for
  `fixtures/caepipe_external/invented/print_to_file_results.csv` and
  `print_to_file_results.provenance.json` beside it, which stay
  untouched (CLM-003), and, with DEL-09-02, P-42. The parity vectors
  in `fixtures/caepipe_mbf/` carry as frozen data, unchanged, and the crate's
  parity tests that replay them carry with them; the vectors' two generator
  scripts are not carried. The Python-parity layer goes: nothing in MOD-15
  reads or runs the Python twin (`core/handoff/caepipe_mbf/`) or either
  generator script. Replay every frozen export call. For each
  changed output identify the call, the requirement that changes it and the
  round-trip test demonstrating the change. Every other output must match
  exactly. DEL-09-02 checks the import calls (P-41a, section 16).
  A file of the crate that serves only the pressure-free
  route, which is not kept, need not be carried (PRD/CON-01). Source:
  PRD/CON-07; PRD/CON-10; section 11; the account,
  P-41a, P-42 and P-44; section 13 ("One implementation").
- **REQ-015** — This piece carries PRD/CON-01's comparison on the recorded
  cases it can affect, run through the path it changes (CLM-005): the results
  the product gives for the recorded cases, recorded in a project that also
  holds export records, saved and read from the reopened file, are compared
  with the results that DEL-02-01, the piece that records the earlier version's
  results, records for the bound set (the groups G1 to G3 of decomposition
  section 11), by PRD/CON-01's test as `docs/PRD.md` states it. Combinations
  are not part of that test. No recorded result is released. Source:
  PRD/CON-01; section 15 ("Numerical changes", "What CON-01
  releases"); section 19 ("Tolerances"); DL-50.
- **REQ-016** — The comparison with independent expected values stands beside
  PRD/CON-01's test and is not replaced by it. Every carried and new reference
  package and benchmark model whose results can reach the project store, and
  which is solvable through the product at this piece's base commit, meets its
  independent expected values after passing through the same path, each
  solved by its own accepted entry point and held to PRD/CON-02's rule through
  DEL-02-01's one comparison; what that rule keeps keeps its reference's own
  criterion: where along a member a stress is greatest, a quantity formed
  without a solve, the forming of a combination from given results, and a
  reference that as carried says it asserts no accuracy. The set is fixed at the base commit, before the change,
  so that a model the change breaks cannot be listed as not yet solvable.
  Expected values that arrive after this piece lands are not a condition of
  it. Source: PRD/CON-01 ("The comparison with independent expected values
  (CON-02) stands beside this test"); PRD/CON-02; section 3 ("reference
  packages, benchmark models"); section 15; `Deliverables.csv`, DEL-02-01
  ("One comparison applies CON-01's test to any later solve, and CON-02's
  rule to any solved result against its expected values"); DL-50.
- **REQ-017** — DEL-09-01 shall perform no act owned by another deliverable,
  and shall perform no act owned by another package: the acts named in CLM-004
  belong to `DEL-09-02`, `DEL-09-03`, `DEL-06-01`, `DEL-06-04`, `DEL-06-02`,
  `DEL-05-01`, `DEL-05-02`, `DEL-05-05`, `DEL-10-01`, `DEL-10-06`, `DEL-11-01`,
  `DEL-01-04`, `DEL-01-05`, `DEL-01-06`, `DEL-10-09`, `DEL-02-01`, `DEL-03-01`, `DEL-02-02`,
  `DEL-02-03` and `DEL-02-04`, and the choices in CLM-006 to the owner; each is
  cited to its owner in CLM-004 and CLM-006. Source: decomposition section 15,
  Allocation; `Deliverables.csv`.
- **REQ-018** — The export supplies no value: the file holds no engineering
  value the model does not hold, a default the person was not shown as one
  included. Where the format requires a value the model lacks, the export
  names it to the person, by item and field; whether it is then named in the
  not-carried list and the rest written, or named as why the file is not
  written, the sources do not say. Source: PRD/REQ-002; PRD/REQ-003 ("Nothing
  is supplied silently"; "A missing value is reported in place, by name");
  OBJ-011; AX-001.

Acceptance criteria:

- **AC-001** — For invented models that together hold every record kind and field the coverage list marks as written, with values held in the model in SI and in US customary units and every value-bearing field of a record holding a value different from the record's other fields, each exported under each choice of every option the coverage list names as governing how other records are written or read, each file's records and fields equal those written by hand from the format documentation for that model and those choices, independently of the writer, with values chosen so that the file's text holds them exactly and compared exactly. Verified by VER-001.
- **AC-002** — The coverage list has an entry for every record kind and field the format documentation gives the MBF and for every record kind and field of the model's records' definition, each saying where it is written or why it cannot be; the format side, each written entry's meaning, unit, sign and axis, which fields the file must hold, the option choices under which each factor field is held, and the options named as governing how other records are written or read agree with the documentation, and no record kind or field the documentation gives a place for, and the model can express, is marked as not carried. Verified by VER-002 and VER-003.
- **AC-003** — Invented models that together hold at least one item of every record kind and field of the model's records are exported; every item is either in the file at its place or named in the not-carried list, each item the coverage list marks as written is in the file and not in the list, and each field the coverage list marks as not carried that holds a value on a written item is named in the list, by item and field or by field with the items it applies to. Verified by VER-004.
- **AC-004** — A model holding items the format can hold beside at least two items of different record kinds the coverage list marks as not carried is exported: the file is written, each of the two is named in the not-carried list by the name the model gives it, and the file's records are identical to those exported from the same model with the two removed. Verified by VER-005.
- **AC-005** — For a model with at least two load cases whose loads the file carries, the not-carried list says that the format holds no choice of which load cases to analyse and that the choice is made in CAEPIPE, and names, for each of those load cases, the case for the person to choose there, by the model's name for that load case or by the name the format documentation gives the case CAEPIPE offers for it. Verified by VER-006.
- **AC-006** — Every option the format documentation says the file carries, the piping code among them, is shown at export as the person's choice, with whether the documentation gives it an effect on the mechanics or on the cases CAEPIPE offers, cited, and with what to confirm in CAEPIPE; any default is shown as a default; for every value of each option whose values the documentation lists, and two values of any other option, the file written carries the choice made as the documentation writes it; and exported with every option left as offered, each option the file carries, or leaves out, is what the dialog showed, as the person's choice or as a default. Verified by VER-007 and VER-008.
- **AC-007** — An invented model with entered flexibility and stress intensification factors on every kind of item whose records hold them, each factor of a record different from the record's others, exported under each option choice the coverage list names, as the documentation gives them, as changing whether the file can hold a factor, has each entered factor in the file at its item with its value where the coverage list says the format and options chosen can hold it, and named in the not-carried list otherwise; exported with every factor removed, the file holds no flexibility or stress intensification factor. Verified by VER-009.
- **AC-008** — Two exports made from two different states of one model, the second after a change not yet saved and followed by a further change before the project is saved, each leave a record naming the state the file was written from; after the project is saved and reopened both records are there with those states, the second not naming the state saved. A further export from the same state with different options has a distinct record. Each record retains the losses by name and its mapping reproduces that file's item and end identities and applicable axis and unit transformations, including after a project move. Even with a clean model, closing warns of an unsaved export record and a crash after acknowledgement recovers it and its mapping. Verified by VER-010.
- **AC-009** — The export is on the capability list once, declared as a file act for the person only; the scripted client, acting as the assistant, is refused the export with no file written and no export record made, and obtains what the file would hold and what would be listed. Preparation and writing each have one declaration in their own files and require no edits to existing IF-29 files. Verified by VER-011.
- **AC-010** — In the real window, the person exports an invented model through the dialog added through IF-28, chooses the options, and sees each option with its label and its stated effect and the not-carried list, each matching the expected entries for that model; the file is written; and the shell is unchanged by the addition. The steps name the IN items exercised, including the export record and assistant refusal, and fail on each falsified outcome. Verified by VER-012.
- **AC-011** — On refusal, cancellation, conflict, blocked backup, partial write, failed placement or differing read-back of any file including the last, preserve the source file, open model and pack, history, unsaved changes and clean or changed status, all original destinations and every new claimant. Preserve files byte for byte. Require Save As with new names on conflict. Only whole files may be placed. Identify any already placed and their durability without recording a failed export as successful. For any future safe replacement retain exact prior backups after completion in SWBPIPE's own local folder, never beside the export. Verified by VER-013.
- **AC-012** — Every statement the export shows about CAEPIPE is a file-format fact cited to the format documentation or stated as observed format behaviour, and none says how CAEPIPE performs or how closely the two programs agree. Verified by VER-014.
- **AC-013** — Each invented model is exported and its file read back, and each invented MBF file of P-44, with any new invented MBF file this piece writes, each saying it is invented, is read and exported again, no file under `validation/caepipe_*` being read; with values the file's text holds exactly, every item the file carries comes back with the identity it had in the model, where those identities are not the ones a fresh numbering would give, and every value comes back on that item, with its unit, equal as a quantity to the model's value. Two loads at one node on one axis, +10 and +20 N, then +10 and −10 N, retain their distinct identities and contributions through exchange. Their physical sums are +30 N and zero respectively, without counting any contribution twice. The list identifies any information lost in the MBF itself. Verified by VER-015.
- **AC-014** — An invented model is committed, with its export, for the owner to open in CAEPIPE 15.10 and run the cases the export listed for choosing, and the owner gives their word on it; nothing of what the owner observes enters Git or a pull request, and whether and in what words the owner's word is recorded is the owner's. Verified by HUMAN_REVIEW.
- **AC-015** — Each file at P-41a's location at `a47e75ffc9` other than its lockfile, which is regenerated (section 15), is reached by the history of a file in the new structure: the writer's files (`src/writer/mod.rs`, `src/writer/read.rs`, `src/writer/render.rs`, `src/sidecar.rs`, `src/export_settings.rs`) and the parity tests with their support (`tests/parity.rs`, `tests/writer_parity.rs`, `tests/common/mod.rs`) without exception, and any other file of `src/` or `tests/` unless the pull request names it as part of the Python-parity layer that goes or as serving only the pressure-free route, which is not kept; so is `schemas/caepipe_mbf_export.schema.json`, each file of `fixtures/caepipe_mbf/`, the parity vectors among them, each file of `fixtures/caepipe_external/` but `invented/print_to_file_results.csv` and `invented/print_to_file_results.provenance.json`, which are not carried (CLM-003), and each location of P-42 this piece moves; neither generator script of the vectors is in the new structure, and MOD-15 reads and runs nothing of the Python twin or of either script. Verified by VER-016.
- **AC-018** — On every recorded case of the bound set (G1 to G3), the results solved in the product, recorded in a project holding export records made from their states, saved, and read from the reopened file meet PRD/CON-01's test as `docs/PRD.md` states it against DEL-02-01's recorded results; every support state and every value still bound after any prior individual release named with its case and requirement remain held. This piece releases none. Verified by VER-019 and VER-021.
- **AC-019** — Every carried and new reference package and benchmark model in the set fixed at the base commit meets its independent expected values after passing through the same path, held to PRD/CON-02's rule through DEL-02-01's comparison, with what that rule keeps held to its reference's own criterion: a value met at the base commit and missed after fails, and so does a miss that is larger after; a miss present and no larger at both is reported by name with both values, stays unmet for the product, and fails unless it is on the list of misses the owner has let stand (CLM-008), where a listed miss that grows fails; one that solved at base and does not after fails. Verified by VER-020.
- **AC-020** — The pull request's diff performs no act CLM-004 gives to another piece of work. Verified by VER-022.
- **AC-021** — An invented model lacking, among its items, a value for each field the coverage list says the file must hold is exported: the file holds no value the model does not hold, and each lacking value is named to the person by item and field. Verified by VER-023.
- **AC-022** — Each invented model holding values the file's text cannot hold exactly, in fields for which CAEPIPE 15.10's documentation states decimal places (fields for which the documentation gives no places are explicitly carved out), is exported and its file read back, with expected `(item, field, unit)` keys enumerated from the source model first so no optional non-exact source field can be dropped: (1) each written raw MBF text field equals the independently rounded value (from the source model value, or subtracted relative offset for offset fields, converted to the field's unit and rounded to the documented places, accepting either rounding neighbour when `|pre_rounded - half| <= 64 * 2^-52 * scale`, all in the field's unit and computed independently from the source model: `scale = max(|x1|, |x2|)` in the field's unit for subtracted relative-offset fields and `|v|` in the field's unit for non-offset fields); and (2) each re-imported model's stored `binary64` value equals the independently decoded sequence of those encoded MBF fields (summing encoded relative offsets as the format defines, then converting to the model's stored unit), compared directly without rounding back to display places — exact where no unit conversion or multi-offset summation applies, and absolute error at most `64 * 2^-52 * scale` where unit conversion or offset summation applies, with every `encoded_offset` converted to the model's stored unit before taking absolute values and summing (`scale = max(|v_decoded|, sum(|encoded_offsets_in_stored_unit|))` for summed coordinates, `|v_decoded|` otherwise) (REQ-011). Verified by VER-024.
- **AC-023** — Each vector file under `fixtures/caepipe_mbf/invented/parity/` is the same Git object as at `a47e75ffc9`. Every frozen export call runs. Each unchanged output matches exactly. Each difference is accounted for by call, governing requirement and passing round-trip test of the changed behaviour. Verified by VER-025.

## Production and Verification Method — Praxeology

Choices that define the product:

- The carried engine is moved first, with its history, and broadened where it
  lands; the earlier version's code is not edited where it stands
  (PRD/CON-07; section 11).
- The coverage list is written from the format documentation and from the
  model's records' definition, so that what the export writes, what it lists
  and what it must not list are each examined against sources that the export
  does not produce.
- The application passes the mapping to MOD-14 for IF-15 persistence.
  MOD-14 has no dependency on MOD-15.
- This piece bears on persistence (the export record in MOD-14) and on a
  destructive operation (writing over a file) (`AGENTS.md`, Verification). The
  author adds VER-010 and VER-013 as targeted regression checks. The reviewer
  runs VER-010, VER-011, VER-013, VER-015, VER-019, VER-020, VER-024 and
  VER-025 at the reviewed head. The round trip is cheap and runs on every change that bears
  on it; the owner's opening is not cheap (section 16).
- Where a round trip reads back a record kind before DEL-09-02 broadens the
  reader, the reading may be MOD-15's reader or a reading in the test of the
  record syntax the format documentation states; either passes VER-015, and
  VER-001 compares the file's content with the documentation independently of
  both.

- **VER-001** — Comparison with a named reference (the CAEPIPE 15.10 format documentation, NI-04, through records written by hand from it for each invented model and each choice of every option the coverage list names as governing how other records are written or read, independently of the writer and before its output is seen): the models hold values in SI and in US customary units, every value-bearing field of a record a value different from its other fields; each exported file's records and fields compared with the hand-written records, record by record, the values chosen so that the file's text holds them exactly and compared exactly.
- **VER-002** — Executable check (observes the coverage list against the model's records' definition, read from the definition itself): fails for any record kind or field of the definition with no entry, so a field added to the records later fails until it has one.
- **VER-003** — Judgment by the independent reviewer (reads the CAEPIPE 15.10 format documentation directly, not the coverage list's account of it, and compares its record kinds and fields with the list's format side; each "cannot be carried" entry; each "written" entry's meaning, unit, sign and axis; which fields the file must hold; the option choices given for each factor field; and the options named as governing how other records are written or read).
- **VER-004** — Executable check (observes the exported file's records and the not-carried list for invented models that together hold every record kind and field of the model's records, read from the definition): each item is looked for in the file at its place and in the list by name; the check fails for an item in neither, for an item the coverage list marks as written that is missing from the file or present in the list, and for a field the coverage list marks as not carried, holding a value on a written item, that the list does not name.
- **VER-005** — Executable check (observes the written file and the not-carried list, and compares the file's records with a control export of the same model with the two not-carried items removed): the file must be written, both items named by the model's names for them, and the two files' records identical.
- **VER-006** — Executable check (observes the not-carried list for a model with at least two load cases whose loads the file carries): the list must state that the choice of which load cases to analyse is made in CAEPIPE and hold an entry for each of those load cases, each compared with the model's name for that load case or with the name the format documentation gives the case CAEPIPE offers for it; a list that names one, or none, or holds an entry that names neither, fails.
- **VER-007** — Executable check (observes the export's shown options and the written file): for each option the coverage list's format side names, every value the documentation lists for it, or two values where it lists none, is chosen and the option record in each written file is compared with the value the documentation gives for that choice; then the model is exported with every option left as the dialog offers it, and an option the file carries or leaves out other than as the dialog showed it, or shown neither as the person's choice nor as a default, fails.
- **VER-008** — Judgment by the independent reviewer (reads the CAEPIPE 15.10 format documentation directly and the options the export shows): every option the documentation says the file carries is shown, each statement of an effect on the mechanics or on the cases CAEPIPE offers agrees with the documentation it cites, and what to confirm in CAEPIPE is named.
- **VER-009** — Executable check (observes the written file and the not-carried list for an invented model with entered factors on every kind of item whose records hold them, each factor of a record different from the record's others, under each option choice the coverage list names for a factor field, and the same model with every factor removed): each entered factor is found in the file at its item with its value or in the list by name as the coverage list says; a factor listed where the list says it can be held fails; any factor in the file of the model with none entered fails.
- **VER-010** — Executable check (observes the export records in the project store against the models the files were written from, before a save and after save and reopen): two exports from two states, the second after an unsaved change and followed by a further change before the save, each record's state compared with the model its file was written from; a record naming the last saved state, the state saved afterwards, or the state at reopening, fails. Repeat from one state with different options and check distinct records against the actual exported files, named losses and independently expected mappings after moving the project. Use repeated labels, unequal ends, asymmetric vectors, SI and customary units and each signed up axis. Check the direction and inverse of each transformation and a missing required direction. With a saved model and a new export, verify the close warning and kill after acknowledgement. Recover the exact record, mapping and state, without re-exporting. Include both load pairs of AC-013 when checking the mapping and recorded losses.
- **VER-011** — Executable check (observes the capability list's declarations and the calls of DEL-01-04's scripted client, pointed at the real tool endpoint by DEL-11-01, through the tool path): the export is read from the list itself and must be declared once, for the person only; the scripted client's call to export, as the assistant, must be refused with no file in the folder and no export record, and its call for what the file would hold must return the records and the list the person's export of that model writes. Check the preparation declaration and the diff for changes to existing IF-29 provider files, including imports and registries.
- **VER-012** — Executable check (observes, in the product's window, driven by DEL-01-04's runner through the hook DEL-10-01 carries, with this piece's step file in `product/checks/real-window/steps/DEL-09-01/`, which must name PRD/REQ-060, PRD/REQ-064 and PRD/REQ-076, each option shown with its label and stated effect and each entry of the not-carried list against the expected entries for the invented model, and the written file; and a diff of the shell's files before and after the addition, which must be empty). Read the export identity and state and the scripted refusal. Name the demonstrated IN items and falsify each observed outcome in turn, including a wrong state. Require the corresponding step to fail.
- **VER-013** — Executable check. Choose existing files of known outside bytes. Verify refusal, cancellation and a successful Save As under fresh names. Read back every file against the intended output. Verify the export folder holds no extra files. Fail each staged write part way, including the last, vary each read-back in turn and fail each placement. Let another writer claim each new name in turn immediately before placement, including one after a preceding file was placed. Repeat with clean and changed work. Show every injected failure was reached. Compare source, open model and pack, history, unsaved changes and clean or changed status, original destinations and claimant bytes independently through cleanup. Check all staged files were verified before the first placement, no partial file was placed and the report identifies exactly the files already placed and any uncertain durability. Check no failure records success. On any future replacement compare each original with its backup in SWBPIPE's own folder before replacement and again after export. Block each backup in turn and repeat all failure and preservation checks.
- **VER-014** — Judgment by the independent reviewer (reads every text the export can show about CAEPIPE, taken from the code's own strings, and the format documentation): each is a file-format fact cited to the documentation or stated as observed format behaviour, and none says how CAEPIPE performs or how closely the two programs agree; and Executable check (observes DEL-01-05's scans run on the change): they refuse nothing.
- **VER-015** — Executable check (observes each item and value read back from each exported invented model, whose identities are not those a fresh numbering would give and whose value-bearing fields of a record each hold a different value, against the model it was written from, item by item by identity, with unit; each P-44 invented MBF file, and each new invented MBF file this piece writes, read and exported again, against its own records; and the paths the round-trip tests read): with values the file's text holds exactly, an item with another identity, or a value missing, on another item, in another unit or unequal, fails; a new MBF file that does not say it is invented fails; a round-trip test that reads a path under `validation/caepipe_*` fails. For both load pairs check the written representation against the format, totals against the entered loads, each identity and contribution in the export mapping and the round trip, and any loss against the list. A zero total must not erase either association.
- **VER-016** — Executable check (traces the history across all merge parents from the files in `product/crates/caepipe-exchange/`, `product/app/` and `product/window/shell/`, and wherever the moved schema and fixtures land, a search of the new structure for either generator script, and a search of MOD-15 for any path, import or call of `core/handoff/caepipe_mbf/` or of either script): for each file at P-41a's location at `a47e75ffc9` but `Cargo.lock`, read from `git ls-tree` under the location `EarlierVersionAccount.csv` gives, for `schemas/caepipe_mbf_export.schema.json`, each file of `fixtures/caepipe_mbf/` and each file of `fixtures/caepipe_external/` but `invented/print_to_file_results.csv` and `invented/print_to_file_results.provenance.json`, and for each location of P-42 this piece moves, the check fails, naming it, if no file's history reaches it, except a file of P-41a's `src/` or `tests/` outside the writer's five and the three parity test files that the pull request names as part of the Python-parity layer or as serving only the pressure-free route; a generator script in the new structure, or any reach into the Python twin or a script, fails; and Judgment by the independent reviewer (reads each file so named and judges whether it serves only byte parity with the Python twin or only the pressure-free route).
- **VER-019** — Comparison with a named reference (DEL-02-01's recorded results of the earlier version at `a47e75ffc9`, for the bound set G1 to G3): every recorded case solved in the product, recorded in a project holding export records made from the states solved, saved, and read from the reopened file, held to PRD/CON-01's four clauses as `docs/PRD.md` states them; run by the author and again by the reviewer at the reviewed head.
- **VER-020** — Comparison with a named reference (the independent expected values of the carried and new reference packages and benchmark models, DEL-02-02 to DEL-02-04, through DEL-02-01's one comparison under PRD/CON-02's rule, with what that rule keeps held to its reference's own criterion): each model of the set fixed at the base commit is solved by its own accepted entry point (through DEL-03-01's moved command-line runner for runner-driven suites and each package's own direct entry point where the runner does not drive it), recorded in a project holding export records, saved, read from the reopened file and compared at base and head under CLM-008's rule (a value met at base and missed after, a miss larger after, a model that no longer solves, or any inherited miss not on the owner's list in CLM-008 fails; a miss present and no larger at both is reported by name with both values).
- **VER-021** — Executable check, run by the independent reviewer at the reviewed head (observes VER-010's persistence checks, VER-013's byte comparisons and VER-019's and VER-020's numerical comparisons, rerun by the reviewer): the reviewer runs the decisive comparisons and reports any difference.
- **VER-022** — Judgment by the independent reviewer (reads the pull request's diff against CLM-004 and names any act that belongs to another piece of work).
- **VER-023** — Executable check (observes the written file, if any, and what the export names to the person, for an invented model lacking, among its items, a value for each field the coverage list says the file must hold, and a control of the same model with those values entered): each lacking value must be named by item and field, and a value in the file at a lacking place fails; the control must write each value at its place.
- **VER-024** — Comparison with a named reference (the CAEPIPE 15.10 format documentation, NI-04, covering fields for which the documentation states decimal places and explicitly carving out fields for which it states none): first enumerate every expected `(item, field, unit)` key from the source model (failing if any source non-exact field is omitted from either the written MBF output or the re-imported model); (1) independently of the writer, compute the expected rounded text value of each expected raw MBF field from the source model value (or subtracted relative offset for offset fields) converted to the field's unit and rounded to the documented places, accepting either rounding neighbour when `|pre_rounded - half| <= 64 * 2^-52 * scale` with pre-rounded value, exact half and `scale` all in the field's unit (`scale = max(|x1|, |x2|)` in the field's unit for subtracted relative-offset fields, `scale = |v|` in the field's unit for non-offset fields), and compare each written raw MBF text field against it; (2) independently decode the sequence of those encoded MBF fields (summing encoded relative offsets as the format defines, then converting to the model's stored unit) and compare each expected re-imported model's stored `binary64` value directly against that independently decoded value without rounding back to display places — exact equality where no unit conversion or multi-offset summation applies, and absolute error at most `64 * 2^-52 * scale` where unit conversion or offset summation applies, converting every `encoded_offset` to the model's stored unit before taking absolute values and summing (`scale = max(|v_decoded|, sum(|encoded_offsets_in_stored_unit|))` for summed coordinates, `|v_decoded|` otherwise); any missing source key, raw field or re-imported stored value outside these rules fails.
- **VER-025** — Comparison with a named reference (P-44 frozen vectors at `a47e75ffc9`): check every vector's Git object, enumerate the calls from `writer_vectors.json` and replay before and after adaptation. Check every recorded output including MBF text, status, associated mapping, digests and errors as applicable. Fail a skipped call or unexplained difference. Judgment by the independent reviewer at the reviewed head: rerun the replay and verify each changed call against its named requirement and round-trip test, checking both what is carried and what is listed. Reject a test that does not demonstrate the change.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is less code: the carried engine broadened where it
  stands in MOD-15, one writer, with the Python-parity layer gone, rather than
  a second writer beside it. That may never be gained by leaving out of the
  file anything the format can hold, or by writing a value the person did not
  enter.
- **AX-002** — Better is nothing hidden from the person: every item not
  carried named in the list, every option's documented effect shown with its
  citation, and the export tied to the state it came from. That may never be
  gained by stating anything about how CAEPIPE performs or how closely the two
  programs agree.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-003, OBJ-004 | REQ-001, REQ-002, CLM-001 | AC-001 | VER-001 | The expected records are written by hand from the documentation before the writer's output is seen, so a writer and a reader that share a mistake both pass a round trip and still fail here. Values in both unit systems, exported under each choice of the options that govern the other records, fail a writer that writes the option chosen but leaves the numbers in the model's unit or its axes untransformed; distinct values in each record fail a writer that exchanges two fields. A meaning, sign or axis read wrongly by the author in both the writer and the hand-written records is caught by VER-003's reading of each written entry. Values the file's text holds exactly make the comparison exact; the other values are AC-022's. |
| OUT-001 | OBJ-003, OBJ-004 | REQ-002, CLM-003 | AC-002 | VER-002, VER-003 | The population comes from two sources the export does not produce: the documentation, read by the reviewer directly, and the records' definition, iterated by the check. A list that omits a record kind, calls one "not carried" that the documentation gives a place for, gives a written field the wrong meaning, unit, sign or axis, or misstates which option choices hold a factor or which fields the file must hold, fails. |
| OUT-001 | OBJ-003 | REQ-002, REQ-003 | AC-003 | VER-004 | The model holds every record kind and field, so an item silently dropped fails, an item the list marks as written but which is only listed fails, and a field with no place in the format, dropped from an item that is written without being named, fails; listing everything does not pass. |
| OUT-001 | OBJ-003 | REQ-003, CLM-003 | AC-004 | VER-005 | Two not-carried items of different kinds fail an export that refuses the whole file, and one that lists only one kind. The control export shows that the listing changed nothing else in the file. |
| OUT-002 | OBJ-003 | REQ-004 | AC-005 | VER-006 | Two load cases tell a generic sentence from one that names the cases, and each entry is compared by name, so entries that number the cases without naming them fail. Whether the entry names the model's own case or the case CAEPIPE offers for it is not settled; either passes. |
| OUT-002 | OBJ-003, OBJ-011 | REQ-005, CLM-003 | AC-006 | VER-007, VER-008 | Every listed value of each option fails a mapping wrong for a value a two-choice test would not choose; the export with options left as offered fails a dialog that shows nothing for an option and writes or omits it unseen. The reviewer reads the documentation itself, so an option missing from the export, or an effect stated that the documentation does not give, fails. |
| OUT-001 | OBJ-003, OBJ-011 | REQ-006 | AC-007 | VER-009 | Factors on every kind of item and each option choice the coverage list names fail a writer that holds only some; distinct factors in a record fail one that writes in-plane for out-of-plane; the model with no factors fails a writer that supplies one. Which choices change holding is the coverage list's, read against the documentation by VER-003, so a writer that lists factors the format could hold, with a list that says no option matters, fails there. |
| OUT-003 | OBJ-003 | REQ-007, REQ-009 | AC-008 | VER-010 | Three exports expose confusion between the last saved, exported and current states and collisions between exports of one state. Independent file mappings expose swapped ends, signs, units or a double rotation. Reopening and crash recovery must retain the same associations. |
| OUT-002 | OBJ-003 | REQ-008 | AC-009 | VER-011 | The capability is read from the list, not from the check's own list; the refusal is shown by the absence of a file and of a record, and the preparation by the content returned against the person's export. |
| OUT-002 | OBJ-003, OBJ-011 | REQ-005, REQ-007, REQ-008 | AC-010 | VER-012 | What is shown, with its label, is compared with the expected entries; that a dialog appears is not enough. The empty diff of the shell shows the panel was added through IF-28. Falsifying each observed outcome tests the step itself. |
| OUT-002 | OBJ-003 | REQ-009 | AC-011 | VER-013 | Challenge every file, including the last, before and during placement and on read-back. All originals, late claimants and work snapshots must survive. Require refusal, accurate partial-set reporting, no false record and full Save As retry. Verify location, exact prior bytes, blocked copies and retention for any future replacement, including files from another program. |
| OUT-002 | OBJ-003, OBJ-011 | REQ-010, CLM-007 | AC-012 | VER-014 | The texts are taken from the code's strings, so text the window does not happen to show is read too. No test can tell a file-format fact from a statement about CAEPIPE's performance; the reviewer's reading establishes it, and DEL-01-05's scans catch what they hold. |
| OUT-004 | OBJ-003, OBJ-004 | REQ-007, REQ-011 | AC-013 | VER-015 | Identities unlike a fresh numbering's fail an export that loses them and a reading that renumbers; items are matched by identity, so a value on the wrong item fails; the P-44 files, and any new invented files, run the trip from the file's side, and a round trip that reads the files left under `validation/caepipe_*`, or a new file that does not say it is invented, fails. DEL-09-02's import relies on what this export carries (DEL-09-02/AC-005). The sum and cancellation cases expose lost load identities or double counting. AC-001 independently checks the writer. |
| OUT-004 | OBJ-003 | REQ-012, CLM-006, CLM-007 | AC-014 | HUMAN_REVIEW: Judgment by the owner, who opens the exported file of the committed invented model in CAEPIPE 15.10 and runs the cases the export listed, privately | Only the owner can run CAEPIPE here. The observation stays out of Git and pull requests; whether, and in what words, the owner's word is recorded is the owner's, not a check's. |
| OUT-001 | OBJ-003 | REQ-013, CLM-003 | AC-015 | VER-016 | Each file of `src/` and `tests/` is checked, so moving `Cargo.toml` and `lib.rs` while writing the writer afresh fails, naming each writer file, and so does dropping the crate's tests unnamed; the parity tests cannot be named as the layer that goes, since the account carries them with the vectors; a file dropped as the Python-parity layer or the pressure-free route must be named and is read by the reviewer. All three carried locations of P-44 are checked, the vectors among them, so carrying `fixtures/caepipe_mbf/` alone, or without its vectors, fails; carrying a generator script, or calling one, fails. The locations come from the account and `git ls-tree`, not from what was moved. P-42 as a whole is checked once DEL-09-02 has also landed, by DEL-01-06's check. |
| OUT-003 | OBJ-003 | REQ-015, CLM-005, CLM-006 | AC-018 | VER-019, VER-021 | A recorded case that no longer solves, loses a value, ends in another support state, or differs beyond PRD/CON-01's test after a save with export records fails. Requests outside the bound set are held to their expected values by AC-019. |
| OUT-003 | OBJ-003 | REQ-016, CLM-005, CLM-008 | AC-019 | VER-020 | The set is fixed at the base commit, so a model the change breaks is a failure, not "not yet solvable". A solved result is held to PRD/CON-02's rule through DEL-02-01's one comparison, so a check that holds it to a tolerance its reference states instead fails; what the rule keeps keeps its reference's own criterion. An inherited miss present and no larger at base and head is reported by name with both values and fails unless on the owner's list (CLM-008). No number is set here. |
| OUT-002 | OBJ-003 | REQ-017, CLM-004 | AC-020 | VER-022 | The owners come from section 15, `Deliverables.csv` and the account. The reviewer's reading establishes the boundary; no test does. |
| OUT-001 | OBJ-003, OBJ-011 | REQ-018 | AC-021 | VER-023 | A model lacking each value the file must hold fails a writer that fills one with a typical value or zero and lists nothing; the control shows the values are written when entered. Which fields the file must hold is the coverage list's, read against the documentation by VER-003. Whether the rest is written or the file is not is not settled; either passes. |
| OUT-004 | OBJ-003, OBJ-004 | REQ-011 | AC-022 | VER-024 | The values are those AC-013 and AC-001 leave out, in fields for which the documentation gives places (fields with no documented places are carved out). Enumerating expected `(item, field, unit)` keys from the source model first catches a writer or reader that silently drops an optional non-exact field. Checking raw written MBF fields against independently rounded values with a field-unit `scale` (`max(abs(x1), abs(x2))` for subtracted relative-offset fields, `abs(v)` for non-offset fields) catches truncation, dropped places and wrong units without failing a correct writer whose consecutive rounded relative offsets sum differently from a single rounded endpoint or whose offset subtraction order differs near an exact half; accepting either neighbour within `64 * 2^-52 * scale` of an exact half lets both half-up and half-to-even pass. Checking re-imported stored `binary64` values directly against the independently decoded sequence with every `encoded_offset` converted to the model's stored unit before summing (`exact` without conversion/summation; within `64 * 2^-52 * scale` with unit conversion or offset summation, never rounded back to display places) passes valid IEEE 754 conversions (such as inches to metres) and multi-segment offset sums while failing corruption beyond the admitted `binary64` band (`64 * 2^-52 * scale`), dropped offsets or wrong conversion factors (REQ-011). |
| OUT-001 | OBJ-003 | REQ-013 | AC-023 | VER-025 | Enumerate each writer call from the unchanged vector files. Exact replay detects drift. A changed call needs its own requirement and round-trip witness. Import replay belongs to DEL-09-02. |
