---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-01-06
package_id: PKG-01
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-203]
package_objective_refs: [OBJ-017]
---

# The earlier version retired

## Purpose and Objective Traceability

The rebuild happens in this repository beside the earlier version's code, and
"what is left is removed when nothing new depends on it" (`docs/PRD.md` §6,
PRD/CON-07, one repository). This piece of work removes what is left of the
earlier version from `main` once nothing new depends on it, and adds the check
that shows each part the accepted account of what is carried (PRD/CON-10) was
moved with its history and that nothing that account leaves remains
(`Deliverables.csv`, DEL-01-06).

The piece is DEL-01-06 in PKG-01, "Proving changes, and the working
environment", of the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md).
It is in phase 5, release, and of size M (section 10).

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-203 | What is left of the earlier version is removed when nothing new depends on it. | OBJ-017: what works in the earlier version is adapted, not started over; each part the owner's accepted account carries is moved with its history and serves its requirement; nothing PRD/CON-10 excludes comes back. This piece carries OBJ-017's history check (section 16, "Each objective"). | PRD/CON-07; PRD/CON-10 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with four of this piece's own:

- **The earlier version** is the code and documents at commit
  `a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1` (`a47e75ffc9`) (`docs/PRD.md`,
  "The earlier version").
- **The account** is `execution/_Decomposition/EarlierVersionAccount.csv`:
  one row per part of the earlier version, with its location at `a47e75ffc9`
  and its disposition, moved, adapted, written again, left, or left (later)
  (section 11).
- A **carried part** is a row of the account whose disposition is moved or
  adapted, and a part that a row written again says is moved: P-53's design
  tokens with their generator, and its context menu (section 11: moved and
  adapted code goes into the new structure with its history).
