---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-01-01
package_id: PKG-01
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-201, SOW-202, SOW-206]
package_objective_refs: [OBJ-014, OBJ-017]
---

# New structure and build

## Purpose and Objective Traceability

The rebuilt product gets its own place in this repository, `product/`, beside
the earlier version's code, with one build unit for each part of the product
but the Chirality Engine, each made empty with its declared dependencies before
any code of the part moves, and a workspace that finds its members by pattern. The hosted check, under its
present name `harness`, builds and tests that new structure on macOS on Apple
silicon, in place of the earlier version, whose own build and tests are
retired before the first part is moved. From then on the earlier version runs
only at `a47e75ffc9` (decomposition §19, OI-10). This is where the build
begins: every later piece of work adds its code to this structure and is
checked by this `harness`.

The piece of work is DEL-01-01 in PKG-01, "Proving changes, and the working
environment", of the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 15, 16 and 19). It is in phase 1, foundation,
of size M, of type `CI_CD_CHANGE`.

| Scope item | What this piece contributes | Objectives | PRD |
|---|---|---|---|
| SOW-201 | The rebuild has its own place, `product/`, in this repository beside the earlier version's code, and this piece edits none of that code where it stands. | OBJ-017 | PRD/CON-07 |
| SOW-202 | The new structure into which kept code is moved, in a form that lets a move keep its history. The moves themselves are DEL-03-01's and DEL-05-02's, which share the item. | OBJ-017 | PRD/CON-07; PRD/CON-10 |
| SOW-206 | The structure and its build tie the product to no one platform beyond the native shell, so that Windows is not made harder. DEL-12-01 shares the item for the signed application. | OBJ-014 | PRD/CON-08 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with these of this piece's
own:

- A **build unit** is what the build tool builds and tests as one: one part
  of the product at one root except during the recorded departures, "a native part under `product/crates/`, the
  application core at `product/app/`, a part of the window under
  `product/window/`", with its tests living with it
  (`execution/PRODUCT_STRUCTURE.md` §13, Locations).
- The **workspace** is what makes the build units of `product/` one build;
  its members are declared by pattern, not listed one by one (decomposition
  §15, "Shared things outside the product").
- The **new structure** is `product/`: the workspace, its build units, and
  the locations outside the product that `execution/PRODUCT_STRUCTURE.md`
  §13 places under it.
- The **hosted check** is the set of workflows and actions under `.github/`
  and the scripts and tests they run. **`harness`** is its one result on a
  pull request, the job `harness` of `.github/workflows/governance-harness.yml`.
- The **earlier version's build and tests** are every build, compile check
  and test suite the hosted check runs on the earlier version's code at
  `a47e75ffc9`. **Retired** means no hosted workflow runs them; it removes
  none of that code (DEL-01-06 removes it).
- The **first move** is the first change that moves a kept part of the
  earlier version into the new structure with its history.
- The **native shell** is the application shell, Tauri (decomposition §17).
- An **empty** build unit holds none of its part's code: this piece "moves
  none of the part's code" (§15, Allocation). A part's **declared
  dependencies** are the parts its "Depends on" entry in section 13 names.

Outputs:

- **OUT-001** — The workspace at `product/`, with its own files at that root, its members declared by pattern, and its lockfiles produced by their tools. Serves SOW-201, SOW-202 and SOW-206.
- **OUT-002** — The build units of the parts of the product: one for each part but the Chirality Engine (MOD-20), at the location `execution/PRODUCT_STRUCTURE.md` §13, Locations, gives it, each empty, with its declared dependencies, standing before any code of the part moves. Serves SOW-202 and SOW-206.
- **OUT-003** — The hosted check pointed at the new structure: `harness`, at `.github/workflows/governance-harness.yml` and the scripts it runs, building and testing the new structure on macOS on Apple silicon; and the earlier version's build and tests retired from every workflow under `.github/` that runs them. Serves SOW-201 and SOW-206.
- **OUT-004** — The hosted check's own tests, changed with it, holding it to this scope. Serves SOW-201 and SOW-206.

Claims:

