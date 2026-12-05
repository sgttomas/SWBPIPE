---
name: swbpipe-user-guide
description: Guide model authoring, analysis and review under the product boundaries.
metadata:
  kind: instruction
  surface: reference
---

# SWBPIPE User Guide

Development toward the [v1.0 release target](../RELEASE_TARGET_v1.0.md) has
stopped, and SWBPIPE is being rebuilt from a new product definition.
This guide retains versioned implementation descriptions, including the 0.1.0
desktop basis below; it is not evidence of a published release or completion of
the target. Consult the [release limitations](../RELEASE_LIMITATIONS_v1.0.md)
and each section's source basis when assessing a workflow.

This guide describes the macOS desktop app and the repository
surfaces behind it: schema contracts, core modules, invented examples and
policy documents. [Current Desktop App](#current-desktop-app-010) lists what
the app does at its stated revision and what it refuses. The stopped line's commitments
are in its own PRD, which is in Git history, its adopted companions and local deliverable ScopeOfWork files;
`deliverable.yaml` records dependency conditions.

SWBPIPE is decision-support software for open, auditable piping
mechanics. Users supply project data, private libraries, rule packs, owner
requirements, protected or licensed design-basis values, and professional
judgment. Public guide content uses invented examples or placeholders only.
The project license is `MIT`, as selected by the human project authority on
2026-09-22 (`D-74`, superseding the 2026-06-03 selection); this is a project governance notice, not legal
advice or an engineering acceptance claim.

## 1. Current Scope And Authority Boundary

Use SWBPIPE to organize a 3D centerline/frame model, run open-mechanics
calculations where implemented, evaluate user-owned rule packs where inputs are
available, review diagnostics, and assemble auditable report records.

Keep these responsibilities separate:

| Responsibility | Current guide meaning |
|---|---|
| Mechanics solve | Software computation of displacements, rotations, forces, moments, reactions, stresses, and diagnostics from the recorded model basis. |
| User rule check | Software computation using user-supplied or lawfully imported private rule-pack data. |
| Human review | A competent person reviews the model, inputs, rule basis, diagnostics, reports, assumptions, and limitations before professional reliance. |
| Public examples | Invented or public-permissive demonstration content only. Public examples are not design bases. |

Any human acceptance record, if used in a future workflow, is external to
automatic solver and rule-pack output and must bind to specific reviewed
hashes.

## Current Desktop App (0.1.0)

SWBPIPE 0.1.0 is a desktop app for Macs with Apple silicon; §3.1 installs it.
It works on local data only. The window has four stages (Model, Loads,
Results, Review) and File, Edit and View menus. This section describes the
app at source commit `62c1efd75b` (2026-10-23).

A model solves on one of two routes:

- the **pressure-free route**, for a model without a pressure contract;
- the **exact pressure route**, for a model with the exact pressure contract
  `3.0.0/exact_pressure_v3`.

**What you can do today**, with invented data or your own private data:

- **Projects.** Use File › New Blank Project (an empty model) or Open Model
  Document… to start. Save Local Project writes the project to the local
  store (§3.2). Open Local Project… shows the Project page with your saved
  projects, where a row opens its project, and Open Most Recent Local Project
  opens the newest without asking which; ⌘S is Save Local Project.
  Save as New Local Project stores the model on screen as a local project of
  its own; it does not start an empty model. Under an id already stored it
  asks first. A save or a create that carries no run (neither a result nor
  its record) keeps a stored run of the same model, and replaces one of
  another model only when this session held it. Quitting (⌘Q) or closing the
  window while the model has unsaved edits (the toolbar shows "Edited") asks
  first: Cancel, Save Local Project and quit, or Quit without saving (for an
  open or a new project, Open or Create without saving). It also asks while
  work is entered that is not yet in the model, and asks about every queued
  change for as long as it is queued, whether or not a save has written it.
  A change queued for review is kept by a save as a record you queue again
  after reopening; without saving, it is kept only as far as an earlier save
  wrote it. A record the reopen will refuse to queue again is named: the prompt
  says why and what to do instead (a value only you enter, such as a
  flexibility factor or a SIF, or a support's hanger selection, is entered
  again; a generated self-weight refresh is regenerated from the model).
  Run sheet rows that are drafted and not queued, a cell you are still
  typing in, and an edit to an applied row are kept by no save; queue the
  drafted rows first. The prompt says what each choice keeps, and follows
  the work while it is open: work that arrives then is shown before a
  choice is taken. The toolbar says in short whatever a quit would ask
  about, for as long as it is so. Save as a new project keeps the queued
  changes; a batch prepared on the old project's model (a generated plan)
  is withdrawn, the copy prompt says so first and the save says so after.
  The window switches to the copy only once the copy's save is confirmed.
  When you chose Save Local Project before quitting, opening or creating,
  and it became Save as a new project that withdrew such a batch, the copy
  is saved and the quit, open or create does not go ahead.
  Opening or creating another project asks the same. While a change is still
  being added to the review queue or applied to the model (a proposal being
  checked, rows being queued from the run sheet, a change being applied),
  opening or creating another project does not start and says why, Quit asks
  whether to keep waiting, and a save waits for a change being queued and writes it; a save pressed while a change is being applied writes nothing if that change landed meanwhile, and says to save again. A change you queue while a question is
  open, or while a save, an open or a new project is running, waits; once
  the question is answered or the operation has ended it is added or, where
  it no longer applies, it is not, and Review changes says why. If the
  question or operation was about to close or replace the working model, it
  then does not, and says what became of your change. A change you queue
  just after an opened document has appeared, while the open is finishing,
  joins that document. If you close a form while the change you
  pressed it to queue is still being checked, the change is either queued
  or, where it is not, Review changes says why. If you enter work
  while a save you chose is still running, or before an open or a new project
  you chose has replaced the model on screen, nothing is closed or replaced:
  the window keeps your work and says so. A value you have typed into a
  form and not yet added to the review queue (in the Inspector, an Insert
  form, a Loads editor or the support form) is not asked about yet: add it
  before you quit or open another project. In the browser preview, projects
  are saved in the page itself, so reloading the page asks first.
  While a dialog is open, ⌘Q and the close button do nothing; finish or
  cancel the dialog first. If a save is still running when you quit again,
  you choose between waiting for it and quitting without saving; the
  question closes when the save ends, and quitting again asks about what is
  then at stake. Quitting
  from the Dock or at logout does not ask yet.
- **Authoring.** Place nodes and pipes in the 3D viewport. Assign materials and
  sections, and add bends, expansion joints, supports, load cases and
  combinations. Each edit is a validated operation that you can review and
  undo (Edit › Undo Model Edit, Redo Model Edit). Undo keeps the last 25
  edits of this session; it is not kept when you quit or open another project.
- **Solving.** The pressure-free route covers linear and nonlinear supports,
  wind, seismic loads and load combinations. The exact route covers pressure,
  load/reference states and objective-connector joints.
- **Results.** Read displacements, element-local forces, reactions and
  stresses, each with its numerical-integrity standing, and view the deformed
  shape.
- **Rule packs.** Author a private rule pack and run it against results. A
  check whose inputs are missing is reported as `RULE_INPUTS_INCOMPLETE`,
  naming the missing inputs, and is not evaluated.
- **Libraries.** Import private material, section and component libraries.
- **Exports.** Both routes export result JSON and stress-neutral JSON, each
  only with explicit local-private intent. Pressure-free results also export
  the PCF and MBF package documents (redacted for downstream tools), a native
  package review manifest and a preview handoff JSON, among others. The MBF
  text is a placeholder record subset that CAEPIPE does not import (§12).
  Outputs that must be byte-exact for a downstream tool (stress-neutral CSV,
  glTF review geometry, PCF text and MBF text) are withheld whenever
  redaction would alter them. Session geometry and result values are
  classified private, so these downloads are withheld in practice: the panel
  builds them but offers no download link.

**Projects saved before model document 0.9.0.** Model document 0.9.0 adds optional operating-condition sets (`condition_sets`, a pipe segment's `condition_set_ref` and a load case's `condition_use`), a single-DOF support's `direction`, a result-state subtraction's `difference_basis` and `subtrahend_support_state`, the `absolute_sum` and `srss` combination bases with combinations as operands (these now solve, §6.2), a load case's hydrostatic `test_condition`, the `snubber` support family and response `spectra` (DEL-02-01 design §1-§2). A document may carry these members and open, edit and save; until the slices that give them meaning land, a solve refuses each one it cannot yet read by name, and nothing is dropped. The pressure-free solve now resolves a case's condition temperature, added weight and wind exposure (§6.1). The desktop opens only the current model-document version, so a project or saved model state stored at 0.8.0 is refused by name when you open it, and nothing is migrated. A 0.8.0 document whose `schema_version` alone is changed to 0.9.0 has the same meaning in 0.9.0; making that change is your re-authoring step, and the stored-document export still writes a refused project's bytes for it. Recorded runs keep their own format and existing read and compare behaviour; this change adds no model-document-version gate for recorded runs. Existing integrity checks and retained-precision/source-reader restrictions still apply. Run history is listed for the active project's id, so the runs of an older project are reached only through a current (0.9.0) project with the same project id. Comparing an older run with a newer one keeps the usual eligibility rules.

**Projects saved before model document 0.8.0.** Model document 0.8.0 adds a reducer's optional eccentric offset and the optional `model_settings.shear_model` beam-theory choice (DEL-02-01). The desktop opens only the current model-document version, so a project or saved model state stored at 0.7.0 is refused by name when you open it, and nothing is migrated. A 0.7.0 document whose `schema_version` alone is changed to 0.8.0 has the same meaning in 0.8.0; making that change is your re-authoring step. Recorded runs keep their own format and existing read and compare behaviour; this change adds no model-document-version gate for recorded runs. Existing integrity checks and retained-precision/source-reader restrictions still apply. Run history is listed for the active project's id, so the runs of an older project are reached only through a current (0.8.0) project with the same project id. Comparing an older run with a newer one keeps the usual eligibility rules.

**What the app refuses or does not offer today:**

- **Reports are local-private only.**
  - On a pressure-free result, **Render report** works for your own review
    when you tick "Include known private values in this local rendered
    report". The render then shows a preview and its canonical HTML SHA-256,
    and offers Save canonical HTML (local private) and Print / PDF. The
    document carries a "LOCAL PRIVATE REPORT … not for sharing or
    publication" notice. Without that selection the render runs in the
    public-report redaction context and stays `blocked=true` with no preview,
    because session inputs are classified private.
  - The rendered report carries the rule-pack name, id, version and checksum,
    each user-rule check's id, status and missing-input names, the software
    and solver versions, the generation time, solver mode and settings from
    a run manifest that verifies, and the result coordinate systems. The
    build or release id, the run's creation time and model-level coordinates
    are stated as "not recorded".
  - On an exact-route result (pressure-2 or pressure-source-1) that Export
    Result JSON admits, **Render report** adds the producer's limitations,
    the stress headline of each section basis, the numerical standing and,
    where present, the resolved load/reference states. The report JSON packet
    still refuses exact-route results with
    `PRESSURE-2-OUTPUT-NOT-YET-AVAILABLE`.
  - Save Report Package… saves a local private package for a pressure-free
    result, or for an exact-route result that Export Result JSON admits,
    after its own local-private selection.

  This is PRD FR-REP-001 (Must) and the MVP item "basic report generation".
- **No model states, run history or comparison** between states or runs. A
  project holds one model and one run. Comparison works only within one run.
- **No rigid elements.** Valves, flanges, reducers and rigid or specialty
  components are analysed as plain pipe on the pressure-free route and
  refused on the exact route.
- **No model export to a file.** There is no save-model-to-file command. The
  handoff download is a preview document, not a schema handoff package.
  Pressure models export no handoff.
- **No design-knowledge entry or constraint validation in the app.** The
  Design Knowledge panel shows a compiled-in document.

## Accessibility Intent

Guide instructions must describe available keyboard navigation, labels, focus
behavior, visible units, missing-data diagnostics and usable result alternatives
where the corresponding interface provides them. Keep the DEL-07-06
accessibility/usability contract and DEL-11-01 acceptance criteria visible when
reviewing a user journey. Document known gaps and test evidence at their actual
reach; an intended control or guide statement does not establish accessibility
conformance or settle a human-selected target.

## 2. Current Repository Surfaces

The guide should refer to these current surfaces when explaining behavior:

| Area | Current surfaces | User-facing note |
|---|---|---|
| Model and units | `schemas/model.schema.yaml`, `schemas/units.schema.yaml`, `schemas/project_persistence.schema.yaml` | Project, model, unit, provenance, persistence, migration, and hash fields are schema-first. SCA-003 selects a local SQLite-backed project store/index; canonical JSON/JCS-compatible payload bytes remain the domain and interchange truth. |
| Analysis status | `schemas/analysis_status.schema.yaml`, `schemas/analysis_boundary.schema.yaml`, `docs/architecture/analysis_status_semantics.md` | Mechanics, user-rule, and human-review statuses remain separate. |
| Solver mechanics | `core/solver/frame_kernel`, `core/solver/straight_pipe`, `core/solver/linear_supports`, `core/solver/nonlinear_supports`, `core/solver/diagnostics`, `core/solver/sparse_direct`, `core/solver/performance_harness` | Current modules are bounded mechanics and diagnostics surfaces. The in-repository sparse skyline solver is selected and the bounded interactive preview/render path uses it by default while retaining dense scrutiny. Unmeasured tolerance entries, release-quality performance thresholds, and full workflow integration remain `TBD`. |
| Loads and stress recovery | `core/loads/primitive_loads`, `core/loads/user_loads`, `core/loads/load_case_algebra`, `core/loads/stress_recovery` | Loads and stress recovery use explicit unit-aware inputs. Code-specific combinations and acceptability checks are user/rule-pack data. |
| Libraries and provenance | `schemas/material.schema.yaml`, `schemas/section.schema.yaml`, `schemas/component.schema.yaml`, `core/library_import/provenance_checker.py`, `core/section_properties/calculator.py` | Materials, sections, and components carry provenance and review status. Public defaults do not include protected tables or proprietary catalog values. |
| Rule packs | `schemas/rule_pack.schema.yaml`, `core/rules/expression_evaluator`, `core/rules/completeness_checker`, `core/rules/rule_pack_lifecycle` | Rule packs are user-owned or invented examples. Required inputs, unit checks, provenance, checksums, and privacy state are explicit. |
| GUI workflow contracts | `schemas/viewport_editor.schema.yaml`, `core/gui/viewport_editor`, `core/gui/model_tree`, `core/gui/editors`, `core/gui/warnings`, `core/gui/solve_execution`, `core/gui/results_viewer`, `apps/desktop` | The Tauri/React/Vite macOS desktop app in `apps/desktop` is the user surface ([Current Desktop App](#current-desktop-app-010)); the `core/gui/*` modules are contract/reference modules (Python engines and a standalone Rust crate) that the app does not call or link. Its native smoke (`apps/desktop/native-smoke/`) and browser specs (`apps/desktop/e2e/`) exercise the app; no single run yet takes a model authored in the app through solve, review, save and reopen. Supported-release acceptance and other platforms remain `TBD`. |
| Hanger sizing | `core/analysis/hanger_sizing`, `schemas/hanger_sizing_result.schema.json`, `schemas/hanger.schema.yaml`, `core/runner/headless/src/bin/openpipestress-runner.rs` (`size-hangers`), `apps/desktop/src/features/hanger-sizing`, `apps/desktop/src/features/results/HangerSizingPanel.tsx`, `docs/theory/hanger_sizing.md` | Sizes the supports you name from your own private hanger library, on the pressure-free and the exact pressure route, and publishes a closed, local-private result document with a hanger table, in the desktop and through the headless runner ([§7.1](#71-hanger-sizing-on-both-routes-in-the-desktop-and-the-headless-runner)). The desktop shows the table, exports it to CSV and applies a run's selections on your acceptance. A sizing result is not recorded as an analysis run. |
| Modal analysis (experimental) | `core/product_physics/src/modal.rs` and `modal/`, `core/solver/modal_eigen`, `core/reporting/modal_result`, `core/runner/headless/src/bin/openpipestress-runner.rs` (`modal`, `read modal-result`), `docs/theory/modal_analysis.md` | Natural frequencies, mode shapes and participation on the dense path, published as an experimental document that is not a public engineering result, through the headless runner only ([§7.2](#72-modal-analysis-with-the-headless-runner-experimental)). There is no desktop view, report section or recorded-run save. |
| Reports and result envelopes | `schemas/report_generator.schema.yaml`, `schemas/report_sections.schema.yaml`, `schemas/results.schema.yaml`, `core/reporting/audit_manifest`, `core/reporting/report_sections`, `core/reporting/result_export`, `core/reporting/report_generator`, `core/reporting/report_renderer`, `core/reporting/protected_content_linter` | Report records preserve manifests, hashes, warnings, provenance, rule-pack references, limitations, and notices. A deterministic hash-bound single-file HTML renderer, a desktop preview and a native report-package save path exist in code, and the app renders a local private report for a pressure-free result after the local-private selection; a public render stays blocked, eligible exact-route results can be rendered and packaged, and the report JSON packet still refuses them ([Current Desktop App](#current-desktop-app-010)). Final styling/layout, deterministic hash-bound PDF policy, portable replay, and release-template integration remain `TBD`. |
| Privacy and export controls | `docs/security/local_first_storage_policy.md`, `docs/security/redaction_export_controls.md`, `docs/security/telemetry_policy.md`, `core/security/redaction` | Private data is local/user-controlled by default. Project storage is local-only and offline-capable. Telemetry is off by default. Redaction/export behavior is metadata-driven. |
| Export interoperability | `schemas/native_json_export.schema.json`, `schemas/stress_neutral_export.schema.json`, `schemas/pcf_export.schema.json`, `schemas/review_geometry_export.schema.json`, `schemas/export_adapter_sdk.schema.json`, `schemas/target_mapping.schema.json`, `core/handoff/*` | SCA-004 makes native JSON, the export of a `.mbf` model batch file, optional user-owned external-run evidence, stress-neutral CSV/JSON, conservative PCF, glTF review geometry, stable ID maps, loss reports, and adapter SDK surfaces explicit. These are bounded package surfaces: handoff evidence for external validation, not a validation outcome. |
| Interop and local analysis | `schemas/adapter_framework.schema.yaml`, `api/api_boundary_contract.yaml`, `schemas/local_fea_handoff.schema.yaml`, `docs/local_analysis/local_fea_handoff_guidance.md`, `core/adapters/framework`, `core/handoff/*` | Public API transport, endpoint syntax, plugin runtime/loading/signing, concrete target field coverage, and local FEA package format remain `TBD`. Adapters cannot bypass units, provenance, privacy, protected-content screening, diagnostics, rule sandboxing, report controls, or human-review boundaries. |

## 3. Setup And Project Storage

### 3.1 Installing the v0.1 macOS build

The v0.1 packaging policy (`DEC-057`) is one artifact for Apple Silicon Macs
(`aarch64-apple-darwin`): the SWBPIPE `.app` bundle in a zip archive, with a
SHA-256 checksum file beside it. Release publication is the owner's act. The
published location is `[OWNER: public repository name and location (DEC-057)]`.
The steps below apply once the owner has published a release there or given you
the two files directly. This guide is not evidence that a release exists.

The two files for version `0.1.0` are named:

- `SWBPIPE_0.1.0_aarch64-apple-darwin.app.zip`, the application;
- `SWBPIPE_0.1.0_aarch64-apple-darwin.app.zip.sha256`, its checksum, in
  `shasum` format (the 64-character hexadecimal digest, two spaces, the zip's
  file name).

**Requirements.** The v1.0 requirement, set after `DEC-057`: macOS 15 or later
on Apple silicon. There is no Intel, Windows or Linux build for v0.1.

**1. Verify the checksum before opening anything.** Put both files in one
folder, then in Terminal:

```bash
cd ~/Downloads        # the folder holding both files
shasum -a 256 -c SWBPIPE_0.1.0_aarch64-apple-darwin.app.zip.sha256
```

The command prints `SWBPIPE_0.1.0_aarch64-apple-darwin.app.zip: OK` when the
zip matches. Any other output means the file differs from the published one.
Delete it and do not open it. Where the release notes also state the digest,
check that it matches the `.sha256` file too. The release artifact record (see
[`BUILD_AND_RELEASE.md`](../BUILD_AND_RELEASE.md) §8.2) binds this digest to the
source commit and that commit's evidence sweep.

**2. Unzip.** Double-click the zip in Finder, or run:

```bash
ditto -x -k SWBPIPE_0.1.0_aarch64-apple-darwin.app.zip .
```

The archive holds `SWBPIPE.app`. Move it to `/Applications` or another folder
you choose.

**3. Open the app.** The v0.1 build is signed with the developer's Developer
ID certificate and notarized by Apple, with the notarization ticket stapled to
the app (owner decision of 2026-10-23, `D-06b`). Double-click `SWBPIPE.app`.
On the first launch of a downloaded copy, macOS asks you to confirm opening an
app downloaded from the internet and names it as checked by Apple for
malicious software; choose **Open**. If macOS instead reports that it cannot
verify the developer or that the app is damaged, do not open it. Delete it and
download it again.

The signature identifies the developer to macOS. The checksum you verified in
step 1 shows that your zip is byte-for-byte the published one, and the release
artifact record ties that digest to the source commit and its evidence sweep.
Repeat the checksum check for each new download.

**Updating.** Verify and unzip the new version as above, then replace the old
`SWBPIPE.app`. Your project store is kept, because it lives outside the app
bundle (below).

**Removing.** Delete `SWBPIPE.app`. Your project store stays in place until you
delete it yourself.

### 3.2 Where SWBPIPE keeps project data

The desktop app keeps its SCA-003 local project store in the macOS application
data folder for its bundle identifier, `com.chirality.swbpipe`:
`~/Library/Application Support/com.chirality.swbpipe/`. The store is
`openpipestress-projects.sqlite3` in that folder, with SQLite's `-wal` and
`-shm` sidecar files beside it. If a store from an earlier preview build exists
under the former identifier `org.openpipestress.technical-preview`, the app
copies it forward once on first launch and never overwrites an existing store.
Saved report packages, reports and exports go wherever you choose to save them.
Back up the store folder like any other private data. A copy of it is a backup,
not a way to move a project to another machine (`docs/RELEASE_LIMITATIONS_v1.0.md`
LIM-045). Nothing in it is sent anywhere: the product is local-only.

SWBPIPE can also keep backups: turn on Backups after Save Local Project, in
Appearance on the toolbar, and choose a folder. After each Save Local Project,
SWBPIPE copies the project's saved model to that folder, unless the project's
newest backup already holds the same model. File > Save as New Local Project and
File > New Blank Project do not write a backup; the next Save Local Project
does. A backup holds the model only, not queued batches, proposals, review
context or solve results. Each backup SWBPIPE writes also leaves, in the backup
folder, the temporary copy it was made from, named
`.swbpipe-backup-<letters and digits>.tmp`; a backup that is refused or fails
partway can leave one too. SWBPIPE's backups delete nothing: remove old backups,
and these copies, yourself when you no longer need them. A backup is made by
cloning that temporary copy, which not every drive can do. Choosing a folder on
a drive that cannot is refused, and the backup setting stays as it was. If a
folder already in use stops being able to, each backup is refused at Save Local
Project and SWBPIPE says so.

For project storage:

- keep the SCA-003 local SQLite-backed project store/index in a
  user-controlled private location;
- treat canonical JSON/JCS-compatible payload bytes as the domain and
  interchange truth; SQLite tables and indexes are storage/projection details,
  not a public SQL contract;
- keep private material, section, component, and owner libraries outside public
  repository paths unless reviewed for public redistribution;
- keep private rule packs in user-controlled private paths unless intentionally
  contributed with documented rights;
- keep generated reports, screenshots, exports, diagnostics, and support
  bundles private by default;
- do not put secrets, credentials, private license material, private paths, or
  project values into public examples or public issue attachments.

The current symbolic path classes are documented in
[`docs/security/local_first_storage_policy.md`](../security/local_first_storage_policy.md).

## 4. Creating A Project

A project record should make identity, units, privacy posture, model references,
rule-pack references, report settings, diagnostics, and hashes explicit. The
canonical project/model structure is schema-first and should be validated
before solve or report workflows consume it.

Start each project with these slots:

| Slot | Required posture |
|---|---|
| Project identity | Project ID, model ID, and descriptive labels. Avoid private client or facility names in public examples. |
| Units | Unit system and unit-bearing quantities. Missing or incompatible units are findings, not defaults. |
| Provenance | Source, license or redistribution status, contributor, contributor certification, and review status for reliance-affecting data. |
| Privacy classification | Public example, private project data, private library data, owner data, or other explicit class. |
| Rule-pack references | ID, version, checksum, source notice, public/private marker, and required-input links where a user rule check is used. |
| Report settings | Manifest, warnings, assumptions, limitation, and notice slots. Final layout remains `TBD`. |

Use invented examples only for public learning. Current public example surfaces
include `examples/models/invented/` and `examples/rule_packs/invented_demo.yaml`.

## 5. Model And Library Data

The global model is a 3D centerline/frame model. A typical model needs:

- nodes with unit-aware coordinates and degree-of-freedom state;
- elements between stable node references;
- pipe runs, bend or branch symbols, rigid components, and specialty component
  references where applicable;
- material and section references with provenance;
- support/restraint definitions with explicit directions and properties;
- primitive load cases, user loads, imposed displacements, and combinations;
- result stations, diagnostics, assumptions, traceability links, and hashes.

Library data remains user-supplied or provenance-gated. Public guide content
must not publish protected standards text, standards tables, copied formulas,
material allowables, SIF/flexibility-factor tables, protected dimensional or
rating tables, proprietary vendor catalog values, owner standards, or private
project values.

When a required value is missing:

- solve-required missing data should surface as `MODEL_INCOMPLETE` or a
  `SOLVE_BLOCKING` diagnostic;
- rule-check-required missing data should surface as
  `RULE_INPUTS_INCOMPLETE` or a `RULE_CHECK_BLOCKING` diagnostic;
- missing source, redistribution, or review evidence should surface as a
  provenance or IP-boundary warning.

## 6. Modeling Workflow

In the desktop app the workflow is:

1. Start a project: File › New Blank Project (an empty model) or Open Model
   Document…. The project lives in the local SQLite store (§3.2). Storage
   roots for other operating systems remain `TBD`. A portable project export
   or copy is not provided in v1.0 (`docs/RELEASE_LIMITATIONS_v1.0.md` LIM-045).
2. Choose the units. New Blank Project opens a units dialog: SI (the
   default), US customary, or a custom unit per key (length, force, moment,
   pressure, stress, temperature, angle) from the unit catalog. Values are
   stored in the units entered, and the length unit is fixed once the project
   has nodes. The display units can be switched.
   After Create, the new blank opens once it has been stored, usually at
   once. If you change the model on screen before then (an applied edit,
   undo or redo) or enter work (a queued change, a run sheet value), your
   change is kept and the blank is not opened. The band under the toolbar then
   says so with the blank's name, and ends its line with the code
   `NEW-BLANK-SUPERSEDED`; the blank's id is behind its Details. The blank is
   stored: use File › Open Local Project… to open it. Selecting, or typing into a form
   other than the run sheet, does not stop the blank from opening.
   New fields start in the project's units:
   - A load case's solve temperature starts in the temperature unit (a legacy
     `C` is shown as `degC`).
   - Seismic gravity starts in `<length>/s^2`: `m/s^2` in a metre project.
     The unit catalog has no `mm/s^2`, `in/s^2` or `ft/s^2` yet, so in other
     projects the field starts unselected with a notice naming the symbol.
     Choose `m/s^2` there.
   - Component stiffness and area start in units composed from the keys:
     `<force>/<length>`, `<moment>/<angle>` and `<length>^2`. For example, SI
     gives `N/m`, `N*m/rad` and `m^2`. A composition the catalog lacks starts
     unselected with a notice.
   - A field whose key is missing is refused by name, and nothing is assumed.
     Choose its unit in the property inspector, or set the key in Project
     units on the Project page. The grid has no unit selector: it refuses such
     a cell and points to the inspector.
   - Stored values keep their units. Changing a project unit changes only
     where new entries start.
3. In the Model stage, create the centerline: place nodes and pipes in the
   viewport, then add bends, expansion joints and other components.
4. Assign materials and sections, and add supports and restraints.
5. In the Loads stage, add load cases and combinations. Imposed
   displacements are accepted on the exact route only; the pressure-free
   route refuses support-targeted loads.
6. Solve. Missing data blocks the solve with named findings in the Missing
   Data Blocking panel; fix them in the model.
7. Note unresolved assumptions in your own project records. The app has no
   slot for tags, notes or unresolved assumptions yet.

### 6.1 Operating-condition sets (model document 0.9.0)

An operating-condition set states a line's temperatures (and other values) once
and lets load cases use them by key. DEL-02-01 owns the design.

**What you enter (in the model document).** Each `condition_sets[]` record has an
`id`, a non-blank `provenance` and, as needed: `conditions[]` (each with a `key`
such as `OPE1` or `HYDRO`, and an absolute `temperature`, `pressure` or
`contents_density`); an `installation_temperature` (the stress-free
temperature); an `added_weight` (`magnitude` as a force per length and the
`direction` it acts along, `global_x`, `global_y` or `global_z`); and `exposure`
marks (`wind`, `snow_ice`, `wave`). Each pipe names its set in
`condition_set_ref`. A load case's `condition_use` names what it takes from the
sets: `temperature` (a key), `added_weight: true`, `wind_exposure: true`
(and `pressure` or `contents_density`, see below). Every value is yours, in a
catalog unit; the product supplies no temperature, weight, exposure, wind input
or set.

**What the pressure-free solve does with it.** Before anything else in the
solve, each case that uses conditions is resolved into ordinary per-case
records, which then solve exactly as if you had typed them:

- `temperature`: for every pipe, in pipe order, a thermal primitive in kelvin
  with ΔT = condition temperature − the set's installation temperature;
- `added_weight`: for every pipe whose set has an added weight, a weight
  primitive with that magnitude and direction, added to the case's own weights
  (a set without an added weight adds none);
- `wind_exposure`: the case's exposed pipes are the pipes whose set is marked
  `wind: true`; the case's own `equivalent_static.wind` supplies the pressure,
  shape factor and direction.

Generated records have ids `load:condition-temperature:…` and
`load:condition-added-weight:…` (length-prefixed case and pipe ids) and a
provenance naming the set, key and method; an authored id equal to one is the
usual `DUPLICATE_ID`. The case's elastic basis is unchanged: condition
temperatures drive thermal strain only.

**The temperature difference.** Each temperature is read as the decimal you
typed, converted to kelvin exactly and subtracted exactly, then rounded once
(§1.5.1). 20.3 degC − 20.1 degC gives exactly the binary64 nearest 0.2. A
temperature change typed directly keeps its existing conversion; for degF and
degR this can differ in the last bit from the condition route (a typed 7 degF
gives 3.8888888888888893 K, 77 degF − 70 degF from conditions gives
3.888888888888889 K). Absolute temperatures must lie within |value| ≤ 10⁶ in
their own unit with a decimal exponent of at least −24.

**Refusals by name** (the case, pipe, set, key and quantity are named; no pipe is
skipped and no value assumed): a pipe without a set
(`OPERATING_CONDITION_SET_MISSING`), a set without the key
(`OPERATING_CONDITION_KEY_MISSING`), a condition without a temperature
(`OPERATING_CONDITION_VALUE_MISSING`), a set without an installation temperature
(`OPERATING_CONDITION_INSTALLATION_TEMPERATURE_MISSING`), a case that also
carries a thermal primitive (`LOAD_CASE_CONDITION_TEMPERATURE_CONFLICT`) or its
own exposed pipes or spans, an authored empty list included (`LOAD_CASE_CONDITION_WIND_EXPOSURE_CONFLICT`), and a
wind-exposure use without `equivalent_static.wind`
(`LOAD_CASE_CONDITION_WIND_INPUT_MISSING`). If no pipe is wind-exposed, the
existing `EQUIVALENT_STATIC_INPUT_MISSING` names the empty exposure. A set and
its values are checked whether or not a case uses them.

**Not yet available.** On a pressure-free document `contents_density` uses are
refused (`LOAD_CASE_CONDITION_CONTENTS_UNSUPPORTED`), and so is a `pressure` use
(`LOAD_CASE_CONDITION_PRESSURE_WITHOUT_PRESSURE_CONTRACT`). On a document with a
pressure contract the only use admitted is a hydrostatic test case's
`contents_density`, which enters that case's generated self-weight in place of
the sections' contents; every other use is refused
(`LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED`) until the exact route's resolution
(S4). A hydrostatic `test_condition` is admitted on a document with a pressure
contract and refused on a pressure-free one
(`LOAD_CASE_TEST_CONDITION_PRESSURE_FREE`); a skewed support `direction` is
refused on a document with a pressure contract by its own code
(`SUPPORT_DIRECTION_SKEW_EXACT_UNSUPPORTED`). The retained Direct and headless routes and the independent
source readers still decline condition sets, references and uses by name; the
ordinary solve publishes. `design`, `peak`, `snow_ice` and `wave` are
carried but not used by the solve in 0.9.0, nor is `contents_density` except in
a hydrostatic test case.

**Editing through the operations (S3a).** The engine's structured operations
author condition sets, pipe assignments and case uses, one record or one member
at a time, alone or in an atomic batch (all applied, or nothing). The desktop reaches
them through the model tree's condition sets, the pipe's condition-set field and
the load manager's Conditions control. On a document with a pressure contract
the Conditions control offers a case marked as a hydrostatic test its test
contents and says, case by case, why every other use is not available; the case
editor's Hydrostatic test section declares the test and its held supports (see
the hydrostatic test workflow below).

- `create_condition_set`, `update_condition_set` and `delete_condition_set` write
  one whole set as you entered it. A set's shape, units, temperature range,
  provenance and key uniqueness are checked when the operation is proposed, with
  the solve's own codes and messages. A set that any pipe still names is not
  deleted (`OP-CONDITION-SET-IN-USE`, naming each pipe); clear or change those
  pipes first.
- `assign_condition_set` sets a pipe's `condition_set_ref`, or clears it. A name
  that is no set is refused (`OPERATING_CONDITION_SET_UNRESOLVED`).
  `connect_pipe_run` does not take a set; assign it as its own step.
- `set_load_case_condition_use` and `clear_load_case_condition_use` state or
  remove a case's use, and `create_load_case` may carry one. On a pressure-free
  document `temperature`, `added_weight: true` and `wind_exposure: true` are
  admitted. `contents_density` (`LOAD_CASE_CONDITION_CONTENTS_UNSUPPORTED`) and
  `pressure` (`LOAD_CASE_CONDITION_PRESSURE_WITHOUT_PRESSURE_CONTRACT`) are
  refused. On a document with a pressure contract the only use admitted is
  `contents_density` stated alone on a hydrostatic test case; any other use, that
  one on a case that is not a test, and clearing the test condition of a case
  whose use still selects contents are refused
  (`LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED`).
- `set_load_case_test_condition` and `clear_load_case_test_condition` declare,
  change or remove a case's hydrostatic `test_condition` (`kind: hydrostatic`
  with `held_supports` `springs_and_constant_effort` or `none`), and
  `create_load_case` may carry one. A test condition is authored only on a
  document with a pressure contract (`LOAD_CASE_TEST_CONDITION_PRESSURE_FREE` on a
  pressure-free one, where one the document already carries can still be
  cleared).

You may state a case's use before every pipe has its set. After each of these
operations the engine runs the solve's own resolution on the result and reports
what the solve would refuse. A pipe without a set, a missing key, value or
installation temperature, a case that also carries a thermal primitive or its own
exposed pipes, a wind-exposure use without `equivalent_static.wind`, and a wind
exposure that resolves to no pipe are shown as warnings, with the solve's code
and message. The edit is applied, and the solve still refuses that case by name
until you supply the input.

Anything else the solve refuses blocks the edit, with one exception: a refusal
the document already had before the edit, and that the edit cannot affect. A
snubber or a skewed support elsewhere in the model, for example, does not stop
you from creating a set, assigning one or stating a case's use. Such a refusal
is shown as information, with the solve's code and message and a note that the
document already carried it, and the edit is applied. It still blocks when the
edit reaches it: when you edit that case itself, when it is a case that uses
conditions and you change any set or a pipe's assignment, or when the edit
makes the refusal appear more often. A refusal the edit introduces, one that
names no particular member, and a use the route refuses always block. The solve
still refuses the document by name until the member is resolved; an applied edit
never means the model solves.

Nothing is defaulted at any step: no set is created or suggested, no pipe is
given a set it was not assigned, and no temperature, weight, exposure or wind
input is filled in. A hydrostatic `test_condition` is authored only on a
document with a pressure contract, and a skewed support `direction` only on one
without (a `subtrahend_support_state` of `minuend_final` is
authored without a pressure contract); a
declared operating comparison (`difference_basis`) is authored on a model
without a pressure contract and refused by name on one with it; absolute sums,
SRSS and combination operands are authored (§6.2).
These are mechanics inputs only: no code operating, design or occasional load
definition is implied, and the results carry no code-compliance claim.

The current viewport/editor contract represents camera, hover, selection,
drag, snap, view primitives, diagnostics, and command intents. Durable edits
should pass through application-service command boundaries rather than bypass
schema, unit, provenance, privacy, diagnostic, report, or human-review controls.

#### Hydrostatic test workflow

A load case's hydrostatic `test_condition` solves on EX; a pressure-free
document refuses it (`LOAD_CASE_TEST_CONDITION_PRESSURE_FREE`). The workflow is
to enter the test pressure in the case's pressure regions, declare the test and
choose the held-support behavior (`set_load_case_test_condition`), select the
test contents (`set_load_case_condition_use` with `contents_density` alone),
generate and review the case's weight with entered gravity, save and reopen,
solve, and inspect the test-marked case. Until the case states a pressure
region, selects its contents and carries a generated self-weight for them to
enter, the solve refuses it by name (`LOAD_CASE_TEST_PRESSURE_REGION_REQUIRED`,
`LOAD_CASE_TEST_CONTENTS_UNSELECTED`, `LOAD_CASE_TEST_SELF_WEIGHT_MISSING`).
Pressure is the user's value; no test factor or fluid density is supplied. The
selected contents density replaces the sections' contents in the case's
generated self-weight, once, and implies no hydrostatic pressure head; ordinary
and test contents share one resolver, and generated weight must preserve its
selected source when a new case is created or inspection uses a scratch case.
In the desktop the test case is set up in the Loads stage. The case's own
weight comes from Plan self-weight loads, which creates a case for the weight
and generates into no existing case, so the test case starts there. Then, with
the case chosen: in Pressure, its regions at the test pressure; in Hydrostatic
test, tick Hydrostatic test case and choose the supports held during the test;
in Conditions, choose the test contents from a condition that states a contents
density; on a load and reference-state document, list each generated weight
load among the case's load sources in Reference state. Each change is checked
by the operation engine, queued, reviewed and applied, and Undo restores the
document before it. Under the Hydrostatic test section, "Model check findings
for this case" lists the model checks' findings that name the case, each with
the engine's code and its own message, and says when the report lists blocking
findings that do not name the case, omits findings, or cannot be read, or when a
later run of the checks did not complete. After a solve, the Results stage names the case as a hydrostatic test case in the case
selector, the Case column and the headline values, and states under the case
selector the supports held and the contents condition used.

A held spring or constant-effort device is replaced at zero displacement from
the authored installed geometry; both its stiffness and force/preload law are
suppressed, and its reaction keeps the original support identity. Plant
coordinates and a preceding operating displacement do not define that zero.
PF test cases remain refused, a combination with a test case among its operands
is withheld (`COMBINATION_HYDROSTATIC_TEST_WITHHELD`) until its meaning is
defined, and the legacy hydrotest pressure primitive remains refused with
pressure regions as the authored alternative. Held devices solve: the reference
system's RS-HYD holds its two variable springs and its constant-effort support.
A held test case beside static seismic cases in one saved document is not yet
shown (DEL-05-01). The mechanics,
source-context and future connected verification contract is in the
[DEL-05-01 scope](../../execution/PKG-05/DEL-05-01/ScopeOfWork.md).

### 6.2 Load combinations: absolute sums, SRSS and combinations of combinations

A combination is a row operation over solved results; it never adds a solve. Model
document 0.9.0 has five bases (DEL-05-02;
theory note `docs/theory/load_combinations.md`):

| Basis | Inputs | Each published row |
|---|---|---|
| `mechanics` | terms (factor and operand) | Σ fᵢ·xᵢ, signed |
| `result_state_subtraction` | `minuend_id`, `subtrahend_id` | x_m − x_s, signed; not an equilibrium state |
| `range_envelope` | `operand_ids`, `mode` | the selected operand row; not one state |
| `absolute_sum` | terms | Σ \|fᵢ·xᵢ\|, unsigned |
| `srss` | terms | √Σ (fᵢ·xᵢ)², unsigned |

**Inputs.** A term names exactly one of `load_case` and `combination`, with a
finite factor; no operand may repeat. A subtraction's or envelope's id names the
load case when one has that id, and a combination otherwise; to name a combination
that shares a load case's id, use a term's `combination`. Combinations may name
combinations declared later in the list, but never in a cycle
(`LOAD_COMBINATION_OPERAND_CYCLE`). A declared operating comparison
(`difference_basis`) names load cases only.

**Declared operating minus sustained difference.** On a model without a pressure
contract, a `result_state_subtraction` may set `difference_basis` to
`operating_minus_sustained` (the minuend is the operating case, the subtrahend the
sustained case). Its rows are the same signed difference as a plain subtraction,
labelled "operating minus sustained difference", with each case at its own solved
support state; it is not an equilibrium state and makes no claim that it is an
expansion range (that meaning is your rule pack's). It is withheld, with a
warning, when the sustained case has a primitive load the operating case lacks
(compared by category, target, direction, dimension, value and unit; ids are
ignored; each counts once: `EXPANSION_BASIS_SUSTAINED_NOT_IN_OPERATING`), or when
the two cases use different modulus bases (`EXPANSION_BASIS_MODULUS_MIXED`).
With `subtrahend_support_state: minuend_final` the subtrahend is solved with the
operating case's support status held (a held-constraint comparison, disclosed when a
held support would need a reaction it cannot supply), and the exact route refuses
the member. A result reader given the document without its model checks
the verdict against the two load multisets the document states, which shows the
document is consistent with itself but cannot show it is true to its model; give
the reader the model to check that.

**Method.** The absolute sum is the exact sum of |factor × value|, rounded once.
The SRSS rounds each factor × value once and takes the correctly rounded square
root of the exact sum of their squares. Both are unsigned, never −0.0, and do not
depend on term order. A value outside the binary64 range is withheld by name
(`LOAD_COMBINATION_ROW_WITHHELD`, "load-case algebra refused"). Displacement and
support-force and -moment magnitudes are the norm of the combination's own
components: for an SRSS that is the SRSS of the operands' magnitudes; for an
absolute sum it bounds every signed combination's magnitude from above. Support
groups publish whole or not at all. Combinations are evaluated in dependency order
(earliest in the list first among those ready), and the results follow that order.

**Assumptions and gates.** A combination counts each fixed load (a consuming
constant-effort support's force, a connector's or tie rod's installed reference)
κ times, its fixed-load count, computed exactly from the operand tree:
- a `mechanics` combination in such a model publishes only when κ is within 2⁻⁴⁶
  of 1 (`CONSTANT_EFFORT_COMBINATION_REQUIRES_SOLVE` or
  `COMBINATION_INSTALLED_REFERENCE_REQUIRES_SOLVE` otherwise; an operand with an
  undefined κ withholds it too);
- an absolute sum or SRSS in such a model publishes only when every operand's κ is
  exactly 0 (`CONSTANT_EFFORT_UNSIGNED_COMBINATION_OPERAND`,
  `INSTALLED_REFERENCE_UNSIGNED_COMBINATION_OPERAND`). Author each seismic
  operand as a difference, (base + EQx) − base, which has κ = 0;
- every load case a combination reaches must share one modulus basis (and, on the
  exact route, one resolved stiffness);
- in a model with nonlinear supports a `mechanics` combination is withheld
  (`NONLINEAR_COMBINATION_REQUIRES_SOLVE`) unless it is one solved load case with
  factor exactly 1 plus one or more combinations with κ exactly 0 (for example
  sustained + SRSS of differences). Its rows say "a solved state plus derived
  differences or bounds; not an equilibrium state", and each operand's standing is
  recorded;
- a combination naming a withheld combination is withheld whole
  (`LOAD_COMBINATION_OPERAND_WITHHELD`).

**Limitations.** Combination rows are derived inspection results: they carry no
numerical check of their own and never enter headlines, maxima or numerical
eligibility. Unsigned rows carry no sign or direction. The desktop shows them in the
Results table, the navigator and the support and displacement summaries labelled
"absolute sum, unsigned" or "SRSS, unsigned", keeps them out of maxima and minima,
and never draws them as a deformed shape or a colour state. The retained routes and
the CAEPIPE SI writer decline these bases and combination operands by name. The
load manager's editors for them are later work. Which combinations a design code
requires, with which factors, is your rule-pack data: SWBPIPE forms the
combinations you author and does not determine code compliance.

**Runs recorded before this change.** This change restated the pressure-free
combination limitation, so a pressure-free (or retained) result recorded or saved
before it names the earlier text. Such a run keeps its existing read and compare
behaviour: it opens as a historical run, read against the exact earlier table it
recorded, and nothing in it is migrated or rewritten. It stays historical; solve
again for a current result. A result carrying the earlier text is not accepted as
a new result anywhere else.

## 7. Solving Mechanics And Reading Status

A mechanics solve starts from a validated analytical model and explicit loads.
Current solver surfaces cover frame-kernel mechanics, straight-pipe element
adaptation, support/restraint behavior, nonlinear support active-state
classification, load application, load-case algebra, stress recovery, and
diagnostics.

Use the status vocabulary exactly:

| Status | User-facing meaning |
|---|---|
| `MODEL_INCOMPLETE` | Required physical data for solving is missing. Fix the model or preserve the finding. |
| `MECHANICS_SOLVED` | Numerical mechanics completed for the stated model and evidence set. It does not mean a user rule check is complete. |
| `RULE_INPUTS_INCOMPLETE` | Mechanics may be solved, but a rule pack lacks required user/code data, provenance, or private inputs. |
| `USER_RULE_CHECKED` | A user-defined rule pack evaluated available results and inputs. |
| `USER_RULE_FAILED` | A user-defined rule pack produced at least one failing result. |
| `HUMAN_REVIEW_REQUIRED` | Professional use still requires competent human review. |
| `HUMAN_APPROVED_FOR_PROJECT` | Reserved for an external human acceptance record bound to the exact reviewed hashes and scope. It is not emitted by the solver or rule-pack evaluator. |

**The two solver modes.** A solve runs in the sparse interactive mode or the dense scrutiny mode. The sparse mode is the default; the dense mode is its parity path, the same model solved a second way. The dense mode costs much more as the model grows: on the reference rack one pass of a nonlinear solve took about 0.6 s at 100 nodes, 6 s at 200 and 68 s at 400 in the dense mode, against about 0.02, 0.07 and 0.19 s in the sparse mode (measured on one machine under other load, in single runs; each right to within a factor of about two). A model with nonlinear supports takes several passes. One in which two or more nonlinear supports act at one node in one direction, and that has not settled by the twelfth pass, is walked, from a repeat or at the latest from the twelfth pass, for up to four passes per nonlinear support of the load case (every nonlinear support counts, whether or not it shares a direction) before it is refused, which at 400 nodes (40 nonlinear supports) comes to about 3 hours in the dense mode and about 30 s in the sparse mode. Each load case is solved, and walked, on its own. Another start, entered as a support's Initial state, may settle (the ordinary start is given below). For a model of a few hundred nodes, solve in the sparse mode. A running solve can be cancelled (Cancel preview). See [LIM-048](../RELEASE_LIMITATIONS_v1.0.md#lim-048--supports-that-share-a-degree-of-freedom-states-not-confirmed-shares-by-convention).

**Nonlinear supports that share a direction.** Two or more nonlinear supports
may act at one node in one direction, as a shoe with friction beside a guide, or
the two gaps of a two-sided clearance. Each is solved and published on its own
force: a sliding friction support carries its coefficient times its normal
against its slip, the support that holds the pipe there carries the rest, and an
open or released support carries zero. A sliding force is accepted as the law's
within the larger of one part in a billion of the largest load, reaction or
friction capacity in the case and one hundredth of the support's own capacity,
whatever the model's conditioning: that allowance exists to refuse a grossly wrong
force and is looser than the solve's own agreement, which on a well-conditioned
model is about 1e-14 of the capacity and grows beside a stiff part: on the arrangements
tried it reached about 1.6e-4 beside a fitting 5 mm long and about 2e-3 beside one
2 mm long, the shortest the engine solved. On the pressure-free route a support
whose own record also rigidly holds a direction that a spring or hanger acts on
publishes its state and its movement but none of its loads, its reaction included,
and a warning names it: read
its load on the exact route, or enter that rigid restraint as a record of its
own at the node. A solve is published only when it has
ended in a state that each support's law accepts, with the forces at the node in
balance with the pipe and any spring there; the supports that share the direction
are checked against their law once more before anything is published, on both
routes. A case that does not end so is refused. Then, before anything is
published, every case with nonlinear supports, sharing a direction or not, is
checked against the support laws by a statement of them written apart from the
solver: a case whose published supports break a law, or whose forces at a node
do not balance, is refused with `NONLINEAR_SUPPORT_LAW_UNMET`, and nothing of
the document is published. Its message names the load case, the first support
and the law it breaks, and says how many more findings there are. This refusal
means that SWBPIPE's own result failed its check: it is a fault in SWBPIPE, not
in the model, and no model is known to produce it. Keep the message with the
model and report it. Where the case is the held-status operand of a combination,
the combination is withheld instead (`HELD_STATUS_SOLVE_FAILED`, whose message
carries the finding) and the document's own cases are published. From
the ordinary start (a gap open, a one-way or lift-off support bearing, a
friction support sticking), the arrangements the product is tested on solve:
lines of two to six guides with or without friction, a rest with a hold-down, a
line stop among guides, and shoes on rests. Another arrangement or another start
may not end; it is then refused, with `NONLINEAR_SUPPORT_NONCONVERGENCE`, and is
never published wrong. Try another start; where the pipe may rest exactly at a stop or at the edge of a shoe's
grip, change the load or the support's gap by a small amount and solve again. On one arrangement a gap entered closed beside a shoe entered
sliding was refused at every load up to 2,750 N short of the stop, where the ordinary
start settled: enter the ordinary start. Where the pipe comes to rest exactly at a stop, every start
may be refused this way. On the one example tried (a 1 m cantilever with a spring,
a 1 mm gap and a friction shoe at its tip), the refusals fell at the exact load and
at loads up to five units above it in its last digit, varying with route and mode,
and the loads one unit below it and two, six and seven units above it settled on
both routes and in both modes. Beside a stiff part, where a friction support's normal
is derived from another support, the window is wider: on the one stiff arrangement
tried (a shoe whose normal comes from a rest, beside a 5 mm fitting, with a 50 mm
gap), isolated loads up to about 1.6 N past the load at which the pipe just reaches
the stop, about one six-thousandth of the shoe's capacity, were refused this way from
every start on both routes in the sparse mode, and up to about 1.1 N in the dense
mode; the loads between them and every load tried more than 2 N past settled.
Where supports hold the pipe together at one position (a
stop of zero clearance beside friction, or two friction supports both holding),
statics does not decide how they share the load: the solve says so in the
warning `NONLINEAR_SUPPORT_SHARES_NOT_DETERMINED`, which gives the ranges of the
first three holders, says how many it does not list, and states the convention
used for the published rows; each holder's own range is on its reaction row. On
a result with combinations the product's readers do not yet check that warning,
so the Diagnostics panel and the report quote it under the label "Supplied
diagnostic text, unverified (not a combination certificate statement)". At such a node the loads are the solve's own
and the product has not confirmed the support states there, so the case's
numerical standing is short of checks passed.

Solver diagnostics should distinguish singular or invalid topology/restraints,
numeric invalidity, conditioning, nonconvergence, unsupported solver settings,
and unresolved `TBD` decisions. Production sparse solver selection, release
tolerances, final result-envelope integration details, and full solve UX remain
`TBD` where not already accepted.

### 7.1 Hanger sizing on both routes, in the desktop and the headless runner

Hanger sizing chooses variable spring hangers and constant-effort supports for the
supports you name. It selects records of your own private hanger library by the tests
you enter. A result establishes neither a hanger's suitability for a service nor code
compliance, and inherits every premise of the solves it uses. It sizes a model on the
pressure-free route and on the exact pressure route (a model with a
`pressure_contract`), load/reference-state documents included. The method, its
assumptions and its limitations are in the
[hanger sizing theory note](../theory/hanger_sizing.md); this section describes how to
use it. The governing scope is DEL-04-11 (`execution/PKG-04/DEL-04-11/ScopeOfWork.md`).

Sizing never changes your model. Every solve it runs uses a copy of the model that is
never saved, and a result is not saved or recorded as an analysis run. The model
changes only when you apply a run's selections and accept the batch (below).

#### The request

In the desktop, **Size hangers** sits beside the model. It starts empty in every
project: you choose the library from your stored hanger libraries, and enter every
other input. In the headless runner the same inputs are the members of the sizing
request. Nothing is defaulted on either entry, and each member must be present even
when it is an empty list:

| Input (runner member) | What you state |
|---|---|
| The hanger library (`library`) | One stored, private hanger library (`schemas/hanger.schema.yaml`, format `1.0.0` or `1.1.0`) that passes the library import boundary and carries a `hanger_library.library_id`. Only a `1.1.0` record with a `working_load_range` can be selected. |
| Candidates (`candidates`) | A non-empty list of supports of your model, each once, each with a family policy: `variable` (variable spring records only), `constant` (constant-effort records only) or `variable_else_constant` (constant-effort records only when no variable record fits). |
| Weight case (`weight_case`) | The load case whose reactions give each candidate's hot-load basis W. Every load it carries enters W. |
| Support state of W (`weight_support_state`) | Only `own_solve`, the weight case's own converged state, is admitted; the desktop shows it as a fixed fact. |
| Design operating case (`design_operating_case`) | The operating load case in which a hot-designed spring carries W. |
| Further operating cases (`check_operating_cases`) | Further operating load cases checked against the same setting; may be empty. |
| Load design (`method.load_design`) | `hot` or `cold`. |
| Variation reference (`method.variation_reference`) | `operating_load` (each case's load) or `design_load` (W). |
| Variation limit (`method.variation_limit`) | The largest variation you accept, a positive finite ratio. |
| Travel allowance (`method.travel_allowance_m`) | A length in metres, at least zero, added at each end of the travel span. |
| Selection rule (`method.selection_rule`) | `smallest_capacity` or `least_variation`. |
| Solver mode (`solver_mode`) | `sparse_interactive` or `dense_scrutiny`; every solve of the run uses it. |

Each named case must be a load case of the model, not a combination, without a test
condition, and named in one role only. A candidate must meet the candidate rules of the
[theory note](../theory/hanger_sizing.md#candidates). In short, it must act on one
translational DOF, its record must carry no direction, it must have no other support on its
node and DOF, and it must not be referenced by another model object. On a load/reference-state document
it must also be active and unmoved in every named case.

**The headless runner.** Build `openpipestress-runner` as the
[headless runner reproduction guide](../validation_manual/headless_runner_reproduction.md)
describes. Its input is one JSON document with exactly three members:

```json
{"request": {"model": …, "materials": […]}, "sizing": <sizing request>, "library": <hanger library>}
```

`request` is the solve request, whose hash identifies the exact model and materials
sized. The runner prints a local-private control record whose `payload` is the result
document. Without `--explicit-local-private-intent` the payload is blocked (`null`,
with one `LOCAL_PRIVATE_INTENT_REQUIRED` finding) and nothing is written to
`--output`. The input can be given on standard input (`--input -`, or no `--input`).

| Exit status | Meaning |
|---|---|
| 0 | Sized, with the local-private flag given. |
| 1 | Refused, or blocked because the flag was not given. A refused document is still written to `--output` when the flag is given. |
| 2 | No document is formed: an unsupported argument, `--solver-mode` (the request's `solver_mode` is the only source of the mode), an input file that cannot be read, or an input over 64 MiB (`HANGER_SIZING_INPUT_TOO_LARGE`, on standard error). |

```bash
openpipestress-runner size-hangers \
  --input fixtures/results/hanger_sizing_input_two_span.json \
  --output two_span_result.json \
  --explicit-local-private-intent
```

This invented example exits 0 and its payload equals
`fixtures/results/hanger_sizing_result_two_span.json`. The exact-route examples
`fixtures/results/hanger_sizing_input_ex_pressurised.json` and
`hanger_sizing_input_ex_riser.json` are sized the same way.

#### The hanger table and its basis

A result document is `sized` (the algorithm completed) or `refused`. `sized` is not an
engineering acceptance and does not mean that every candidate has a record. In the
desktop the table and its basis are shown beside the request, and each table exports
to CSV.

- **The table** has one row per candidate. Each row gives:
  - the outcome (`selected`, `selected_by_fallback` or `no_record_fits`) and the
    selected record;
  - the hot-load basis W;
  - for a variable record, the installed setting F_cold (at the drawn position) and,
    labelled separately, the cold-condition load F_C, with each operating case's
    position, load and variation;
  - for a constant record, its load;
  - the travel span, the required travel and the governing cases;
  - the verified values, with any fit test the verified values fail;
  - for a candidate with no fit or a fallback, the count of records failing each test.

  A detail view lists each record with the first test it fails.
- **The basis** states every request input, the library id and hash, the solve
  request's hash, the **route** the solves ran on (`pressure_free` or
  `exact_pressure`), each named case's role, load categories and use of an
  operating-condition set, and the installation assumption.
- **The verification standing** is `unconditional` when every candidate has a
  selection. It is `conditional` when some candidate has no fit: the verification
  then assumed that candidate carries a force equal to its hot-load basis, which
  applying the selected records alone does not reproduce.
- **Disclosures** name nonlinear supports whose state differs between the weight solve
  and the design operating solve (`HANGER_SIZING_SUPPORT_STATE_DIFFERS`) or the
  cold-condition solve (`HANGER_SIZING_COLD_REFERENCE_STATE_DIFFERS`); judge whether W
  is representative when either appears.
  They also name, by solve label (such as `S_O1`), each derived solve whose
  standing is not `solver_checks_passed`, with its standing
  (`HANGER_SIZING_DERIVED_SOLVE_INTEGRITY`), and each solve whose displacement
  correction was unavailable, with the solver's own message
  (`DISPLACEMENT_CORRECTION_UNAVAILABLE`). Values taken from that solve carry its
  standing.
- **Integrity bound.** `solver_checks_passed` means only that the solver's own
  checks found nothing against a solve; it is not a verified error bound, and the
  desktop shows and exports it with the sentence that the checks do not measure the
  error.
  SWBPIPE does not verify that bound, so every sized result, the panel and each
  CSV row state `integrity_bound` as `not_verified`
  (`inverse_norm_bound_not_verified`, LIM-026).
- **Each derived solve.** The derived-solves table and its CSV show each solve's
  standing (`solver_checks_passed`, or the non-passing token its disclosure names)
  and its support-state confirmation: the solver's report of whether the converged
  support state was established, with the solver's quoted reason where it gives one,
  or not applicable for a solve without nonlinear supports. An established state is
  the solver's report, not an independently verified confirmation, and never stands
  beside the solve's displacement-correction-unavailable disclosure: the solver
  withdraws its confirmation when the correction fails. The desktop shows and exports
  nothing of a result whose bound, standing or confirmation is outside these values
  or disagrees with its disclosures, whose solve labels repeat, whose integrity
  disclosures are not sizing's own message for exactly one of its solves each, whose
  correction-unavailable disclosures do not each name one of its solves once with a
  message, or that states an established state beside a correction-unavailable
  disclosure; it says the result could not be displayed.
- **CSV provenance.** Each export records the result hash and analysis route of the
  document as the panel read it when it formed the view, never the document as it
  stands when you export.
- **Standings.** The desktop shows the product reader's standings for the document it
  shows: closure, binding, arithmetic consistent with the published positions and
  derivation. None of them states that the mechanics are verified.

A result names records of your private library, so the whole document is
local-private output. Keep it out of public locations (§3.2).

#### Refusals

A refused document has no table. Each refusal gives a code, the objects it names and a
message. The checks run in stages, and each stage lists every finding together, so fix
every finding listed and run again.

| Code | Cause | What to do |
|---|---|---|
| `HANGER_SIZING_INPUT_NOT_ADMITTED` | The input is not JSON, repeats a key, or holds a number outside the canonical profile. `names` gives the kind and the path; the value is never quoted. The document's `route` is then `null`, since no model was read. | Correct the input at that path. |
| `HANGER_SIZING_INPUT_SHAPE_INVALID` | The input is not exactly `{request: {model, materials}, sizing, library}`; an absent library is `HANGER_SIZING_LIBRARY_REQUIRED` instead. | Add the missing members and remove any others named. |
| `HANGER_SIZING_LIBRARY_REQUIRED` | No hanger library is supplied. | Supply your library. |
| `HANGER_SIZING_WEIGHT_CASE_REQUIRED`, `_DESIGN_OPERATING_CASE_REQUIRED`, `_CHECK_OPERATING_CASES_REQUIRED`, `_FAMILY_POLICY_REQUIRED`, `_LOAD_DESIGN_REQUIRED`, `_VARIATION_REFERENCE_REQUIRED`, `_VARIATION_LIMIT_REQUIRED`, `_TRAVEL_ALLOWANCE_REQUIRED`, `_SELECTION_RULE_REQUIRED`, `_SOLVER_MODE_REQUIRED` (each prefixed `HANGER_SIZING`) | The named input is absent; `names` gives its path. A candidate without a family policy is named by its path in `candidates`. | Enter that input. The further operating cases are stated as a list even when it is empty, and the travel allowance even when it is zero. |
| `HANGER_SIZING_LIBRARY_NOT_ADMITTED` | The library fails the import boundary or carries no `library_id`. | Correct the library document. |
| `HANGER_SIZING_REQUEST_INVALID` | A request member is unknown, or present with a value of the wrong kind or not among the allowed values, where no code of its own applies. `names` gives each path. | Give each named member an allowed value, or remove an unknown one. |
| `HANGER_SIZING_VARIATION_LIMIT_INVALID`, `HANGER_SIZING_TRAVEL_ALLOWANCE_INVALID` | The limit is not a positive finite ratio, or the allowance is negative or not finite. | Enter a valid value. |
| `HANGER_SIZING_CASE_UNKNOWN`, `HANGER_SIZING_TEST_CASE_UNSUPPORTED`, `HANGER_SIZING_CASE_ROLES_OVERLAP` | A named case is not a load case, carries a test condition, or is named in two roles. | Name each load case once, without test-condition cases. |
| `HANGER_SIZING_CANDIDATES_REQUIRED`, `HANGER_SIZING_CANDIDATE_UNKNOWN`, `_DUPLICATE` | No candidate (absent or an empty list), a support that does not exist, or one named twice. | Name each candidate support of the model once. |
| `HANGER_SIZING_CANDIDATE_DOF_UNSUPPORTED`, `_SKEW_UNSUPPORTED`, `_FAMILY_UNSUPPORTED`, `_DOF_SHARED`, `_REFERENCED` | The support does not meet a candidate rule. | Correct the support in the model, or remove it from the candidates. |
| `HANGER_SIZING_CANDIDATE_MOVED` | On a load/reference-state document, the candidate's state in a named case is not exactly one active state without boundary motion, base motion or device reference. A standing limitation ([LIM-008](../RELEASE_LIMITATIONS_v1.0.md#lim-008--an-inactive-locked-or-device-referenced-hanger-location-is-not-sized); for a moving attachment, [LIM-061](../RELEASE_LIMITATIONS_v1.0.md#lim-061--a-hanger-whose-attachment-moves-in-a-named-case-is-not-sized)). | Give the candidate one ordinary state in every named case, or remove it from the candidates. |
| `HANGER_SIZING_WEIGHT_SUPPORT_STATE_REQUIRED`, `HANGER_SIZING_WEIGHT_SUPPORT_STATE_UNSUPPORTED` | The support state W is formed in is absent, or is not `own_solve`. W is formed only in the weight case's own state, a standing limitation ([LIM-009](../RELEASE_LIMITATIONS_v1.0.md#lim-009--the-hot-load-basis-is-formed-only-in-the-weight-cases-own-support-state)). | State `own_solve`; the desktop sets it for you. |
| `HANGER_SIZING_ID_COLLISION` | The model already uses an id `load:hanger-sizing:<support>`, which sizing reserves. | Rename the model object. |
| `HANGER_SIZING_LOAD_NOT_POSITIVE` | A candidate's hot-load basis W is not positive along its DOF; every such candidate is named. | Remove the named candidates and run again. |
| `HANGER_SIZING_DERIVED_SOLVE_FAILED` | Source admission was refused, or one of the run's solves was refused, published a blocking diagnostic or lacked a needed result. `names` gives `source` for the check before projection, or the solve (such as `S_W`); the message carries the product's own diagnostic codes and affected objects. | Read the diagnostics and correct the model or the candidates. |

#### Applying a run's selections in the desktop

Applying is your act. Beside a sized result, **Apply every selection of this run**
prepares one batch that writes, into each support with a selection, the record your
tests selected and the loads the run sized, with a source note naming the run, the
library and the record. A support with no fit is left as it is. The supports of a run
were sized together, so a run with two or more selections is applied whole; a run with
one selection can also be applied from that candidate's row. The batch goes to the
operation review, changes the model only when you accept it there, and one undo
restores the model as it was.

A selection is offered only while the model and the stored library are the ones the
result binds. If either has changed, or the library is no longer stored, the desktop
says so and offers nothing: size again. A stored or imported batch that writes a sized
hanger selection is refused when you register it ("This batch applies a sized hanger
selection and can only be applied from its sizing result; size and apply again"); make
the selection again from a sizing result.

One present condition applies to an applied model: a model with an applied hanger
selection cannot be released as a shareable report package
(`REPORT-USER-RELEASE-LIBRARY-REFERENCED`); its local private report is unaffected.

The solve of an applied model applies each variable spring's entered cold load as a
constant force on the pipe along its line of action, by the law the sizing uses
(F_cold − k·u, u along that line), in every case that does not hold the spring, and
publishes it as the spring's applied-load row. The line of action is the record's
direction, the way the hanger pushes the pipe ({0, 0, −1} pushes it along −Z), or the
positive axis of its stiffness DOF where the record has none. An inclined hanger is
solved where a skewed restraint is (LIM-054), and a hanger whose record carries a
direction is not sized (LIM-063).

Engineering judgement on the inputs, the cases, the library and the result remains
yours, and competent human review is required before professional reliance (§1).

### 7.2 Modal analysis with the headless runner (experimental)

Modal analysis computes the natural frequencies and mode shapes of your model,
with the mass each mode carries. Today it runs only from the command line,
through `openpipestress-runner modal`, and **only as an experiment**. Every
result document states `admission.status: experimental` and
`public_engineering_result: false`. A modal result is not yet an engineering
result you can issue, and SWBPIPE does not present it as one. The desktop app
does not offer modal analysis yet. The method is explained in the
[modal analysis theory note](../theory/modal_analysis.md), and the governing
scope is DEL-04-09 (`execution/PKG-04/DEL-04-09/ScopeOfWork.md`).

**Why experimental.** The method's thresholds and parameters have selected
values, and every document states that as its parameter standing
(`parameter_standing: selected`, `parameter_label: selected_a1_a2_a3_criteria`).
That is separate from the result standing. DEL-04-09's admission conditions for
an engineering result are not met: the calibrated input class and its
allocation, stopping and publication protections are not established, and
production caps remain unset. The existing command runs without an internal
weighted-work budget and remains experimental. It applies the dense memory
guard, every request/model refusal and the integrity checks. The resource
policy promises neither a completion time nor a process-memory bound; it does
not weaken the numerical checks.

**The input.** The input is one JSON object, the modal request, which the
command passes to the product's modal entry unchanged:

```json
{"model": …, "materials": […], "mode_count": 6, "frequency_cutoff": {"value": 40, "unit": "Hz"}, …}
```

| Member | What you state |
|---|---|
| `model`, `materials` | Your model document and its materials, as for a solve. |
| `mode_count`, `frequency_cutoff` | The extraction bound: a positive mode count, a positive frequency with its unit, or both. At least one is required (`MODAL_EXTRACTION_BOUND_REQUIRED`). The result reports the lowest modes up to whichever bound stops first; the cut-off is inclusive, and a cluster cut by the bound is completed and disclosed. |
| `state_case` | The load case whose solved state defines the modal model. It is required when the document is a load/reference-state document or the model has a nonlinear support (`MODAL_STATE_CASE_REQUIRED`). The case is solved in the same run. Its moduli, contents density, nonlinear-support states and restraints define the stiffness and mass. |
| `modulus_basis_ref`, `modulus_basis_temperature` | Without a state case, the modulus basis, as for a solve. With a state case they are refused (`MODAL_MODULUS_BASIS_CONFLICT`). |
| `weight_to_mass_acceleration` | A positive acceleration with its unit. It is required when a component's weight enters the mass (`MODAL_WEIGHT_ACCELERATION_REQUIRED`), and it must equal the acceleration of any applied component-weight primitive exactly (`MODAL_WEIGHT_ACCELERATION_MISMATCH`). |
| `include_dynamic_only_restraints` | Recorded with the result; no support family admitted today uses it. |

Nothing is defaulted. The runner adds no bound, state case, modulus basis or
acceleration, and a request without a required member is refused by name.

**Running it.**

```bash
openpipestress-runner modal \
  --input fixtures/results/modal_cantilever_below_cutoff.request.json \
  --output cantilever_modal.json \
  --explicit-local-private-intent
```

The output is the runner's local-private control record. Its `payload` is the
modal document, unchanged. The exit status is 0 when the document is `solved`
and 1 when it is `refused`. Status 2 means the input was unusable and no
document was formed: not JSON, or outside the checked canonical profile (for
example a duplicate member), or an argument the command does not take, such as
`--solver-mode`.

**Privacy.** The whole document is local-private output, because it binds and
states values derived from your model. Without `--explicit-local-private-intent`
the run exits 1. It prints one blocking decision at `$`, with `"payload": null`
and none of the document's content, digests or identifiers, and writes no
file. With the flag the document is printed, and written to `--output` if you
name one, with one warning. A document saved through `--output` keeps its
experimental stamp. It is not an analysis run, a released report or a
mechanics export: the command records nothing in a project, and a modal result
is run again when you need it.

**Reading the document.** Check that `status`, `binding.options` and
`binding.state_case` are what you asked for. A solved document then gives:

- `extraction`: which bound stopped the set, and any cluster extension;
- `tables.modes`: each mode's frequency (Hz), circular frequency (rad/s),
  period (s), generalized mass, normalization case and cluster;
- `tables.participation`: participation factors, effective masses (kg) and
  effective-mass fractions, with their cumulative sums, in X, Y and Z;
- `tables.mass_totals`: the model's mass by category and the free-DOF mass;
- `sturm`, `formation`, `orthogonality`: the integrity evidence, with each
  premise stated;
- `standing`: its `token` is `sensitive`, with the reasons, when a mode's
  residual or the orthogonality exceeded its threshold;
- `tables.disclosures` and `tables.diagnostics`: what was ignored,
  approximated or excluded, such as massless families, frozen sliding friction
  or ignored loads.

Mode shapes are normalized: a mode with translation has its largest
translation +1, and a mode with none (such as pure torsion) has its largest
rotation +1. That is a display convention, not a physical amplitude.
Frequencies and effective masses do not depend on it.

**Checking a document with the product reader.** `read modal-result` gives the
verdict of DEL-04-09's Rust reader, which shares no code with the producer.
Supply the document and the request it binds:

```bash
openpipestress-runner read modal-result --input reader_input.json
# reader_input.json: {"source": <the modal document>, "request": <the modal request>}
```

The outcome is `{"ok", "verdict"}`. `verdict` reports, for the document's
closure, its binding to the request you supplied, and each relation (mass,
normalization, participation, counts, clusters, Sturm, evidence, standing,
units), whether it `passed`, `failed`, was `unresolved`, is
`scoped_unsupported` or was `not_checked`. It also gives a `decision`, a
`validation` status (`fully_validated` or `not_fully_validated`) and
`public_admission`, which is always `disabled`. `ok` is true, with exit
status 0, when the decision is not `rejected`. That means only that the
document is readable and its checked relations do not contradict it. **It is
not numerical eligibility and not admission.** Without `request`, the binding
to your request and the model-derived mass are not checked; the document's
internal binding relations are still checked. The read is therefore
`not_fully_validated`. A document read against a request other than the one
it binds is rejected, with exit status 1. A refused document reads as
`refusal_consistent` when its refusals are well formed. The reader re-derives
relations; it does not re-run the eigen-solve.

**Limitations.**

- Experimental only. The admission conditions for an engineering result are
  open (above).
- Dense path only, under the dense memory guard. A model too large for it is
  refused.
- Timoshenko straight members are refused (`MODAL_TIMOSHENKO_MASS_UNSUPPORTED`).
  The exact-route pressure authoring default writes them, so select
  Euler–Bernoulli members explicitly if you need a modal result. That changes
  the straight-member theory in every analysis of the model
  (`docs/RELEASE_LIMITATIONS_v1.0.md` LIM-020).
- Realized bends use a thin curved-beam element whose application range is not
  established (LIM-021). A modal result inherits that.
- Skewed restraints are refused by the modal document
  (`MODAL_DOCUMENT_SKEW_RESTRAINT_UNSUPPORTED`).
- No damping and no pressure stiffening. Loads are ignored by the
  eigenproblem.
- No desktop modes table, mode-shape view, report section or CSV.

Numerical integrity does not establish physical correctness. A modal result
does not determine code compliance. Engineering judgement on the inputs, the
model and the result remains yours, and competent human review is required
before professional reliance (§1).

## 8. Running User Rule Checks

Rule checks are not built-in protected standards checks. They are user-defined
computations over solver results and user-supplied rule-pack data.

A rule-pack workflow should:

- load or reference a rule pack by identity, version, checksum, source notice,
  privacy class, redistribution status, and review state;
- check required inputs for value, unit, dimension, provenance, redistribution,
  and review status;
- evaluate only through the sandboxed, deterministic, unit-aware rule boundary;
- preserve missing-input and provenance findings instead of inserting defaults;
- report rule outcomes separately from mechanics solve status and human review.

The invented demonstration rule pack is a software example only. Replace it
with project-specific, lawfully supplied, reviewed private rule-pack content
before real project use.

## 9. Reviewing Results

The results-review structure should cover:

- displacements and rotations (a rotation is the cross-section's; in a straight member solved with shear deformation it is not the slope of the centreline);
- forces, moments, and reactions;
- stress components and stress summaries from open mechanics;
- user-rule ratios or findings where a user rule pack was supplied;
- units, dimensions, load case or combination basis, and result stations;
- diagnostics, warnings, assumptions, limitations, and unresolved `TBD`s;
- provenance and hash references for result and model basis.

Stress recovery in the public project covers open mechanics quantities. Code
category mappings, allowable comparisons, SIF/flexibility-factor data, owner
criteria, and project acceptability thresholds are user/rule-pack content, not
public defaults.

## 10. Reports And Audit Records

The desktop app renders a report only as a local private document, after the
local-private selection, for a pressure-free result or an exact-route result
that Export Result JSON admits, and the report package is saved locally for
the same results (see
[Current Desktop App](#current-desktop-app-010)). The table below is the
intended report content. The rendered report now carries rule-pack
references, user-rule check outcomes, software and solver versions, the
generation time and the analysis settings a verified run manifest binds;
it also records the provenance of materials, sections, components and supports and lists the library records the model references, with the library store's findings on them.

Reports are structured review artifacts. A report should include or reference:

| Report slot | Expected content |
|---|---|
| Software and solver basis | Software version or commit basis, solver version stamp, and schema versions where available. |
| Model and input manifest | Model hash, input manifest, load cases, combinations, units, and relevant assumptions. |
| Provenance summary | Material, section, component, rule-pack, owner-data, and source notes with review state. |
| Results | Displacements, rotations, forces, moments, reactions, stresses, and user-rule results where available. |
| Diagnostics and warnings | Missing data, unit issues, provenance warnings, nonlinear findings, IP-boundary warnings, and unresolved `TBD`s. |
| Rule-pack references | Rule-pack ID, version, checksum, source notice, public/private marker, completeness status, and redaction status. |
| Limitations and notices | Model scope, unsupported cases, validation status, data boundaries, and human-review-needed language. |

Public report templates and public examples must not embed protected standards
content, private rule-pack payloads, private project values, proprietary values,
or real secrets. A clean protected-content linter run is development review
evidence, not legal clearance.

## 11. Review Workflow

Before relying on a report or export, users should review:

1. Project identity, units, model scope, and privacy classification.
2. Geometry, supports/restraints, loads, combinations, and assumptions.
3. Material, section, component, owner, and rule-pack provenance.
4. Solve diagnostics, missing-data findings, nonlinear findings, and warnings.
5. User rule-pack required inputs, checksum, source notice, and outcomes.
6. Report manifest, hashes, limitations, unresolved `TBD`s, and redaction state.
7. External human review records, if any, with hash-bound scope and limitations.

Any changed model, rule pack, result, input manifest, or report basis invalidates
prior hash-bound human acceptance references for the changed content.

## 12. Export, Privacy, And Local Analysis

Export and sharing workflows are review-gated by default. Public/shared exports
should include only public metadata, invented public examples, or content with
documented redistribution rights and review disposition. Private values should
be redacted, omitted, or blocked according to export context and metadata.

Telemetry is off by default. SCA-004 adds explicit export-family surfaces for
native JSON packages, the export of a `.mbf` model batch file, optional
user-owned external-run evidence, stress-neutral CSV/JSON, conservative PCF, glTF review
geometry, stable ID maps, loss reports, and adapter SDK support. These exports
must remain deterministic, provenance-bearing, privacy-aware, and loss-reporting
where target limitations exist.

The desktop `.mbf` text is not yet a CAEPIPE model: it writes a placeholder
record subset (`UNIT`, `NODE`, `PIPE`, `SUPPORT`, `LOADCASE` lines) that CAEPIPE
does not import, so do not hand it to CAEPIPE. A real SI MBF writer for a pilot
subset exists in `core/handoff/caepipe_mbf/si_writer.py` for the developer
correlation pilot (DEL-17-05); the desktop
export does not use it yet.

Export evidence must not bundle commercial solvers, bypass licenses, reverse
engineer protected formats, or embed proprietary examples. Export packages are
handoff evidence for external validation, not a validation outcome; validation
occurs in the user's accepted professional tools. Public API transport, endpoint
syntax, target field coverage, source confirmations, plugin loader mechanics,
redaction workflow details, and local FEA handoff package format remain `TBD`
unless a later accepted deliverable resolves them.

Units in the PCF, `.mbf` and local FEA exports:

- **Missing project unit.** An export refuses by name when a project unit it
  writes is missing, and offers no download:
  - `.mbf`: length, force or temperature (`MBF-PROJECT-UNIT-MISSING`);
  - PCF: length (`PCF-PROJECT-UNIT-MISSING`);
  - local FEA: length, temperature, or force or stress where no result row of
    that kind is referenced (`LOCAL-FEA-PROJECT-UNIT-MISSING`).

  Set the key in Project units on the Project page. A missing length in a model
  with nodes cannot be set; re-author the model.
- **Lengths in millimetres.** PCF and `.mbf` lengths convert exactly to
  millimetres from `m`, `mm`, `in` (25.4 mm) and `ft` (304.8 mm). Node
  coordinates convert from the project length unit. PCF OD and wall thickness
  convert from their own units.
  - A unit without a routine exact conversion is refused by name:
    `MBF-LENGTH-UNIT-UNSUPPORTED` or `PCF-LENGTH-UNIT-UNSUPPORTED`.
  - So is a value that is not finite: `MBF-LENGTH-OUT-OF-RANGE` or
    `PCF-LENGTH-OUT-OF-RANGE`.
  - In either case the download is withheld.
- **Local FEA result units.** The local FEA handoff declares its stress and
  force units from the result rows they label. The governing stress maximum
  sets the stress unit; in the demo, that is `Pa`. It refers only to rows in
  that unit, and converts none.
  - A row in another unit is left out and named in a
    `LOCAL-FEA-RESULT-ROW-UNIT-OMITTED` warning. Read that row from the result
    in its own unit.
  - If no row governs and the rows disagree, the handoff is refused
    (`LOCAL-FEA-RESULT-UNIT-INCONSISTENT`).

Local shell/solid FEA is a specialized handoff path, not the default global
analysis method. Handoff packages should preserve units, provenance, target
mapping, unsupported-behavior findings, diagnostics, report boundaries, privacy
classification, and limitations.

## 13. Troubleshooting And Warnings

Use warnings to preserve uncertainty:

| Warning or finding | Typical cause | User response |
|---|---|---|
| `SOLVE_BLOCKING` | Required physical input is missing or invalid. | Add source-backed model data or keep the model in an incomplete state. |
| `RULE_CHECK_BLOCKING` | Mechanics can solve, but rule-pack data is missing. | Supply lawful private rule-pack inputs or record the rule check as incomplete. |
| `PROVENANCE_WARNING` | A value has missing or weak source evidence. | Add source, license/redistribution, contributor, and review information. |
| `ASSUMPTION_WARNING` | A user/model assumption needs review. | Record owner, scope, affected objects, downstream effect, and review state. |
| `NONLINEAR_WARNING` | Active-state or convergence uncertainty exists. | Review support definitions, load steps, convergence facts, and limitations. |
| `IP_BOUNDARY_WARNING` | Protected, proprietary, private, or unclear data may be in a public/report path. | Stop publication/export, quarantine if needed, and request human review. |

Warnings should be carried into reports and exports when they affect result
interpretation, rule-check readiness, privacy, or review.

## 14. Known Limitations And Current TBDs

The following remain explicit limitations or open decisions:

- the app refusals and gaps listed under
  [Current Desktop App](#current-desktop-app-010): reports only as local private
  documents, and the report JSON packet only for pressure-free results, no model states, run history or comparison, no rigid elements, no model export
  to a file, and no design-knowledge entry or constraint validation;
- hanger sizing results are not recorded as analysis runs (§7.1); a hanger
  whose record carries a direction is not sized (LIM-063), and an inclined hanger
  is solved only where a skewed restraint is (LIM-054);
- modal analysis only through the headless runner and only as an experimental
  result, not a public engineering result, on the dense path, with Timoshenko
  straight members and skewed restraints refused and no desktop view or
  report section (§7.2);
- publication of the v0.1 macOS Apple Silicon `.app` zip, which is the
  owner's act; the published location is still to be named (§3.1);
- exact dependency versions and an end-to-end run of a model authored in the
  app through solve, review, save and reopen;
- unmeasured per-kind and nonlinear-class tolerance entries, release-quality
  performance thresholds, and sparse-default hardening beyond bounded
  interactive preview/render evidence;
- canonical DEC-022 typed-AST rule grammar is fixed; a writable text syntax is
  deferred by DEC-037, while final evaluator/library integration and the
  private rule-pack storage workflow remain `TBD`;
- storage roots for platforms other than macOS (§3.2) and product/DB migration
  tooling; a portable project export or copy is not provided in v1.0
  (`docs/RELEASE_LIMITATIONS_v1.0.md` LIM-045);
- public API transport, endpoint syntax, plugin loader, and concrete
  target-field coverage for the accepted adapter/export families;
- target field coverage, source confirmations, stable-ID carriage, and loss
  taxonomy for export packages where not already accepted;
- final report styling/layout, deterministic hash-bound PDF policy, portable
  report-package replay, release-template integration, and redaction UX beyond
  the bounded export surface;
- local FEA handoff package format and external-tool execution behavior;
- activation of the accepted public sanitized-export GitHub Actions path,
  numeric coverage floors, and remaining maintainer policy details;
- a contributor legal instrument if external intake is later activated,
  legal-review authority, security contact, release-label vocabulary,
  human-acceptance workflow, and jurisdiction-specific professional-practice
  wording; external contribution intake remains closed and maintainer quorum
  and release authority are currently held by the sole human project
  authority.

Unknowns must remain `TBD` until resolved by the appropriate accepted
deliverable or human governance record.

## 15. Glossary

| Term | Meaning |
|---|---|
| Open Mechanics | Public mechanics implemented by the solver: geometry, stiffness, loads, stress recovery, units, diagnostics, and reports. |
| Protected Standards Data | Standards-body text, tables, figures, protected examples, copied code formulas, allowables, SIF/flexibility tables, and protected dimensional tables. |
| User-Supplied Code Data | Licensed or project-specific values, formulas, allowables, SIFs, flexibility factors, load combinations, owner requirements, and interpretations entered by the user. |
| Centerline Model | A 3D line-element representation of piping centerlines and components for global analysis. |
| Rotation | A rotation is the cross-section's; in a straight member solved with shear deformation it is not the slope of the centreline. |
| Rule-Pack Check | A user-defined expression or comparison applied to solver outputs and user-supplied inputs. |
| Export Package | A deterministic, provenance-bearing downstream package or sidecar set with explicit stable ID mapping, loss reporting, privacy metadata, diagnostics, and professional-boundary notices. |
| Diagnostic | A structured finding for missing data, units, provenance, solver state, rule readiness, IP boundary, privacy, report completeness, or unsupported behavior. |
| Provenance | Source, license or redistribution status, contributor certification, and review disposition for reliance-affecting data. |
| Human Acceptance Record | External hash-bound review record, if used. It is not emitted by the solver or rule-pack evaluator. |
