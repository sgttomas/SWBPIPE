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

A runner drives the real application window, step by step, and drives the
assistant's tool path with a scripted client. Each later capability adds its
own step file, and the runner runs on macOS in the change check (the
description of DEL-01-04 in `Deliverables.csv`). It is the means by which a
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
27-node reference system, by the person's steps and by the scripted client,
by the integration owner PKG-10 with this piece's runner (decomposition §16).

| Scope item | What it asks | This piece contributes | Objective |
|---|---|---|---|
| SOW-197 | Every change passes a check that runs the tests it bears on before it merges. | The runner, run on macOS in the change check, so that the real-window steps a change bears on run before it merges. Choosing which tests a change bears on is DEL-01-02's, which shares this item with DEL-01-03 | OBJ-013 |
| SOW-215 | Each requirement is shown by using the product, in the real application window, on a model built for the purpose. | The runner and its scripted client, in which each capability's step file runs. Each step file is written by the piece of work that adds the capability. Showing that every requirement has been shown is TBD-001 | OBJ-001 to OBJ-006 |

## Deliverable Definition — Ontology

Words:

- The **real application window** is the window of the SWBPIPE application,
  as built, on macOS (`docs/PRD.md` §7; PRD/CON-08).
- A **step** is one act made in the window, or one call made through the
  scripted client, with what it expects to observe. A **step file** holds the
  steps of one piece of work, in that piece's own folder under `steps/` in this
  piece's location, `steps/DEL-nn-nn/` (`execution/PRODUCT_STRUCTURE.md`,
  Locations).
- The **scripted client** calls SWBPIPE's tools as a harness would, with no
  harness and no provider (decomposition §16, the thin path; the description
  of DEL-11-01 in `Deliverables.csv`).
- The **tool path** is the Chirality Engine's tool path, a session-bound
  loopback endpoint with a bearer secret (decomposition §18, UB-03), by which
  SWBPIPE's tools reach a harness (PRD/CON-06). Under the fallback of
  decomposition §16 it is SWBPIPE's tool endpoint, IF-25, called directly.
- A **stub tool** is a tool served for this piece's own check only
  (decomposition §16).
- The **change check** is the check every change passes before it merges
  (PRD/CON-04): the hosted check, `harness`, which builds and tests the new
  structure (DEL-01-01), running the tests a change bears on (DEL-01-02).

- **OUT-001** — The window driver: the runner that drives the window of the SWBPIPE application, as built, step by step from the step files under `steps/`, at the planned code location `product/checks/real-window/`. Serves SOW-197 and SOW-215.
- **OUT-002** — The scripted client, at `product/checks/real-window/`, through which a step calls SWBPIPE's tools by the tool path. Serves SOW-215.
- **OUT-003** — The runner's own check: a synthetic step file under `steps/`, a stub tool, and their run on macOS in the change check. Serves SOW-197 and SOW-215.

Where it lands and what it rests on:

