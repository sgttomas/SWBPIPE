---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-09-02
package_id: PKG-09
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-130, SOW-131, SOW-135, SOW-216]
package_objective_refs: [OBJ-003, OBJ-004, OBJ-011]
---

# Import of a CAEPIPE model

## Purpose and Objective Traceability

The person brings an existing CAEPIPE model into SWBPIPE and goes on working
on it. They choose a CAEPIPE model batch file (MBF); SWBPIPE brings in
everything in it that a SWBPIPE model can express, lists by name what it
cannot, and supplies no value the file does not hold, so that the setup step
lists each such value as missing (`Deliverables.csv`, DEL-09-02: "The person
imports an MBF: what cannot be brought in is listed by name, the rest comes
in, and values the file does not hold are listed as missing by the setup
step.").

The piece of work is DEL-09-02 in PKG-09, "Exchange with CAEPIPE, and PCF
import", of the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md).
It is in phase 4, capability, and of size M (section 10).

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-130 | "The person can import a CAEPIPE model batch file. What cannot be brought in is listed at import, by name, and the rest is imported." The whole of it. | OBJ-004 | PRD/REQ-061 |
| SOW-131 | "A value an imported MBF does not hold, such as a flexibility or stress intensification factor that CAEPIPE would take from a code, is not supplied: the setup step lists it as missing." This piece supplies no such value; the setup step that lists it is DEL-05-05's. | OBJ-004, OBJ-011 | PRD/REQ-061, PRD/REQ-004 |
| SOW-135 | "Exchange follows the file formats of CAEPIPE 15.10, and covers everything a SWBPIPE model can express that those formats can hold." The reading half; the writing half is DEL-09-01's. | OBJ-003, OBJ-004 | PRD/REQ-064 |
| SOW-216 | "Exchange is shown by round trip through CAEPIPE's file format." The import half: identity kept through the round trip (section 16). DEL-09-01 shares the item. | OBJ-003, OBJ-004 | `docs/PRD.md` §7 |

OBJ-004 is activity D, "import a CAEPIPE model, or the layout of a line from a
PCF file, and keep working on it"; its check, "Import of invented MBF and PCF
files, then continued work", is carried by this piece and DEL-09-04 (section
16). OBJ-003 is activity C, whose round trip this piece's import closes.
OBJ-011: "No value, case, factor or support behaviour is supplied silently."
Importing is an act on a file, which stays with the person: the assistant
prepares what a file will hold and is refused the act itself (section 4,
preamble; PRD/REQ-076).

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with these of this piece's
own:

- The **MBF** is CAEPIPE's model batch file, as of CAEPIPE 15.10 (section 3;
  PRD/REQ-064). Its format belongs to CAEPIPE's vendor; its public
  documentation is NI-04 (section 7).
- **Brought in** means entered into the imported model. The **import list**
  is what the import shows the person of what it could not bring in, each
  thing by name (PRD/REQ-061).
