---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-10-09
package_id: PKG-10
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-208]
package_objective_refs: [OBJ-017]
---

# No second copy of the core in the window

## Purpose and Objective Traceability

The earlier version's window loads a copy of the core built for a browser
before it first draws, and asks it for answers the rest of the product gets
from the native side. This piece of work makes the native side give those
answers, the same answers the browser copy gave, and leaves the browser
builds. Its description in `Deliverables.csv`: "What the window computes
today with the browser build of the core (model hash, document check, number
display, derived shear modulus, condition preview, result readers) is
answered by the native side, and the browser builds are left."

The PRD does not carry "the second copy of the core made for a browser"
(`docs/PRD.md` §6, PRD/CON-10), and the decomposition leaves it "so each
responsibility has one part" (section 13, "One implementation").

The piece of work is DEL-10-09 in PKG-10 of the
[accepted decomposition](../../_Decomposition/DECOMPOSITION.md). It is in
phase 2, the thin path, and of size M (section 10).

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-208 | The rebuild adapts what the earlier version built that works; what the window asked of the browser copy moves to the native side, which already holds the code each answer comes from. DEL-03-01, DEL-05-02, DEL-07-01, DEL-10-01 and DEL-10-06 share the item. | OBJ-017: "What works in the earlier version is adapted, not started over. Each part the owner's accepted CON-10 account carries is moved with its history and serves its requirement. Nothing CON-10 excludes comes back." | PRD/CON-10; PRD/CON-07 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with these of this piece:

- **The browser copy of the core**: the three builds of earlier-version code
  for WebAssembly that `apps/desktop/scripts/build-wasm-engine.mjs` makes at
  `a47e75ffc9` (lines 81-84), each from a crate built both natively and for
  the browser (`crate-type = ["cdylib", "rlib"]` and a `wasm` feature that
  adds `wasm-bindgen`):
  - the operation engine, `core/model_operations/operation_applier/`
    (`Cargo.toml:13`, `:18`, `:37`), whose browser exports are the 26
    functions of the module `wasm_api`, `src/lib.rs:1188-1576`, loaded by
    `apps/desktop/src/services/wasmEngine/loadWasmEngine.ts`; the window
    loads it before its first render (`apps/desktop/src/main.tsx:12`) and
    renders anyway if the load fails;
  - the self-weight plan, `core/loads/self_weight_wasm/` (`Cargo.toml:9`,
    `:13`, `:20`), export `generate_self_weight_plan_json`
    (`src/lib.rs:182-183`), loaded by
    `apps/desktop/src/services/wasmEngine/loadSelfWeightEngine.ts`;
  - the MBF engine's wrapper, `core/handoff/caepipe_mbf_wasm/`
    (`Cargo.toml:10`, `:14`, `:20`), exports `render_mbf_json` and
    `import_mbf_json` (`src/lib.rs:227-234`), loaded by
    `apps/desktop/src/services/mbfEngine.ts`, which no window module other
    than tests imports.
- **The six uses**, and the operation engine's exports that serve each in the
  window at `a47e75ffc9` (their window callers read the browser copy with no
  branch to the native side):
  - **model hash**: `canonical_json_string`, `canonical_sha256_hex`,
    `canonical_json_checked_v1`, `canonical_sha256_hex_checked_v1`
    (`apps/desktop/src/services/hashService.ts:118-138`);
  - **document check**: `validate_model_document_json`
    (`apps/desktop/src/features/model-file/modelDocumentShape.ts:230`);
  - **number display**: `display_number_text`
    (`apps/desktop/src/features/load-cases/combinationDelete.ts:34`,
    `apps/desktop/src/features/model-tree/removalIntents.ts:26`);
  - **derived shear modulus**: `derived_shear_modulus_json`
    (`apps/desktop/src/features/library/libraryApply.ts:466`, `:499`);
  - **condition preview**: `preview_operating_conditions_json`
    (`apps/desktop/src/services/operatingConditionPreviewService.ts:53`);
  - **result readers**: `validate_retained_precision_json`,
    `validate_retained_precision_transport_json`,
    `retained_precision_semantics_json`, `reader_dispatch_json`,
    `reader_validate_json`, `reader_transport_json`,
    `reader_row_semantics_json`, `reader_row_semantics_each_json`,
    `reader_recorded_json`, `reader_recorded_row_semantics_each_json`,
    `reader_report_standing_json`, `numerical_health_json`
    (`apps/desktop/src/features/results/resultReader.ts:133`,
    `retainedPrecisionReader.ts`, `numericalHealth.ts`).