- A **left part** is a row whose disposition is left or left (later)
  (section 11: not carried, removed when nothing new depends on it; left
  (later) stays in Git's history for later).
- **The new structure** is `product/` (`execution/PRODUCT_STRUCTURE.md`,
  Locations).
- **The removal's head** is the head commit of the pull request that makes
  this piece's removal, as reviewed. Every check of this scope, the
  reviewer's decisive comparison among them, is made at that commit before
  the pull request merges; none waits for the commit of `main` that the
  merge makes. Where this scope says a path is on or off `main` at the
  removal's head, it means in that commit's tree.

Outputs:

- **OUT-001** — The removal: every path of the earlier version still on `main` at its own location is taken off `main`, except what something new depends on, each kept path named with what depends on it. It lands in no part of the product. Serves SOW-203.
- **OUT-002** — The history check of carried parts and of what is left, with the removal check it runs beside: an executable check in `product/checks/` (planned, `execution/PRODUCT_STRUCTURE.md`, Locations, "the checks of the working environment"). It is this piece's targeted regression check. Serves SOW-203 and OBJ-017.

Claims:

- **CLM-001** — Where the work lands (section 15). DEL-01-06 lands in no part of the product: "none (removes the earlier version's code, which is outside the new structure)". It defines no published entry (section 14) and removes no departure from the order (D-1 to D-9 each have another piece of work, section 13). It carries no comparison under PRD/CON-01 (the kept solver's results against its recorded results): section 15 does not name it among the pieces that comparison travels with. Its row of section 16: "No new part imports the earlier version's code; each carried part's history reaches its old location", observed by a build and history check, cheap. OBJ-017's row of section 16: "the history check that every carried part was moved and nothing excluded remains", carried by DEL-01-06.
- **CLM-002** — When the work may start. The sources place it in phase 5 (section 10) and say that what is left is removed once nothing new depends on it (`Deliverables.csv`, DEL-01-06; PRD/CON-07). For the material that compares SWBPIPE with CAEPIPE, the account says the pieces of work that carry inputs from its folders move those inputs first (P-43c, below). The history check reads every carried part, so it passes only once every piece of work the account names as moving or adapting a part has landed (the account's `DoneBy` column). No order of section 15 names DEL-01-06; the sources say no more about when it starts.
- **CLM-003** — What neighbouring pieces own, which a builder might take for this piece's. Moving each carried part into the new structure with its history is the moving piece's named in the account: `DEL-03-01` for the kept solver and its runner, `DEL-02-02` for the reference packages and benchmarks (it also moves the 34 benchmark model documents `annular_bend_elasticity` reads), `DEL-09-01` for the MBF reader and writer and their invented fixtures (`DEL-09-01` also moves the corpus under `validation/caepipe_correlation/authored/` and `cases/`), and every other piece in the account's `DoneBy` column for its rows. Separating what is not carried from a carried file is the piece section 11's table names: `DEL-03-11` (the second solve route), `DEL-03-02` and `DEL-03-12` (the certifying machinery), `DEL-10-09` (the browser copy of the core), `DEL-10-08` (the approval queue's callers), `DEL-10-01` (the release machinery in the solve worker) and `DEL-10-05` (the load form's prefill). The new structure, and pointing the hosted check `harness` at it while retiring the earlier version's own build and tests before the first move, are `DEL-01-01`'s (section 19, OI-10). The checks that keep protected standards content, private data, anything that evaluates CAEPIPE and public text about how CAEPIPE performs out of the repository are `DEL-01-05`'s. Checking generated files against their generators is `DEL-01-02`'s. Writing the reader of CAEPIPE's printed results again is `DEL-09-03`'s (P-43a). Recording the earlier version's results at `a47e75ffc9` is `DEL-02-01`'s. Removing the earlier version's `execution/PKG-00` to `PKG-17`, `execution/_ScopeChange/` and `execution/_Coordination/` is project setup's, as pull request 739 of `sgttomas/SWBPIPE` records, and is not a piece of work's. Rewriting Git's history, and what of the repository is public, are the owner's (`AGENTS.md`, "Standing Git grant" and "The owner's").
- **CLM-004** — The material that compares SWBPIPE with CAEPIPE (decomposition section 6, F-08; the account's row P-43c, "Comparison harness and records"), and what this piece must do with it. The account gives P-43c the disposition left, serving PRD/CON-05, and places its removal in this piece, in phase 5. Section 6 records that the material, by its own descriptions, compares SWBPIPE with CAEPIPE or prepares that comparison, and does not judge whether any of it evaluates CAEPIPE in PRD/CON-05's sense; this scope does not judge it either. At `a47e75ffc9` (file names listed with `git ls-tree`, nothing under `validation/caepipe_*` opened) it is:
  - `validation/caepipe_benchmark/`: 110 files, `manifest.json` and 109 model documents under `models/` (60 `cpb-g*`, 22 `cpb-p*`, 12 `cpb-s*`, 10 `cpb-dyn*`, 4 `cpb-n*`, 1 `cpb-h*`);
  - `validation/caepipe_correlation/`: 57 files, `authored/` (23 `.mbf` files, 23 `.provenance.json` files and `manifest.json`), `cases/` (8 case models, `cpc-01` to `cpc-08`), `hand_calcs.py` and `series/shear-deformation.json`;
  - `validation/caepipe_sitting_pack/`: 1,136 files (`pack/` 716, `records/` 420), and `validation/caepipe_sitting_pack_identity.txt`;
  - `tools/caepipe_correlation/`: 11 files, among them `run_pilot.py` and `check_public_observations.py`;
  - in `core/handoff/caepipe_external/`: `harness.py`, `benchmark.py`, `correlation.py`, `run.py` and `guest/` (three PowerShell scripts), which are P-43c's; `print_csv.py`, which is P-43a's, written again in Rust by DEL-09-03 and so left at its old location; and `__init__.py`, which imports all five modules (lines 3-32).
- **CLM-005** — What sits in those folders that other pieces move out first. Two sets of files under the folders F-08 names are inputs to parts the decomposition carries:
  - the corpus behind the tests of the reader and writer of CAEPIPE model files (P-41a, carried by DEL-09-01): the 47 files of `validation/caepipe_correlation/authored/` and the 8 of `cases/`. At `a47e75ffc9` the harvesting tools of the MBF parity vectors read them (`tools/fixtures/caepipe_mbf_import_vectors.py:65-66`; `tools/fixtures/caepipe_mbf_writer_vectors.py:233`), and so do the tests `tests/test_caepipe_mbf_import_parity.py:57-58`, `tests/test_caepipe_mbf_si_writer.py:215-216` and `tests/test_caepipe_mbf_writer_parity.py:56`; the Rust engine's tests replay the vectors (`core/handoff/caepipe_mbf_engine/tests/parity.rs:23`, `writer_parity.rs:22`) (account, P-41a and P-43c);
  - the inputs of the carried reference package `validation/references/annular_bend_elasticity`, carried by DEL-02-02: the 34 model documents `validation/caepipe_benchmark/models/cpb-g[234]-*.json`, which its generator reads (`generators/annular_reference.py:58`, `MODELS_GLOB`), and which `software-workflow.json:479` and `.github/workflows/annular-bend-reference.yml:16` name (account, P-64 and P-43c; `ReferenceClassification.csv`, row 2).

  What those files hold is known here only from descriptions outside them: the package's README calls the model documents "invented inputs" (`validation/references/annular_bend_elasticity/README.md:176-177`), and `docs/IP_AND_DATA_BOUNDARY.md:248-250` calls the authored cases invented, hand-written MBF files. One of the cases, `cpc-06-cantilever-fault-injected.json`, is a case into which the pilot injects a fault (`tools/caepipe_correlation/run_pilot.py:405`, `:576-577`).
- **CLM-006** — Where the material is named elsewhere at `a47e75ffc9`, which bears on what must be true when the removal is done. Tests import the comparison modules or the pilot (for example `tests/test_caepipe_data_boundary.py:30-36`; `tests/test_performance_rack_model.py:429` takes `runner_request` from `run_pilot`); `tests/test_ci_python.py:517` names a test that goes with the material. The harvesting tools of the MBF parity vectors run tests that go with it: `tools/fixtures/caepipe_mbf_import_vectors.py:62-63` names `tests/test_caepipe_private_mbf_import.py`, and `tools/fixtures/caepipe_mbf_writer_vectors.py:77-79` names that test, `tests/test_caepipe_benchmark.py` and `tests/test_caepipe_correlation.py`; the import tool refuses to write the vectors when a named suite fails (`tools/fixtures/caepipe_mbf_import_vectors.py:466-467`). The writer vectors record 491 of their 1,448 rows from two of those tests (489 from `tests/test_caepipe_benchmark.py`, 2 from `tests/test_caepipe_private_mbf_import.py`), and the import vectors 33 of their 13,803 rows from the latter (counted from the `sources` of `fixtures/caepipe_mbf/invented/parity/writer_vectors.json` and `import_vectors.json`), so removing those tests removes nothing from the vectors. The workflow `.github/workflows/piping-windows-read-script.yml:74` runs `tests/test_caepipe_read_script_windows.py`, a test of the guest scripts, and `.github/workflows/nightly-full-ci.yml:53-54, 64`, `tools/software_workflow/nightly_report.py:49` and `tools/software_workflow/test_hosted_ci_workflows.py:27` name that workflow. `.gitattributes:8` names `validation/caepipe_sitting_pack/**`. `tools/validation/pressure_elongation_inventory.declarations.json:195-197` names `validation/caepipe_benchmark/models/cpb-p*.json` as a group. Two checks of the earlier version guard the private boundary: `tests/test_caepipe_data_boundary.py`, which scans tracked files and imports from the modules and pilot that go (lines 30-33, 36), six document kinds among what it takes, and whose test at line 207 scans `validation/caepipe_correlation/`; and `tools/caepipe_correlation/check_public_observations.py`, which screens public text added on a branch against a private terms file (line 698), imports only the standard library (lines 42-52), and is called by no workflow, only by its test `tests/test_check_public_observations.py` and in prose by `tools/REGISTRY.md:14`.
- **CLM-007** — Removing files from `main` does not remove them from Git. They stay in Git's history and at `a47e75ffc9`, where the earlier version's results are recorded (DEL-02-01) and the browser copy's answers are captured (DEL-10-09) (section 19, OI-10). Force pushes and history rewrites are not granted (`AGENTS.md`, "Standing Git grant"); what of the repository is public is a repository setting and the owner's (`AGENTS.md`, "The owner's").

Not allocated by the decomposition:

- **TBD-001** — No piece of work is given the act of confirming what the files carried out of the F-08 folders hold: that the 55 files of `validation/caepipe_correlation/authored/` and `cases/` and the 34 `validation/caepipe_benchmark/models/cpb-g[234]-*.json` hold invented inputs and nothing that evaluates CAEPIPE, and whether `cpc-06-cantilever-fault-injected.json` belongs among them. It must be done before they are carried, by someone allowed to open those folders; the search that listed them could not open them, and neither could the author of this scope. The accepted decomposition does not yet give this act to a piece of work. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. What waits on it here: REQ-006, AC-004 and VER-008, and so the removal of those two folders (REQ-005).
- **TBD-002** — No piece of work is given the generators of the MBF parity vectors, `tools/fixtures/caepipe_mbf_import_vectors.py` and `tools/fixtures/caepipe_mbf_writer_vectors.py`: carrying, adapting or replacing them, or leaving them with the vectors. No row of the account names them. The account carries `fixtures/caepipe_mbf/`, which holds the vectors, as P-44 (DEL-09-01), while P-41a says "the Python-parity layer goes" and also that its tests replay vectors generated from the corpus DEL-09-01 moves first; the two places do not say whether the vectors and their generators carry. The generators name tests this piece removes (CLM-006). The accepted decomposition does not yet give this act to a piece of work. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. What waits on it here: REQ-008's condition on generators, AC-006 and the part of VER-002 that runs the generators.

Not settled by the sources, and stated here as such:

- What becomes of files of the repository itself that were present at
  `a47e75ffc9` and that nothing in the new structure depends on in the sense
  of REQ-001: `LICENSE`, `README.md`, `.gitignore` and the like. PRD/CON-07
  and section 11 speak of the earlier version's parts; they do not say
  whether such a file is part of it. Licence is the owner's (`AGENTS.md`,
  "The owner's"). Until it is settled this scope neither removes nor keeps
  them by its own rule: the removal's pull request lists each such path and
  what it does with it, and removing one is not passed by AC-001 alone.
- Which of the earlier version's files the project's own working instructions
  use count as depended on by something new. `AGENTS.md` names
  `docs/IP_AND_DATA_BOUNDARY.md`, `docs/RELEASE_TARGET_v1.0.md` and the query
  `tools.deliverables`, all present at `a47e75ffc9`. Such a file is not
  removed while something new uses it (PRD/CON-07); whether it moves into a
  new location, and whether text of it that names a removed path changes, is
  not settled.
- How the history check reads a carried row whose location lies inside files
  that other rows leave or write again: X-10, "Preview before a reconnect or
  bend insertion", at `apps/desktop/src/features/toolkit/BatchReviewPanel.tsx:36`
  (in X-09's files, left) and the direct commit path of
  `workspaceSession.ts` (P-53 and P-25c, written again). No file in the new
  structure need have history reaching it.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — What is left of the earlier version is removed from `main`: every path present at `a47e75ffc9` that is still on `main` at that path, whatever row of the account or none names it, is removed, except a path something new depends on, which is kept and named with what depends on it. This includes every left part, whichever piece of work the account names for it, and whatever a carried row says goes and is still at its old location. Source: SOW-203; PRD/CON-07; `Deliverables.csv`, DEL-01-06; section 11 ("Left: not carried. It is removed when nothing new depends on it (DEL-01-06)"); section 15, Allocation.
- **REQ-002** — The removal is made only once nothing new depends on what it removes: no file of the new structure, its checks, its workflows or its registries imports, reads, runs, routes to or lists as input anything the removal takes away; and at the removal's head the new structure builds and every check `harness` runs passes. A workflow left on `main` calls no removed workflow and runs no removed test, so neither `harness` nor the nightly run of `main` fails for the removal. Source: PRD/CON-07; section 16, DEL-01-06 ("No new part imports the earlier version's code"); PRD/CON-04; `AGENTS.md`, "Standing Git grant" (a failing `main` comes first).
- **REQ-003** — Every carried part is in the new structure with its history: for each carried part, the history of files in the new structure reaches each location the account gives for it at `a47e75ffc9`. Source: section 16, DEL-01-06 ("each carried part's history reaches its old location"); `Deliverables.csv`, DEL-01-06; OBJ-017; PRD/CON-07; SOW-202; section 11 (moved; adapted).
- **REQ-004** — Nothing PRD/CON-10 excludes remains or comes back: no location of a left part is on `main` at the removal's head, and no file in the new structure has history reaching a file that only left parts name. Where a left part shares a file with a carried part, its separation is the piece section 11's table names, with that piece's check. Source: `Deliverables.csv`, DEL-01-06 ("nothing CON-10 excludes remains"); OBJ-017 ("Nothing CON-10 excludes comes back"); PRD/CON-10 ("Not carried"); section 5, "Where a kept part shares a location with something not carried"; section 11.
- **REQ-005** — The F-08 material goes with what is left: every path CLM-004 names is off `main` at the removal's head, except the inputs REQ-006 names, which are at the locations the pieces that carry them gave them. Source: decomposition section 6, F-08; the account, P-43c and P-43a; PRD/CON-05; SOW-200 ("See F-08").
- **REQ-006** — The folders `validation/caepipe_correlation/` and `validation/caepipe_benchmark/` are removed only after DEL-09-01 has moved the 55 files of `authored/` and `cases/` and DEL-02-02 has moved the 34 `cpb-g[234]-*.json` model documents, each into the new structure with their history, and only after what those files hold was confirmed before they were carried, by someone allowed to open them (TBD-001). After the removal, the carried checks that read them pass on the moved inputs as before. Source: the account, P-43c, P-41a and P-64; `ReferenceClassification.csv`, row 2; PRD/CON-07; PRD/CON-05.
- **REQ-007** — The removal edits none of the earlier version's code where it stands; it takes files away. Source: PRD/CON-07 ("That code is not edited where it stands"); SOW-201.
- **REQ-008** — When the removal is done: every generated file on `main` is still reproduced by its generator, and no generator on `main` runs or reads a removed test or path (TBD-002); the removal changes no reference data and no expected value, the MBF parity vectors and `annular_bend_elasticity`'s figures included; and the checks that guard the private boundary still run on every change and still refuse what they refuse, and none is left whose only subject was removed. Source: PRD/CON-04; PRD/CON-02 ("An expected value changes only on independent grounds"); `AGENTS.md`, "Verification" (an expected value is never changed to make a comparison pass) and "How the work is organised" (never weaken a check); PRD/CON-05; OBJ-015, carried by DEL-01-05 (section 16).
- **REQ-009** — The removal lands on `main` as ordinary commits: Git's history is not rewritten, `a47e75ffc9` stays an ancestor of `main`, and every removed path stays readable there. Source: `AGENTS.md`, "Standing Git grant"; section 19, OI-10 (the earlier version runs only at `a47e75ffc9`); CLM-007.
- **REQ-010** — DEL-01-06 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-003 belong to `DEL-03-01`, `DEL-02-02`, `DEL-09-01`, `DEL-03-11`, `DEL-03-02`, `DEL-03-12`, `DEL-10-09`, `DEL-10-08`, `DEL-10-01`, `DEL-10-05`, `DEL-01-01`, `DEL-01-05`, `DEL-01-02`, `DEL-09-03` and `DEL-02-01`, and to project setup and the owner; each is cited to its owner in CLM-003. Source: decomposition section 15, Allocation; `Deliverables.csv`; the account's `DoneBy` column.

- **AC-001** — At the removal's head, every path present at `a47e75ffc9` is absent at that path, except each path the check lists as kept, with the new file, check or instruction that depends on it; no file of the earlier version is changed in place by the removal. The population is the tree at `a47e75ffc9`, not a list written for the check. Verified by VER-001, VER-004 and VER-005.
- **AC-002** — At the removal's head, every path CLM-004 names is absent, apart from the 89 inputs of CLM-005, which are at their new locations. Verified by VER-001.
- **AC-003** — Before the removal, the 55 files of `validation/caepipe_correlation/authored/` and `cases/` and the 34 `validation/caepipe_benchmark/models/cpb-g[234]-*.json` are in the new structure with history reaching their paths at `a47e75ffc9`; at the removal's head, `annular_bend_elasticity`'s check reproduces its stated figures from the moved model documents and the MBF reader and writer's tests replay their vectors from the moved corpus, with every reference file byte for byte as before the removal. Verified by VER-003, VER-004 and VER-006.
- **AC-004** — The pull requests that carried the inputs of AC-003 record that someone allowed to open them confirmed, before they were carried, that they hold invented inputs and nothing that evaluates CAEPIPE. Verified by VER-008.
- **AC-005** — At the removal's head, the new structure builds and every check `harness` runs passes, and no file left on `main` imports, reads, runs, routes to or lists as input a removed path or a removed test; no part of the product under `product/` imports, builds from or runs a path of the earlier version, whether removed or kept; no workflow left on `main` calls a removed workflow. Verified by VER-002.
- **AC-006** — At the removal's head, every generated file on `main` is reproduced by its generator, no generator on `main` names a removed test or path, and no reference data or expected value differs from the head before the removal. Verified by VER-002 and VER-004.
- **AC-007** — For every carried part (as the ontology defines it: every row of the account moved or adapted, and P-53's moved parts), each location the account gives at `a47e75ffc9` is reached by the history of at least one file in the new structure. Verified by VER-003 and VER-004.
- **AC-008** — For every left part, none of its locations is on `main` at the removal's head, and no file in the new structure has history reaching a file that only left parts name. Verified by VER-001 and VER-003.
- **AC-009** — At the removal's head, DEL-01-05's checks run and refuse planted protected text, planted private data and planted text that evaluates CAEPIPE, and no check guarding the private boundary reads only paths the removal took away. Verified by VER-007.
- **AC-010** — `a47e75ffc9` and the head of `main` before the removal are both ancestors of the removal's head, and every path the removal took away reads at `a47e75ffc9`. Verified by VER-009.
- **AC-011** — The work contains none of the acts CLM-003 gives to others. Verified by VER-010.

## Production and Verification Method — Praxeology

Choices that define the product:

- The check is built on Git's own record: the tree at `a47e75ffc9`, the
  account's rows, and `git log --follow` on files of the new structure. It
  writes no list of its own of what is carried or left; it reads the account
  (section 11).
- The removal is a destructive operation and takes away the folders that held
  inputs of carried reference data (`AGENTS.md`, "Verification"). Its author
  adds the history and removal check (VER-001 and VER-003, OUT-002) as the
  targeted regression check, in `product/checks/`, and the reviewer runs
  VER-004, the decisive comparison, at the reviewed head.
- The reference criteria the checks of VER-006 apply stay as their sets
  state them: the owner has decided that their tolerances are to be set to
  engineering practice on a proposal Agent 0 owes, and until the owner
  decides, every reference criterion stays as its set states it (section 19).
  This piece sets no criterion of agreement.

- **VER-001** — Executable check (observes every path of Git's tree at `a47e75ffc9` against the tree at the removal's head, with the account's left rows and CLM-004's paths): it lists every path still present at the same path and fails unless the kept list names it with what depends on it, reporting CLM-004's paths and each left row's locations by path and row, and fails when a kept path differs from the head before the removal; it is shown to fail on a branch where one left path is restored.
- **VER-002** — Executable check (observes, at the removal's head, the build and every check `harness` runs on the new structure, `DEL-01-02`'s comparison of generated files with their generators, a search of every file left at that head for a removed path or removed test name used as an import, read, run, route or listed input, and a comparison of what every build unit and file of the product's parts under `product/` imports, builds from or runs against the whole population of paths present at `a47e75ffc9`, the paths VER-001 lists as kept included): it fails on any failure, on any such use of a removed path, and on any part of the product that imports, builds from or runs a path of the earlier version, kept or not; it is shown to fail on a branch with one planted import of a removed path, and on one where a part imports a path the kept list names; text naming a removed path in a kept document is reported, not failed.
- **VER-003** — Executable check (observes `git log --follow` of the files in the new structure against each location the account gives at `a47e75ffc9`, and against CLM-005's 89 inputs): it fails, naming the row, for a carried part with a location no file's history reaches, and for a file whose history reaches a file only left parts name; it is shown to fail on a branch where one carried file is replaced by a copy with no history; it reports X-10 by name.
- **VER-004** — Executable check, run by the independent reviewer at the reviewed head (observes the paths removed against VER-001's population, VER-003's result, and every reference file and generated file byte for byte against the head before the removal): the reviewer runs this decisive comparison and reports any path removed that is carried, any carried part unreached and any byte changed.
- **VER-005** — Judgment by the independent reviewer (reads each path VER-001 keeps and what it names as depending on it, and each row VER-003 reports as not examinable by history).
- **VER-006** — Comparison with a named reference: at the removal's head, `annular_bend_elasticity`'s check reproduces the figures of its `figures.json` from the moved `cpb-g[234]` model documents, and the MBF reader and writer's tests replay their parity vectors from the moved corpus, each run as the piece that carries it runs it (DEL-02-02; DEL-09-01).
- **VER-007** — Executable check (observes DEL-01-05's checks at the removal's head on planted protected text, planted private data and planted text that evaluates CAEPIPE, and the paths each check reads): each planted kind is refused, and the check fails when a guard of the private boundary reads only removed paths.
- **VER-008** — Judgment by the independent reviewer (reads the pull requests that carried CLM-005's inputs for a recorded confirmation of what they hold, made before they were carried by someone allowed to open them): cannot be made until TBD-001 is settled.
- **VER-009** — Executable check (observes Git's ancestry of the removal's head and the tree at `a47e75ffc9`): `a47e75ffc9` and the head before the removal are ancestors of the removal's head, and every removed path reads at `a47e75ffc9`.
- **VER-010** — Judgment by the independent reviewer (reads the removal's diff against CLM-003 and names any act that belongs to another piece of work, to project setup or to the owner).

## Governing Values and Decisions — Axiology

- **AX-001** — Better is less of the earlier version on `main`: one implementation of each thing, in the new structure, and nothing kept that nothing uses. That may never be gained by losing a carried part's history, an expected value or an input a carried check reads, or by weakening a check that guards the private boundary.
- **AX-002** — Better is a check that reads Git and the account rather than a list kept by hand: Git's own history and tree, and the account's rows, are the population. That may never be gained by a check that passes because its population is what happens to exist.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-017 | REQ-001, REQ-007, CLM-001, CLM-002 | AC-001 | VER-001, VER-004, VER-005 | The population is Git's tree at `a47e75ffc9`, so a path no row names cannot be missed: a removal that leaves any path in place fails unless the kept list names it, and the reviewer judges each kept path's reason. Which of the earlier version's files the project's instructions use count as depended on is not settled (ontology); each is named and judged, not passed silently. An edit in place shows as a changed path at its old location and fails. |
| OUT-001 | OBJ-017 | REQ-005, CLM-004 | AC-002 | VER-001 | CLM-004's paths are checked by path; a removal that keeps any of them fails, except the 89 inputs, whose new locations AC-003 examines. Nothing under `validation/caepipe_*` is opened by the check. |
| OUT-001 | OBJ-017 | REQ-006, CLM-005 | AC-003 | VER-003, VER-004, VER-006 | A removal made before the inputs moved leaves no file whose history reaches them and fails VER-003; a fresh copy without history fails it too. After the removal, a carried check that still reads the old folders fails VER-006 (the annular check stops when it reads no model document). Reference files differing by a byte fail VER-004. The criteria the carried checks apply stay as their sets state them (section 19). |
| OUT-001 | OBJ-017 | REQ-006, CLM-005, TBD-001 | AC-004 | VER-008 | No piece of work is given the confirmation (TBD-001). The criterion cannot be examined until TBD-001 is settled and is not passed meanwhile; the two folders are not removed until it is. |
| OUT-001 | OBJ-017 | REQ-002, CLM-006 | AC-005 | VER-002 | The new structure is built and every check run at the head where the earlier version's paths are gone, so a new part importing removed code fails to build or test; the search covers every file left, workflows and registries included, and the planted import shows it can fail. A part that imports an earlier helper which the kept list names would build and pass the search for removed paths; the comparison of every part's imports with the whole population at `a47e75ffc9`, kept paths included, fails it (section 16: "No new part imports the earlier version's code"). The nightly workflows are among those searched. |
| OUT-001 | OBJ-017 | REQ-008, CLM-006, TBD-002 | AC-006 | VER-002, VER-004 | A kept generator that runs a removed test refuses to write (as `caepipe_mbf_import_vectors.py:466-467` does) and fails the generator comparison. Who carries or replaces the vectors' generators is TBD-002; until it is settled, the part of the criterion on those generators cannot be examined and is not passed. Any regenerated or edited reference file differs byte for byte and fails VER-004. |
| OUT-002 | OBJ-017 | REQ-003, CLM-001 | AC-007 | VER-003, VER-004 | The population is the account's moved and adapted rows, read from the file, not a list of what was moved: a row with no file reaching its location fails by name, and a part written afresh in place of a move has no history and fails. A location given as a folder is passed by one file reaching it, so a part moved in part and rewritten in part can pass; the reviewer's VER-004 run reports each row's files for reading. X-10 cannot be examined by history (ontology) and is reported. |
| OUT-002 | OBJ-017 | REQ-004, CLM-001 | AC-008 | VER-001, VER-003 | A left location still on `main` fails VER-001; a left file moved into the new structure fails VER-003. A left part copied into the new structure without history is not seen by either; where it shares a file with a carried part, its separation is shown by the piece section 11 names, not here. |
| OUT-001 | OBJ-017 | REQ-008, CLM-003, CLM-006 | AC-009 | VER-007 | DEL-01-05's checks are run on planted examples at the removal's head, so a guard the removal broke fails; a guard reading only removed paths (as the earlier test at `tests/test_caepipe_data_boundary.py:207` reads `validation/caepipe_correlation/`) would pass vacuously, and the check fails on it. |
| OUT-001 | OBJ-017 | REQ-009, CLM-007 | AC-010 | VER-009 | A force push or rewrite drops the head before the removal from the ancestry and fails; every removed path is read at `a47e75ffc9`. |
| OUT-001 | OBJ-017 | REQ-010, CLM-003 | AC-011 | VER-010 | The owners come from the account, sections 11 and 15 and `Deliverables.csv`. The reviewer's reading establishes the boundary; no test does. |