- **CLM-001** — This piece of work lands in no part of the product (section 15, Allocation: "none (test runner)"; kept current in `execution/PRODUCT_STRUCTURE.md`). It defines no published entry (section 14), removes no departure (section 13), and is named in no order of section 15. Its location is outside the product and belongs to no part: `product/checks/real-window/`, the real-window test runner and its scripted client; each capability's step files are under `steps/` there, in a folder named for the piece of work that adds the capability and writes them (`execution/PRODUCT_STRUCTURE.md`, Locations; section 15, "Shared things outside the product"). Because it lands in no part and changes no path a recorded result passes through, it carries no comparison under PRD/CON-01 (section 15, "CON-01 travels with consequence"). It uses, and does not define, IF-25, the tool endpoint a harness or a scripted client calls, defined by DEL-11-01, which must hold "reaches only what the person has open; makes no file; every change recorded as the assistant's, for its request"; and IF-24, the Engine's embedding and tool path at a pinned revision, whose revision is chosen when DEL-11-01 starts (section 14; section 19, OI-07). When it may start: no order of section 15 names it, and it is in phase 2 (section 10); the sources say no more. Its own check runs a synthetic step in the real application window (decomposition §16). The sources do not say which build of the application, or what of its window, that step runs in, and they order this piece against no piece of work that builds the application or its window; that is undecided. What the application must carry so that the runner can drive its window is TBD-002.
- **CLM-002** — What is carried from the earlier version. `EarlierVersionAccount.csv` row P-56, the real-window test driver and performance runner, at `apps/desktop/native-smoke/`, `apps/desktop/walkthrough/` and `apps/desktop/e2e/`, is adapted: "The real-window driver and the performance runner are kept as section 7's instrument; release, standing and handoff journeys and the browser benchmark go." The row names DEL-01-04 and DEL-10-07. This piece carries the real-window driver (its anticipated artifacts in `Deliverables.csv`: "window driver"): it is moved with its history into `product/checks/real-window/` and changed only there (PRD/CON-07; PRD/CON-10). At `a47e75ffc9`:
  - `apps/desktop/native-smoke/run.mjs` builds the application with the cargo feature `native-smoke` (`run.mjs:302`) and launches it;
  - the application evaluates `apps/desktop/native-smoke/driver.js` in its own webview once the page has loaded (`apps/desktop/src-tauri/src/native_smoke.rs:1149-1185`), and that file is compiled only with the feature (`apps/desktop/src-tauri/src/lib.rs:49-52`; `apps/desktop/src-tauri/Cargo.toml:14-16`);
  - `apps/desktop/walkthrough/native/run.mjs` launches the same build (its header, lines 7-10).

  A hosted macOS runner has been shown able to do this with the earlier application. In a trial recorded in pull request 742 (closed unmerged), which passed twice, a GitHub-hosted Apple-silicon runner built the application with that feature, opened its window, sent one menu command through the hook and read the outcome back from the window. The trial found two things a check on that runner needs: the frontend type check ran out of memory at Node's default heap and passed with the heap raised for that step; and the runner's display, 1024 by 768, is smaller than the window's minimum size, 1280 by 800, which reading the page did not mind but a step that clicks by screen position or compares screenshots would. It did not establish: reliability beyond two runs on one runner image; the time taken with cold caches; that a step whose expectation is not met fails the run; that it runs as a job of `harness` on a pull request; the scripted client or the tool path; or anything about the rebuilt application.

  The account does not list the driver file by file. It does not say which of DEL-01-04 and DEL-10-07 carries the performance runner; that is undecided. It says nothing of the browser tests in `apps/desktop/e2e/` other than the benchmark. The runner imports helpers outside the row's locations (`apps/desktop/scripts/appBinaryBinding.mjs` and `apps/desktop/scripts/worktreeBuildLock.mjs`, `run.mjs:138` and `:148`), for which the account has no row. The application's side of the driver, `native_smoke.rs`, is in the location of row P-47, the native side, adapted by DEL-10-01 and DEL-12-01; that row's account of what changes does not name it, and no source gives any piece of work the act of providing, in the rebuilt application, what the runner needs there (TBD-002). Running the runner in the change check is work to do: at `a47e75ffc9` the hosted workflows name the native-smoke folder only to run its tooling's own tests, which "build and launch no app" (`.github/workflows/piping-desktop-e2e.yml:231-236`), in a workflow no pull request runs (lines 1-3). No row of the account carries a scripted client; it is written new.