- **The other six exports** of the operation engine, `validate_operation_json`,
  `apply_operation_json`, `validate_operation_batch_json`,
  `apply_operation_batch_json`, `convert_display_quantities_json` and
  `model_checks_json`, and the self-weight plan's export: in the application
  window at `a47e75ffc9` their callers ask the native side and use the browser
  copy only when the window runs outside the application
  (`services/operationService.ts:62-84`, `operationBatchService.ts:63-70`,
  `displayQuantityService.ts:27-35`, `features/diagnostics/modelChecks.ts:197-205`,
  `services/selfWeightPlanService.ts:76-78`). The six uses are the ones the
  decomposition names (`Deliverables.csv`; section 11). Of these six exports,
  the on-demand model checks are not carried: "its on-demand model checks
  (`model_checks.rs`) are not carried, the audit giving that reading
  (DEL-05-05)" (account row P-22; section 15).
- **The capture**: the answers the browser copy gave at `a47e75ffc9` for the
  six uses, each recorded with its input, a refusal recorded as the answer it
  is, and with how it was made. It is output of the earlier version's code,
  not an independent expected value: agreement with it shows the native side
  gives the same answers, not that they are right.
- **The evidence models**: the sources do not define them further than
  "the evidence models" (section 11). This scope takes the widest reading
  that section 5 supports: every JSON file at `a47e75ffc9` at the evidence
  locations of section 5, P-64 (`validation/references/`), P-65
  (`validation/benchmarks/`, `validation/hand_calcs/`, `validation/witness/`),
  P-66 (`fixtures/reference_system/`) and P-68 (`examples/models/invented/`).
  For an answer compared as given (REQ-003, REQ-004), a narrower reading
  cannot fail a native side that gives the same answers on this set.
- **The native side**: MOD-19, the application core, and the native parts it
  serves the window from (section 13).

Outputs:

- **OUT-001** — Native answers for the six uses, served to the window by MOD-19, the application core ("Holds the open model, its history and results; declares every capability once; serves the window"; it hides "The boundary between window and native side"), at the planned location `product/app/` (`execution/PRODUCT_STRUCTURE.md`, Locations), computed by the moved code each answer comes from. Serves SOW-208.
- **OUT-002** — MOD-09, operations and history, without its browser build, at the planned location `product/crates/operations/`. Serves SOW-208.
- **OUT-003** — The capture, with the means of making it again at `a47e75ffc9`, and the comparison of each native answer with it, which is this piece's targeted regression check. Serves SOW-208.
- **OUT-004** — A check, run by the hosted check `harness`, that no code of the product's native parts is built for the browser and that the window loads no browser copy of the core, and a real-window step, under `product/checks/real-window/steps/DEL-10-09/` (`execution/PRODUCT_STRUCTURE.md`, outside the product: "Each capability's step files are under `steps/` there, in a folder named for the piece of work that adds the capability and writes them (`steps/DEL-nn-nn/`), so that a change to a step file is traced to its piece."), in which the window starts and reads the cantilever's results with no browser copy built. Serves SOW-208.

Claims:

- **CLM-001** — Where the work lands, and when it may start (section 15). DEL-10-09 changes MOD-19, the application core, and removes MOD-09's browser build ("MOD-19 changes; MOD-09 removes (its browser build)"). It defines no published entry. Both parts are high consequence (section 13). MOD-19's entries are DEL-10-01's and what must hold of them holds through this change: IF-22, window to native side, "The window holds no model of its own; what the window sends is checked before it is acted on; an old result is never presented as current"; IF-29, the one capability list, "Commands and tools are served from the list, never declared again; a capability not on the list cannot be called" (section 14). MOD-09's order is DEL-05-02 > DEL-05-03 > DEL-10-09 > DEL-06-03: this piece's change to MOD-09 comes after DEL-05-02 moves the operations and DEL-05-03 adds the change history, and before DEL-06-03 moves library apply out. MOD-19's order is DEL-10-01 > DEL-10-09 > DEL-10-08 > DEL-12-01: this piece's change comes after DEL-10-01 builds MOD-19 and before DEL-10-08 brings the window to the native side. Section 11 adds that the browser copy stops building once the operation engine moves (DEL-05-02), so this piece follows DEL-05-02 in phase 2 and lands before the thin path is run in the window. The orders are of changes to each part; the sources say no more of when the work may start.
- **CLM-002** — What the accepted account (`EarlierVersionAccount.csv`) says is to change, for the rows that name this piece:
  - X-05, "Browser build of the operation engine and its loaders" (the `wasm` feature and `wasm_api` of the operation engine; `apps/desktop/src/services/wasmEngine/`; `apps/desktop/scripts/build-wasm-engine.mjs`), left: "Leaving it is work: hashing, document checks, number display, derived shear modulus, condition preview and result readers move to the native side first." Serves PRD/CON-10 (not carried).
  - X-06, "Self-weight plan", `core/loads/self_weight_wasm/`, adapted: "The native plan the desktop calls (src-tauri/src/lib.rs:3350) stays; its browser build goes." Done by "DEL-03-07 (into Loads, MOD-05); DEL-10-09 (browser build)". Serves PRD/REQ-010 and PRD/REQ-070. See TBD-002.
  - P-41c, "MBF browser build", `core/handoff/caepipe_mbf_wasm/` and `services/mbfEngine.ts`, left. Serves PRD/CON-10 (not carried).
  A part that is left is removed from its place at `a47e75ffc9` by DEL-01-06 once nothing new depends on it (section 11). This piece moves nothing: what it changes in MOD-09 was moved there by DEL-05-02, and is changed in place (PRD/CON-07).
