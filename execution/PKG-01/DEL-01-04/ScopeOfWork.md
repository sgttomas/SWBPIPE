---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-01-04
package_id: PKG-01
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-197, SOW-215]
package_objective_refs: [OBJ-001, OBJ-002, OBJ-003, OBJ-004, OBJ-005, OBJ-006, OBJ-013]
---

# Real-window test runner

## Purpose and Objective Traceability

A runner drives a real application window, step by step, and drives the
assistant's tool path with a scripted client and a stub tool. It is complete on
a window of its own built for the purpose, and the native side (DEL-10-01)
carries its hook into the product. Each capability adds its own step
file. Each step names the requirements and ledger items it demonstrates.
The report lists each requirement until passing steps together demonstrate
all its IN items, including native work, so DEL-12-05 can establish, in the
product's window, that none is left unshown. The runner runs on macOS in the
change check (the description of DEL-01-04 in `Deliverables.csv`). It is the means by which a
requirement is shown by using the product, in the real application window, on
a model built for the purpose (`docs/PRD.md` §7), and by which a change's
real-window steps run in the check every change passes before it merges
(PRD/CON-04).

This piece of work lies in the area of work PKG-01, proving changes and the
working environment, and is in phase 2, the thin path (decomposition §10). It
serves seven objectives (decomposition §4): OBJ-001 to OBJ-005, activities A
to E working from start to finish (model and solve a system; check the
engineer's own criteria; have the results checked independently; bring an
existing model in; work with the assistant); OBJ-006, the report; and
OBJ-013, every change passing a check that runs the tests it bears on before
it merges. For OBJ-001, activity A is walked through in the real window on the
27-node reference system. PKG-10 integrates the person's steps and the
scripted client's steps with this runner. DEL-12-05 runs both (decomposition §16).

| Scope item | What it asks | This piece contributes | Objective |
|---|---|---|---|
| SOW-197 | Every change passes a check that runs the tests it bears on before it merges. | The runner, run on macOS in the change check, so that the real-window steps a change bears on run before it merges. DEL-01-02 chooses which tests a change bears on. ScopeLedger.csv names all contributors. | OBJ-013 |
| SOW-215 | Each requirement is shown by using the product, in the real application window, on a model built for the purpose. | The runner and its scripted client, in which each capability's step files run, and the report of every requirement still missing evidence (REQ-006). The piece exposing a behaviour supplies its step, and the package integration owner supplies steps spanning pieces. Establishing, in the product's window, that the report is empty is DEL-12-05's, which shares this item | OBJ-001 to OBJ-006 |

## Deliverable Definition — Ontology

Words:

- A **real application window** is the window of an application as built and
  run on macOS (`docs/PRD.md` §7; PRD/CON-08). The **product's window** is the
  SWBPIPE application's. This piece's own check runs in a real application
  window of its own, **built for the purpose** (the description of DEL-01-04
  in `Deliverables.csv`; decomposition §16).
- The **hook** is what an application carries so that the runner can drive its
  window and read what it shows, in the form the earlier application carries
  under its test-only build feature (CLM-002; the description of DEL-01-04).
- A **step** is one act made in the window, or one call made through the
  scripted client, with what it expects to observe. A **step file** holds the
  steps of one piece of work, in that piece's own folder under `steps/` in this
  piece's location, `steps/DEL-nn-nn/` (`execution/PRODUCT_STRUCTURE.md`,
  Locations), and names each demonstrated requirement and IN item per step (the description of
  DEL-01-04).
- The **report** is the runner's list, by name, of every requirement of the
  PRD with any IN item still unproved or no assigned items (REQ-006).
  Coverage in the purpose-built test window is separate from evidence in
  the product's window.
- The **scripted client** calls SWBPIPE's tools as a harness would, with no
  harness and no provider (decomposition §16, the thin path; the description
  of DEL-11-01 in `Deliverables.csv`). There is one scripted client, this
  piece's, which DEL-11-01 points at the real tool endpoint (the descriptions
  of DEL-01-04 and DEL-11-01; DL-50, point 10).