- **CLM-001** — Where the work lands (section 15): in no part of the product ("none (workspace, build and hosted check; it makes each part's build unit empty, with its declared dependencies, and moves none of the part's code)"). This piece defines no published entry (section 14), removes no departure from the order (section 13), and is named in no order of section 15. It carries no comparison under PRD/CON-01 (the kept solver's results against its recorded results): section 15 does not name it among the pieces that comparison travels with, and its check in section 16 is "Build of every part on macOS Apple silicon, an empty build unit for every part of section 13 but the external Chirality Engine (MOD-20) with its declared dependencies standing before any code of it moves; `harness` runs the new structure's checks and no longer the earlier version's; the earlier document and test reads, jobs and stale cache keys retired before the first move, live checks still running", observing "build; hosted check". It uses no reference package. No row of `EarlierVersionAccount.csv` names it.
- **CLM-002** — When it lands, and what waits on it. It is in phase 1, and the build stage, like every stage, starts on the owner's word; until then no product work starts or merges, except the repair of a failing `main` (decomposition §1, the owner's direction). The sources order this piece before the first move: "the earlier version's own build and tests are retired before the first move (DEL-01-01)" (§19, OI-10; `Deliverables.csv`). They name no piece that must land before it, and say no more about its order. What waits on it: every piece that moves a kept part into the new structure, first among them DEL-03-01 (the kept solver) and DEL-05-02 (the operations); every piece that adds a build unit under `product/`, which adds it to this workspace without editing a list (§15); and the checks of DEL-01-02, DEL-01-03 and DEL-01-04, which run in the hosted check this piece points at the new structure (`Deliverables.csv`: DEL-01-04 "runs on macOS in the change check (UB-14)"); and DEL-01-03's order check, which has every part from the start because each part's unit stands, empty, before any of its code moves (`Deliverables.csv`, DEL-01-01).
- **CLM-003** — What neighbouring pieces own, which a builder might take for this piece's: selecting the tests a change bears on (those of the parts it touches and of every part that depends on them, directly or through others), so that no change merges unless they have run and passed, the hosted check's own tests among them for a change to the hosted check, and checking each generated file against its generator, are `DEL-01-02`'s; enforcing the order between the parts from the build graphs, with the recorded departures, failing a departure removed while a path it names still exists and a live departure missing even one named path, and checking Rust source boundaries, is `DEL-01-03`'s; the real-window runner and its place in the change check are `DEL-01-04`'s; the scans for protected standards content, private data, anything that evaluates CAEPIPE, public text about how CAEPIPE performs, and credentials are `DEL-01-05`'s; removing what the account gives it to remove of the earlier version (its code, data, schemas and tools), while the repository's own tooling and every file `AGENTS.md` or `harness` uses stays, and the history check over every carried part, are `DEL-01-06`'s; moving the kept solver with its history, keeping the kernel and loads separate, moving the self-weight plan as a build unit of its own in the loads part (D-5), and recording each departure with the paths it covers, are `DEL-03-01`'s; pinning the Chirality Engine's revision and declaring MOD-21's pinned dependency on MOD-20 are `DEL-11-01`'s (§15, Allocation: "MOD-20 changes (the pinned revision); MOD-21 adds"; §19, OI-07: "The revision to pin is chosen when DEL-11-01 starts"), and the assistant host (MOD-22) uses that pin when `DEL-11-02` adds it, with `DEL-11-03` rechecking the pin in order (§15); moving the operations is `DEL-05-02`'s; rechecking separation when plain outcomes land is `DEL-03-09`'s; recording the earlier version's results at `a47e75ffc9`, and the translator, are `DEL-02-01`'s; carrying the reference packages and benchmark models, with their generators, is `DEL-02-02`'s; packaging, signing and notarizing the application is `DEL-12-01`'s (`Deliverables.csv`; decomposition §13, D-5, D-8 and "Departures from the order"; §15; `execution/PRODUCT_STRUCTURE.md` §13, Locations).

What the change must deal with in the hosted check, at the paths and lines
where this piece starts (on `main`):

- There is no workspace at the root of the repository: no root `Cargo.toml`,
  and `package.json:5-7` lists `apps/desktop` alone. `product/` does not
  exist. At `a47e75ffc9` the earlier version has 58 Cargo manifests, none at
  the root, and every path dependency among them is a relative path (for
  example `core/reporting/modal_result/Cargo.toml:16-17`), which is why a move
  leaves the crates that depend on the moved one unresolvable (§19, OI-10).
- `harness` waits on a job list written in the workflow
  (`.github/workflows/governance-harness.yml:197`) and passes when each name
  in a second, hand-written list succeeds
  (`tools/software_workflow/documentation_ci.py:191`, `:194-205`). A job it
  waits on that is not in that list does not count: with a failing job added
  beside the four, the aggregate exits 0.
