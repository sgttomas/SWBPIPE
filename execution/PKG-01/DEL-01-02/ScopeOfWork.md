---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-01-02
package_id: PKG-01
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-197, SOW-198]
package_objective_refs: [OBJ-013]
---

# Every change runs the tests it bears on

## Purpose and Objective Traceability

No change merges unless the tests it bears on have run and passed, and every
generated file is checked against its generator, so that nothing is kept
correct by hand (`docs/PRD.md` §6, PRD/CON-04, "The change is what gets
proved"). The engineer gains a product whose every change was proved before it
reached `main`, without every change paying for every test.

The piece of work is DEL-01-02 in PKG-01, "Proving changes, and the working
environment", of the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 10, 15 and 16). It is in phase 1, foundation, and
of size M. Its description in `Deliverables.csv`: "No change merges unless the
tests it bears on have run and passed: the tests of the parts it touches and of
every part that depends on them, directly or through others, and no other
part's tests; a change that touches no part runs the tests that read what it
changed; every generated file (the window's model types, the tool schemas, the
translated reference models, the committed rack) is checked against its
generator. A test that belongs to no part, such as the example models' opening check or the committed rack's checks, runs on a change to any part it reads, directly or through others."

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-197 | Every change passes a check that runs the tests it bears on before it merges. The order check, real-window runner and additional checks in CLM-007 share the item. | OBJ-013 | PRD/CON-04 |
| SOW-198 | This piece checks generated files against their generators. DEL-01-07 tests rejection of drift through the gate. | OBJ-013 | PRD/CON-04 |

OBJ-013: "Every change passes a check that runs the tests it bears on before it
merges, and generated files are checked against their generators." This
piece carries the selection and generator part of its check: "A change runs
the tests of the parts it touches and of
every part that depends on them, directly or through others, and no other
part's tests; a change that touches no part runs the tests that read what it
changed; a test that belongs to no part runs on a change to any part it reads; a stale generated file fails" (section 16, "Each objective").

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with four of this piece's
own:

- A **change** is what merges into `main`: a pull request, or the merge-queue
  group that carries it, at its exact head. On push it includes the whole
  change from the previous tip to the new tip of `main`.
- The **change check** is `harness`, the hosted check a pull request must pass
  before it merges (`AGENTS.md`, "Standing Git grant": merge "once the review is
  done and `harness` is green on the exact head"). It keeps its name; DEL-01-01
  points it at the new structure (section 19, OI-10).
- A **test a change bears on** is a test whose outcome the change can alter.
  CLM-003 lists the ones the sources name; what else the phrase covers is
  stated as undecided below where the sources leave it open.
- A **generated file** is a file a program writes from other files (its
  **generator** and the generator's inputs). The **generator comparison** runs
  the generator again and compares its output with the committed file.

Outputs:

- **OUT-001** — The change-scoped test selection, and its place in the change check: for each change, the tests it bears on are chosen and run, and `harness` is green only when each of them has run and passed. Planned code location: `product/checks/`, "the checks of the working environment (the pieces of work of PKG-01)" (`execution/PRODUCT_STRUCTURE.md` §13, Locations). Serves SOW-197.
- **OUT-002** — The generator comparison, which checks every generated file against its generator and fails a stale or hand-edited one. Planned code location: `product/checks/`. Serves SOW-198.
- **OUT-003** — The tests of OUT-001 and OUT-002 themselves, which run in the change check on every change that bears on them. Serves SOW-197 and SOW-198.

Claims:

- **CLM-001** — Where the work lands. DEL-01-02 lands in no part of the product: "none (checks)" (section 15, Allocation). It defines no published entry (section 14) and removes no departure (section 13). No section 15 order names it. No row of `EarlierVersionAccount.csv` names it, so nothing of the earlier version is carried by it. No row of `ReferenceClassification.csv` names it: it uses no reference package, and carries no comparison under PRD/CON-01 (the kept solver's results against its recorded results), since section 15 names no part it lands in among those the comparison travels with. It sets no tolerance or threshold: the comparison and the reference criteria it runs are run as their owners state them. A solved result is held to its expected value by PRD/CON-02's rule, and PRD/CON-01's test stands as `docs/PRD.md` has it; one comparison, DEL-02-01's, applies both, and this piece runs it as DEL-02-01 states it (section 19, "Tolerances"; DL-50; `Deliverables.csv`, DEL-02-01). DEL-03-01 registers the numerical comparison through the runner. This check selects that command and supplies the revisions. DEL-02-01 and section 15 govern its judgments.
- **CLM-002** — The condition this piece changes at `43c5740b96`. DEL-01-01 makes `harness` build and test the workspace on the product route and require every job it waits on. The repository regressions (`tools/ci/repository_checks.py --regressions`), including tests of the hosted check itself, still run only in `.github/workflows/nightly-full-ci.yml`. A change to a check can pass on the pull request and fail those regressions that night.
- **CLM-003** — The tests the sources say a kind of change bears on:
  - every change: the scans for protected standards content, private data, anything that evaluates CAEPIPE, public text about how CAEPIPE performs, and credentials, which "run on every change" (`Deliverables.csv`, DEL-01-05; section 16, OBJ-015's check);
  - a change touching one or more parts: the tests of the parts it touches and of every part that depends on them, directly or through others, and no other part's tests (`Deliverables.csv`, DEL-01-02; section 16, DEL-01-02's row; DL-50 (vii));
  - a change to the model records (MOD-02), the solver kernel (MOD-03), result records (MOD-04), loads (MOD-05), stress recovery (MOD-06), case solving (MOD-07), the solve process (MOD-18), the project file (MOD-14) or hanger sizing (MOD-13), to any path that affects a value, state or its interpretation, including native replacement of browser reads: DEL-02-01's one comparison, which applies PRD/CON-01's test on the recorded cases the change can affect and PRD/CON-02's rule to solved results against the carried and new expected values (section 15, "Numerical changes"; `Deliverables.csv`, DEL-02-01; DL-50; PRD/CON-01, "every change to the solver is held to that"; section 14, IF-03 and IF-06, "free (held to CON-01)");
  - presentation changes: compare with the reader under the declared conversion and rounding, reading a finished PDF independently. Check the model file by solving from reopened inputs and packaging alone by an installed solve. A numerical change on any such path carries both comparisons (section 15);
  - any change that can affect operating-condition preview, including a lifted refusal: replay the fixed captures and compare with current condition resolution (DEL-10-09/VER-005 and section 15);
  - a change to how combinations are formed or read (MOD-08; DEL-07-01, DEL-07-02): their independent expected values (section 15);
  - a change that bears on results, cases, combinations or storage: the regression of the committed rack's solve time and peak memory, from when DEL-10-07 adds it (section 16, DEL-10-07's row and "What follows it", item 2);
  - the real-window runner's steps, which DEL-01-04's runner runs in the change check, each capability adding its own step file (`Deliverables.csv`, DEL-01-04; section 15, "Shared things outside the product");
  - a change to the reference data outside the product (`product/reference/`: the captured requests, the recorded results, the translator, PRD/CON-01's comparison, the reference packages and benchmark models, the new expected values and the committed rack): every test whose outcome the change can alter, which are the comparison's own tests where the comparison or a recorded result changes, the changed set's own check that its generator reproduces its values, and each comparison that reads what changed (PRD/CON-04, "the tests it bears on"; the definition above; section 15, "Shared things outside the product"; the scopes of DEL-02-01, DEL-02-03 and DEL-02-04, which leave the selection to this piece);
  - a change to a generated file, its generator or the generator's inputs: the generator comparison (REQ-005, REQ-006);
  - a change to a part read directly or transitively by a test outside all parts: that test too, including the committed rack checks, example opening and actual MBF and PCF imports with the guide's choices (DEL-12-02/VER-003), and tests discovering individual extension examples. Changes to examples, choices or packaging inputs such as `docs/THIRD_PARTY_NOTICES.md` select the corresponding readers while used, even on a documentation-only change;
  - a change to the checks (`product/checks/`, the hosted check's workflows and the tools they call): the checks' own tests (PRD/CON-04; CLM-002).
- **CLM-004** — The generated files the sources name, and where they are kept. The window's model types and the tool schemas are generated from the model records (MOD-02; IF-02, "the projections are generated, never written by hand", defined by DEL-05-01). The generator is kept with the model records, at `product/crates/model-records/`, and each generated file in the part that uses it, in a folder named `generated/` (`execution/PRODUCT_STRUCTURE.md` §13, Locations). The translated reference models are generated by DEL-02-01's translator, at `product/reference/translator/`, from the captured requests of carried packages, "checked against the translator by DEL-01-02" (section 15, "Shared things outside the product"; DL-31). DEL-02-01 translates and checks every representable capture, including refusals and incidental requests with no carried package. It checks incidental translations in memory. DEL-02-02 commits only the carried packages' models. Only a nonfinite refusal control has no translation. It is a typed request constructed directly in Rust with a nonfinite number and no JSON request at the value entry, refused without publication on every original call. DEL-02-01 marks its value entry unrepresentable and must replay the original typed input bit for bit in each original mode, reproducing the refusal. The committed rack is "produced by its generator and checked against it" (DEL-02-05), the generator at `product/reference/` (`Deliverables.csv`, DEL-02-05; section 16, DEL-02-05's row, "checked against it (DEL-01-02)"; DL-50 (A12)). A change to the model records updates the translator, not every package; capturing the earlier version's results again is a change to reference data (section 15; `AGENTS.md`, "Verification").
- **CLM-005** — When this piece may start, and what relies on it. Its original phase 1 peers were DEL-01-01, DEL-01-03, DEL-02-01 and DEL-02-02. Section 10 also places the additional checks in CLM-007 in phase 1. This piece starts when the build starts, on the owner's word (section 1). No section 15 order names it, and the sources give no order between it and DEL-01-01, which moves the change check to the new structure, or DEL-02-01, which builds the translator; they say no more. DEL-01-07 to DEL-01-10 rely on this selection and the checks it runs. Later consumers include DEL-05-01 (phase 2), whose check that the window's types and the tool schemas match what the record definition generates, and that each regenerated reference model matches its generator, runs as this piece's generator comparison (`execution/PKG-05/DEL-05-01/deliverable.yaml`, needs from DEL-01-02; DEL-05-01/VER-001, DEL-05-01/VER-014); DEL-02-05 (phase 3), whose committed rack this piece's generator comparison holds against its generator (section 16, DEL-02-05's row; DEL-02-05/AC-006); every later piece, whose tests reach `main` through the change check.
- **CLM-006** — What neighbouring pieces own, which a builder might take for this piece's. Pointing `harness` at the new structure, building and testing it there, retiring the earlier version's own build and tests before the first part is moved, and the workspace with its members declared by pattern and its lockfiles regenerated by their tools are `DEL-01-01`'s (`Deliverables.csv`; section 15; section 19, OI-10). The build-order check is `DEL-01-03`'s. The real-window runner, its scripted client and running it in the change check are `DEL-01-04`'s, and each step file is the piece's that adds the capability (section 15). The scans for what must never enter the repository are `DEL-01-05`'s. Removing what the account gives it to remove of the earlier version (its code, data, schemas and tools), while the repository's own tooling and every file `AGENTS.md` or `harness` uses stay, is `DEL-01-06`'s. The translator, the captured requests, the recorded results and the one comparison that applies PRD/CON-01's test and PRD/CON-02's rule are `DEL-02-01`'s; the carried reference packages, their expected values and the check that their generators reproduce them are `DEL-02-02`'s, and the new expected values `DEL-02-03`'s and `DEL-02-04`'s (section 16); the committed rack and its generator are `DEL-02-05`'s. The record definition, the generator of the window's types and the tool schemas, and the projections themselves are `DEL-05-01`'s (section 14, IF-02). The regression of the rack's solve time and peak memory, and the measurement tools it commits, are `DEL-10-07`'s (DL-50, point 31). Which checks branch protection requires, and every other repository setting, are the owner's (`AGENTS.md`, "The owner's"; section 19, OI-10). Registration and execution of the solver comparison in the reference runner belong to `DEL-03-01`. This piece assigns the selected command to a separate job in each workflow and includes the result in each verdict.
- **CLM-007** — DEL-01-02 covers test selection and generator comparisons. Its own change excludes the adverse trials of DEL-01-07, comment and suppression checks of DEL-01-08, advisory coverage of DEL-01-09, and ownership and review reporting of DEL-01-10. Those additions do not count as work performed by DEL-01-02. Changes to test selection and generator comparisons require independent review.

Not settled by the sources, and stated here as such:

- Which of the real-window runner's steps a change bears on.
- Whether a lockfile, which "is regenerated by its tool, never merged by hand"
  (section 15), is a generated file under this piece's comparison or is held
  only by its tool's own locked build (DEL-01-01).
- Whether the expected values of the reference packages, which DEL-02-02,
  DEL-02-03 and DEL-02-04 show "reproduced by its own generator" (section 16),
  are also held by this piece's generator comparison, or only by those pieces'
  checks run as tests a change bears on.
- How a change merges that bears on a check the change check cannot run.
  Section 16 lists checks that are not cheap (the full run of the earlier
  version for DEL-02-01, the probe of DEL-10-07, DEL-11-03, DEL-12-01 to
  DEL-12-05), and section 19 says that for these "the expensive run is made
  once at the end of the work, and a small model is used for every change".
  The sources say no more.
- Whether any of the present hosted checks' tooling, which sits outside the
  product (`tools/ci/`, `tools/software_workflow/`), is moved into
  `product/checks/` with its history (PRD/CON-07) or stays where it is. No row
  of `EarlierVersionAccount.csv` names it.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — No change merges unless the tests it bears on have run and passed. They run in the change check on the change's exact head, and `harness` is green only when every test selected for the change has run and passed: a selected test that fails, is cancelled, is skipped while selected or reports no result makes `harness` fail. The tests excluded from ordinary runs at `a47e75ffc9` that DEL-03-01 carries with the moved code are never selected as passing tests. Each is registered with its package, harness, test name, reason, origin and attributes. The registry is checked against the sources on every head. A complete run of a selected package reports each of its registered exclusions as ignored, not run and not counted. A partial early stop reports the registered exclusions of the harnesses it runs. An unselected package owes no report. Any other ignored test, or a registered one not reported as ignored, makes `harness` fail. Source: PRD/CON-04; SOW-197; `Deliverables.csv`, DEL-01-02; `AGENTS.md`, "Standing Git grant"; CLM-002; DEL-03-01 REQ-007.
- **REQ-002** — The tests run are scoped to the change: a change runs the tests of the parts it touches and of every part that depends on them, directly or through others, and no other part's tests. Among part-owned tests, a change to a part nothing depends on runs only its tests, and a change to a part others depend on runs theirs too. A change that touches no part runs the tests that read what it changed (CLM-003). This holds for every part's build unit, including the distinct solver kernel and loads units populated at DEL-03-01 (DL-62). Also run tests outside all parts on changes to their direct and transitive inputs, including combined changes to a part and files outside it. Use the innermost build unit for a nested source. Include the tests of every resolved runner binding, keeping the mechanics benchmark’s user-loads support outside workspace membership under DEL-02-02. Source: `Deliverables.csv`, DEL-01-02; section 16, DEL-01-02's row and OBJ-013's check; DL-50 (vii); PRD/CON-04 ("the tests it bears on").
- **REQ-003** — A change of a kind CLM-003 names runs the test CLM-003 names for that kind, from when that test exists; a change of none of those kinds does not run it. Assign each selected command to one of the two reader groups and run it once. For the one numerical comparison, run the clean comparison once and each applicable application check once. Each application's results must match the clean results for its revision. Give the numerical comparison the event, resolved base and exact head used for the change. Require the runner declaration and its numerical inputs once the solver kernel or case solving is populated. Keep a missing comparison visible while both units are planned and empty. On a push to main select from the whole before-to-head change, including both sides of moves. Run the full selection on scheduled and manual runs. Require both reader groups in the verdict on both routes and in the full run. Require an outcome from every part of both reader groups for the same revision pair. Every ordinary reader job must report the same complete assignment, including when it has no command to run. Only a pull request, merge group or push to main may report an unselected comparison, and all parts must agree with the selection for the same pair. Source: CLM-003 and the sources it cites, section 15 (DL-66), DEL-03-01’s need on DEL-01-02 and section 16, DEL-01-02's row ("and not others").
- **REQ-004** — Where the selection cannot establish what a change bears on, the change does not pass the change check having run fewer tests than it bears on: either every test runs, or `harness` fails. Source: PRD/CON-04; `Deliverables.csv`, DEL-01-02 ("No change merges unless the tests it bears on have run and passed").
- **REQ-005** — Every generated file is checked against its generator: the window's model types, the tool schemas, the translated reference models and the committed rack, and any other file the repository's generators write. A generated file edited by hand, or left as it was after its generator or the generator's inputs changed, fails. Nothing is kept correct by hand. For generated capability clients and schemas cover each addition separately and in combination, including generated fragments or build-time discovery. The result must be reproducible without concurrent additions editing one tracked aggregate. Source: SOW-198; PRD/CON-04; `Deliverables.csv`, DEL-01-02; CLM-004.
- **REQ-006** — The generator comparison is one of the tests a change bears on when the change touches a generated file, its generator or the generator's inputs, and it runs in the change check for such a change. Source: PRD/CON-04; SOW-197; SOW-198; CLM-003.
- **REQ-007** — The checks' own tests are tests a change to the checks bears on. They run in the change check of each change that touches the checks, before it merges; their run in the nightly run of `main` does not meet REQ-001. Source: PRD/CON-04; SOW-197; CLM-002; CLM-003.
- **REQ-008** — The generator comparison changes nothing it compares: it writes no generated file, captured request, recorded result or reference model into the repository. Source: section 15 ("capturing them again is a change to reference data"); `AGENTS.md`, "Verification" ("An expected value is never changed to make a comparison pass"); PRD/CON-02 ("An expected value changes only on independent grounds").
- **REQ-009** — DEL-01-02 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-006 belong to `DEL-01-01`, `DEL-01-03`, `DEL-01-04`, `DEL-01-05`, `DEL-01-06`, `DEL-02-01`, `DEL-02-02`, `DEL-02-03`, `DEL-02-04`, `DEL-02-05`, `DEL-03-01`, `DEL-05-01` and `DEL-10-07`; each is cited to its owner in CLM-006. Source: section 15, Allocation; `Deliverables.csv`.
- **REQ-010** — In its own change DEL-01-02 adds none of the controls assigned in CLM-007 to DEL-01-07 through DEL-01-10 and changes nothing about independent review. The exclusion governs this piece alone. Source: CLM-007 and §15 of the decomposition.

- **AC-001** — On a change made for the check, `harness` is green when the selected test passes, and red when that test fails, is cancelled, is skipped while selected, or reports no result, including when the test's job is in `harness`'s `needs` but not among the results its aggregate requires. Each inherited exclusion registered under REQ-001 is reported without pass credit. Any other ignored test makes `harness` fail. Verified by VER-001.
- **AC-002** — For every build unit of the product's parts, taken from the workspace when the check runs and not from a list the check holds, with a test planted in it for the check, a change touching only that unit runs that planted test. On two units neither of which depends on the other, a change touching one runs its planted test and not the other's, and the reverse; a change touching both runs both. A change touching a unit runs the planted tests of a unit that depends on it directly and of one that depends on it only through another, and not that of a unit that depends on it neither way; a change touching a unit nothing depends on runs its planted test alone among those planted in units. An external test runs on a change to either a direct or indirect supplier even when no other unit depends on the changed unit. An unrelated external test is not selected on that basis. Changing a nested runner binding selects its tests and its dependents even when the binding is outside workspace membership. Verified by VER-002.
- **AC-003** — For each kind of change CLM-003 names whose test exists when the check runs, a change of that kind runs that test, and a change touching only an unrelated document under `docs/` runs none of the tests CLM-003 names for a narrower kind. The check covers every kind CLM-003 names and reports by name each kind whose test does not yet exist. Each numerical change selects the comparison once with the correct pair. The required verdict rejects a push compared only to the last parent or a numerical result inconsistent with the reader selection. A missing or incomplete declaration on a built solver, a substituted command or a missing, skipped, cancelled or failed required job fails the check. Absence of a selected comparison on an unrelated change earns no numerical credit. Verified by VER-003.
- **AC-004** — A change touching a path the selection cannot place in any part or listed location, or a path in a listed location for which the selection holds no kind of CLM-003, either runs every test or makes `harness` fail; it never makes `harness` green having run fewer. Verified by VER-004.
- **AC-005** — For each generated file the comparison holds, the comparison passes when the file is as its generator writes it; fails, naming the file, when the file is edited by hand; fails, naming the file, when its generator or an input of the generator is changed and the file is not generated again; and passes again once it is generated again. It fails, naming the file, for a generated file it holds whose generator it cannot run. Verified by VER-005.
- **AC-006** — The generator comparison holds the window's model types, the tool schemas, the translated reference models and the committed rack once each exists, and every other file a generator in the repository writes. Adding two independent capabilities and then removing either gives the same generated membership and content in fresh and incremental builds. Verified by VER-005 and VER-006.
- **AC-007** — A change touching a generated file, its generator or the generator's inputs runs the generator comparison in the change check, and a comparison that fails makes `harness` red for that change. Verified by VER-007.
- **AC-008** — On a change that touches the checks, `harness` runs the checks' own tests: with one of those tests made to fail, the change's own `harness` run is red; with it passing, green. Verified by VER-008.
- **AC-009** — After the generator comparison runs, the working tree, the captured requests, the recorded results and the translated reference models are as they were before it ran. Verified by VER-009.
- **AC-010** — The diff delivering DEL-01-02 contains none of the acts CLM-006 and CLM-007 assign elsewhere. Later additions in the same check files are examined under their own scopes. Verified by VER-010.

## Production and Verification Method — Praxeology

Choices that define the product:

- The tests a change bears on are found from the build's own graph and the
  workspace, so that a unit added later is covered without a list being
  edited (REQ-002). How the selection is built is the work's to choose.
- The selected rack regression has two parts because DEL-10-07 requires
  the same development machine for the calibration and the change. Run
  the repeated launches on that machine at the exact candidate commit.
  The hosted change check runs the instrument controls, checks selection
  and independently compares the samples in that pull request with the
  committed calibration. A missing, stale, conflicting or failing result
  blocks that change. This arrangement applies only to the rack regression.
  On main and nightly, also exercise the fresh installed solve and both
  displays on the hosted Mac. Distinguish that observation from the
  pre-merge development measurement.
- The ordinary reader job had used about 42 of its 45 minutes before
  the solver move. Run the ordinary checks in parallel, with a
  75-minute limit for each job. Keep the regression job and divide the
  selected declarations among four jobs. Include the additional runner
  tests and the full selection on shared inputs.
  Give the two-build comparison its own 45 minutes. Run its clean
  comparison and the two application checks in parallel, each subject
  to that limit. A timeout in any reader job fails the verdict (REQ-001).
- The generator comparison runs each generator again and compares its output
  with the committed file; it does not take the committed file's word for
  being current (REQ-005).
- Where none of the generated files CLM-004 names exists yet when this piece
  lands, its check is shown on a generator and generated file of its own,
  made for the check; DEL-05-01's, DEL-02-01's and DEL-02-05's generated files come
  under the comparison as they land (CLM-005).
- This piece changes none of what `AGENTS.md` ("Verification") singles out
  (numerical meaning, reference data, persistence, permissions, export
  controls, destructive operations): it reads reference data and writes none
  (REQ-008).

- **VER-001** — Executable check (observes `harness`'s result on a change made for the check whose selected test passes, fails, is cancelled, is skipped while selected, reports no result, and runs in a job in `harness`'s `needs` that the aggregate does not require): `harness` is green for the first alone.
- **VER-002** — Executable check (observes which tests run for a change touching only one build unit, for every unit enumerated from the workspace with a test planted in each; for changes to each of two units neither of which depends on the other; and for a change to a unit with one unit depending on it directly, one only through another and one neither way): each change runs its unit's planted test, a change to one of the two does not run the other's and one touching both runs both, the direct and indirect dependents' tests run and the other's does not, and a change to a unit nothing depends on runs its test alone. Plant a test outside the units with a direct and a transitive input, and a second reading neither. Change each input separately and together with a file read by the second test. Require the first on every trial, the second only on the mixed trial. Remove a previously read input and require the affected check still runs or the change fails. Exercise a real Cargo graph with a runner, the mechanics binding and its user-loads support. Verify that the support is outside the workspace members. Change the support alone and check the selected commands for all three. Show both a passing support test and a planted failure.
- **VER-003** — Executable check (observes the tests run for a change of each kind CLM-003 names, and for a change touching only an unrelated document under `docs/`): each kind whose test exists runs it, the document change runs none of the narrower kinds' tests, and each kind whose test does not exist yet is reported by name. As checks appear, verify actual selection for each of MOD-02, MOD-14, MOD-15 and MOD-16 with the guide unchanged, then change only an example or its guide choices. Require DEL-12-02/VER-003 to execute the readers. Check selection on a rack supplier change and on a notices-only change while a packaging check consumes it. When condition preview exists, change only a refusal in its shared model checks, leaving the preview entry untouched. Require selection of the native preview comparison. Exercise a kernel change and a reference-only change, both reader groups together and separately. Observe the merge base on a divergent pull request and merge group, the before commit on push and the first parent on a scheduled or manual run. Change a reference after resolving the commits and require the original pair. On push, include a numerical change followed by an unrelated document edit. Require the comparison on the whole push. Check that an unrelated document alone earns no comparison on a selected route. A scheduled or manually dispatched full run cannot omit it. Delete the declaration on a built solver, omit a required supplier and substitute a different command in separate controls. Each must fail. Remove or fail each job in turn in both verdicts and try a cancelled and a skipped numerical job. None may pass.
- **VER-004** — Executable check (observes `harness` on a change touching a path outside every part and every listed location, and on a change touching only a path in a listed location with the selection's kind for that location removed for the check): each ran every test or is red.
- **VER-005** — Executable check (observes the generator comparison on each generated file it holds, unchanged, edited by hand, left stale after a change to its generator or an input, and generated again, and on a held file whose generator cannot run): it passes for the unchanged and the regenerated file and fails naming the file otherwise. Regenerate from two separately supplied additions and their examples. Check both together, each removal and an obsolete surviving fragment or input. Compare the complete output set in a fresh build and after each incremental change. Require detection of missing, extra and stale generated files, including unchanged files orphaned by a removal.
- **VER-006** — Judgment by the independent reviewer (searches the repository for files a generator writes, the four kinds `Deliverables.csv` names first, and names any the generator comparison does not hold).
- **VER-007** — Executable check (observes the tests run and `harness`'s result for a change touching a generated file, one touching its generator and one touching an input of the generator, each with the file left stale): the generator comparison runs for each and `harness` is red.
- **VER-008** — Executable check (observes `harness`'s own run on a change touching the checks, with one of the checks' own tests made to fail and then passing): red, then green, on the pull request's run and not only the nightly run of `main`.
- **VER-009** — Executable check (observes the working tree, the captured requests, the recorded results and the translated reference models before and after the generator comparison runs): nothing changed.
- **VER-010** — Judgment by the independent reviewer. Read the change delivering DEL-01-02 against CLM-006 and CLM-007 and name any act outside this piece.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is fewer tests run on a change that does not bear on them, so that the change check stays cheap enough to run on every change. That may never be gained by a change passing the change check without a test it bears on having run and passed.
- **AX-002** — Better is less bespoke machinery: selection read from the build's own graph and workspace, and a comparison that regenerates and compares, over hand-kept lists of paths, units or files. That may never be gained by a part, a generated file or a check's own test falling outside what the change check runs.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-013 | REQ-001, CLM-002 | AC-001 | VER-001 | A gate that counts a skipped, cancelled or missing test as a pass, or that requires only a fixed list of jobs, turns green on one of the planted outcomes and fails. The passing control shows the check is not red for every change. |
| OUT-001 | OBJ-013 | REQ-002 | AC-002 | VER-002 | A selector restricted to unit-owned tests misses the external reader through the indirect input. The units come from the workspace and each carries a planted test, so a unit missing from a hand-kept list is found by name even where it has no tests of its own yet. A selection that runs every test fails the planted pair; one that runs nothing fails every unit; one that stops at the first changed unit it recognises fails the change touching both. A selection that runs only the touched unit's tests fails on the dependents; one that follows only direct dependents fails on the one that depends through another; one that runs every test fails on the unit that depends neither way; one that follows the graph the wrong way, from a unit to what it depends on, fails the change to a unit nothing depends on. |
| OUT-001 | OBJ-013 | REQ-003, CLM-003 | AC-003 | VER-003 | Compare the exact arguments and the complete set of selected commands across the two reader groups, including each ordinary job and each part of the numerical comparison. Check both verdicts with missing, stale and inconsistent job results. The comparison itself keeps its separate product and change verdicts. The kinds come from CLM-003 and its sources, not from what the selection happens to hold; a kind whose test does not exist yet is named, so it cannot pass unexamined. The unrelated document-only change tells a selection that runs a narrower kind's test on every change from one that scopes it. Kinds whose tests land later (PRD/CON-01's comparison through each part, the rack regression, the real-window steps) are examined when they exist. |
| OUT-001 | OBJ-013 | REQ-004 | AC-004 | VER-004 | A selection that runs nothing for a path it cannot place, and lets `harness` pass, fails. So does one that knows a location, such as `product/reference/`, and holds no kind for it: a change to a recorded result or an expected value alone would otherwise merge with nothing run. |
| OUT-002 | OBJ-013 | REQ-005, CLM-004 | AC-005 | VER-005 | The generator's own output is the reference. A hand edit and a stale file each differ from it; a comparison that checks only that the file exists, or reads a recorded hash of the file, passes a stale file and fails. The regenerated control shows the comparison is not red for every file. |
| OUT-002 | OBJ-013 | REQ-005, CLM-004 | AC-006 | VER-005, VER-006 | Comparing membership catches a stale fragment after removal. The executable part shows each file the comparison holds is compared; the reviewer's search, starting from the four kinds `Deliverables.csv` names, establishes that no generated file is outside it, which no check over the held files alone can show. The window's types and the tool schemas exist from DEL-05-01, the translated reference models from DEL-02-01, and the committed rack from DEL-02-05; until each exists it cannot be examined and is not passed. |
| OUT-002 | OBJ-013 | REQ-006 | AC-007 | VER-007 | A selection that runs the comparison only when a generated file itself changes passes the first change and fails the other two. |
| OUT-003 | OBJ-013 | REQ-007, CLM-002 | AC-008 | VER-008 | The observation is the pull request's own `harness` run; a failing test of the checks that only the nightly run of `main` reaches leaves that run green and fails. |
| OUT-002 | OBJ-013 | REQ-008 | AC-009 | VER-009 | A comparison that writes the generator's output over the committed file, and so always agrees, shows a changed tree and fails. |
| OUT-001 | OBJ-013 | REQ-009, REQ-010, CLM-006, CLM-007 | AC-010 | VER-010 | The owners come from section 15 and `Deliverables.csv`; the items not delivered from CLM-007. The reviewer's reading establishes the boundary; no test does. |