- The **tool path** is the Chirality Engine's tool path, a session-bound
  loopback endpoint with a bearer secret (decomposition §18, UB-03), by which
  SWBPIPE's tools reach a harness (PRD/CON-06). Under the fallback of
  decomposition §16 it is SWBPIPE's tool endpoint, IF-25, called directly.
- A **stub tool** is a tool served for this piece's own check only
  (decomposition §16).
- The **change check** is the check every change passes before it merges
  (PRD/CON-04): the hosted check, `harness`, which builds and tests the new
  structure (DEL-01-01), running the tests a change bears on (DEL-01-02).

- **OUT-001** — The window driver: the runner that drives a real application window step by step, through its hook, from the step files under `steps/`, and gives the report, at the planned code location `product/checks/real-window/`. Serves SOW-197 and SOW-215.
- **OUT-002** — The one scripted client, at `product/checks/real-window/`, through which a step calls SWBPIPE's tools by the tool path, and which DEL-11-01 points at the real tool endpoint. Serves SOW-215.
- **OUT-003** — The runner's own check: a real application window of its own built for the purpose, with a hook in the earlier application's form; a synthetic step file under `steps/`; a stub tool; planted steps for the report; and their run on macOS in the change check. Serves SOW-197 and SOW-215.

Where it lands and what it rests on:

- **CLM-001** — This piece of work lands in no part of the product (section 15, Allocation: "none (test runner)"; kept current in `execution/PRODUCT_STRUCTURE.md`). It defines no published entry (section 14), removes no departure (section 13), and is named in no order of section 15. Its location is outside the product and belongs to no part: `product/checks/real-window/`, the real-window test runner and its scripted client; each capability's step files are under `steps/` there, "in a folder named for the piece of work that adds the capability and writes them (`steps/DEL-nn-nn/`), so that a change to a step file is traced to its piece" (`execution/PRODUCT_STRUCTURE.md`, Locations; section 15, "Shared things outside the product"). Because it lands in no part and changes no path a recorded result passes through, it carries no comparison under PRD/CON-01 (section 15, "Numerical changes"). It uses, and does not define, IF-25, the tool endpoint a harness or a scripted client calls, defined by DEL-11-01, which must hold "reaches only what the person has open; makes no file; every change recorded as the assistant's, for its request"; and IF-24, the Engine's embedding and tool path at a pinned revision, whose revision is chosen when DEL-11-01 starts (section 14 and section 19, DL-59). When it may start: no order of section 15 names it, and it is in phase 2 (section 10); the sources say no more. This piece is complete on a real application window of its own built for the purpose, driven through a hook in the form the earlier application carries under its test-only build feature. The native side, DEL-10-01, carries that hook into the product behind a test-only build feature, and the window shell's check, DEL-10-06's, is the first real-window step on the product's window (the descriptions of DEL-01-04, DEL-10-01 and DEL-10-06 in `Deliverables.csv`; decomposition §16; DL-50, A4). This piece's own check waits on neither.
- **CLM-002** — What is carried from the earlier version. `EarlierVersionAccount.csv` row P-56, the real-window test driver and performance runner, at `apps/desktop/native-smoke/`, `apps/desktop/walkthrough/` and `apps/desktop/e2e/`, is adapted: "The real-window driver (DEL-01-04) and the performance runner (DEL-10-07) are kept as section 7's instrument; release, standing and handoff journeys and the browser benchmark go." This piece carries the real-window driver: it is moved with its history into `product/checks/real-window/` and changed only there (PRD/CON-07; PRD/CON-10). At `a47e75ffc9`:
  - `apps/desktop/native-smoke/run.mjs` builds the application with the cargo feature `native-smoke` (`run.mjs:302`) and launches it;
  - the application evaluates `apps/desktop/native-smoke/driver.js` in its own webview once the page has loaded (`apps/desktop/src-tauri/src/native_smoke.rs:1149-1185`), and that file is compiled only with the feature (`apps/desktop/src-tauri/src/lib.rs:49-52`; `apps/desktop/src-tauri/Cargo.toml:14-16`);
  - `apps/desktop/walkthrough/native/run.mjs` launches the same build (its header, lines 7-10).

  That a hosted macOS runner of the change check can build the application, open its real window and drive it is UB-14, tried and true; decomposition §18 states what it did not establish and the needs it found (more memory for the type check, and a display larger than 1024 by 768 for any step that works by screen position).

  The account does not list the driver file by file. It says nothing of the browser tests in `apps/desktop/e2e/` other than the benchmark. The runner imports helpers outside the row's locations (`apps/desktop/scripts/appBinaryBinding.mjs` and `apps/desktop/scripts/worktreeBuildLock.mjs`, `run.mjs:138` and `:148`), for which the account has no row. The application's side of the driver, `native_smoke.rs`, is in the location of row P-47, the native side, adapted by DEL-10-01 and DEL-12-01. That row says "the real-window runner's hook (native_smoke.rs, behind the native-smoke feature) is carried into the product, behind a test-only build feature (DEL-01-04)", and DEL-10-01 carries it (its description). Whether the hook of this piece's window built for the purpose is taken from that file's form at `a47e75ffc9` or written for the check, the sources do not say; the file itself is DEL-10-01's to carry. Running the runner in the change check is work to do: at `a47e75ffc9` the hosted workflows name the native-smoke folder only to run its tooling's own tests, which "build and launch no app" (`.github/workflows/piping-desktop-e2e.yml:231-236`), in a workflow no pull request runs (lines 1-3). No row of the account carries a scripted client; it is written new.
