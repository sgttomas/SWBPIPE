---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-12-01
package_id: PKG-12
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-204, SOW-206, SOW-223]
package_objective_refs: [OBJ-014]
---

# Signed and notarized application

## Purpose and Objective Traceability

"SWBPIPE is a signed and notarized macOS application that runs on macOS 15
or later on Apple silicon, and nothing in how it is built makes Windows
harder" (`Deliverables.csv`, DEL-12-01). This piece makes the application
core's packaging, and the configuration for signing and notarizing it, such
that the owner, with the owner's own credentials, can turn a build of the
product into an application that Gatekeeper lets open on a clean macOS 15
machine, and that runs there, solve process and harness included. Signing,
notarizing and publishing any release, and its licence, stay the owner's
(`docs/PRD.md` §9).

It serves OBJ-014, "The first release is a signed and notarized macOS
application for macOS 15 or later on Apple silicon, with a user guide and
notes on its theory, built so that Windows is not made harder"
(decomposition §4), whose check is "A signed and notarized build on macOS
15; the guide and notes reviewed", carried by DEL-12-01 to DEL-12-03
(§16). The guide and the notes are DEL-12-02's and DEL-12-03's.

The piece of work is DEL-12-01 in PKG-12, "Release and fitness for use", of
the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md). It is in
phase 5, release, of size S, of type `CI_CD_CHANGE`; its anticipated
artifacts are "packaging; signing and notarization configuration"
(`Deliverables.csv`).