- The safety scans rest on the earlier version's change selector:
  `tools/ci/repository_checks.py:47-49` imports
  `tools/software_workflow/documentation_ci.py`, which imports
  `tools/software_workflow/hosted_ci.py` when it loads (`:26`), which imports
  the selector (`hosted_ci.py:15-16`). The route choice of `harness` and its
  aggregate load the same module.
- One of the hosted check's own tests forbids what this piece asks of
  `harness`: `tools/software_workflow/test_hosted_ci_workflows.py:49-57`
  fails if any step of `harness` holds a test command from its list at
  `:29-30` (`cargo test`, `npm test`, `vitest`, `-m pytest` and others), and
  `:53` fixes the set of `harness`'s jobs.
- A build check that finds nothing passes: `tools/ci/crate_check.py` builds
  one command per tracked Cargo manifest (`:30-34`, `:51-54`) and, with no
  manifest, prints "Checked 0 root(s)" and exits 0 (`:61-76`).
- A pull request's own check does not run the hosted check's own tests: they
  are the repository regressions (`tools/ci/repository_checks.py:33-35`,
  `:53-57`), run only by the nightly (`.github/workflows/nightly-full-ci.yml:25-45`).
- The nightly's verdict requires its jobs by name
  (`tools/software_workflow/nightly_report.py:48-49`); a failing run of
  `main` opens an issue labelled `nightly`, and while one is open every pull
  request fails `harness` unless it carries `repairs-main`
  (`tools/ci/main_first.py:31-32`).

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The rebuilt product has its own place, `product/`, in this repository, beside the earlier version's code. This piece creates it, with the workspace's own files at its root. Source: SOW-201; PRD/CON-07; `Deliverables.csv`, DEL-01-01; `execution/PRODUCT_STRUCTURE.md` §13, Locations.
- **REQ-002** — The workspace declares its members by pattern, so that a later piece adds a build unit under `product/` with no other authored change to a member list, workspace configuration or the hosted check. Outside the new unit only lockfile updates reproduced by the tools are allowed. Its lockfiles are produced by their tools, never written or merged by hand, and the build uses them as committed. Source: `Deliverables.csv`, DEL-01-01 ("its workspace members declared by pattern so that later work does not edit the list"); decomposition §15, "Shared things outside the product" ("Lockfiles are regenerated by their tools, never merged by hand"); `AGENTS.md` ("Prefer a check to a rule").
- **REQ-003** — This piece makes, for each part of the product in `execution/PRODUCT_STRUCTURE.md` §13, Locations, with a location under `product/`, one build unit at that location, empty, declaring as its dependencies the parts its "Depends on" entry in section 13 names and no other, so that the order check has every part from the start. The Chirality Engine (MOD-20) is another project's and has no local build unit under `product/`; MOD-21's and MOD-22's external dependency on MOD-20 is not declared in their phase-1 empty units, because the revision to pin is chosen when DEL-11-01 starts, declaring MOD-21's pinned external dependency is DEL-11-01's, and the assistant host uses that pin when added by DEL-11-02, before DEL-11-03 rechecks it (CLM-003, §15 Allocation, §19 DL-59). Once code moves, the units are as the departures in force say, and no others: the solver kernel (MOD-03) and the load records (MOD-05) remain distinct (DL-62). The self-weight plan has its own recorded root under `product/crates/` outside the other units until DEL-03-07 (D-5). Seed MOD-08 depending on MOD-04. At the move DEL-03-01 replaces this edge with its reverse until DEL-03-12 restores it (D-2). The window units declare their use of the native application boundary in build inputs the graph check can resolve, without importing Rust code. Source: `Deliverables.csv`, DEL-01-01 ("with one build unit for each part of the product but the external Chirality Engine (MOD-20), each made empty with its declared dependencies before any code of the part moves, so that the order check has every part from the start"); decomposition §15, Allocation; §16, DEL-01-01's row; §21, DL-50 (A1) and (v); §13, D-5 and D-8; `execution/PRODUCT_STRUCTURE.md` §13, Locations.
- **REQ-004** — Nothing this piece places in the new structure stops a later move of kept code from keeping its history: after a kept file is moved to its part's location, its history reaches its location at `a47e75ffc9`. Source: SOW-202; PRD/CON-07 ("What is kept is moved into the new structure, keeping its history").
- **REQ-005** — The earlier version's code is not edited where it stands. This piece writes `product/`, its reference checkout attributes and the hosted check, and edits, moves and deletes no file of the earlier version's code; retiring its build and tests removes none of it. Source: SOW-201; PRD/CON-07; SOW-203 and `Deliverables.csv`, DEL-01-06 (what is left is removed when nothing new depends on it).
- **REQ-006** — `harness`, under its present name, builds and tests every build unit of the new structure, running each unit's own tests, on macOS on Apple silicon. This is the full run. Under DL-88, the product route builds every unit. On eligible ordinary source and test pull requests run the changed units, direct dependents and actual data readers under DEL-01-02 REQ-002. Keep the full affected package selection on other product changes, including merge groups and fresh pushes to main. Select external checks through the full dependency graph. Both routes require safety. A registered document change may omit the reader planner and product jobs only when the route and verdict independently establish that there are no consumers under DEL-01-02 REQ-003. If selection is uncertain, all tests run or the check fails. On push use the whole change since the before commit. DEL-01-02 REQ-011 states when a push may rely on an earlier run in place of the Mac jobs. Nightly and manual runs retain the full suite. Its result is the result of every job it waits on: it fails when the build or a test of a unit fails, when a job it waits on fails or does not run where it applies, and when a part that `execution/PRODUCT_STRUCTURE.md` §13, Locations, gives a location under `product/` is held by no build unit for it to build. A required workspace build cannot pass with a missing unit. Source: `Deliverables.csv`, DEL-01-01; decomposition §16, DEL-01-01's row; §19, OI-10; PRD/CON-04 (every change passes a check that runs the tests it bears on before it merges; nothing is kept correct by hand).
- **REQ-007** — The earlier version's own build and tests are retired, before the first part is moved, from `harness` and from every other workflow under `.github/`: none builds or tests the earlier version, whether on a pull request, on `main`, on a schedule or on dispatch. The earlier version then runs only at `a47e75ffc9`. Include the earlier cache warmers `shared-build-cache.yml` and `piping-e2e-cache.yml`, the `annular-bend-reference.yml` job and any remaining callers of `build_cache.py`, `wasm_cache.py` and `result_cache.py`. Retire old cache keys including restore prefixes. If caching Cargo targets, isolate the new build by `product/Cargo.lock`, platform and toolchain and clean stale local outputs across moves. Preserve reference bytes on checkout with `product/reference/** -text` in `.gitattributes` (CON-08). Source: `Deliverables.csv`, DEL-01-01; decomposition §19, OI-10 ("The earlier version then runs only at `a47e75ffc9`"); DL-36.
- **REQ-008** — The checks that are not the earlier version's build and tests stay in `harness` and keep checking what they check, when this piece lands and after the first move: the route choice; the document route's parsers and boundary guard; the six safety-scan steps named at `tools/ci/repository_checks.py:59-64` (the accepted product definition pin, the deliverable dependency structure, the execution boundary and changed specification structure, conflict markers with credentials and escaping links, private terms and junit host names, and Python syntax); and the step that blocks a pull request affected by a failure on `main` under DL-71. None of them rests on anything this piece retires or a move takes away. Source: `Deliverables.csv`, DEL-01-01 (only the earlier version's "own build and tests are retired"); `AGENTS.md`, "Standing Git grant" ("A failing `main` comes first"); the Library's `project-setup` method, `resources/software-activation.md` ("arrange for what the change would break to be repaired before it lands").
- **REQ-009** — No workflow that runs on `main`, on a push or on a schedule, fails because the earlier version's build and tests are retired or because a part is moved; and the watcher reports unsuccessful main attempts in issues labelled `nightly` as defined by DEL-01-07/REQ-004. Cover indirect reads too (decomposition §11, Repository files). Narrow `REGRESSION_TARGETS` and `SELECTOR_TESTS` in `tools/ci/repository_checks.py` by continuing purpose, including tests discovered by directory. Cut obsolete `DOCUMENT_TESTS` pairs in `documentation_ci.py`. Keep live checks, including the notices input while used, and retire no test by deleting its file here. Update the nightly reporter and its tests together. Source: `AGENTS.md`, "Standing Git grant" ("A failing `main` comes first"); decomposition §19, OI-10; the Library's `project-setup` method, `resources/software-activation.md`.
- **REQ-010** — The hosted check's own tests agree with it as changed: they pass when this piece lands, and none of them forbids `harness` to build or test the new structure or requires it to run the earlier version's jobs. Keep the tests of routing, registry commands, safety, crate discovery and nightly reporting meaningful on the rebuilt workspace. Provide sufficient memory for the hosted window type check (UB-14). Source: `Deliverables.csv`, DEL-01-01 ("the hosted check ... builds and tests the new structure"); the Library's `project-setup` method, `resources/software-activation.md` (search "the gate scripts, their tests and fixtures").
- **REQ-011** — The new structure builds on macOS on Apple silicon, and nothing in its workspace, its build configuration or the hosted check's build of it ties the product to one platform beyond the native shell. Source: SOW-206; PRD/CON-08; `Deliverables.csv`, DEL-01-01; decomposition §17 ("Windows later").
- **REQ-012** — No repository setting, branch protection or required check changes: `harness` keeps its name, so the check branch protection requires is the same. Source: decomposition §19, OI-10 ("Keeping the check's name means branch protection needs no change; any change to which checks it requires is the owner's"); `AGENTS.md`, "The owner's" (repository settings and protections).
- **REQ-013** — DEL-01-01 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-003 belong to `DEL-01-02`, `DEL-01-03`, `DEL-01-04`, `DEL-01-05`, `DEL-01-06`, `DEL-03-01`, `DEL-11-01`, `DEL-11-03`, `DEL-05-02`, `DEL-03-09`, `DEL-02-01`, `DEL-02-02` and `DEL-12-01`; each is cited to its owner in CLM-003. Source: decomposition §15, Allocation; `Deliverables.csv`.

- **AC-001** — At this piece's head, `product/` holds the workspace's files at its root, and the diff from the base adds or changes paths only under `product/`, in the hosted check (the workflows and actions under `.github/`, and the scripts and tests they run), in `.gitattributes` for `product/reference/** -text` and under `execution/`; no file of the earlier version's code is edited, renamed or deleted. Verified by VER-001.
- **AC-002** — A build unit added at a new location under `product/` that the workspace's patterns cover, a native one and a window one each with one passing test, is built and its test run by `harness` with no other authored change. Outside the new units only lockfile updates reproduced by the tools are allowed. No member list, workspace configuration or hosted check changes. With either test made to fail, `harness` fails. Verified by VER-002.
- **AC-003** — A lockfile of the workspace out of step with its manifests makes `harness`'s build fail rather than be rewritten by it; regenerated by its tool, it passes. Verified by VER-003.
- **AC-004** — At this piece's head, for each part that `execution/PRODUCT_STRUCTURE.md` §13, Locations, gives a location under `product/`, exactly one build unit is at that location, holding none of the part's code, a member of the workspace, whose dependencies on other parts, as the build graphs read them, are exactly the parts its "Depends on" entry names other than MOD-20; no unit holds two parts, and no build unit is at a location neither table of Locations gives. Verified by VER-004.
- **AC-005** — In a trial move of a part the accepted account moves, into its planned location on top of this piece's head, the check examines all merge parents and traces each moved file to its location at `a47e75ffc9`. Verified by VER-005.
- **AC-006** — On this piece's pull request, the check named `harness` builds every build unit of the new structure, one for each part but MOD-20 among them, and runs each unit's tests, in a job on macOS on Apple silicon. Verified by VER-006.
- **AC-007** — Each of these, planted alone, makes `harness` fail, and with it removed `harness` passes: a compile error in a build unit; a failing test in a build unit; a job added to those `harness` waits on that fails; a part's build unit removed. Verified by VER-007.
- **AC-008** — At this piece's head no workflow or action under `.github/` builds or tests the earlier version's code, and with a manifest of the earlier version deleted `harness` still passes. Neither a cold build nor a restore with earlier caches available uses retired jobs, keys or compiled units. Reference bytes are unchanged on a checkout with line-ending conversion enabled. Verified by VER-008.
- **AC-009** — At this piece's head, and again after the trial move of AC-005: each of the six safety-scan steps fails on a change planted to violate it and passes without it; the route choice takes the document route for a change of document Markdown alone and the product route for a change under `product/`; the main-first step and the integrator together block a pull request for a confirmed material regression or relevant missing required evidence and permit its labelled repair. An incomplete supplementary run alone does not block. See DEL-01-07/AC-004. Verified by VER-009.
- **AC-010** — Each workflow that runs on `main` on a push or a schedule passes at this piece's head and after the trial move of AC-005; the nightly's verdict requires only jobs the nightly has; and a failing or incomplete run of each retained workflow is reported through an issue labelled `nightly`. Preserve the distinction between failure and missing evidence under DL-71. The document route and nightly regressions run without reading retired inputs or requiring retired jobs. A failing live safeguard still fails its route. Verified by VER-010.
- **AC-011** — The hosted check's own tests pass at this piece's head, run by the author and again by the reviewer, and none of them forbids `harness` to build or test the new structure or requires the earlier version's jobs. The window type check completes on the hosted runner and rejects a planted type error. Verified by VER-011.
- **AC-012** — The workspace, the build configuration of each build unit this piece writes and the hosted check's build of the new structure hold nothing that ties the product to one platform beyond the native shell. Verified by VER-012.
- **AC-013** — The pull request changes no repository setting, branch protection or required check, and its result is reported by the check named `harness` from `.github/workflows/governance-harness.yml`. Verified by VER-013.
- **AC-014** — The work contains none of the acts CLM-003 gives to other pieces of work. Verified by VER-014.

## Production and Verification Method — Praxeology

Choices that define the product:

- The build units are found by the workspace's own patterns and built and
  tested by the build tools' own workspace commands, so that adding a unit
  changes no list (decomposition §15).
- `harness` keeps its name and stays the one result a pull request needs;
  what changes is what it builds and tests (§19, OI-10).
- The earlier version's build and tests are retired by stopping the hosted
  workflows from running them; its code stays where it is until DEL-01-06
  removes it (PRD/CON-07).
- The first move cannot be observed before it is made, so the conditions on
  it are examined on a trial move in a throwaway copy or branch, made on this
  piece's head and deleted afterwards. A file this piece places at the path a
  moved file will take must be removed in a commit of its own before the move:
  where the two are one commit, the moved file overwrites the placeholder
  and its history cannot establish an unambiguous move.
- Where the change alters a workflow's token permissions (its `permissions:`),
  it is a change to permissions under `AGENTS.md`, Verification: its author
  adds a targeted check of them and the reviewer runs the comparison at the
  reviewed head. Otherwise this piece is not of the kinds that section
  singles out; the reviewer runs VER-007 and VER-011 again at the reviewed
  head.

- **VER-001** — Executable check (observes `git diff --name-status` from the pull request's base to its head, path by path) and Judgment by the independent reviewer (classes each changed path outside `product/`, `.github/` and `execution/` as the reference checkout rule or part of the hosted check, including its configuration and tests, or names it as an edit of the earlier version's code): no path of the earlier version's code is edited, renamed or deleted.
- **VER-002** — Executable check (observes `harness`'s result and the build units it built and tested, on a throwaway branch or with its jobs' commands in a throwaway copy): a synthetic native unit and a synthetic window unit, each with one passing test, are added under `product/` at new locations the patterns cover with no other authored change. Verify that outside the new units the diff contains only the lockfile updates reproduced by the tools, with no change to member lists, workspace configuration or the hosted check. Both units are built and their tests run. Make each test fail separately and observe `harness` fail on that test.
- **VER-003** — Executable check (observes `harness`'s build on a throwaway copy): a dependency added to a synthetic unit's manifest without regenerating the lockfile fails the build and leaves the lockfile unchanged; regenerated by its tool, it passes.
- **VER-004** — Executable check (observes the build units under `product/`, the workspace's members, each unit's sources and its dependencies as the Rust and TypeScript build graphs resolve them, against the Locations tables and the "Depends on" entries of `execution/PRODUCT_STRUCTURE.md` §13, read as the population): it fails, naming the part, for a part with a location under `product/` that has no unit or more than one there, a unit holding code of its part, a dependency missing or added against the entry (MOD-20 aside), a unit holding two parts, and a unit at a location neither table gives; run later, it requires separate kernel and loads units, allows D-5's plan only at its separate recorded root and expects the dependency swap under D-2, each only while live. Once code moves, check unit membership and the live dependencies, without requiring built units to remain empty.
- **VER-005** — Executable check (observes Git history in a throwaway clone at this piece's head): the files of one part `EarlierVersionAccount.csv` marks moved are moved with `git mv` into its planned location, after removing in a commit of its own anything this piece placed at a path a moved file takes, each such path named; the check examines all merge parents and traces every moved file to its location at `a47e75ffc9`.
- **VER-006** — Executable check (observes the run of `harness` on this piece's pull request: its jobs, each job's runner operating system and architecture as the run log reports them, and the build units built and the tests run): every build unit is built and its tests run in a job whose runner reports macOS and ARM64.
- **VER-007** — Executable check (observes `harness`'s result with each fault planted alone and then removed, on a throwaway branch or with its jobs' commands and its aggregate in a throwaway copy): a compile error in a unit, a failing test in a unit, a failing job added to those it waits on, and a part's unit removed each fail it; each removed, it passes; run by the author and again by the reviewer at the reviewed head.
- **VER-008** — Executable check (observes every step of every workflow and action under `.github/` at the head, and `harness`'s result in a throwaway copy with a Cargo manifest of the earlier version deleted) and Judgment by the independent reviewer (reads each remaining workflow for a build or test of the earlier version): no step builds or tests a path of the earlier version's code, and `harness` passes. Trace jobs through invoked actions and scripts. Exercise a cold build and a build offered the old `crate-check-v1-` cache and a stale local artifact across a trial move. Inspect keys, restores and actual outputs, then repeat with the new lockfile changed. Require clean-equivalent outputs and no stale restore. In a disposable checkout with `core.autocrlf=true`, compare a planted LF reference under `product/reference/` byte for byte with its Git blob.
- **VER-009** — Executable check (observes each check that stays, at the head and in VER-005's copy after the trial move): each of the six steps at `tools/ci/repository_checks.py:59-64` fails on a change planted to violate it and passes without; the route choice gives the document route for document Markdown alone and the product route for a change under `product/`; check both routes on push as well as before merge. Include a multi-commit push, missing or zero before commit and a changed specification outside a sparse working tree. Exercise the main-first step with GitHub’s answer stubbed. Require rejection on a blocking issue, a pass for its `repairs-main` repair and a pass on incomplete supplementary work alone. Refuse an unreadable answer.
- **VER-010** — Executable check (observes each workflow under `.github/` that runs on a push to `main` or a schedule, dispatched on this piece's branch and on a throwaway branch holding the trial move, and the reporter's own tests): each such workflow that can be dispatched passes on both; the nightly's verdict names only jobs the nightly has; exercise a failed and an incomplete attempt of each retained workflow in the reporter’s tests. Inspect the `nightly` issues. Check classification, retry, same-commit escalation and impact as in DEL-01-07/VER-004. Run `--regressions` and route document changes with obsolete inputs unavailable in the trial copy, checking collected tests and file reads against the live suite. Include changed notices and a retired document/test pair. A reachable stale selector, cache helper or test fails the check. Plant a failure in a retained check to catch losing it through narrower selection.
- **VER-011** — Executable check (observes the hosted check's own tests at the head, run by the author and again by the reviewer at the reviewed head) and Judgment by the independent reviewer (reads them for any test that forbids `harness` to build or test the new structure or requires the earlier version's jobs): all pass and none is found. Run the hosted window type check clean and with one deliberately invalid assignment. Inspect `test_repository_checks.py`, `test_crate_check.py` and `test_nightly_report.py` against the commands and jobs actually retained.
- **VER-012** — Judgment by the independent reviewer (reads the workspace's files, the build configuration of each unit this piece writes and the hosted check's build of the new structure, and names each setting, path, tool or dependency there that holds only on macOS outside the native shell).
- **VER-013** — Judgment by the independent reviewer (reads the pull request's diff and the acts its author reports, and the check runs GitHub shows on the pull request): no setting, protection or required check is changed, and the result is the check run named `harness` from `.github/workflows/governance-harness.yml`.
- **VER-014** — Judgment by the independent reviewer (reads the pull request's diff against CLM-003 and names any act that belongs to another piece of work).

## Governing Values and Decisions — Axiology

- **AX-001** — Better is fewer lists in the hosted check kept by hand: build units found by the workspace's own patterns, built and tested by the build tools' own workspace commands, and `harness`'s result read from every job it waits on. That may never be gained by a failing build or test, a job that did not run, or a part with nothing to build, leaving `harness` green.
- **AX-002** — Better is a smaller hosted check once the earlier version's build and tests are retired. That may never be gained by a check that stays (the route choice, the safety scans, the failing-main step and its reporter) checking less than it did.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-017 | REQ-001, REQ-005, CLM-001 | AC-001 | VER-001 | The diff is the whole population of what changed. A change that edits, renames or deletes a file of the earlier version's code is named by the path listing; the reviewer's classing settles what belongs to the hosted check, which no list in the repository yet states. |
| OUT-001 | OBJ-017, OBJ-014 | REQ-002, CLM-002 | AC-002 | VER-002 | A workspace that lists its members, or a `harness` that names units, needs an authored change outside the new units and fails the check. Only tool-reproduced lockfile updates may change outside the new units. A build that misses either test stays green when that test is made to fail. Both kinds of unit are added, so a pattern covering only native units fails. |
| OUT-001 | OBJ-017 | REQ-002 | AC-003 | VER-003 | A build that rewrites the lockfile, or ignores it, passes with the stale lockfile and fails the check; a lockfile left unchanged after the failure shows the build did not write it. |
| OUT-002 | OBJ-017, OBJ-014 | REQ-003, CLM-003 | AC-004 | VER-004 | The population is the Locations tables and section 13's "Depends on" entries, not the tree: units made only for the parts whose code arrives first, a part split into two units, a joint unit of MOD-03 and MOD-05, a unit already holding moved code, a dependency declared in a file the build graphs do not read, one declared against the order or one left out, and a unit outside the given locations each fail by name. Twenty-four empty units, each declaring its entry's parts but MOD-20, pass. At the move the check requires both separate units, the recorded self-weight unit and the temporary dependency reversal. |
| OUT-002 | OBJ-017 | REQ-004 | AC-005 | VER-005 | A placeholder at a path a moved file takes, removed in the same commit as the move, leaves the placeholder in the file’s history and fails; a check that only finds the file in its new place would pass a fresh copy, so the check reads the history back to `a47e75ffc9`. The moves themselves, and their own history checks, are DEL-03-01's and DEL-05-02's. |
| OUT-003 | OBJ-014 | REQ-006, REQ-011 | AC-006 | VER-006 | A `harness` that builds on another platform or architecture, skips a unit, or skips a unit's tests, is seen in the run log; at this piece's head the units are the empty unit of every part but MOD-20, so a `harness` building fewer is seen against AC-004's population. |
| OUT-003 | OBJ-014 | REQ-006 | AC-007 | VER-007 | Each fault has a control: the same `harness` passes with it removed, so a `harness` that fails for another reason fails the check. A result read from a hand list that omits the added job, a build step that passes having built nothing, and a test step that does not run tests each leave one of the four faults green. Every part has a unit from this piece's head, so the removed unit can be any part's. |
| OUT-003 | OBJ-017 | REQ-007, CLM-002 | AC-008 | VER-008 | A workflow that still builds or tests the earlier version names its paths and is found by the search; the deleted manifest shows `harness` no longer depends on the earlier version's build. A stale target or changed reference bytes fail the cache and checkout trials. A `harness` that builds nothing would also pass with the manifest deleted, which AC-007 rules out. |
| OUT-003 | OBJ-017 | REQ-008 | AC-009 | VER-009 | The list of steps is the one at `tools/ci/repository_checks.py:59-64`. Each step is shown refusing a planted violation, not merely running, so a step left importing a retired module and failing, or one reduced to checking nothing, fails the check; the trial move shows none breaks when a part moves. |
| OUT-003 | OBJ-017 | REQ-009 | AC-010 | VER-010 | A retired input read through a test directory fails the trial even when no workflow names it. A nightly verdict that still requires a retired job, or a workflow that still builds the earlier version on `main`, fails when dispatched. A workflow that runs on `main` but cannot be dispatched is named by the check and read by the reviewer. A lost report, failure hidden by an incomplete attempt or wrong blocking decision fails the trial. |
| OUT-004 | OBJ-014, OBJ-017 | REQ-010 | AC-011 | VER-011 | A skipped type check misses the planted fault. A test left forbidding test commands in `harness`, or fixing its jobs to the earlier version's, fails against the changed workflow. Passing tests do not show they hold `harness` to this scope; the reviewer's reading looks for a test that would hold it back. |
| OUT-001 | OBJ-014 | REQ-011 | AC-012 | VER-012 | No check observes "Windows not made harder" (section 16's check for this piece observes the build on macOS only); the reviewer's reading establishes it, and names any macOS-only setting outside the native shell. |
| OUT-003 | OBJ-014, OBJ-017 | REQ-012 | AC-013 | VER-013 | A renamed check would leave the required check unreported on the pull request and is seen there. A setting changed outside the repository's files is seen only in what the author reports and GitHub shows; the reviewer reads both and changes nothing. |
| OUT-003 | OBJ-017 | REQ-013, CLM-003 | AC-014 | VER-014 | The owners come from section 15, `Deliverables.csv` and `execution/PRODUCT_STRUCTURE.md` §13. The reviewer's reading establishes the boundary; no test does. |