- **CLM-003** — DEL-10-01 supplies the test-only hook for DEL-10-06's first product-window step and a test-only entry to the assistant layer before DEL-11-01 connects this client to real tools. Neither a stub nor this interim entry proves the tool path. Keep headless and test-application results out of the product coverage report. Direct use by keyboard and pointer runs separately without the hook (DL-63). Before a product step relies on a new kind of action or observation, DEL-01-04 supplies it in the shared runner and exercises a passing and a falsified result. The synthetic counter and tool stub demonstrate only the runner’s own checks. The product path needs real control entry and selection, checks of displayed values and drawn directions, a product launch with fresh evidence, and the scripted client pointed at the actual session by DEL-11-01. DEL-10-01 supplies the product hook. Capability authors supply their own steps. PKG-10 assembles the five-step cantilever through the real endpoint after all phase 2 contributors in §16 have landed, repeating from empty after DEL-10-08 and DEL-10-05. With all capabilities in place it integrates the separate activity A steps on the translated 27-node reference, with product-generated weight and equivalent starting states for both actors. The paths cover line entry, audit, case and combination definition, solve, reading and navigation, changing a support and solving again with keep and undo, hanger sizing and support-load handoff. DEL-12-05 runs both paths against the same expected outcomes, fails either for a missing step or false result, and independently checks the coverage report. The assistant can prepare content, only the person acts on files.
- **CLM-004** — Neighbouring work that a builder might take for this piece's:
  - `DEL-11-01`: the assistant's tools, served from the one capability list; the tool endpoint IF-25; the pin of the Chirality Engine, IF-24; and trying whether the scripted client can use the Engine's tool path with no harness (UB-03), which its first check does (decomposition §19). It points this piece's scripted client, the one scripted client, at the real tool endpoint (the descriptions of DEL-01-04 and DEL-11-01; decomposition §16).
  - `DEL-10-01`: the one capability list IF-29 and the boundary between window and native side IF-22, which it defines in the application core, MOD-19, the native side carried from row P-47, and carrying this runner's hook into the product behind a test-only build feature, as the earlier application had it (its description; row P-47). This piece lands in no part (CLM-001), so it writes nothing in the application.
  - `DEL-10-06`: the window shell and its extension point for panels, IF-28, and the first real-window step on the product's window, through the hook DEL-10-01 carries (its description; decomposition §16).
  - `DEL-01-01`: the workspace, the build, and the hosted check `harness`.
  - `DEL-01-02`: choosing the tests a change bears on, and checking generated files against their generators.
  - `DEL-01-06`: removing what is left of the earlier version once nothing new depends on it, and the history check over every carried part.
  - `DEL-10-07`: measuring speed and memory early and as a regression, and carrying the earlier version's performance runner (row P-56; its description).
  - `DEL-12-05`: section 7's final measurement, running both paths of activity A, and establishing, with every capability in place, that this runner's report is empty in the product's window, a requirement the window cannot show being brought to the owner (its description).
  - `DEL-11-03`: the three harnesses, through which the Engine's tool path is first shown if UB-03 is false.
  - The piece exposing each behaviour writes its steps, including steps showing native results. The package integration owner supplies steps spanning pieces (§15).
  - PKG-10 integrates the thin path and both paths of activity A (§16).

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The runner drives a real application window step by step, on macOS, through a hook in the form the earlier application carries under its test-only build feature. Each step acts in the window by using the product, or reads what it shows, and compares what is shown, with its label, against what the step expects. A step whose expectation is not met fails the run. This piece is complete on a window of its own built for the purpose; the runner drives the product's window through the hook the native side carries into the product (DEL-10-01), first in the window shell's check (DEL-10-06). Source: the description of DEL-01-04 in `Deliverables.csv`; SOW-215 (`docs/PRD.md` §7); SOW-197 (PRD/CON-04); decomposition §16; `EarlierVersionAccount.csv` row P-47; DL-50 (A4). A step can quit the application or end it abruptly as a crash would, start a fresh process and continue the same scenario (Deliverables.csv).
- **REQ-002** — Each capability adds its own step files in a folder named for the piece of work that adds the capability, under `steps/` (`steps/DEL-nn-nn/`), written by that piece, and the runner runs them without that piece writing any other file of the runner. Each step names the requirements and IN items it demonstrates. Check the assigned pieces against both registers and identify the contribution of steps spanning pieces. Source: the description of DEL-01-04 in `Deliverables.csv` ("each later capability adds its own step file"); section 15, "Shared things outside the product"; `execution/PRODUCT_STRUCTURE.md`, Locations.
- **REQ-003** — The scripted client drives the assistant's tool path: a step can call SWBPIPE's tools through it, as a harness would, with no harness and no provider. The path is the Chirality Engine's tool path. Whether a scripted client can use it with no harness and no provider remains to be shown on the real endpoint (UB-03, decomposition §18), and DEL-11-01's first check tries it (decomposition §19). If it cannot, the scripted client calls SWBPIPE's tool endpoint (IF-25) directly, and the Engine's path is first shown at DEL-11-03 (decomposition §16 and §18). The same client can target a stub without the Engine pin or IF-25, then DEL-10-01's interim test entry before the endpoint lands. Source: the description of DEL-01-04 in `Deliverables.csv`; decomposition §16 (DEL-01-04's check, the thin path, OBJ-001, OBJ-005); the description of DEL-11-01 in `Deliverables.csv`.
- **REQ-004** — The runner runs on macOS in the change check, so that a change's real-window steps run before it merges, and a step that fails there fails the check. Require fresh deterministic results from this runner and its client for the checked head (DEL-01-07/AC-006). Choosing the tests a change bears on is DEL-01-02's; which of the runner's steps a change bears on is not settled by the sources. The runner's own check is cheap enough to run on every change while the work is under way. That a hosted macOS runner of the change check can build the application, open its real window and drive it is UB-14, tried and true (decomposition §18). Source: the description of DEL-01-04 in `Deliverables.csv` ("It runs on macOS in the change check (UB-14)"); SOW-197; OBJ-013; PRD/CON-04; decomposition §16 ("Cheap": yes).
- **REQ-005** — What this piece carries of row P-56, the real-window driver, is moved with its history into `product/checks/real-window/` and changed only there. What the row says goes, the release, standing and handoff journeys and the browser benchmark, is not carried, and what is left is removed by DEL-01-06 once nothing new depends on it. Source: PRD/CON-07; PRD/CON-10; `EarlierVersionAccount.csv` row P-56; the description of DEL-01-06 in `Deliverables.csv`; CLM-002.
- **REQ-006** — Start with every stable requirement in `docs/PRD.md` §4. Read `ScopeLedger.csv` and `Deliverables.csv` for all its IN items and assignments, including native work and items shared by requirements. Report it by name with gaps until the union of qualifying steps covers them all. Each step must name and exercise the item on a purpose-built model, observe the relevant outcome in the real window, pass and demonstrably fail when that outcome is falsified. A claim alone earns nothing. Report missing assignments to Agent 0. Empty or unassigned requirements and those without a window demonstration stay visible and go to the owner. Each item needs all its clauses demonstrated, including where the item itself spans steps. No exclusions by agents. DEL-12-05 independently checks the complete set in the product's window. Numerical comparisons and non-window checks, including restrictions in the application and public text, remain separate. Source: SOW-215, PRD §7, decomposition §§15–16.
- **REQ-007** — This deliverable shall perform no act owned by another deliverable and shall perform no act owned by another package. The acts it excludes: the assistant's tools, the tool endpoint IF-25, the Engine pin IF-24, the trial of UB-03, and pointing the scripted client at the real tool endpoint (`DEL-11-01`); the capability list IF-29, the boundary IF-22, the native side carried from row P-47, and carrying the runner's hook into the product (`DEL-10-01`); the window shell, IF-28, and the first real-window step on the product's window (`DEL-10-06`); the workspace, the build and the hosted check (`DEL-01-01`); choosing the tests a change bears on (`DEL-01-02`); removing what is left of the earlier version and the history check over every carried part (`DEL-01-06`); measuring speed and memory early and as a regression, and the performance runner (`DEL-10-07`); section 7's final measurement, running both activity A paths and establishing the report empty in the product's window (`DEL-12-05`); the three harnesses (`DEL-11-03`); steps for exposed behaviour (its provider) and across pieces (the package integration owner), including integration of the thin path and activity A (PKG-10). Each is cited to its owner in CLM-004.