- **CLM-003** — What relies on this piece. The thin end-to-end path runs through it (section 16). DEL-05-02's scope states that the window cannot apply an edit until this piece answers natively. DEL-06-03 takes MOD-09 as this piece leaves it. DEL-10-08 then brings the window's tables, tree, inspector and forms to read the native side's view of the model. DEL-01-06 removes what is left of the browser copy at its earlier places and checks that nothing PRD/CON-10 excludes remains.
- **CLM-004** — What neighbouring pieces own, which a builder might take for this piece's. Moving the operations into MOD-09, with the number display and the derived shear modulus among them, and taking the result-reader exports out of the operations, are `DEL-05-02`'s (account row P-22). The canonical JSON and hashing code, the model's records, and the records' validator, the document check's code, which "moves to the records (DEL-05-01)" (row P-22), are `DEL-05-01`'s (rows P-24, P-21a, P-22; section 15, "MOD-02 changes, defines IF-02 (with the records' validator, moved from the operation engine)"). How results are held and read natively, and taking the reader verdict and retained-precision modules out of the result records, are `DEL-07-01`'s (row P-35a). Holding the open model on the native side, IF-22 and the one capability list IF-29 are `DEL-10-01`'s. Bringing the window to read the native side's view of the model, leaving the window's operation routing (row P-25a) and leaving the standing, integrity and pressure-free result screens (row P-37d) are `DEL-10-08`'s. The window shell and leaving the panels the PRD does not ask for are `DEL-10-06`'s. Moving case solving, with the condition preview's code (`operating_conditions.rs`) in it, is `DEL-03-01`'s. Moving the self-weight plan into the loads is `DEL-03-07`'s (row X-06). Moving the MBF engine is `DEL-09-01`'s (row P-41a). Of the model checks before a solve, "The checks that refuse a solve stay in case solving as its admission check, which DEL-03-14 extends ... and completes" (the two items it extends to are those of PRD/REQ-066), and "those that only warn or inform are gathered into the audit" (row P-12): the admission check is `DEL-03-01`'s, which moves the part that runs alone, and `DEL-03-14`'s, which completes it; the audit is `DEL-05-05`'s (section 15, "The admission check and the audit, stated once"). Rebuilding how an operating condition is resolved is `DEL-03-13`'s and `DEL-03-03`'s (rows P-09b, P-09c). The real-window runner is `DEL-01-04`'s. Recording the earlier version's results is `DEL-02-01`'s. Removing the earlier version's code at its places once nothing new depends on it, and the history check of carried parts, are `DEL-01-06`'s (`Deliverables.csv`; section 11; section 15).
- **CLM-005** — PRD/CON-01 (the kept solver's results against its recorded results). Section 16 gives this piece a comparison with the capture and no comparison under PRD/CON-01, and section 15 does not name MOD-19 or MOD-09 among the parts that comparison travels with. Whether this piece's change to how the window reads results is "a path a recorded result passes through on its way to the person" (section 15, "CON-01 travels with consequence") the sources do not settle. The comparison with the capture sets and uses no tolerance: its criterion is the same answer (section 11). It compares no solved result with an expected value a reference gives, so the rule of agreement of PRD/CON-02 does not apply to it; this piece uses no reference package's expected values.

Not settled by the decomposition:

- **TBD-001** — What the native side must answer for the result readers. Section 11 (the row for the browser copy), section 16 (DEL-10-09's row) and `Deliverables.csv` require each answer the browser copy gave, the result readers' among them, to be given by the native side. The account says the modules that compute those answers go: row P-35a, "The reader verdicts, retained-precision, combination-certificate and pressure-free modules go" (DEL-07-01); row P-37d leaves the window's retained-precision and numerical-health screens (DEL-10-08); and the report-standing crate that `reader_report_standing_json` and `numerical_health_json` read is left (section 13, D-7). The decomposition contradicts itself on which result-reader answers the native side gives, and so on what "the same answer" is for them. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, say it; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. What waits on it here: REQ-005, AC-005 and VER-006.
- **TBD-002** — Removing the self-weight plan's browser build from the new structure. The account gives it to this piece (row X-06, "DEL-10-09 (browser build)"). Section 15 gives this piece no landing in MOD-05, loads, where the plan belongs (MOD-05 is built from X-06, section 13), and MOD-05's order, DEL-03-01 > DEL-03-12 > DEL-03-07, does not name it. The account has DEL-03-07, in phase 4, move the plan "into Loads", while departures D-5 and D-9 place the plan in MOD-05 from DEL-03-01's move, in phase 2. The account gives the act to this piece, but the decomposition contradicts itself on where and when it is done: section 15 gives this piece no landing in the part that holds the plan, and the sources disagree on when the plan arrives there. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give the act to one piece of work at one time; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. What waits on it here: REQ-008, AC-009 and VER-011; AC-008 holds for every other build unit meanwhile.

Not settled by the sources, and stated here as such:

- What counts as the same answer for a use whose input is a model (the document check, the condition preview) where the native side reads the model only in the rebuilt records' form (IF-02, DEL-05-01) and not as the earlier version's document the browser copy was given. The sources give no criterion of agreement for that case.
- Whether the comparison with the capture stays a check after a later piece of work changes what an answer computes (DEL-03-13 and DEL-03-03 rebuild the condition resolution behind the condition preview), and how such a change would release a captured answer.
- Whether the checked hashing profile (`canonical_json_checked_v1`, `canonical_sha256_hex_checked_v1`, "used only by versioned 0.2 result records", `operation_applier/src/lib.rs:1426`) is kept. Row P-24 says "The second hashing form used for state records leaves with the store" (DEL-05-01) without naming which form.
- Where in the repository the capture is kept. `execution/PRODUCT_STRUCTURE.md` names `product/reference/` for "the earlier version's recorded results" and the expected values, and does not name the capture.
- Which pieces of work must have landed for this piece's real-window step to run: it needs a window that starts, takes in the cantilever, solves it and shows its results (DEL-10-06's shell, DEL-07-01's results table, and a way to take the cantilever in: opening it from a model file, DEL-06-04, or entering it in the layout table with its load case and point load, DEL-10-02 and DEL-10-10). The sources order this piece only after DEL-05-02 and before the thin path is run in the window, and do not say which way the cantilever is taken in. This does not stop the piece starting; AC-010 and VER-012 cannot be run, and are not passed, until one of those ways has landed with the shell and the results table.
- Whether the window's reading of results through this piece carries PRD/CON-01's comparison (CLM-005).

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The window asks the native side, through IF-22 and the capabilities declared on IF-29, for each of the six uses, and computes none of them itself: no browser build, and no second implementation in the window. What the window sends for each is checked before it is acted on. Source: `Deliverables.csv`, DEL-10-09; PRD/CON-10 (not carried: the second copy of the core made for a browser); section 13, "One implementation"; IF-22 and IF-29, what must hold (section 14); CLM-001.
- **REQ-002** — The answers the browser copy gave are captured at `a47e75ffc9`, from the browser copy itself, on the evidence models, for each of the six uses. The capture can be made again at `a47e75ffc9` from what the repository holds. Source: section 11 (row for the browser copy: "captured there on the evidence models"); section 16, DEL-10-09's row; section 19, OI-10 ("The earlier version then runs only at `a47e75ffc9`: that is where the results are recorded (DEL-02-01) and where the browser copy's answers are captured (DEL-10-09)"); `AGENTS.md`, Verification (reference data).
- **REQ-003** — For the model hash, the number display and the derived shear modulus, the native side gives the same answer the browser copy gave, on every captured input. Source: section 11 ("Each use ... gives the same answer from the native side as the browser copy gave"); section 16, DEL-10-09's row.
- **REQ-004** — For the document check and the condition preview, the native side gives the same answer the browser copy gave on each captured evidence model. Where the native side reads the model only in the rebuilt records' form, what counts as the same answer is undecided (ontology). Source: section 11; section 16, DEL-10-09's row.
- **REQ-005** — For the result readers, the native side gives the answers TBD-001 settles. Source: section 11; section 16, DEL-10-09's row; account rows P-35a and P-37d; section 13, D-7; TBD-001.
- **REQ-006** — Each native answer of REQ-003 and REQ-004 is computed by the earlier version's code the browser copy wrapped, in the place in the new structure to which its moving piece of work brought it, and by nothing else in the product: `canonical_json` and `sha256_hex`, re-exported at `operation_applier/src/lib.rs:10534-10541` from `core/serialization/canonical_json/`; `display_number_text` (`lib.rs:10511`); `derived_shear_modulus_pa` (`lib.rs:50`, in `library_apply.rs`); `document_validator::validation_report` (`document_validator.rs:230`), which DEL-05-01 places in the records, MOD-02 (row P-22; section 13, MOD-02 built from "P-22 (its document validator)"); `operating_conditions::preview_operating_conditions` (`core/product_physics/src/operating_conditions.rs:476`). Source: account row X-05 ("move to the native side"); section 13, "One implementation"; OBJ-017 ("adapted, not started over"); PRD/CON-10.
- **REQ-007** — MOD-09 holds no browser build: no `wasm` feature, no browser binding dependency, no library type built for the browser, and no browser export module. The change is made to MOD-09's files in place, and their history still reaches their places at `a47e75ffc9`. Source: section 15 ("MOD-09 removes (its browser build)"); account row X-05; PRD/CON-07.
- **REQ-008** — The self-weight plan has no browser build in the new structure; its native plan stays. Who removes the browser build, and when, waits on TBD-002. Source: account row X-06; TBD-002.
- **REQ-009** — No copy of the core is made for the browser, under any name: no code of the product's native parts (MOD-01 to MOD-22, section 13) and none of the code the account names in its browser builds (rows X-05, X-06, P-41c) is built for the browser, and the window loads no module that holds a model or gives an answer a native part gives. The criterion excludes the second copy of the core, not a technology: a module from an outside dependency that does neither is not excluded. Nothing PRD/CON-10 excludes comes back. Source: `Deliverables.csv`, DEL-10-09 ("the browser builds are left"); account rows X-05 and P-41c; PRD/CON-10 ("the second copy of the core made for a browser"); section 17 ("It does not hold a model of its own, and there is no second copy of the core for a browser (CON-10)"); IF-22 ("The window holds no model of its own"); OBJ-017 ("Nothing CON-10 excludes comes back").
- **REQ-010** — With no browser copy built, the window starts and reads the cantilever's results. Source: section 16, DEL-10-09's row; section 11 (row for the browser copy); section 16, the thin end-to-end path.
- **REQ-011** — DEL-10-09 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-004 belong to `DEL-05-02`, `DEL-05-01`, `DEL-07-01`, `DEL-10-01`, `DEL-10-08`, `DEL-10-06`, `DEL-03-01`, `DEL-03-14`, `DEL-03-07`, `DEL-09-01`, `DEL-05-05`, `DEL-03-13`, `DEL-03-03`, `DEL-01-04`, `DEL-02-01` and `DEL-01-06`; each is cited to its owner in CLM-004. Source: decomposition section 15, Allocation; `Deliverables.csv`; the account's `DoneBy` column.

- **AC-001** — For each of the six uses named in the ontology, the window obtains the answer from the native side through a capability declared once on the one capability list (IF-29), the window's code holds no browser build and no implementation of any of the six, and input the window sends for each use that the use cannot take is refused before it is acted on, with no answer given. Verified by VER-001 and VER-002.
- **AC-002** — The capture holds, for each of the six uses, the answer the browser copy gave at `a47e75ffc9` on each of its inputs: every JSON file at the evidence locations named in the ontology, for the model hash (both profiles), the document check and the condition preview; every number those files hold, for the number display; every elastic modulus and Poisson's ratio with its unit that their material records hold, for the derived shear modulus; a refusal is recorded as the answer. The capture records how it was made, and making it again at `a47e75ffc9` gives the same capture. Verified by VER-003.
- **AC-003** — On every captured input of the model hash, the number display and the derived shear modulus, the native answer is the same as the captured one: the same text, byte for byte, for the canonical form, the hash and the number display; the same binary64 value, or the same refusal, for the derived shear modulus. Verified by VER-004.
- **AC-004** — On every captured evidence model that the native side takes as the browser copy was given it, the native answer of the document check and of the condition preview equals the captured one as a JSON value. Where the native side takes a model only in the rebuilt records' form, the answer is not passed until a criterion of agreement is decided (ontology). Verified by VER-005.
- **AC-005** — For the result readers, the native side gives the answers TBD-001 settles, the same as the captured ones. Verified by VER-006.
- **AC-006** — Each native answer of AC-003 and AC-004 is computed by the moved code REQ-006 names, and no other code in the product computes the canonical form, the hash, the number display, the derived shear modulus, the document check or the condition preview. Verified by VER-007.
- **AC-007** — MOD-09's build declares no `wasm` feature, no dependency on `wasm-bindgen`, no library type built for the browser, and holds no browser export module, and `git log --follow` of each MOD-09 file this piece changes reaches that file's place under `core/model_operations/operation_applier/` at `a47e75ffc9`. Verified by VER-008 and VER-009.
- **AC-008** — No build unit of the new structure that holds code of a native part (MOD-01 to MOD-22), other than the self-weight plan's, depends on `wasm-bindgen` or is built for a WebAssembly target; no WebAssembly module among the application's built window assets, as a file or inlined, is built from code of a native part or from the code of the browser builds rows X-05, X-06 and P-41c name, and none holds a model or gives an answer a native part gives (the six uses among them). Verified by VER-010.
- **AC-009** — The self-weight plan's build unit, wherever it is in the new structure, declares no `wasm` feature, no dependency on `wasm-bindgen` and no library type built for the browser. Verified by VER-011.
- **AC-010** — On an application build that meets AC-008, the real window starts, the cantilever of section 16's thin path is solved, and the window shows its tip deflection and its anchor's force and moment, each equal to the value the native side's results reader gives for that solve and with the label and unit the native side declares for it. Verified by VER-012.
- **AC-011** — The work contains none of the acts CLM-004 gives to other pieces of work. Verified by VER-013.

## Production and Verification Method — Praxeology

Choices that define the product:

- Each answer is served by the code the browser copy wrapped, which is
  already native in the earlier version (REQ-006); the window asks for it
  across IF-22. No answer is written again.
- The capture is made from the browser build itself, built at `a47e75ffc9`
  in a checkout of that commit by the commands the earlier version used
  (`npm run build:wasm --workspace apps/desktop`,
  `apps/desktop/package.json:10`), so that what is compared is what the
  window was given. It is kept outside every part of the product, and no
  part of the product reads it.
- MOD-19 and MOD-09 are parts of high consequence (section 13); the number
  display and the derived shear modulus bear on numerical meaning, and the
  capture is reference data. Under `AGENTS.md`, Verification, the author adds
  VER-004 and VER-005 as the targeted regression check, and the reviewer runs
  VER-003, the decisive comparison, at the reviewed head.

- **VER-001** — Judgment by the independent reviewer (reads the window's code in the new structure for any call to a browser build and any implementation of a canonical form, a hash, a number display, a shear modulus derivation, a document check, a condition resolution or a result reading, and searches it for `wasm`, `WebAssembly`, `crypto.subtle` and hashing libraries; and follows each place the window shows the text of a value before a delete or in a diff row, the text the number display gave at `a47e75ffc9` (`operation_applier/src/lib.rs:10507-10510`; its window callers `combinationDelete.ts:34` and `removalIntents.ts:26`), to the native capability, naming any such text the window formats itself with `String`, `toString`, `toFixed`, `toPrecision` or `Intl.NumberFormat`): names each place found.
- **VER-002** — Executable check (observes, for each of the six uses taken from this scope's ontology, not from the capability list, that a capability on IF-29 answers it when called as the window, and that input it cannot take is refused before anything is acted on): a native-session test fails, naming the use, for a use with no capability on the list, and for a malformed input that is answered.
- **VER-003** — Comparison with a named reference (the browser copy at `a47e75ffc9`), run by the independent reviewer: the reviewer builds the browser copy in a clone of the repository at `a47e75ffc9`, makes the capture again by the recorded means, and compares it byte for byte with the committed capture; independently lists the JSON files at the evidence locations at `a47e75ffc9` and confirms the capture's inputs are exactly those, with each file's refusal recorded where the browser copy refused it; confirms that every number, and every elastic modulus and Poisson's ratio with its unit, those files hold is among the inputs of its use; confirms that the further inputs VER-004 and VER-005 name are among the captured inputs; confirms that the recorded means runs the WebAssembly module the window loaded and not a native build of the same crate; then runs VER-004 and VER-005 at the reviewed head.
- **VER-004** — Comparison with a named reference (the capture of AC-002): a test gives each captured input of the model hash (both profiles), the number display and the derived shear modulus to the native side and compares each answer with the captured one, exactly; it also takes, captured at `a47e75ffc9` in the same way, the 20 cases of `fixtures/canonical_hash/cases.json`, the number `1000000000000000.25` (`operation_applier/src/lib.rs:10507-10510`) and negative zero, which the moved display writes `0` (`lib.rs:10515-10521`), and an elastic modulus in each stress unit the earlier version's unit catalogue (`core/units/`) names, with Poisson's ratios at and inside the bounds `derived_shear_modulus_pa` refuses (`library_apply.rs:511`); controls show that one changed captured answer fails it, that a canonical form sorting keys by code point fails on the case `key-sort-utf16-code-units`, that an ECMAScript rendering of the number display fails it, and that a number display written as `format!("{value}")` fails it on negative zero; and a search shows no part of the product references the capture's location.
- **VER-005** — Comparison with a named reference (the capture of AC-002): a test gives each captured evidence model that the native side takes as given to its document check and condition preview and compares each answer with the captured one as a JSON value, lists every model the native side takes only in the rebuilt records' form as not passed, and is shown failing by one changed captured answer; for the condition preview it also takes, captured at `a47e75ffc9` from the browser copy in the same way, the documents of the 14 rows of `fixtures/operating_conditions/preview_parity.json` (made "for the wasm engine's parity check", its description) and the models of the 25 cases of `fixtures/model_operations/condition_set_contract_corpus.json`, held to the same comparison.
- **VER-006** — Comparison with a named reference (the capture of AC-002): for the result readers, what is compared waits on TBD-001.
- **VER-007** — Judgment by the independent reviewer (follows each native capability of AC-003 and AC-004 to the function REQ-006 names, confirms by `git log --follow` that the function's file reaches its place at `a47e75ffc9`, and searches the product for any other implementation of the five): names each second implementation found.
- **VER-008** — Executable check (observes MOD-09's build manifest and source): the check fails on a `wasm` feature, a `wasm-bindgen` dependency, a `cdylib` library type or a browser export module in MOD-09; a planted `wasm` feature makes it fail.
- **VER-009** — Executable check (observes `git log --follow` of each file under `product/crates/operations/` the pull request adds or modifies): fails, naming the file, where the history does not reach a place under `core/model_operations/operation_applier/` at `a47e75ffc9`.
- **VER-010** — Executable check, run by the hosted check `harness` on every change (observes the dependencies and targets of every build unit of the new structure, which of them depend on a unit under `product/crates/` or `product/app/`, and whose files' history by `git log --follow` reaches those locations; and every WebAssembly module in the built window assets of the application build VER-012 runs, found by its header `\0asm` in each asset's bytes or in any base64 string or data URL in them once decoded, with the outside dependency that ships it), and Judgment by the independent reviewer (reads what each such dependency's module does): the check fails on a unit, other than the self-weight plan's, that depends on `wasm-bindgen` or builds for a WebAssembly target and is under `product/crates/` or `product/app/`, depends on a unit there, or holds a file whose history reaches a location at `a47e75ffc9` that section 13 builds a native part from (the "Built from" rows of MOD-01 to MOD-22, at their locations in the account) or that rows X-05, X-06 or P-41c name, and on a module that neither an outside dependency ships nor a unit it lists builds, and lists each other such unit and module with what ships or builds it; a planted `wasm-bindgen` dependency in a native unit and a planted `.wasm` asset built from product code each make it fail; the reviewer names any listed unit or module that holds a model or gives an answer a native part gives, a canonical form, a hash, a number display, a shear modulus, a document check, a condition preview or a result reading among them.
- **VER-011** — Executable check (observes the self-weight plan's build manifest wherever it is in the new structure): what it checks is VER-010's, applied to that unit; when it applies waits on TBD-002.
- **VER-012** — Executable check (observes, in the real window through DEL-01-04's runner, on an application build VER-010 passes, the tip deflection and the anchor's force and moment shown for the solved cantilever, with their labels and units): the step compares each shown value, label and unit with the value the native side's results reader gives for the same solve and the label and unit the native side declares for that kind of result, and fails on a value not shown, shown as unavailable, or different; a control step with one expected value changed fails.
- **VER-013** — Judgment by the independent reviewer (reads the pull request's diff against CLM-004 and names any act that belongs to another piece of work).

## Governing Values and Decisions — Axiology

- **AX-001** — Better is fewer copies and fewer builds: one implementation of each answer, on the native side, and no WebAssembly build, binding generator or loader to keep, held so by a check the build runs rather than by a rule. That may never be gained by an answer that differs from the one the browser copy gave, or by a window that cannot start, show a number or read a result.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-017 | REQ-001, CLM-001 | AC-001 | VER-001, VER-002 | VER-002 takes its six uses from this scope, so a use with no capability on the list fails it by name rather than going unchecked; a use served by a command declared outside the list, or answering malformed input, fails it. A window that keeps a TypeScript canonical form or number display passes VER-002 and is found by VER-001's reading and search; a window that writes the text of a value before a delete or in a diff row with JavaScript's own number formatting, never calling the number display it has on the list, is named by VER-001's trace of each such place. The number display at `a47e75ffc9` gave that text only, "the text every delete before value and diff row uses" (`operation_applier/src/lib.rs:1405-1406`), so the check does not require result values to be shown through it. Where such places first appear in the window (DEL-10-05, DEL-10-08) the reviewer of that piece's pull request reads them against this criterion. |
| OUT-003 | OBJ-017 | REQ-002, CLM-005 | AC-002 | VER-003 | A capture made from the native build of the same crate, or from the rebuilt code, gives a comparison of the native side with itself; the reviewer confirms the recorded means runs the browser build, so repeating a flawed means does not reproduce the flaw unseen, and the reviewer's capture from the browser build at `a47e75ffc9` differs from a capture made otherwise wherever the two differ, and a capture taken from a chosen subset of files differs from the reviewer's independent list of inputs. A capture that drops refusals fails the same list. The capture shows consistency with the earlier version, not correctness (CLM-005). |
| OUT-001 | OBJ-017 | REQ-003, REQ-006 | AC-003 | VER-004 | A native canonical form that sorts keys by code point, renders -0 or a tie differently, a number display that follows ECMAScript, or one written as `format!("{value}")`, which writes negative zero `-0` where the moved display writes `0`, fails on the named cases even where every evidence model's keys and numbers would let it pass; a shear modulus wrong in one stress unit, or at a bound of ν, fails on the inputs taken in each unit and at the bounds even where the evidence models use one unit; the controls show the comparison can fail. A native side that answers by looking up the capture is excluded by the search for the capture's location. The comparison sets no tolerance: the criterion is the same answer. |
| OUT-001 | OBJ-017 | REQ-004, REQ-006 | AC-004 | VER-005 | A document check or condition preview that differs on a model the native side takes as given fails. Few evidence files hold operating conditions, so a condition preview that resolves only the reference system's conditions and answers "no conditions" or refuses elsewhere would agree with the evidence alone; it fails on the condition documents of `preview_parity.json` and `condition_set_contract_corpus.json`, which VER-005 adds. The models the native side takes only in the rebuilt records' form are listed and not passed, so a native side that refuses every earlier document cannot pass by emptying the compared set: each such model stays visible until a criterion of agreement is decided. |
| OUT-001 | OBJ-017 | REQ-005, TBD-001 | AC-005 | VER-006 | It cannot be examined until TBD-001 is settled, and it is not passed meanwhile. |
| OUT-001 | OBJ-017 | REQ-006, CLM-004 | AC-006 | VER-007 | An answer computed by new code beside the moved function passes VER-004 and VER-005 when it agrees on the captured inputs; the reviewer's trace from each capability to the moved function, with its history, finds it. |
| OUT-002 | OBJ-017 | REQ-007, CLM-002 | AC-007 | VER-008, VER-009 | A `wasm` feature, binding dependency or export module left in MOD-09 fails VER-008, which the planted feature shows can fail. MOD-09 written afresh without the browser build passes VER-008 and fails VER-009, whose history of each changed file must reach the operation engine's place at `a47e75ffc9`. |
| OUT-004 | OBJ-017 | REQ-009, CLM-002, CLM-003 | AC-008 | VER-010 | Running on every change, the check fails when a later move (DEL-09-01's MBF engine among them) brings a browser build of product code back, not only at this piece's landing, when the MBF engine is not yet in the new structure. A copy of the core under another name fails: built from a native unit, or from a unit elsewhere that depends on one or holds code moved from a native part's earlier location or from the browser builds rows X-05, X-06 and P-41c name, it fails on that unit's target or binding; built outside the build and committed as an asset, neither an outside dependency ships it nor a listed unit builds it; written afresh in a window unit for the browser, it is listed and named by the reviewer, since it gives an answer a native part gives. A window that takes an outside hashing package shipping its module as base64 inside JavaScript to make the model hash is found by the decoded header, listed with its package, and named by the reviewer, since it gives an answer a native part gives. A correct window that ships an outside module for drawing only, such as a geometry decoder for the 3D view, or a window unit built for drawing that holds a helper carried with the 3D view (MOD-23, built from P-48, a window part), is listed and passes, since its history reaches no native part's location and it holds no model and gives no answer a native part gives. The two planted controls show that a native unit's binding and an asset built from product code are each seen. The self-weight plan's unit is examined under AC-009. |
| OUT-004 | OBJ-017 | REQ-008, TBD-002 | AC-009 | VER-011 | It cannot be examined as this piece's until TBD-002 says who removes the self-weight plan's browser build and when, and it is not passed meanwhile. |
| OUT-004 | OBJ-017 | REQ-010, CLM-003 | AC-010 | VER-012 | A window that starts but shows results as unavailable, or shows nothing, fails the comparison of each shown value and label with the native reader's value for the same solve; one built with a copy of the core in its assets is refused by VER-010 before the step counts. The step observes the reading path, not the solver: the cantilever's hand calculation belongs to the thin path. The step cannot be run, and is not passed, until the window can take the cantilever in by one of the ways the ontology names. |
| OUT-001 | OBJ-017 | REQ-011, CLM-004 | AC-011 | VER-013 | The owners come from section 15, `Deliverables.csv` and the account. The reviewer's reading establishes the boundary; no test does. |