- **CLM-003** — What relies on this piece. The thin end-to-end path is carried by the integration owner, PKG-10, using this piece's runner; its fifth step is the cantilever built and solved by the scripted client through the Engine's tool path, with no harness and no provider, and one of its changes undone (decomposition §16). OBJ-001's walk-through of activity A uses the runner (decomposition §16). Section 16 names real-window steps or the scripted client in the checks of DEL-05-04, DEL-09-04, DEL-10-03, DEL-10-04, DEL-10-05, DEL-10-08, DEL-10-10, DEL-11-01 and DEL-11-04, and in OBJ-011's real-window checks (DEL-10-02, DEL-10-05, DEL-04-03). Section 11 names real-window steps in the separations made by DEL-10-05 and DEL-10-08. DEL-05-04 and DEL-05-05 declare needs on this piece: the scripted client making a change through the tool path, and the runner running a step file of their own.
- **CLM-004** — Neighbouring work that a builder might take for this piece's:
  - `DEL-11-01`: the assistant's tools, served from the one capability list; the tool endpoint IF-25; the pin of the Chirality Engine, IF-24; and trying whether the scripted client can use the Engine's tool path with no harness (UB-03), which its first check does (decomposition §19). Its register row also lists a scripted client among its anticipated artifacts; the sources do not say whether that is this piece's client or a second one, and that is undecided.
  - `DEL-10-01`: the one capability list IF-29 and the boundary between window and native side IF-22, which it defines in the application core, MOD-19, and the native side carried from row P-47 as that row's account of what changes says. This piece lands in no part (CLM-001), so it writes nothing in the application; what the application must carry for the runner is TBD-002 and is not this neighbour's by any source.
  - `DEL-10-06`: the window shell and its extension point for panels, IF-28.
  - `DEL-01-01`: the workspace, the build, and the hosted check `harness`.
  - `DEL-01-02`: choosing the tests a change bears on, and checking generated files against their generators.
  - `DEL-01-06`: removing what is left of the earlier version once nothing new depends on it, and the history check over every carried part.
  - `DEL-10-07` and `DEL-12-05`: measuring speed and memory as `docs/PRD.md` §7 says.
  - `DEL-11-03`: the three harnesses, through which the Engine's tool path is first shown if UB-03 is false.
  - Each capability's step file: the piece of work that adds the capability (section 15; `execution/PRODUCT_STRUCTURE.md`, Locations).
  - The thin path and the walk-through of activity A: the integration owner, PKG-10 (decomposition §16).

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The runner drives the window of the SWBPIPE application, as built, on macOS, step by step. Each step acts in the window by using the product, or reads what it shows, and compares what is shown, with its label, against what the step expects. A step whose expectation is not met fails the run. Source: the description of DEL-01-04 in `Deliverables.csv`; SOW-215 (`docs/PRD.md` §7); SOW-197 (PRD/CON-04); decomposition §16.
- **TBD-002** — The act of giving the rebuilt application whatever it must carry so that the runner can drive its real window step by step and read what it shows. At `a47e75ffc9` that is a hook compiled into the application's own native side under a test-only build feature (`apps/desktop/src-tauri/src/native_smoke.rs`; CLM-002). This piece lands in no part of the product (section 15, Allocation), so it cannot write it. Row P-47's location includes the earlier file, but its account of what changes does not name it, and neither row P-56, nor sections 13 to 16 of the decomposition, nor `execution/PRODUCT_STRUCTURE.md` gives the act to any piece of work. So the accepted decomposition gives this act to no piece of work. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. Waiting on it: REQ-001, AC-001 and VER-001, and through them the steps every other piece of work runs in the real window.
- **REQ-002** — Each capability adds its own step files in a folder named for the piece of work that adds the capability, under `steps/` (`steps/DEL-nn-nn/`), written by that piece, and the runner runs them without that piece writing any other file of the runner. Source: the description of DEL-01-04 in `Deliverables.csv` ("each later capability adds its own step file"); section 15, "Shared things outside the product"; `execution/PRODUCT_STRUCTURE.md`, Locations.
- **REQ-003** — The scripted client drives the assistant's tool path: a step can call SWBPIPE's tools through it, as a harness would, with no harness and no provider. The path is the Chirality Engine's tool path. Whether a scripted client can use it with no harness and no provider is untried (UB-03, decomposition §18), and DEL-11-01's first check tries it (decomposition §19). If it cannot, the scripted client calls SWBPIPE's tool endpoint (IF-25) directly, and the Engine's path is first shown at DEL-11-03 (decomposition §16 and §18). By which of the two the stub tool of this piece's own check is reached is undecided: the Engine's revision is chosen when DEL-11-01 starts (OI-07), and IF-25 is DEL-11-01's. Source: the description of DEL-01-04 in `Deliverables.csv`; decomposition §16 (DEL-01-04's check, the thin path, OBJ-001, OBJ-005); the description of DEL-11-01 in `Deliverables.csv`.
- **REQ-004** — The runner runs on macOS in the change check, so that a change's real-window steps run before it merges, and a step that fails there fails the check. Choosing the tests a change bears on is DEL-01-02's; which of the runner's steps a change bears on is not settled by the sources. The runner's own check is cheap enough to run on every change while the work is under way. Source: the description of DEL-01-04 in `Deliverables.csv`; SOW-197; OBJ-013; PRD/CON-04; decomposition §16 ("Cheap": yes).
- **REQ-005** — What this piece carries of row P-56, the real-window driver, is moved with its history into `product/checks/real-window/` and changed only there. What the row says goes, the release, standing and handoff journeys and the browser benchmark, is not carried, and what is left is removed by DEL-01-06 once nothing new depends on it. Source: PRD/CON-07; PRD/CON-10; `EarlierVersionAccount.csv` row P-56; the description of DEL-01-06 in `Deliverables.csv`; CLM-002.
- **REQ-006** — Each requirement of `docs/PRD.md` §4 is shown by using the product, in the real application window, on a model built for the purpose. This piece supplies the runner in which that is done; the act of showing each requirement, and of establishing that none is left unshown, waits on TBD-001. Source: SOW-215; `docs/PRD.md` §7.
- **TBD-001** — The act of showing each requirement of `docs/PRD.md` §4 by using the product in the real application window, on a model built for the purpose, and of establishing that none is left unshown. `ScopeLedger.csv` gives SOW-215, which states it, to this piece of work alone. The rest of the decomposition gives this piece the runner, whose own check observes one synthetic step (decomposition §16), and gives each capability's step file to the piece of work that adds the capability (section 15, "Shared things outside the product"; `execution/PRODUCT_STRUCTURE.md`, Locations). Section 16's checks of many pieces observe something other than real-window steps (for example the expected values of DEL-03-04 and the evaluator tests of DEL-08-01), and no piece is given a check that every requirement has been shown. So the accepted decomposition gives this act to no piece of work. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. Waiting on it: REQ-006, AC-007 and VER-007.
- **REQ-007** — This deliverable shall perform no act owned by another deliverable and shall perform no act owned by another package. The acts it excludes: the assistant's tools, the tool endpoint IF-25, the Engine pin IF-24, and the trial of UB-03 (`DEL-11-01`); the capability list IF-29, the boundary IF-22 and the native side carried from row P-47 (`DEL-10-01`); the window shell and IF-28 (`DEL-10-06`); the workspace, the build and the hosted check (`DEL-01-01`); choosing the tests a change bears on (`DEL-01-02`); removing what is left of the earlier version and the history check over every carried part (`DEL-01-06`); measuring speed and memory (`DEL-10-07`, `DEL-12-05`); the three harnesses (`DEL-11-03`); each capability's step file (the piece of work that adds the capability); and the thin path and the walk-through of activity A (PKG-10). Each is cited to its owner in CLM-004.