- **AC-001** — On macOS, a synthetic step file runs in a real application window built for the purpose, driven through a hook in the form the earlier application carries under its test-only build feature: its step acts in the window, and the value the window then shows, with its label, is the value the step expects. A synthetic step whose expected value is not the one shown fails the run. The step also continues after orderly quit and after abrupt termination, each in a new process. Source: REQ-001; decomposition §16 (DEL-01-04's check). Verified by VER-001.
- **AC-002** — A second synthetic step file, added in a folder of its own under `steps/` by a change that writes no other file of the runner, is run by the runner. Source: REQ-002. Verified by VER-002.
- **AC-003** — With no harness present and no provider key given, the scripted client makes a tool call that reaches a stub tool: the stub receives the tool name and the arguments the client sent, and the client reports the result the stub returned. With the stub not served, the call fails the run. Source: REQ-003; decomposition §16 (DEL-01-04's check). Verified by VER-003.
- **AC-004** — In the change check on a pull request, the runner runs on macOS with the synthetic step file and the scripted call. A pull request that carries a synthetic step built to fail fails the change check. Only a fresh, correct result from this run at the checked head passes. Source: REQ-004. Verified by VER-004.
- **AC-005** — Each file of the real-window driver that this piece carries is under `product/checks/real-window/`, and its history reaches its path in one of row P-56's locations at `a47e75ffc9`. The files carried are those of the real-window driver in row P-56's locations. Source: REQ-005; PRD/CON-07. Verified by VER-005.
- **AC-006** — Nothing that row P-56 says goes is carried into `product/checks/real-window/`: no release, standing or handoff journey and no browser benchmark. Source: REQ-005; `EarlierVersionAccount.csv` row P-56. Verified by VER-006.
- **AC-007** — With no steps the report names every PRD §4 requirement. Steps from several pieces together remove exactly the requirements for which every IN item is assigned and demonstrated. Dropping any item's only evidence restores its requirement. Naming an item without exercising it, skipping it, missing the observation, failing the step or passing with its outcome falsified leaves it unproved. No credit for an unknown assignment, a requirement with no items, synthetic runs in the product report or an item unrelated to the named requirement. Source: REQ-006, decomposition §§15–16. Verified by VER-007.
- **AC-008** — The work contains none of the acts REQ-007 excludes. Source: REQ-007; CLM-004. Verified by VER-008.

## Production and Verification Method — Praxeology

Choices that define the product:

- The runner, its scripted client and the step files are at
  `product/checks/real-window/`, outside the product, with each capability's
  step files in its piece's own folder under `steps/`
  (`execution/PRODUCT_STRUCTURE.md`, Locations).
- What is carried is moved first, with its history, and adapted in its new
  place (PRD/CON-07).
- This piece lands in no part, and is none of the changes `AGENTS.md`
  (Verification) singles out for a targeted regression check. Its checks are
  cheap enough to run on every change (decomposition §16).
- An expected value in a step is never changed to make a step pass
  (`AGENTS.md`, Verification).

- **VER-001** — Executable check (observes the runner's output for a synthetic step file run on macOS in the window of an application built for the purpose): the step acts in that window and reads back the value shown with its label against the value it expects, and a control step whose expected value differs from the one shown makes the run fail; with judgment by the reviewer of the pull request (reads the purpose-built application's hook against the earlier application's form, `apps/desktop/src-tauri/src/native_smoke.rs` behind the `native-smoke` feature at `a47e75ffc9`, and confirms it is compiled only under a test-only build feature). Record process identities and exits on normal quit and forced termination without a close callback. After each restart require a new process and a fresh labelled observation in the continued step. A retained process, stale observation or missing continuation fails.
- **VER-002** — Executable check (observes which step files the runner runs): a change that adds a second synthetic step file in a folder of its own under `steps/` and writes no other file of the runner is run, and the runner's output shows both synthetic files run and their steps' results.
- **VER-003** — Executable check (observes the stub tool's record and the client's report, in a run with no harness present and no provider key given): compares the tool name and arguments the stub received with those the client sent, and the result the client reports with the one the stub returned, and, as a control, runs the call with the stub not served and observes the run fail.
- **VER-004** — Executable check (observes the change check's result on pull requests): on a pull request carrying a synthetic step built to fail, the change check runs the runner on macOS and fails; on one without it, the runner's synthetic step and scripted call pass in the same check. Compare their observations with the expected values at that head. In isolated trials remove a result, change its value, substitute another revision and replay a previous result at the same revision. Require each to fail.
- **VER-005** — Executable check (traces the history across all merge parents for each file the pull request names as carried from row P-56 and observes that each reaches its path at `a47e75ffc9`), with judgment by the reviewer of the pull request (reads the named list against row P-56's locations and the real-window driver there, and confirms no carried file arrives without that history).
- **VER-006** — Judgment by the reviewer of the pull request: reads what is carried into `product/checks/real-window/` against row P-56, and confirms that no release, standing or handoff journey and no browser benchmark is among it.
- **VER-007** — Executable check (observes reported requirements, missing items and step outcomes against a separate enumeration from PRD §4 and the two registers). In the runner's test window plant all AC-007 controls, including empty and unassigned inputs in test copies. For PRD/REQ-044 omit SOW-106 despite passing steps for other items, then observe both member ends and the greatest stress with its place on both sections. For PRD/REQ-018 show entry alone, then actual formation at the same position and section with factors and signed components (SOW-069 and SOW-070). In a partial-step control omit only the reduced section and leave the item unproved. Falsify the section and the combined result separately. Restore passing steps across pieces, omit each sole witness in turn and compare the exact report each time. Check shared items under each applicable requirement. Run synthetic evidence against the product report and require no credit.
- **VER-008** — Judgment by the reviewer of the pull request: reads the diff against REQ-007 and CLM-004, and confirms that no act REQ-007 excludes is in it.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is one small runner that every capability reuses through a step file of its own, with failures enforced by the change check rather than by machinery of the runner's own. That may never be gained by a step that cannot fail, or by driving anything other than the real application window.
- **AX-002** — Prefer one reusable client requiring neither a harness nor a provider. Never count a stub or interim entry as proof of the real tool path. Exercise the deployed tools under the same permissions and session limits as a harness.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001, OBJ-002, OBJ-003, OBJ-004, OBJ-005, OBJ-006 | REQ-001, CLM-001 | AC-001 | VER-001 | A runner that runs the step elsewhere than in a real application window, such as in a browser page serving a window's code, fails, because the check reads the value back from the window of the application built for the purpose. A step that only finds the value present, without comparing it and its label with the expected value, does not meet the criterion. The control step shows that a step which is not met fails the run. A hook compiled into every build of the purpose-built application, and not only under a test-only build feature, is found by the reviewer's reading. Distinct exits, fresh observations and process identities distinguish restarts from a page reload. Driving the product's window through the hook DEL-10-01 carries is first shown by DEL-10-06's check, not here. |
| OUT-001 | OBJ-001, OBJ-002, OBJ-003, OBJ-004, OBJ-005, OBJ-006 | REQ-002, CLM-001 | AC-002 | VER-002 | A runner that runs only step files listed in a file of its own fails, because the second file is added without writing any other file of the runner. |
| OUT-002 | OBJ-001, OBJ-002, OBJ-003, OBJ-004, OBJ-005, OBJ-006 | REQ-003, CLM-001 | AC-003 | VER-003 | A client that reports a result without reaching the stub fails, because the stub's own record is compared with what the client sent, and the call with the stub not served must fail. A client that needs a harness or a provider fails, because none is present. The check shows a call reaching a stub tool; it does not show the Engine's tool path or real tools, examined at DEL-11-01 under UB-03 (REQ-003). |
| OUT-003 | OBJ-013 | REQ-004, CLM-001 | AC-004 | VER-004 | A change check that does not run the runner on macOS, or that passes with a failing step, fails, because the pull request with the step built to fail must fail. A saved result cannot substitute for fresh evidence from the runner and client. Which of the runner's steps a change bears on is DEL-01-02's selection, not settled by the sources, and is not judged here. |
| OUT-001 | OBJ-001 | REQ-005, CLM-002 | AC-005 | VER-005 | A driver written afresh in the new place fails, because its history stops at the new path. The account does not list the driver's files, so whether the named list is complete is the reviewer's reading of row P-56's locations, not a test. |
| OUT-001 | OBJ-001 | REQ-005, CLM-002 | AC-006 | VER-006 | A release, standing or handoff journey or a browser benchmark carried into the new place is found by reading, not by a test. |
| OUT-001 | OBJ-001, OBJ-002, OBJ-003, OBJ-004, OBJ-005, OBJ-006 | REQ-006 | AC-007 | VER-007 | Compare the full PRD population and ledger against the union demonstrated. Missing native items, false observations and empty mappings must survive as gaps. The controlled examples test reporting. DEL-12-05 independently examines the actual steps and their outcomes. |
| OUT-001 | OBJ-013 | REQ-007, CLM-004 | AC-008 | VER-008 | The reviewer reads the diff against the owners in CLM-004, so an act that belongs to a neighbour is found by reading and not by a test. |