| Scope item | What this piece contributes | Objectives | PRD |
|---|---|---|---|
| SOW-204 | The packaged application runs on macOS 15 or later on Apple silicon: it declares no later minimum, its code is for Apple silicon, and the signed build opens and runs on a clean macOS 15 machine. | OBJ-014 | PRD/CON-08 |
| SOW-206 | What is macOS-only in packaging, signing and notarizing stays in the packaging's macOS settings and in the signing and notarization steps, so that Windows is not made harder. DEL-01-01 shares the item for the structure and its build. | OBJ-014 | PRD/CON-08 |
| SOW-223 | The configuration by which the owner signs and notarizes the application for the owner's own use; the acts of signing, notarizing and publishing, and the licence, are the owner's (the item's note). | OBJ-014 | `docs/PRD.md` §9 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (§3), with these of this piece's own:

- The **bundle** is the macOS application bundle (`.app`) the packaging
  produces from a commit: the window, the native side, and every executable
  the application starts from code of its own.
- **Signed and notarized** is the state Apple's tools give a bundle signed
  with a Developer ID identity and accepted by Apple's notary service;
  **Gatekeeper** is the part of macOS that assesses a bundle carrying the
  quarantine attribute before its first launch (§16 names it as what this
  piece's check observes).
- The **owner's signed build** is a bundle built from this piece's head
  commit and signed and notarized by the owner with the owner's credentials
  (§7, NI-10) through this piece's configuration.
- A **clean macOS 15 machine** is, for the check, a fresh installation of
  macOS 15 on Apple silicon with no developer tools, no Rosetta, nothing of
  SWBPIPE and no exception added to Gatekeeper. Who provides it is TBD-001.
- A **run-time exception** is an entitlement that relaxes the hardened
  runtime for the bundle or for an executable in it.

Outputs:

- **OUT-001** — The packaging of the application core (MOD-19) at `product/app/`: the bundle's configuration for macOS 15 or later on Apple silicon, adapted from P-47's packaging in place. Serves SOW-204 and SOW-206.
- **OUT-002** — The signing and notarization configuration, with the steps by which the owner signs and notarizes the bundle with the owner's own credentials, holding no credential. Serves SOW-223, SOW-204 and SOW-206.
- **OUT-003** — The packaging's checks: the bundle's declared minimum and architecture, its run-time exceptions against the list committed with it, and its unsigned packaging without credentials. Serves SOW-204, SOW-206 and SOW-223.

Claims:

- **CLM-001** — Where the work lands (§15, Allocation; `execution/PRODUCT_STRUCTURE.md` §15): "MOD-19 changes (packaging, signing and notarization)". MOD-19, the application core, "Holds the open model, its history and results; declares every capability once; serves the window; makes every file act the person asks for; lets nothing leave the application but the provider connection", hides "The boundary between window and native side", is PKG-10's, and is high consequence (§13). Its planned location is `product/app/` (`execution/PRODUCT_STRUCTURE.md` §13, Locations). This piece defines no published entry (§14) and removes no departure from the order (§13, D-1 to D-9). MOD-19's entries are DEL-10-01's, and what must hold of them holds through this change: IF-22, window to native side, "The window holds no model of its own; what the window sends is checked before it is acted on; an old result is never presented as current"; IF-29, the one capability list, "Commands and tools are served from the list, never declared again; a capability not on the list cannot be called" (§14).
- **CLM-002** — What the accepted account (`EarlierVersionAccount.csv`) says for the row that names this piece, at `a47e75ffc9`. P-47, "Native side: commands, solve worker in a child process, job registry, memory pool, packaging", at `apps/desktop/src-tauri/`, is adapted by DEL-10-01 and DEL-12-01, serving PRD/REQ-031, PRD/REQ-033, PRD/REQ-035, PRD/REQ-080, PRD/CON-08 and `docs/PRD.md` §9: "Holds the open model and its history; lib.rs (14,162 lines) split by area; the worker takes the model from the native side and loses its attestation frame." Adapted means "moved with its history, then changed as the row says" (§11), so what the row does not change is carried as it is. Section 5 names `tauri.conf.json` among P-47's files; at `a47e75ffc9` its `bundle` section declares the `app` target, the icons `icons/icon.icns` and `icons/icon.png`, the hardened runtime and a minimum system version of 15.0 (`apps/desktop/src-tauri/tauri.conf.json:26-37`). DEL-10-01 moves P-47's files and this piece changes the packaging after it (DEL-10-01/CLM-002, which says the same).
- **CLM-003** — When the work may start, and what it rests on. It is in phase 5 (§10); the build starts on the owner's word. "MOD-19 order: DEL-10-01 > DEL-10-09 > DEL-10-08 > DEL-12-01" (§15): this piece's change to MOD-19 lands after DEL-10-08's, and is the last of the four. The order orders changes to MOD-19; the sources say no more of when this piece may start than its phase. Its check uses what earlier pieces build: the solve process (DEL-10-01), the layout table (DEL-10-02) and the thin path's cantilever (§16), and a harness the person installs through the Chirality Engine's installation and SWBPIPE starts under its limits (DEL-11-02, DEL-11-03; §19, OI-07). Its check is not cheap ("needs the owner's credentials", §16), and for such checks "the expensive run is made once at the end of the work, and a small model is used for every change" (§19). What relies on it: OBJ-014's check (§16); DEL-01-06's history check over P-47, which names this piece (DEL-01-06's declared need on it); and DEL-01-05's scope, which says the population of shipped text can be examined once the application is packaged (DEL-01-05, ontology), an act the sources do not give this piece.
- **CLM-004** — PRD/CON-01 does not travel through this piece. Section 15 names, among the paths a recorded result passes through on its way to the person, model records, the solver kernel, result records, loads, stress recovery, case solving, the solve process and how it publishes results (DEL-10-01), the project file (DEL-06-01) and hanger sizing (DEL-03-10); it does not name packaging or this piece, and §16's check for this piece observes "Gatekeeper". This piece carries no comparison with the recorded results, uses no reference package, and releases no recorded result.
- **CLM-005** — What neighbouring pieces own, which a builder might take for this piece's: moving P-47's files into the new structure with their history, the solve process (IF-23) and the application core's entries IF-22 and IF-29 are `DEL-10-01`'s; answering natively what the window computed with the browser copy of the core, and removing its browser build, are `DEL-10-09`'s; the window working from the native side is `DEL-10-08`'s; the new structure, its build and the hosted check, with the structure tying the product to no one platform beyond the native shell, are `DEL-01-01`'s; the scans for protected standards content, private data and anything that evaluates CAEPIPE are `DEL-01-05`'s; removing what is left of the earlier version, and the history check over every carried part, are `DEL-01-06`'s; the real-window runner is `DEL-01-04`'s; the keychain, the provider connection and the limits on a harness (IF-26, IF-27) are `DEL-11-02`'s; the three harnesses, their installation offered through the Chirality Engine and each completing a tool call inside its limits are `DEL-11-03`'s; the user guide is `DEL-12-02`'s; the notes on the theory are `DEL-12-03`'s; the interface criteria and scoring, and preparing the owner's trial, are `DEL-12-04`'s; section 7's final measurement on the least machine is `DEL-12-05`'s. Sources: §15, Allocation; §16; §17; `Deliverables.csv`; `EarlierVersionAccount.csv`.
- **CLM-006** — Reserved to the owner (`docs/PRD.md` §9; `AGENTS.md`, "The owner's"; `docs/RELEASE_TARGET_v1.0.md`, "Reserved to the owner"): signing and notarizing the application, publishing any release, its licence and legal sign-off, the signing and notarization credentials (§7, NI-10: "The owner's. Never in Git."), acceptance and issuance, accepting a risk, and the verdict on the product. Also the owner's: any tolerance or threshold, including those for the reference sets' criteria and for PRD/CON-01's comparison, which are to be set to engineering practice on a proposal Agent 0 owes the owner; until the owner decides, every reference criterion stays as its reference set states it and PRD/CON-01's test stays as `docs/PRD.md` has it (§19, "Tolerances"). This scope copies no threshold and invents none. A check passed, a review done or a merge made implies no acceptance and no release.

Not allocated by the decomposition:

- **TBD-001** — The clean macOS 15 machine on Apple silicon that this piece's check needs (§16, "opens on a clean macOS 15 machine"). Section 7 lists the inputs the work needs from outside and who holds each; it names no such machine, and the least machine it names (NI-08) is linked to the development host. The accepted decomposition does not yet give this input to anyone. It is settled when the decomposition names it among section 7's inputs, with who holds it; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. What waits on it: REQ-002 and REQ-003, AC-002, AC-003 and AC-004, and VER-002, VER-003 and VER-004, which cannot be examined until then and are not passed meanwhile.

Not settled by the sources, and stated here as such:

- Whether the earlier version's signing, notarization and packaging scripts are carried. At `a47e75ffc9`, `tools/release/` holds `build_signed_app.py`, `notarize_app.py` and `package_release_artifact.py`, whose opening lines say they build the signed `.app`, notarize it, and package it (`:2` of each); no row of `EarlierVersionAccount.csv` names `tools/release/`. Either way this scope holds: a file of the earlier version this piece carries arrives with its history (REQ-006), and what it writes afresh is held to the same criteria.
- Whether the bundle carries third-party notices, and which. The packaging carried as it is (CLM-002) lists among the bundle's resources `docs/THIRD_PARTY_NOTICES.md` (`tauri.conf.json:29-31`); that file is outside P-47's location and no row of the account names it, so it is not carried, and DEL-01-06 removes it with what is left. What notices the bundle carries is a licence matter, the owner's (CLM-006); no criterion here requires or forbids them.
- Whether the user guide (DEL-12-02) and the notes on the theory (DEL-12-03) are packaged inside the bundle or accompany it. `docs/PRD.md` §9 says the first release comes "with a user guide and notes on the theory it implements"; it does not say where they sit, and the scopes of DEL-12-02 and DEL-12-03 leave it open in the same terms. No criterion here requires or forbids either. Whether the builds that DEL-12-04 puts before its reviewers and DEL-12-05 measures must be this piece's signed build is left open by those scopes, and nothing here decides it.
- Whether each of the three harnesses PRD/REQ-078 names must be started from the owner's signed build, or one suffices. Section 18 states the untried behaviour as "Notarization of a Tauri application that starts a solve process and sandboxed harnesses" (UB-12). AC-004 requires at least one, which either reading passes for the harness started; under the reading that each is required, the others are not examined by this scope and are not passed by it.
- Whether a packaged build of the application is a path a recorded result passes through on its way to the person, so that PRD/CON-01's comparison should run through it; section 15 does not name it (CLM-004).
- What the cheap check run on every change is for this piece, where §19 says "a small model is used for every change"; the sources say no more.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The bundle is a macOS application for macOS 15 or later on Apple silicon: it declares a minimum system version no later than macOS 15, its executable code is for Apple silicon, and it holds every executable the application starts from code of its own. Source: SOW-204; PRD/CON-08; `Deliverables.csv`, DEL-12-01.
- **REQ-002** — The application is signed and notarized: through this piece's configuration, the owner, with the owner's credentials, signs every piece of code in the bundle and has the bundle notarized, and Gatekeeper accepts the owner's signed build on a clean macOS 15 machine, which opens it with no override. Source: SOW-223; `docs/PRD.md` §9; decomposition §16, DEL-12-01's row ("A signed and notarized build opens on a clean macOS 15 machine"; "Gatekeeper").
- **REQ-003** — The owner's signed build runs on that machine, including the processes it starts: it solves a model in its solve process, and starts a harness under its limits. Source: SOW-204 ("runs"); decomposition §18, UB-12; §13, MOD-18 and MOD-22; PRD/REQ-078.
- **REQ-004** — No credential enters the repository: the packaging and the signing and notarization configuration hold no credential and no file that holds one, and take the owner's credentials only from outside the repository, at the owner's act. Source: decomposition §7, NI-10 ("Never in Git"); `AGENTS.md`, Boundaries ("No credentials in Git"); SOW-223, note.
- **REQ-005** — Nothing in how the application is packaged, signed or notarized makes Windows harder: what is macOS-only sits in the packaging's macOS settings and in the signing and notarization steps, and the build of every part needs neither signing nor notarization. Source: SOW-206; PRD/CON-08; decomposition §17 ("Windows later").
- **REQ-006** — The packaging is adapted in place, keeping its history: the packaging files of P-47 that DEL-10-01 carries into `product/app/` (`tauri.conf.json` and the two icons it lists) are changed where they are, and after this piece's change `git log --follow` on each reaches its location at `a47e75ffc9`; any other file of the earlier version this piece carries arrives the same way. Source: PRD/CON-07; SOW-202; `EarlierVersionAccount.csv`, P-47; decomposition §11 (adapted: "moved with its history, then changed as the row says").
- **REQ-007** — Where this piece sets what the application's code may do at run time, it changes permissions (`AGENTS.md`, Verification; MOD-19 is high consequence, §13): the run-time exceptions the bundle carries are exactly those a list held by the regression check names, each named in the pull request with what needs it; the author adds a targeted regression check of them, and the reviewer runs the decisive comparison on the owner's signed build. Source: `AGENTS.md`, Verification; decomposition §13, MOD-19.
- **REQ-008** — The acts CLM-006 reserves stay the owner's: this piece performs none of them and assigns none to an agent; it makes no release, tag, publication or upload, and nothing it writes says the product is accepted or released. Source: `docs/PRD.md` §9; SOW-223, note; `AGENTS.md`, "The owner's"; CLM-006.
- **REQ-009** — DEL-12-01 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-005 belong to `DEL-10-01`, `DEL-10-09`, `DEL-10-08`, `DEL-01-01`, `DEL-01-05`, `DEL-01-06`, `DEL-01-04`, `DEL-11-02`, `DEL-11-03`, `DEL-12-02`, `DEL-12-03`, `DEL-12-04` and `DEL-12-05`; each is cited to its owner in CLM-005. It lands only in MOD-19. Source: decomposition §15, Allocation; `Deliverables.csv`.

Acceptance criteria:

- **AC-001** — The bundle the packaging produces at this piece's head declares a minimum system version no later than 15.0, and every executable file in it has Apple silicon (arm64) code built for a minimum macOS no later than 15.0. Verified by VER-001.
- **AC-002** — The owner's signed build, on a clean macOS 15 machine with the quarantine attribute set on it, is accepted by Gatekeeper as notarized Developer ID software, its code signature verifies in full, and it opens on first launch with no override; an unsigned bundle of the same commit, placed there the same way, is refused. Verified by VER-002.
- **AC-003** — On that machine the owner's signed build solves the thin path's cantilever, entered in the layout table, in a solve process started from an executable inside the bundle, with the outcome solved and its results shown. Verified by VER-003.
- **AC-004** — On that machine the owner's signed build starts at least one harness, installed by the person through the Chirality Engine's installation that the build offers, by its own launch of a harness under its limits, and the system stops neither the harness nor the build. Verified by VER-004.
- **AC-005** — No file the pull request adds or changes holds a credential or names a file that holds one, and the configuration takes the owner's credentials only from outside the repository. Verified by VER-005.
- **AC-006** — The build of every part, and the packaging of an unsigned bundle, complete on a host with no signing identity and no notarization profile; and every macOS-only setting the pull request adds sits in the packaging's macOS settings or in the signing and notarization steps. Verified by VER-006.
- **AC-007** — After this piece's change, `git log --follow` on each of `tauri.conf.json`, `icons/icon.icns` and `icons/icon.png` at their places under `product/app/` reaches its path under `apps/desktop/src-tauri/` at `a47e75ffc9`, the configuration the bundler reads is that `tauri.conf.json`, and each file of the earlier version the pull request carries likewise reaches its path at `a47e75ffc9`. Verified by VER-007.
- **AC-008** — The run-time exceptions read back from the bundle and from each executable in it equal a list the regression check holds apart from the configuration that sets them, each named in the pull request with what needs it; one planted in the configuration and absent from that list fails the regression check. Verified by VER-008.
- **AC-009** — The pull request and the repository at its head contain no release, tag, publication or upload, record the signing and notarizing as the owner's acts, assign none of CLM-006's acts to an agent, and say nowhere that the product is accepted or released. Verified by VER-009.
- **AC-010** — The work contains none of the acts CLM-005 gives to other pieces of work. Verified by VER-010.

## Production and Verification Method — Praxeology

Choices that define the product:

- The shell's own bundler and Apple's own signing and notarization tools do
  the work, configured in the packaging; the owner's credentials stay where
  the owner keeps them, and the configuration names them only by reference
  (§7, NI-10).
- The expensive check is run once at the end of the work, on the owner's
  signed build of this piece's head commit (§19, "Expensive checks"); it
  needs no credential to examine, only to produce.
- Each check on the clean machine has a control, so that a machine on which
  Gatekeeper never assesses anything cannot pass it: an unsigned bundle of
  the same commit, placed the same way, must be refused.
- This piece changes permissions where it sets the bundle's run-time
  exceptions (REQ-007): VER-008 is the targeted regression check, and the
  reviewer reads the exceptions back from the owner's signed build at the
  reviewed head. It changes no numerical meaning, reference data or
  persistence.

- **VER-001** — Executable check (observes the bundle the packaging produces at the head commit: `LSMinimumSystemVersion` in its `Info.plist`, and, for every Mach-O file found by walking the whole bundle, `lipo -archs` and the minimum OS of its arm64 code from `vtool -show-build`): the declared minimum and each file's minimum OS are no later than 15.0 and every Mach-O file lists arm64; controls: the declared minimum planted at 15.1 fails, an executable built for a later minimum OS fails by name, and a planted x86_64-only executable fails by name.
- **VER-002** — Executable check (observes Gatekeeper on a clean macOS 15 machine on Apple silicon, TBD-001, its state read first: `sw_vers` gives 15.x, `uname -m` gives arm64, and `arch -x86_64 /usr/bin/true` fails for want of Rosetta; with the owner's signed build of the head commit, as the pull request records it, placed there with `com.apple.quarantine` set, confirmed by `xattr -p` before first launch): `spctl --assess --type execute -vv` accepts it with source "Notarized Developer ID", `codesign --verify --deep --strict` passes, and it opens after the ordinary first-launch confirmation with no Open Anyway, no Control-click open and no change to Gatekeeper's settings; control: an unsigned bundle of the same commit, placed the same way on the same machine, is refused by `spctl` and does not open.
- **VER-003** — Executable check (observes, on the same machine in the owner's signed build, the thin path's cantilever entered in the layout table and solved, with process executions recorded by `eslogger exec` during the solve): the outcome is solved; the tip deflection and the anchor's force and moment are shown in the results table; the recorded executions include the solving process, executed from a path inside the bundle; and the system log shows no code-signing or Gatekeeper termination of any process of the build.
- **VER-004** — Executable check (observes, on the same machine in the owner's signed build, a harness the person installed through the build's offer of the Chirality Engine's installation, started by the build, with process executions recorded by `eslogger exec`): the recorded executions show the harness started through the build's launch of it under its limits, its process is still running a minute after the start, and the system log shows no code-signing or Gatekeeper termination of it or of the build; until a harness is available to the build (DEL-11-03; §19, OI-07), this is not passed.
- **VER-005** — Judgment by the independent reviewer (reads every file the pull request adds or changes, and the pull request's record of the owner's signed build): finds no credential, private key, certificate, password, notarization secret or path to a file holding one, and finds that the configuration reaches the owner's credentials only by a reference to something outside the repository.
- **VER-006** — Executable check (observes the change check's build of every part, and a packaging run producing an unsigned bundle, both on a host whose keychain holds no signing identity and with no notarization profile or signing variable set) and Judgment by the independent reviewer (names each macOS-only setting the pull request adds and where it sits): both runs complete, and with a signing identity planted as required in the configuration the unsigned packaging run fails; a macOS-only setting outside the packaging's macOS settings and the signing and notarization steps fails.
- **VER-007** — Executable check (observes `git log --follow --name-status` from the head on `tauri.conf.json`, `icons/icon.icns` and `icons/icon.png`, the population taken from `apps/desktop/src-tauri/` at `a47e75ffc9`, not from `product/app/`; a distinctive value planted for the run in the carried `tauri.conf.json` and read back from the bundle's `Info.plist`; and the same history read on each file of the earlier version the pull request carries): each of the three reaches its path at `a47e75ffc9`, one absent or written afresh fails by name, and a second configuration beside the carried one, read by the packaging instead of it, leaves the planted value out of the bundle and fails.
- **VER-008** — Executable check (observes `codesign -d --entitlements -` on a bundle the packaging signs ad hoc at the head commit, for the bundle and for each executable in it, against the list the check holds apart from the configuration that sets them): they are equal, and a run-time exception planted in the configuration and absent from the list fails; and Judgment by the independent reviewer (runs the same read on the owner's signed build at the reviewed head, compares it with the list, and judges each exception against what the pull request says needs it).
- **VER-009** — Judgment by the independent reviewer (reads the pull request, its commits and the repository's tags and releases at its head): no release, tag, publication or upload is made, signing and notarizing are recorded as the owner's acts, no act of CLM-006 is given to an agent, and no text says the product is accepted or released.
- **VER-010** — Judgment by the independent reviewer (reads the pull request's diff against CLM-005, and lists every path it changes outside `product/app/`): names any act that belongs to another piece of work.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is fewer steps and less code between the owner's credentials and a notarized build: the shell's bundler and Apple's own tools, configured, over scripts of the project's own. That may never be gained by a credential in the repository, an executable of the bundle left unsigned, a run-time exception nobody named, or an act of the owner's done by an agent.
- **AX-002** — Better is fewer macOS-only settings, each in the packaging's macOS settings or the signing and notarization steps. That may never be gained by a bundle that Gatekeeper refuses, or that opens but cannot start its solve process or a harness, on a clean macOS 15 machine.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-014 | REQ-001, CLM-001 | AC-001 | VER-001 | The population is every Mach-O file found by walking the bundle, so a helper built for Intel alone, or compiled for a later macOS than its `Info.plist` declares, fails by name; one missing from the bundle is not seen here, and is caught by VER-003 on a machine without Rosetta. The planted controls show the check can fail. Declaring no later minimum is a proxy for "or later"; no later macOS is examined. |
| OUT-002 | OBJ-014 | REQ-002, CLM-006, TBD-001 | AC-002 | VER-002 | A build signed but not notarized is reported by `spctl` with another source and fails; a bundle placed without the quarantine attribute would open whatever it is, which the `xattr` reading and the unsigned control rule out; a machine on a later macOS, or with Rosetta, is seen in its state read first. An app opened only by Open Anyway fails. That the owner's signed build is of the head commit rests on the pull request's record of it; no check compares the two. Until TBD-001 is settled there is no machine to run it on: AC-002 cannot be examined and is not passed. |
| OUT-001 | OBJ-014 | REQ-003, CLM-003, TBD-001 | AC-003 | VER-003 | A bundle that opens but whose solve process is refused, unsigned or Intel-only shows no solved outcome, or a termination in the log. A solve done in the main process passes the outcome but fails the execution record, which, unlike a process listing, catches a solve too short to be seen running. This shows the build runs, not that its results are right, which other pieces' checks hold. Waits on TBD-001 as AC-002 does. |
| OUT-001 | OBJ-014 | REQ-003, CLM-003, CLM-005, TBD-001 | AC-004 | VER-004 | A bundle whose launch of a harness under its limits is stopped by the system fails on the log or on the process gone within the minute; a harness started some other way than the build's launch is seen in the execution record. Whether the limits hold is DEL-11-02's containment check; this observes that the notarized build can start it. With no harness available it is not passed, and is not read as not applicable. Whether each of the three harnesses must be shown is unsettled; this examines one. Waits on TBD-001. |
| OUT-002 | OBJ-014 | REQ-004, CLM-006 | AC-005 | VER-005 | No check observes this; the reviewer's reading of every changed file establishes it. A configuration holding a certificate, a password or a path to a key file fails on reading. |
| OUT-002 | OBJ-014 | REQ-005 | AC-006 | VER-006 | A build that needs a signing identity or notarization to complete fails on the host without them, and the planted requirement shows the run can fail. That both complete is a proxy: it does not show Windows is not made harder, which the reviewer's naming of each macOS-only setting establishes. |
| OUT-001 | OBJ-014 | REQ-006, CLM-002 | AC-007 | VER-007 | The population is the three packaging files at `a47e75ffc9`, not what exists under `product/app/`, so one deleted and written afresh fails by name, and one left behind while a new configuration is read fails on the planted value missing from the bundle. The move itself is DEL-10-01's; this shows the change kept the history. |
| OUT-003 | OBJ-014 | REQ-007 | AC-008 | VER-008 | The list is held by the check, apart from the configuration, and compared with what the bundle carries, so an exception added in the configuration but not to the list fails. The author writes both, so the check guards against drift, not against an exception added to both: that one is named in the pull request with what needs it and judged by the reviewer, who reads the owner's signed build itself. |
| OUT-002 | OBJ-014 | REQ-008, CLM-006 | AC-009 | VER-009 | A tag, release or upload is seen in the repository; signing recorded as an agent's, or a claim of acceptance, is seen on reading. No test observes it. |
| OUT-001 | OBJ-014 | REQ-009, CLM-005 | AC-010 | VER-010 | The owners come from §15, `Deliverables.csv` and the neighbours' scopes. A path changed outside MOD-19's location is listed for the reviewer to judge. |