- A value **the file holds** is one the file states, read as the format's
  documentation says it is written, and kept in whatever form the model
  holds it: a node's position given by adding the offsets the file states,
  a length the file writes in feet and inches, a direction or angle in the
  file's own axes and angle unit, each in any unit (IF-01), axes or
  representation the model keeps it in. Reading what the file states is not
  supplying a value. Engineering data the file does not state is not held,
  even where it could be worked out from values the file does state (a shear
  modulus where the file states the elastic modulus and Poisson's ratio and no
  shear modulus) or taken from anything else (a table, a material's name, a
  code, a typical value): it is not supplied, and the setup step lists it as
  missing where the model needs it (PRD/REQ-061: "A value the file does not
  hold, such as a flexibility or stress intensification factor that CAEPIPE
  would take from a code, is not supplied: the setup step lists it as
  missing"; PRD/REQ-002; PRD/REQ-004).
- A **blank field** is read as Agent 0 (HELP_HUMAN) settled it, as a matter
  of precision (`AGENTS.md`, "The owner's": HELP_HUMAN "may settle a matter
  of precision or detail … recording the resolution and its reason in the
  governing scope"): "Where the format's documentation says a blank means the
  thing is absent or zero (no insulation, no offset, no gap), the file states
  that, and the import reads it so. Where the documentation says a blank takes
  a value from anywhere else (a code, a library, a material, a calculation
  from other fields, or any non-zero default), the value is not held by the
  file: it is not supplied and the setup step lists it as missing. A shear
  modulus that could be worked out stays not supplied." The reason, in Agent
  0's words: "PRD/REQ-061's own example is a value taken from elsewhere, and
  nothing of that kind ships with the app; a documented blank-means-none is
  the file's own statement, and listing each as missing would make every
  import ask the person for things the file already says."
- A **missing value** is a value the model still needs before it can be
  solved; the setup step lists it (PRD/REQ-004; DEL-05-05).
- An **invented MBF file** is one written for the purpose, holding invented
  values and saying so (PRD/REQ-002: "Example models use invented values and
  say so"; section 16: "invented MBF files").
- An **expected model** is the model an invented MBF file should import to,
  with its import list and its missing values, written from the file and from
  CAEPIPE 15.10's public format documentation without product code. Product
  code is the rebuilt product's code and the earlier version's code at
  `a47e75ffc9`, as DEL-02-03's scope defines it; so the earlier version's
  importer cannot write an expected model.

Outputs:

- **OUT-001** — The MBF reader's import, in MOD-15, CAEPIPE exchange (planned location `product/crates/caepipe-exchange/`), adapted from the import half of P-41a: it brings in everything in the file a SWBPIPE model can express, lists by name what it cannot, and supplies no value the file does not hold; with its tests and their invented MBF files and expected models, which are this piece's targeted regression check (`AGENTS.md`, Verification). Serves SOW-130, SOW-131, SOW-135, SOW-216.
- **OUT-002** — Importing an MBF as a capability on the one capability list (IF-29), declared for the person only, in MOD-19, the application core (planned location `product/app/`), adapted from the native import of P-42. Serves SOW-130.
- **OUT-003** — The import dialog, a panel added through IF-28 to MOD-25, the window shell (planned location `product/window/shell/`), adapted from the window import of P-42, which shows the import list by name; with the import's real-window step file in this piece's own folder, `product/checks/real-window/steps/DEL-09-02/` (`execution/PRODUCT_STRUCTURE.md` §13, Locations), which names the PRD requirements it shows. Serves SOW-130, SOW-131.

Claims:

- **CLM-001** — Where the work lands (section 15, kept current in `execution/PRODUCT_STRUCTURE.md` §15): "MOD-15 changes; MOD-19 adds (through IF-29); MOD-25 adds (through IF-28)". MOD-15, CAEPIPE exchange, "Writes and reads CAEPIPE 15.10 model files, and reads CAEPIPE's printed results for the side-by-side"; it hides "CAEPIPE's formats", depends on MOD-01, MOD-02, MOD-04 and MOD-09, and is high consequence (section 13). The entry it reads through is IF-16: kind, stored format; "CAEPIPE 15.10 model batch file, written and read"; what must hold, "Follows CAEPIPE 15.10; what cannot be carried is listed by name"; defined by "CAEPIPE 15.10 format documentation (NI-04)"; how it may change, "in step" (section 14). This piece makes IF-16's rule true of reading. MOD-19, the application core, "makes every file act the person asks for"; IF-29, defined by DEL-10-01, is the one capability list, "file acts declared for the person only". IF-28, defined by DEL-10-06, adds a panel to the window: "A new panel needs no change to the shell". Additions through an extension point are not contention (section 15). This piece defines no entry and removes no departure from the order (D-1 to D-9, section 13).
- **CLM-002** — When the work may start, and in what order. It is in phase 4 (section 10); the build starts on the owner's word (section 1). MOD-15 order: DEL-09-01 > DEL-09-02 > DEL-09-03 (section 15): DEL-09-01, which adds MOD-15, lands before this piece, and DEL-09-03 changes MOD-15 after it. That order is of changes to MOD-15. This piece also uses what earlier pieces define: the model's records, IF-02 (DEL-05-01, phase 2); the operations and undo through which the imported model is changed (DEL-05-02, DEL-05-03, phase 2); IF-29 (DEL-10-01, phase 2); IF-28 (DEL-10-06, phase 2); the real-window runner and its scripted client (DEL-01-04, phase 2), driving the product's window through the hook the native side carries (DEL-10-01), DEL-10-06's check being the first step on it; the assistant's tools, with the scripted client pointed at the real tool endpoint (DEL-11-01, phase 2); and the setup step (DEL-05-05, phase 4). The sources give no order between this piece and DEL-05-05, though AC-003 reads the setup step; AC-003 cannot be examined before DEL-05-05's setup step exists. The sources say no more of when the work may start.
- **CLM-003** — What relies on this piece. DEL-09-03 follows it in MOD-15's order. OBJ-004's check is carried by this piece with DEL-09-04 (section 16). DEL-05-05's scope names this piece as relying on its setup step to list an imported model's missing values. DEL-05-01's scope says identity through exchange with CAEPIPE is shown by DEL-09-01 and this piece. DEL-01-06 declares a need on this piece: the parts P-41a and P-42 in the new structure, with the history of their files reaching their locations at `a47e75ffc9`.
- **CLM-004** — What neighbouring pieces own, which a builder might take for this piece's. Making MOD-15's empty build unit at its location belongs to `DEL-01-01` (DL-50); first landing code in MOD-15's build unit and marking it built, writing the MBF, the options and factors at export and the list of what cannot be carried at export, recording each export against the model state in the project store, the round trip of invented models with their values, carrying the invented MBF fixtures and the frozen parity vectors (P-44), and writing new invented MBF files where those do not cover its round trip (P-41a), are `DEL-09-01`'s (section 15; section 16; `EarlierVersionAccount.csv`, P-41a, P-44). The files under `validation/caepipe_correlation/authored/` and `cases/` are carried by no piece: they stay with the comparison harness (P-43c; DL-50). Reading CAEPIPE's printed results and showing them side by side is `DEL-09-03`'s; importing a layout from a PCF file is `DEL-09-04`'s. The model's records, their fields and identities, and a default held as a default are `DEL-05-01`'s; the one list of operations, through which every change to the imported model passes, is `DEL-05-02`'s; undo and redo are `DEL-05-03`'s; the setup step, which lists every missing value by name, grades it and takes the person to it, is `DEL-05-05`'s. The capability list IF-29, with file acts declared for the person only, is `DEL-10-01`'s; the window shell's extension point IF-28 is `DEL-10-06`'s. Serving the assistant's tools from the list, and showing that each file act called through the tool path is refused with its content prepared instead, are `DEL-11-01`'s (section 16). The real-window runner and its scripted client are `DEL-01-04`'s; pointing the client at the real tool endpoint is `DEL-11-01`'s, and carrying the runner's hook into the product is `DEL-10-01`'s (`Deliverables.csv`, DEL-01-04 and DEL-10-01; DL-50). The scans that keep anything that evaluates CAEPIPE, and public text on how CAEPIPE performs, out of the repository are `DEL-01-05`'s. Removing the Python twin of the MBF engine (P-41b) and the comparison material (P-43c), and the history check over every carried part, are `DEL-01-06`'s; the MBF engine's browser build (P-41c) goes with `DEL-10-09` (`EarlierVersionAccount.csv`). Recording the earlier version's results is `DEL-02-01`'s.
- **CLM-005** — PRD/CON-01's comparison does not travel with this piece. Section 15 ("CON-01 travels with consequence") names the parts and paths that carry it, and neither MOD-15 nor the import is among them; a recorded result reaches no solve through the import, because each recorded request's model is generated by DEL-02-01's translator (section 15, "Shared things outside the product"). Section 16's row for this piece names no comparison and no reference package. This piece compares no solved result with an expected value, and sets no tolerance or threshold. The owner decided agreement with expected values in pull request 740 (PRD/CON-02's rule) and kept PRD/CON-01's test unchanged (section 19, "Tolerances"; DL-50). Reserved to the owner: changes to `docs/PRD.md` and to the decomposition, and accepting a risk (`AGENTS.md`, "The owner's").
- **CLM-006** — The earlier version's parts, and what is to change in them (`EarlierVersionAccount.csv`). P-41a, "MBF reader and writer (Rust)", at `core/handoff/caepipe_mbf_engine/`, adapted, done by DEL-09-01 and DEL-09-02: "Coverage broadened to everything CAEPIPE 15.10's format can hold; import and export carry the rest and list what is lost, instead of refusing the whole file; the Python-parity layer goes. Its tests replay parity vectors carried as frozen data (P-44); the files they were generated from, under validation/caepipe_correlation/authored/ and cases/, stay with the comparison harness (P-43c). Its round-trip tests take their invented MBF files from P-44's fixtures (fixtures/caepipe_mbf/), and DEL-09-01 writes new invented files where those do not cover what its check needs." P-42, "Desktop MBF export and import", at `apps/desktop/src-tauri/src/mbf_export.rs, mbf_import.rs, mbf_worker.rs; apps/desktop/src/features/caepipe-mbf/`, adapted, done by DEL-09-01 and DEL-09-02. Adapted means moved with its history, then changed as the row says (section 11). The account does not say which of the two pieces moves which file. At `a47e75ffc9`:
  - the import half of P-41a is `src/importer/` (`mod.rs`, `assemble.rs`, `build.rs`, `finish.rs`, `pressure.rs`) and `src/import_review.rs` in that crate;
  - the crate's import parity vectors are `fixtures/caepipe_mbf/invented/parity/import_vectors.json`, which its test `tests/parity.rs` reads (`parity.rs:23`). They carry as frozen data with P-44 (DEL-09-01), "reproducible at a47e75ffc9, where their two generator scripts (tools/fixtures/caepipe_mbf_import_vectors.py, tools/fixtures/caepipe_mbf_writer_vectors.py) stay in Git: the scripts import the Python twin, which is left (P-41b), so they are left with it" (P-44; DL-50, A7). The account does not list which files make up the Python-parity layer;
  - the import half of P-42 is `apps/desktop/src-tauri/src/mbf_import.rs` with its tests `mbf_import_tests.rs`, and in `apps/desktop/src/features/caepipe-mbf/` the files `MbfImportDialog.tsx`, and `mbfImport.ts`, `mbfImportCancel.ts` and `mbfImportSession.ts`, each with its test; `mbf_worker.rs` is the export's (`mbf_worker.rs:1-3`).
- **CLM-007** — The CAEPIPE boundary. Nothing of the private CAEPIPE evaluation enters Git or a pull request, and nothing is published about how CAEPIPE performs or how closely the two programs agree (`AGENTS.md`, Boundaries; PRD/REQ-062; PRD/CON-05). Public text may state the format facts the reader needs, each cited to the vendor's public manual where it covers the fact, or otherwise stated plainly as observed format behaviour (`docs/IP_AND_DATA_BOUNDARY.md` §6.2). This piece's checks use invented MBF files committed for the purpose and need nothing under `validation/caepipe_*`. The files under `validation/caepipe_correlation/authored/` and `cases/`, from which the parity vectors were generated, are read by nothing carried; they stay with the comparison harness and in Git at `a47e75ffc9` (P-41a, P-43c, P-44; DL-50). The account places the removal of that material in phase 5, by DEL-01-06 (P-43c).

Not settled by the sources, and stated here as such:

- Whether the imported model is opened as a model of its own or brought into
  the model already open. The sources say only that the person imports the
  model and goes on working on it (`docs/PRD.md` §3 D). Nor do they say,
  for an import brought into the open model, what becomes of a record already
  there that the file also holds. Every check here is made on the model that
  holds the import, whichever it is, and in it every identity is unique
  (PRD/REQ-008; DEL-05-01/AC-004).
- For which files identity is kept. PRD/REQ-008 keeps identity "through
  edits, saving and exchange", and section 16 asks for "identity kept through
  the round trip". This scope requires it for a file SWBPIPE exported and that
  is imported unchanged; whether identity must also be kept for a file CAEPIPE
  has written again, or one imported where its export is not recorded, is not
  stated. The check of AC-005 passes either reading.
- The criterion of agreement for a value whose conversion from the unit the
  file states, or whose position summed from the file's offsets, cannot be
  held exactly. The sources give none, and this scope sets none. The invented
  files' values are chosen so that each converts, and each position sums,
  exactly (IF-01; AC-001), so that every value is compared with
  its unit, equal as a quantity, with no tolerance (as DEL-09-01's and
  DEL-09-03's scopes compare values after conversion).
- What the import does with a file that declares a version of the format
  other than 15.10. PRD/REQ-064 says exchange follows CAEPIPE 15.10's formats
  and no more.
- Which files make up what the account calls the Python-parity layer
  (CLM-006). DEL-09-01's scope requires of MOD-15 that nothing in it reads or
  runs the Python twin, and this scope requires the same of the import; the
  sources say no more.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The person can import an MBF of CAEPIPE 15.10's format. Everything in the file that a SWBPIPE model can express is brought in. Each thing brought in carries the meaning, unit, sign and axis the format gives it, read under the file's own choices of how its records are read. What cannot be brought in is listed at import, each thing by name, and the rest is imported: a file is not refused whole because something in it cannot be brought in. Source: SOW-130, SOW-135; PRD/REQ-061, PRD/REQ-064; PRD/REQ-005; IF-01 ("Every quantity carries its unit"); IF-16; P-41a ("import and export carry the rest and list what is lost, instead of refusing the whole file"); CLM-006.
- **REQ-002** — The import supplies no value the file does not hold, a flexibility or stress intensification factor that CAEPIPE would take from a code among them: such a value stays missing in the imported model, so that the setup step lists it (DEL-05-05). Source: SOW-131; PRD/REQ-061; PRD/REQ-003 ("Nothing is supplied silently"); PRD/REQ-002; PRD/REQ-004; OBJ-011.
- **REQ-003** — The person, and the assistant, keep working on the imported model: it is changed through the one list of operations and each change can be undone, and once the missing values the setup step lists are entered the model can be solved. Source: `docs/PRD.md` §3 D ("continues working on it in SWBPIPE"); OBJ-004 and its check, "Import of invented MBF and PCF files, then continued work" (section 16); PRD/REQ-070; PRD/REQ-071; PRD/REQ-007; PRD/REQ-004.
- **REQ-004** — Identity is kept through the round trip: a model SWBPIPE exported, imported again from the unchanged file, has every record the export wrote, each with the identity it had in the exported model, on that record. No imported record carries an identity the exported model gave another record, whatever has changed in the file since the export, and every identity is unique in the model that holds the import. Source: SOW-216; section 16, DEL-09-02 ("identity kept through the round trip"); PRD/REQ-008 ("so that a result, a report and a recorded change each say exactly what they refer to"); DEL-05-01/AC-004; IF-02 ("Identities never change through edits, saving and exchange").
- **REQ-005** — Importing an MBF is a capability on the one capability list, declared once and for the person only: the window serves it as a command, the assistant's tools do not offer it, and the assistant's call to import is refused. Source: PRD/REQ-076; section 4, preamble; IF-29 ("file acts declared for the person only"); section 15 ("MOD-19 adds (through IF-29)").
- **REQ-006** — The import is shown in the real application window: the import dialog, added through IF-28, shows the import list by name, and a step file in `product/checks/real-window/steps/DEL-09-02/`, written by this piece, which adds the capability, shows it and names the PRD requirements it shows, PRD/REQ-061 among them. Source: `docs/PRD.md` §7 ("Each requirement is shown by using the product, in the real application window, on a model built for the purpose"); section 15 ("MOD-25 adds (through IF-28)"; "each capability adds its own step file"); `Deliverables.csv`, DEL-01-04 ("Each later capability adds its own step file, which names the requirements it shows"), DEL-09-02 (anticipated artifacts: "MBF reader; import dialog").
- **REQ-007** — The import halves of P-41a and P-42 (CLM-006) are in the new structure with their history, whether DEL-09-01 or this piece moves them, and are changed only there; the earlier version's code is not edited where it stands. Source: P-41a, P-42 (adapted); section 11 (adapted: "moved with its history, then changed as the row says"); PRD/CON-07; PRD/CON-10; the need DEL-01-06 declares on this piece.
- **REQ-008** — What the account calls the Python-parity layer goes from the import: nothing in the import reads or runs the Python twin of the MBF engine, `core/handoff/caepipe_mbf/`, which is left (P-41b), as DEL-09-01's scope requires of MOD-15. The parity vectors carry as frozen data and the tests that replay them carry with the import; their generator is left with the Python twin. Source: P-41a ("the Python-parity layer goes"; "Its tests replay parity vectors carried as frozen data (P-44)"); P-41b (left); P-44; DL-50 (A7); section 13 ("One implementation. The Python twin of the MBF engine, the Python import check and the browser copy of the core are left, so each responsibility has one part").
- **REQ-009** — What this piece commits stays within the CAEPIPE boundary: its MBF files are invented and say so; each format fact its code, tests and text rest on is cited to the vendor's public manual or stated as observed format behaviour; and nothing it commits says how CAEPIPE performs or how closely the two programs agree. Source: section 16, DEL-09-02 ("invented MBF files"); PRD/REQ-002; PRD/REQ-062; PRD/CON-05; `docs/IP_AND_DATA_BOUNDARY.md` §6.2; `AGENTS.md`, Boundaries; CLM-007.
- **REQ-010** — DEL-09-02 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-004 belong to `DEL-01-01`, `DEL-09-01`, `DEL-09-03`, `DEL-09-04`, `DEL-05-01`, `DEL-05-02`, `DEL-05-03`, `DEL-05-05`, `DEL-10-01`, `DEL-10-06`, `DEL-11-01`, `DEL-01-04`, `DEL-01-05`, `DEL-01-06`, `DEL-10-09` and `DEL-02-01`, and the choices in CLM-005 to the owner; each is cited to its owner in CLM-004 and CLM-005. Source: decomposition section 15, Allocation; section 16; `Deliverables.csv`; `EarlierVersionAccount.csv`.

- **AC-001** — The invented MBF files of the import tests cover each choice of every option that CAEPIPE 15.10's format documentation says governs how the file's other records are read (the unit system among them), and their values are chosen so that each value, and each position or direction the file's layout gives, comes out exactly in any unit (IF-01), axes or representation the model may hold it in. Each file holds several things the import cannot bring in, among them a whole section and, where the format has one, a record or a field within a section whose other records come in. Each file imports: the imported model equals its expected model in every record and field, each value with its unit and equal as a quantity, and every value brought in carries the "imported" origin meaning (IF-02; DEL-05-02/REQ-005; without prescribing a particular serialization), and the import list names each thing not brought in once and nothing else. The same file with those things taken out imports to the same model with an empty import list. Verified by VER-001, VER-002 and VER-008.
- **AC-002** — Every section, record kind and field that CAEPIPE 15.10's public format documentation defines is either brought in or listed at import by name, nothing the import lists is something the model's records (IF-02) can express, and each thing brought in lands in the model field of the meaning, unit, sign and axis the documentation gives it. Verified by VER-002.
- **AC-003** — An invented MBF file that does not hold the flexibility and stress intensification factors of its bends and branch connections, or other values a solve needs, among them, where the model's records need one, engineering data the file does not state that could be worked out from values it does state, and, where the format has one, a field left blank that the documentation says means none or zero, imports to a model that holds no value the file does not hold (ontology) and no value its expected model lacks, with every value brought in carrying the "imported" origin meaning (IF-02; DEL-05-02/REQ-005; without prescribing a particular serialization), and the setup step then lists by name exactly the missing values the expected model lists, no more and no fewer. Once exactly those values are entered, the setup step lists no missing value and the model solves. Verified by VER-003 and VER-008.
- **AC-004** — After an import, the person in the real window and the assistant through the scripted client each change the imported model through the one list of operations, the assistant's change is recorded as the assistant's, and each change is undone. Verified by VER-004 and VER-005.
- **AC-005** — An invented model holding records of every kind the export writes, whose identities are not those a fresh numbering would give and whose values the file's text holds exactly, is exported by DEL-09-01's export, then changed, and the file imported unchanged: every record the export wrote is in the imported model with the identity it had in the exported model, carried by the record of the same kind, labels and values as the exported record of that identity; every identity in the model holding the import is unique; and when the exported file has one record taken out and one added, with whatever the export wrote or recorded beside it left as it was, no imported record carries an identity the exported model gave a record of another kind, labels or values, and the added record carries none of the exported model's identities. Verified by VER-006.
- **AC-006** — On the one capability list, importing an MBF is declared once and for the person only: the window's commands include it, the assistant's tools, served from the same list, do not, and the scripted client's call to import through the tool path is refused with the model unchanged. Verified by VER-007.
- **AC-007** — In the real application window, the person imports an invented MBF file chosen in the window; the import dialog shows each thing not brought in by name, against the expected list, and the setup step then shows each missing value by name, against the expected list; the step file that shows this names the PRD requirements it shows, PRD/REQ-061 among them. Verified by VER-005.
- **AC-008** — The code of the import is in files of the new structure whose history (`git log --follow`) reaches, at `a47e75ffc9`, `core/handoff/caepipe_mbf_engine/src/importer/mod.rs`, `apps/desktop/src-tauri/src/mbf_import.rs` and `apps/desktop/src/features/caepipe-mbf/MbfImportDialog.tsx`, and nothing under `core/` or `apps/` is edited where it stands. Verified by VER-009.
- **AC-009** — Nothing in the import's code or tests reads, imports or runs anything under `core/handoff/caepipe_mbf/`. Verified by VER-010.
- **AC-010** — Every MBF file this piece commits is invented and says so, every format fact it rests on is cited to the vendor's public manual or stated as observed format behaviour, and nothing it commits says how CAEPIPE performs or how closely the two programs agree. Verified by VER-011.
- **AC-011** — The work contains none of the acts CLM-004 gives to other pieces of work. Verified by VER-012.

## Production and Verification Method — Praxeology

Choices that define the product:

- The import halves of P-41a and P-42 are moved with their history, or arrive
  with it from DEL-09-01, and are changed there as the account says: the
  import carries the rest and lists what is lost instead of refusing the whole
  file, its coverage is broadened to everything CAEPIPE 15.10's format can
  hold, and the Python-parity layer goes (section 11; P-41a; P-42).
- The reader lives in MOD-15 and reads into the model's records as DEL-05-01
  defines them; the import reaches the person through the one capability list
  in MOD-19 and the import dialog in MOD-25 (section 15; IF-02; IF-29; IF-28).
- The reader's format facts come from CAEPIPE 15.10's public documentation
  (NI-04), or are stated as observed in files (`docs/IP_AND_DATA_BOUNDARY.md`
  §6.2).
- MOD-15 is high consequence, and this piece bears on numerical meaning (the
  values a model takes from a file) and on permissions (importing is the
  person's act alone) (`AGENTS.md`, Verification). The author adds OUT-001's
  tests (VER-001 and VER-003) and VER-007 as the targeted regression check, and
  the reviewer runs VER-008, the decisive comparison, at the reviewed head.

- **VER-001** — Comparison with a named reference (the expected models, each written from its invented MBF file and CAEPIPE 15.10's public format documentation without product code): each file of AC-001, and its control with the things not brought in taken out, is imported, and the imported model is compared with the expected model record by record and field by field, each value with the unit it enters with and equal as a quantity after conversion by IF-01's definitions, checking that every value brought in carries the "imported" origin meaning (IF-02; DEL-05-02/REQ-005) without requiring a particular serialization (failing an importer that stamps person-entered, assistant-entered or no origin on imported values), and the import list compared with the expected list by name both ways, so that a reader that refuses the file, drops a record it can express, attaches the wrong unit, ignores a file's choice of an option that governs how its other records are read, or lists one thing not brought in where the file holds several, fails.
- **VER-002** — Judgment by an independent reviewer agent that did not write the reader: builds from CAEPIPE 15.10's public format documentation (NI-04) the list of the format's sections, record kinds and fields, and from DEL-05-01's definition the fields of the model's records, reads the reader and its invented files against both, and names each part of the format the import neither brings in nor lists, each thing it lists that the model's records can express, each field brought in whose model field differs from the documentation in meaning, unit, sign or axis, and each choice of an option the documentation says governs how other records are read that no invented file of AC-001 makes.
- **VER-003** — Comparison with a named reference (the expected model and its list of missing values, written from the invented MBF file without product code): the file of AC-003 is imported and every field of the imported model compared with the expected model, any value the expected model lacks failing it, whether worked out from values the file states or taken from anywhere else, while each value the file states, read as the format's documentation says (positions from its offsets, and a blank the documentation says means none or zero, among them), is found as the expected model holds it, checking that every value brought in carries the "imported" origin meaning (IF-02; DEL-05-02/REQ-005) without requiring a particular serialization; the setup step's list is compared with the expected list both ways; then exactly the listed values are entered, and the check observes that the setup step lists no missing value and that the model solves.
- **VER-004** — Executable check (observes the imported model and its change history through the scripted client on the tool path, DEL-01-04): after an import made by the person, the scripted client applies a change to the imported model, the change is found recorded as the assistant's for its request, and its undo restores the model as imported.
- **VER-005** — Executable check (observes the real application window through DEL-01-04's runner): a step file imports an invented MBF file chosen in the window, reads each name in the import dialog's list and in the setup step's list of missing values against the expected lists, then makes a change in the layout table and undoes it, reading the changed and the restored value in the table; the step file's own list of the PRD requirements it shows is read and must include PRD/REQ-061.
- **VER-006** — Executable check (observes the identities of the imported model against those of the exported model): the invented model holds records of every kind the export writes, with records deleted and added before the export so that its identities are not a fresh numbering; it is exported by DEL-09-01's export, the model is then changed, and the file is imported unchanged; for each identity the export wrote, the imported record carrying it is compared with the exported record of that identity (kind, labels and every value, with its unit), and the identities of the model holding the import are checked unique; then, as a control, the exported file with one record taken out and one added, with whatever the export wrote or recorded beside it left as it was, is imported, and each imported record carrying an exported identity is compared with the exported record of that identity; an import that numbers records afresh or by position, pairs identities with records in another order, or gives a record the identity of another, fails.
- **VER-007** — Executable check (observes the capability list and what is served from it): the entry for importing an MBF appears once, declared for the person only; the window's commands include it and the list of the assistant's tools does not; and the scripted client's call to import an invented MBF file through the tool path is refused and the open model is found byte for byte as before, beside the person's import of the same file succeeding.
- **VER-008** — Comparison with a named reference, run by the independent reviewer at the reviewed head (the expected models and lists of VER-001 and VER-003): the reviewer runs VER-001 and VER-003, comparing each imported model, import list and list of missing values with its expected one, and the control files with theirs.
- **VER-009** — Executable check (observes `git log --follow` of the files that hold the import's code in the new structure, and the diff under `core/` and `apps/`): their history reaches the three files AC-008 names at `a47e75ffc9`, a copy with no history fails, and the diff under `core/` and `apps/` holds only moves out of them, no edit.
- **VER-010** — Executable check (observes a search of the import's code and tests in MOD-15, MOD-19 and MOD-25 for any path, import or call of `core/handoff/caepipe_mbf/`, and a run of the import's tests with that folder absent): a reference to it fails the search, and a test that needs it fails the run, the tests replaying the frozen parity vectors among them.
- **VER-011** — Judgment by the independent reviewer (reads every file this piece commits: each MBF file is invented and says so, each format fact is cited to the vendor's public manual or stated as observed format behaviour, and no text says how CAEPIPE performs or how closely the two programs agree), with DEL-01-05's scans passing on the pull request.
- **VER-012** — Judgment by the independent reviewer (reads the pull request's diff against CLM-004 and names any act that belongs to another piece of work).

## Governing Values and Decisions — Axiology

- **AX-001** — Better is less code: the earlier version's reader adapted, with its whole-file refusal and its Python-parity layer taken out, rather than a new reader. That may never be gained by a value supplied that the file does not hold, or by something the file holds dropped without being listed.
- **AX-002** — Better is an import the person can read at a glance: everything the file holds is either in the model or named in the list, and everything still missing is in the setup step. That may never be gained by a shorter list that leaves something unnamed.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-004 | REQ-001, CLM-006 | AC-001 | VER-001, VER-002, VER-008 | A reader that refuses the whole file returns no model and fails. One that drops what it could bring in gives a model unequal to the expected one; one that names one loss where the file holds several, or names a loss that is not one, fails the list compared both ways. The control shows the rest is the same with or without the losses. The expected models are written without product code, so the earlier importer's output cannot stand in for them. Values are compared with their units as quantities, on values chosen so that each value and each position or direction the layout gives comes out exactly in any form the model may hold it, so a correct reader that adds offsets into positions or changes units or axes passes with no tolerance, while a reader that attaches the wrong unit, or converts every value, is still compared and fails if wrong; files in each choice of every option the documentation says governs how other records are read fail a reader that ignores one, every value brought in is checked for carrying the "imported" origin meaning (IF-02; DEL-05-02/REQ-005; without prescribing a particular serialization, failing an importer that stamps person-entered, assistant-entered or no origin), and the reviewer (VER-002) names a choice the files do not cover. |
| OUT-001 | OBJ-003, OBJ-004 | REQ-001 | AC-002 | VER-002 | The population is the format's public documentation and the model's records, not the files the tests happen to hold, so a kind of record the tests never meet is still found. A field read with the wrong meaning, sign or axis, in the reader and the expected model alike, passes VER-001 and is found here, by a reviewer who did not write either. The judgment can miss a part of the format the reviewer does not see in the documentation. |
| OUT-001 | OBJ-004, OBJ-011 | REQ-002, REQ-003 | AC-003 | VER-003, VER-008 | A value supplied that the file does not hold is found as a field the expected model lacks, and fails. A setup step that lists too few or too many fails the list compared both ways. The control (entering exactly the listed values, then solving) fails if a needed value was neither in the file nor listed. Cannot be examined before DEL-05-05's setup step exists (CLM-002). Engineering data the file does not state, worked out from what it does state (a shear modulus from the elastic modulus and Poisson's ratio), is not held (ontology; PRD/REQ-061), so an import that enters it fails, and the setup step must list it instead; a reader that adds the file's offsets into positions, or changes a value's unit or axes, is reading what the file states, and passes where its result equals the expected model. A blank the documentation says means none or zero is read as none or zero, so an import that lists it as missing fails the list compared both ways, while one that fills a blank the documentation says takes a value from elsewhere fails as a supplied value (Agent 0's reading, ontology). Every value brought in is checked for carrying the "imported" origin meaning (IF-02; DEL-05-02/REQ-005) without prescribing a particular serialization, so an importer that stamps person-entered or assistant-entered fails while any valid representation of imported origin passes. |
| OUT-002 | OBJ-004 | REQ-003 | AC-004 | VER-004, VER-005 | A change to the imported model that does not pass through the operations is not recorded or not undone, and fails. The undo is read against the model as imported, not merely as a second change. |
| OUT-001 | OBJ-003, OBJ-004 | REQ-004 | AC-005 | VER-006 | An import that numbers records afresh or by position gives identities unequal to those of a model whose records were deleted and added before export, and fails; one that pairs identities with records in another order puts an identity on a record of other labels or values, and fails. The control fails a reader that applies what the export left beside the file to an altered file and shifts identities onto other records. The change between export and import fails an import that duplicates identities in the model holding it. Whether identity must be kept for an altered file, and what an import into the open model does to records already there, are not settled (ontology); this check passes either reading. |
| OUT-002 | OBJ-004 | REQ-005, CLM-001 | AC-006 | VER-007 | Declaring the import for the assistant, or declaring it twice, fails; so does an import the scripted client can make through the tool path, which changes the model. The person's import of the same file is the control. Whether another capability, such as a general open, reaches a file for the assistant is DEL-11-01's check. |
| OUT-003 | OBJ-004, OBJ-011 | REQ-006 | AC-007 | VER-005 | What the window shows is read name by name against the expected lists, so a dialog that shows a count, or a list without names, fails. A step file that names no requirement, or not PRD/REQ-061, fails; whether each step must also be shown failing when its outcome is made false is DEL-01-04's runner's to report, and is not examined here. |
| OUT-001 | OBJ-004 | REQ-007, CLM-006 | AC-008 | VER-009 | A fresh rewrite has no history reaching the earlier files and fails, and so does an edit of the earlier code where it stands. It passes whichever of DEL-09-01 and this piece made the move. |
| OUT-001 | OBJ-004 | REQ-008, CLM-006 | AC-009 | VER-010 | A path or call to the Python twin is found by the search, and one built at run time fails the run with the folder absent; a replaying test that regenerates its vectors through the left generator needs the twin and fails the run, while one that reads the frozen vectors passes. What else the layer holds is not listed by the account (ontology). |
| OUT-001 | OBJ-004 | REQ-009, CLM-007 | AC-010 | VER-011 | The reviewer reads every committed file; DEL-01-05's scans refuse planted evaluation text, and the reading covers what a scan cannot, such as a format fact stated without its citation. |
| OUT-001 | OBJ-004 | REQ-010, CLM-004, CLM-005 | AC-011 | VER-012 | The acts and their owners come from section 15, section 16, `Deliverables.csv` and the account; the reviewer reads the diff against them. |