- **AC-001** — On macOS, a synthetic step file runs in the window of the SWBPIPE application, as built: its step acts in the window, and the value the window then shows, with its label, is the value the step expects. A synthetic step whose expected value is not the one shown fails the run. Source: REQ-001; decomposition §16 (DEL-01-04's check). Verified by VER-001.
- **AC-002** — A second synthetic step file, added in a folder of its own under `steps/` by a change that writes no other file of the runner, is run by the runner. Source: REQ-002. Verified by VER-002.
- **AC-003** — With no harness present and no provider key given, the scripted client makes a tool call that reaches a stub tool: the stub receives the tool name and the arguments the client sent, and the client reports the result the stub returned. With the stub not served, the call fails the run. Source: REQ-003; decomposition §16 (DEL-01-04's check). Verified by VER-003.
- **AC-004** — In the change check on a pull request, the runner runs on macOS with the synthetic step file and the scripted call. A pull request that carries a synthetic step built to fail fails the change check. Source: REQ-004. Verified by VER-004.
- **AC-005** — Each file of the real-window driver that this piece carries is under `product/checks/real-window/`, and `git log --follow` on it reaches its path in one of row P-56's locations at `a47e75ffc9`. The files carried are those of the real-window driver in row P-56's locations. Source: REQ-005; PRD/CON-07. Verified by VER-005.
- **AC-006** — Nothing that row P-56 says goes is carried into `product/checks/real-window/`: no release, standing or handoff journey and no browser benchmark. Source: REQ-005; `EarlierVersionAccount.csv` row P-56. Verified by VER-006.
- **AC-007** — Each requirement of `docs/PRD.md` §4 is shown by a step run by this runner in the real application window, on a model built for the purpose. Source: REQ-006; SOW-215. Verified by VER-007.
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

- **VER-001** — Executable check (observes the runner's output for a synthetic step file run on macOS): the window the synthetic step acts in is that of the SWBPIPE application as built, the step acts in it and reads back the value shown with its label against the value it expects, and a control step whose expected value differs from the one shown makes the run fail.
- **VER-002** — Executable check (observes which step files the runner runs): a change that adds a second synthetic step file in a folder of its own under `steps/` and writes no other file of the runner is run, and the runner's output shows both synthetic files run and their steps' results.
- **VER-003** — Executable check (observes the stub tool's record and the client's report, in a run with no harness present and no provider key given): compares the tool name and arguments the stub received with those the client sent, and the result the client reports with the one the stub returned, and, as a control, runs the call with the stub not served and observes the run fail.
- **VER-004** — Executable check (observes the change check's result on pull requests): on a pull request carrying a synthetic step built to fail, the change check runs the runner on macOS and fails; on one without it, the runner's synthetic step and scripted call pass in the same check.
- **VER-005** — Executable check (runs `git log --follow` on each file the pull request names as carried from row P-56 and observes that each reaches its path at `a47e75ffc9`), with judgment by the reviewer of the pull request (reads the named list against row P-56's locations and the real-window driver there, and confirms no carried file arrives without that history).
- **VER-006** — Judgment by the reviewer of the pull request: reads what is carried into `product/checks/real-window/` against row P-56, and confirms that no release, standing or handoff journey and no browser benchmark is among it.
- **VER-007** — Executable check (observes, for each requirement listed in `docs/PRD.md` §4, a step file that names it and whose steps pass in the real application window on a model built for the purpose, and that the same steps fail when the outcome the requirement asks for is made false in that model or that run), with judgment by an independent reviewer that each step performs the act the requirement is about and reads from the window the outcome the requirement asks for: its owner and when it runs wait on TBD-001.
- **VER-008** — Judgment by the reviewer of the pull request: reads the diff against REQ-007 and CLM-004, and confirms that no act REQ-007 excludes is in it.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is one small runner that every capability reuses through a step file of its own, with failures enforced by the change check rather than by machinery of the runner's own. That may never be gained by a step that cannot fail, or by driving anything other than the real application window.
- **AX-002** — Better is a scripted client that calls the tools exactly as a harness would and needs nothing a harness or a provider supplies. That may never be gained by a client that reaches SWBPIPE by a route the assistant's tools are not served on.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001, OBJ-002, OBJ-003, OBJ-004, OBJ-005, OBJ-006 | REQ-001, CLM-001 | AC-001 | VER-001 | A runner that runs the step elsewhere than in the window of the SWBPIPE application as built, such as in a browser page serving the window's code, fails, because the check reads the value back from that application's window. A step that only finds the value present, without comparing it and its label with the expected value, does not meet the criterion. The control step shows that a step which is not met fails the run. Whether a step can be run in the real window at all waits on TBD-002, which gives no piece the act of fitting the application to be driven; until it is settled, this criterion cannot be examined and is not passed. |
| OUT-001 | OBJ-001, OBJ-002, OBJ-003, OBJ-004, OBJ-005, OBJ-006 | REQ-002, CLM-001 | AC-002 | VER-002 | A runner that runs only step files listed in a file of its own fails, because the second file is added without writing any other file of the runner. |
| OUT-002 | OBJ-001, OBJ-002, OBJ-003, OBJ-004, OBJ-005, OBJ-006 | REQ-003, CLM-001 | AC-003 | VER-003 | A client that reports a result without reaching the stub fails, because the stub's own record is compared with what the client sent, and the call with the stub not served must fail. A client that needs a harness or a provider fails, because none is present. The check shows a call reaching a stub tool; it does not show the Engine's tool path or real tools, which DEL-11-01's check shows, and the route of the stub call is undecided (REQ-003). |
| OUT-003 | OBJ-013 | REQ-004, CLM-001 | AC-004 | VER-004 | A change check that does not run the runner on macOS, or that passes with a failing step, fails, because the pull request with the step built to fail must fail. Which of the runner's steps a change bears on is DEL-01-02's selection, not settled by the sources, and is not judged here. |
| OUT-001 | OBJ-001 | REQ-005, CLM-002 | AC-005 | VER-005 | A driver written afresh in the new place fails, because its history stops at the new path. The account does not list the driver's files, so whether the named list is complete is the reviewer's reading of row P-56's locations, not a test. |
| OUT-001 | OBJ-001 | REQ-005, CLM-002 | AC-006 | VER-006 | A release, standing or handoff journey or a browser benchmark carried into the new place is found by reading, not by a test. |
| OUT-001 | OBJ-001, OBJ-002, OBJ-003, OBJ-004, OBJ-005, OBJ-006 | REQ-006 | AC-007 | VER-007 | The population is the requirements of `docs/PRD.md` §4, not the step files that exist, so a requirement with no step fails. A step that opens a panel, passes and names a requirement it does not exercise shows nothing: each step is made to fail by falsifying the outcome its requirement asks for, and the reviewer judges that the act and the outcome read are the requirement's. It cannot be examined until TBD-001 is settled, and it is not passed meanwhile. |
| OUT-001 | OBJ-013 | REQ-007, CLM-004 | AC-008 | VER-008 | The reviewer reads the diff against the owners in CLM-004, so an act that belongs to a neighbour is found by reading and not by a test. |
