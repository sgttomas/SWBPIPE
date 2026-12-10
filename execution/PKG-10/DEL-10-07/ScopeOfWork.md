---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-10-07
package_id: PKG-10
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-095, SOW-096]
package_objective_refs: [OBJ-009]
---

# Speed and memory: early probe and regression

## Purpose and Objective Traceability

PRD/REQ-033 sets limits on time, memory and responsiveness on the least
machine, "a MacBook Air with an Apple M3 and 16 GB of memory", and
`docs/PRD.md` §7 says how each is measured, on one committed model, the
1,000-node rack. The final measurement, with every capability in place, is
DEL-12-05's. This piece of work comes before it and does two things
(`Deliverables.csv`, DEL-10-07): "Early in the work, the 1,000-node rack's
three cases are solved and shown on the 16 GB MacBook Air, and the solve
time, peak memory and frame time they allow are taken as a probe"; then "A
cheap check of the rack's solve time and peak memory on the development
machine then runs on every change that bears on results, cases, combinations
or storage." The probe's value "is to show early whether the limits are
within reach" (decomposition section 16, "What follows it", item 2); among
them is a frame time on the least machine that nobody has tried and that "would change the
3D view's design if false" (section 18, UB-13).

The piece of work is DEL-10-07 in PKG-10, "The application window", of the
[accepted decomposition](../../_Decomposition/DECOMPOSITION.md). It is of
size M, in phase 3, "second path", and its type is a test suite. It serves
OBJ-009, that the limits of PRD/REQ-033 on time, memory and responsiveness
"are met on the least machine, measured on the committed 1,000-node model as
section 7 says" (section 4). OBJ-009's check is "Section 7's measurements on the least
machine, with the regression between", carried by DEL-12-05 and DEL-10-07
(section 16).

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-095 | The rack's solve time, from the request until the results are shown, probed on the least machine against the 60 seconds; then the rack's solve time checked on every change that bears on it. The final measurement is DEL-12-05's, which shares the item. | OBJ-009 | PRD/REQ-033; `docs/PRD.md` §7 |
| SOW-096 | The peak memory of SWBPIPE and every process it starts, probed on the least machine against the 8 GiB; then the rack's peak memory checked on every change that bears on it. DEL-07-01 (results read in pages) and DEL-12-05 (final) share the item. | OBJ-009 | PRD/REQ-033; `docs/PRD.md` §7 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with these of this piece's
own:

- **The rack** is the invented 1,000-node pipe rack of `docs/PRD.md` §7,
  committed by DEL-02-05 in the rebuilt model format: "an invented pipe rack
  of 1,000 nodes with bends, committed to the repository, in which under its
  loads some gaps close, some rests lift off and some friction supports
  slide. It is solved for one sustained case, two operating cases and the
  three differences between them" (`docs/PRD.md` §7). **Its three cases** are
  the sustained case and the two operating cases. **The three differences**
  are combinations of them (section 3, "combination").
- **The least machine** is "A MacBook Air with an Apple M3 and 16 GB"
  (section 3; PRD/REQ-033). It is NI-08, "Linked to the development host",
  standing "Available" (section 7).
- **The development machine** is the machine `Deliverables.csv` names for
  the regression. The sources say no more of it.
- **Section 7's measurements** are those `docs/PRD.md` §7 defines, nine in
  all: the time; the memory; a selection and a frame during the solve; and,
  afterwards with the results open and one shown in colour, a selection, a
  frame, a sort, a filter and a search of the largest table of results. As
  §7 defines them: "The time runs from the person's request to solve until
  every result asked for can be read in the tables and seen on the 3D
  model." "Memory is the peak physical footprint of SWBPIPE and every process
  it starts, taken together, from that request until the last measurement
  below is made." "A frame is timed from one drawn frame to the next while
  the view is turned." "For selection, frames, sorting, filtering and
  searching, at least 100 measurements are taken for each in each phase it
  applies to, and at least 95% of all the measurements for each in that
  phase must meet its limit."
- **The limits** are PRD/REQ-033's: shown "within 60 seconds of the person
  asking"; "no more than 8 GiB of that memory at any moment"; a frame "within
  33.3 milliseconds as it is turned"; "Each limit on responsiveness is met by
  at least 95% of its measurements." They are the PRD's own numbers, cited
  here and not set here.
- **The probe** is this piece's one measurement on the least machine. Of
  section 7's measurements it makes the time and the memory for the three
  cases, and the frame "with the rack coloured by a result" (section 16,
  DEL-10-07's row). "The phase-3 probe states what it can observe" (section
  21, DL-41).
- **The probe record** is what the probe shows: the values, how each was
  taken, and what was not measured and why. It is kept in the pull request
  that lands the work, with the samples each value is computed from: the
  repository keeps the work and "the pull request that records it", and no
  run records (`AGENTS.md`, "What the repository keeps" and "Verification").
- **The regression** is the cheap check of the rack's solve time and peak
  memory on the development machine. "'Cheap' means the check is quick enough
  to run on every change while the work is under way" (section 16).
- **The performance runner** is the part of `EarlierVersionAccount.csv` row
  P-56 that row keeps, with the real-window driver, "as section 7's
  instrument" (CLM-002).

Outputs:

- **OUT-001** — The probe of the rack on the least machine, and its record in the pull request. It is a measurement, not product code, and has no location in the repository (section 15, "none (measurement)"). Serves SOW-095 and SOW-096.
- **OUT-002** — The regression of the rack's solve time and peak memory on the development machine, run on every change that bears on results, cases, combinations or storage. Planned location: none named; `execution/PRODUCT_STRUCTURE.md` §13, Locations, gives `product/checks/` to "The checks of the working environment (the pieces of work of PKG-01)" and names no place for this check. Serves SOW-095 and SOW-096.

Claims:

- **CLM-001** — Where the work lands. DEL-10-07 lands in no part of the product: "none (measurement)" (section 15, Allocation; `execution/PRODUCT_STRUCTURE.md` §15). It defines no published entry (section 14) and removes no departure from the order (section 13). No order of section 15 names it. No row of `ReferenceClassification.csv` names it: it uses no reference package. It changes none of the parts along which PRD/CON-01's comparison travels (section 15, "CON-01 travels with consequence"), so it does not carry that comparison. It compares no solved result with an expected value, so the rule of agreement PRD/CON-02 states does not bear on it: what it compares, a measurement with the limits of PRD/REQ-033 as `docs/PRD.md` §7 measures them, takes no tolerance, and it sets none. It is not a change to numerical meaning, reference data, persistence, permissions or export controls, nor a destructive operation (`AGENTS.md`, "Verification").
- **CLM-002** — What is carried. One row of `EarlierVersionAccount.csv` names this piece: P-56, "Real-window test driver and performance runner", at `apps/desktop/native-smoke/`, `walkthrough/` and `e2e/` (under `apps/desktop/`) at `a47e75ffc9`, disposition adapted ("moved with its history, then changed as the row says", section 11), done by DEL-01-04 and DEL-10-07. What changes: "The real-window driver and the performance runner are kept as section 7's instrument; release, standing and handoff journeys and the browser benchmark go." The account does not list the runner's files and does not say which of the two pieces carries it (TBD-001); DEL-01-04 carries the real-window driver into `product/checks/real-window/` (DEL-01-04/CLM-002). At `a47e75ffc9` the files of `apps/desktop/native-smoke/` whose names begin with `perf` are `perf.mjs`, `perf-driver.js`, `perf-sampler.py`, `perf-plan.json`, `perf-plan-c1.json`, `perf-plan-c1-small.json` and `perf.test.mjs`. `perf.mjs` imports `./launch-env.mjs`, `./launch-outcome.mjs` and `./marks-check.mjs` from the same folder, and `../scripts/worktreeBuildLock.mjs`, outside the row's locations (`perf.mjs:82-85`); the driver's `run.mjs` also imports `./launch-outcome.mjs` and `../scripts/worktreeBuildLock.mjs` (`run.mjs:145`, `:148`).
- **CLM-003** — When the work may start, and what it relies on. It is in phase 3 (section 10); the build starts on the owner's word (section 1). The probe is made early, "before more features are added" (section 9), and "before phase 4" (section 19, UB-13). No order of section 15 names this piece, and the sources say no more of when it may start than its phase. It uses: the committed rack (DEL-02-05, phase 3; section 16, "What follows it", item 2: DEL-10-07 "opens the committed rack (DEL-02-05)"); opening a model file (DEL-06-04, IF-15); the solve process, "Bound to one revision; its memory counted toward the 8 GiB" (DEL-10-01, IF-23); results read in pages and arrays for the 3D view (DEL-07-01, IF-04); the 3D view's "colour by a chosen quantity" (DEL-10-03, `Deliverables.csv`); the real-window driver (DEL-01-04); and the selection of the tests a change bears on (DEL-01-02). The three differences and the timed sort, filter and search of the largest table "first become possible in phase 4 (DEL-04-01, DEL-07-02), and are measured in full at DEL-12-05" (section 16, "What follows it", item 2). Relying on it: DEL-01-02, which selects the regression for "a change that bears on results, cases, combinations or storage" from when this piece adds it (DEL-01-02/CLM-003); DEL-01-06, whose history check needs row P-56 carried (its declared need on this piece, `execution/PKG-01/DEL-01-06/deliverable.yaml`); DEL-12-05, the final measurement (section 16, OBJ-009's check).
- **CLM-004** — What neighbouring pieces own, which a builder might take for this piece's. Committing the rack, its generator and its property check is `DEL-02-05`'s (section 16). Section 7's measurements in full, with every capability in place, among them selection and frames during the solve, selection afterwards, the three differences and the sort, filter and search of the largest table, are `DEL-12-05`'s (section 16; `Deliverables.csv`). Forming the three differences is `DEL-04-01`'s and sorting, filtering and searching a table of results `DEL-07-02`'s (section 16, DEL-10-07's row). The solve process, its memory grant and the measurement of its memory footprint in the product are `DEL-10-01`'s (section 15, Allocation: MOD-18 adds, defines IF-23; section 17, "carried with the solve worker by DEL-10-01"). The 3D view is `DEL-10-03`'s (section 15). The real-window driver, its scripted client and running it in the change check are `DEL-01-04`'s (`Deliverables.csv`; DEL-01-04/CLM-002). Choosing which tests a change runs is `DEL-01-02`'s (section 16). Measuring the project file's size and memory on the rack is `DEL-06-01`'s (section 16). Removing what row P-56 says goes, once nothing new depends on it, and the history check over every carried part are `DEL-01-06`'s (`Deliverables.csv`; section 16). Showing which harnesses are present, and offering the Chirality Engine's installation of the one the person chooses, are `DEL-11-03`'s; installing one is the person's act (SOW-160).
- **CLM-005** — What the decomposition says of memory. The solve's "memory is counted toward the 8 GiB limit (IF-23). The memory pool's 12 GiB default does not enforce the 8 GiB; DEL-10-07 probes it and DEL-12-05 measures it" (section 17). At `a47e75ffc9` that default is `DEFAULT_INVOCATION_BUDGET_BYTES: u64 = 12_884_901_888` (`apps/desktop/src-tauri/src/memory_pool.rs:101`). A harness's memory counted with SWBPIPE's is "Untried; measured at DEL-10-07 if a harness is present" (section 18, UB-10).

Not allocated by the decomposition:

- **TBD-001** — Moving row P-56's performance runner into the new structure with its history, and where it goes. The account names DEL-01-04 and DEL-10-07 for the row and does not say which carries the runner; DEL-01-04's scope says the same (DEL-01-04/CLM-002), and DEL-01-06's need on this piece says it too. `execution/PRODUCT_STRUCTURE.md` §13 names `product/checks/real-window/` for "The real-window test runner and its scripted client (DEL-01-04)" and names no place for the performance runner. So the accepted decomposition gives this act to neither piece alone. It is settled when the decomposition (its account), and section 15 of `execution/PRODUCT_STRUCTURE.md` with its Locations, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. Until then this piece does not move the runner. Waiting on it: REQ-004, AC-007 and VER-005, and through them the probe (REQ-001 to REQ-003, AC-001 to AC-006), which is made with that runner.
- **TBD-002** — The criterion by which the regression fails a change: a threshold on the rack's solve time and peak memory on the development machine, absolute or against an earlier run. The sources give none: `Deliverables.csv` and section 16 say only that the check runs. A threshold is the owner's to decide, through Agent 0. It is settled when a pull request that records the owner's decision reconciles this scope and removes this entry. Waiting on it: REQ-005's failing part, AC-010 and VER-008.
- **TBD-003** — Acting on a probe result that is not met, or for memory not shown either way: among them the change to the 3D view's design that section 18, UB-13, says a missed frame limit would bring. The probe states the result and takes it to whoever integrates (REQ-002); the accepted decomposition gives what follows to no piece of work. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. Nothing of this scope waits on it: AC-005 is met by stating the result and taking it to whoever integrates.

Not settled by the sources, and stated here as such:

- Whether "every process it starts" (`docs/PRD.md` §7) takes in processes the
  operating system starts to serve the window. Until it is settled, the
  probe record gives each process's footprint at each sample and names those
  processes apart, so that the peak can be computed under either reading
  (AC-003).
- Whether the rack's two operating cases can be solved as the rack defines
  them before DEL-03-03 (phase 4) solves "Each case ... with its own operating
  condition's pressure and contents"; DEL-03-13 (phase 3) admits operating
  conditions only "in the uses the earlier version admitted" (`Deliverables.csv`).
  DEL-02-05's scope says the same. The probe solves the three cases as the
  product then can, and the record gives each case's outcome as the product
  states it (AC-001).
- Whether a change to a part outside those AC-009 names also "bears on
  results, cases, combinations or storage": for example units (MOD-01), the
  engineering table (MOD-24), or the parts that only read results, the rules
  (MOD-12), the report (MOD-17) and the CAEPIPE exchange (MOD-15). AC-009
  takes the parts that define a case, form, hold, store or show a result, or
  form a combination, by what section 13 says each part does, with section
  15's words for a result's path ("a path a recorded result passes through on
  its way to the person"); no source says whether the others bear. This scope
  neither requires nor forbids the regression for them.
- Where the regression runs: the hosted check `harness` or another
  machine. `Deliverables.csv` says "on the development machine", and PRD/CON-04
  says "Every change passes a check that runs the tests it bears on before it
  merges". This scope requires that it run before the change merges and that
  its values be in the pull request (AC-009), wherever it runs.
- Whether the regression runs through the real window, and whether it forms
  the three differences once DEL-04-01 has landed. This scope requires the
  three cases, solved, and neither requires nor forbids the window or the
  differences.
- Section 19 says of the expensive checks that "a small model is used for
  every change"; `Deliverables.csv` and section 16 say the regression is of
  "the rack's solve time and peak memory". This scope follows the latter.
- Section 7, NI-01, names "The invented 1,000-node pipe-rack model, and the
  tools used for the PRD's measurements", held by Agent 0 outside the
  repository, for DEL-02-05 and DEL-10-07. Whether those tools are other than
  row P-56's runner, and whether they are committed, the sources do not say.
  This scope requires the probe's values to be taken with the runner row P-56
  keeps "as section 7's instrument" (AC-007) and neither requires nor forbids
  other tools beside it.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — On the least machine, in the real application window, the committed rack is opened from its file and its three cases are solved, and the probe measures, as `docs/PRD.md` §7 defines each: the time from the request to solve until every result asked for can be read in the tables and seen on the 3D model; the peak physical footprint of SWBPIPE and every process it starts, taken together, from that request until the probe's last measurement; and, with the results open and the rack coloured by a result, at least 100 frames, each timed from one drawn frame to the next while the view is turned. Source: SOW-095; SOW-096; `Deliverables.csv`, DEL-10-07; section 16, DEL-10-07's row ("the rack's open, solve time and peak memory for its three cases, and frame time with the rack coloured by a result") and "What follows it", item 2; `docs/PRD.md` §7; PRD/REQ-033; OBJ-009 ("measured on the committed 1,000-node model as section 7 says"); section 18, UB-10 and UB-13.
- **REQ-002** — The probe record states, for each value, its limit under PRD/REQ-033 and whether it is met; the build and machine measured and the instrument used; and, for each of section 7's nine measurements the probe does not make, that it was not made and why. A value beyond its limit is stated as not met and taken to whoever integrates the work. Source: section 16, "What follows it", item 2 ("Its value is to show early whether the limits are within reach"); section 21, DL-41 ("The phase-3 probe states what it can observe"); section 18, UB-13; `AGENTS.md`, "Verification" and "How the work is organised" ("Take an assumption you were given that proves false, and its consequence, to whoever integrates your work").
- **REQ-003** — The probe is made in phase 3, before phase 4. Source: section 19, UB-13 ("It is probed at DEL-10-07, before phase 4"); section 9 ("as an early probe, before more features are added"); section 21, DL-33.
- **REQ-004** — The probe's values are taken with row P-56's performance runner, carried into the new structure with its history and changed only there. Which piece moves it is TBD-001. Source: `EarlierVersionAccount.csv` row P-56 ("kept as section 7's instrument"); PRD/CON-07 ("What is kept is moved into the new structure, keeping its history, and is changed only there"); PRD/CON-10; section 11 ("Adapted: moved with its history, then changed as the row says"); CLM-002.
- **REQ-005** — From the probe on, a cheap check of the committed rack's solve time and peak memory runs on the development machine on every change that bears on results, cases, combinations or storage, before the change merges, and fails a change by the criterion TBD-002 leaves undecided. Source: SOW-095; SOW-096; `Deliverables.csv`, DEL-10-07; section 16, DEL-10-07's row ("then the regression check of rack time and peak memory on every relevant change"; cheap: "the regression is") and "What follows it", item 2; PRD/CON-04; DEL-01-02/CLM-003.
- **REQ-006** — DEL-10-07 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-004 belong to `DEL-02-05`, `DEL-12-05`, `DEL-04-01`, `DEL-07-02`, `DEL-10-01`, `DEL-10-03`, `DEL-01-04`, `DEL-01-02`, `DEL-06-01`, `DEL-01-06` and `DEL-11-03`; each is cited to its owner in CLM-004. The act of TBD-001 is not taken by this piece until it is settled. Source: decomposition section 15, Allocation; section 16; section 17; `Deliverables.csv`; `EarlierVersionAccount.csv`.

- **AC-001** — The probe is made on a MacBook Air with an Apple M3 and 16 GB of memory, in the real application window of the build at the commit it names; the model it opens from its file is, byte for byte, the rack DEL-02-05 commits at that commit, with 1,000 nodes; each of its three cases is asked for in the window, and the record gives each case's outcome as the product states it. Source: REQ-001; PRD/REQ-033; PRD/REQ-031; `docs/PRD.md` §7; section 16.
- **AC-002** — The time is measured from the person's request to solve, made in the window, until every result asked for can be read in the tables and seen on the 3D model; the results asked for are every result the build gives for each of the three cases, of every kind it declares, and not a part of them; and the record says which were asked for. Source: REQ-001; `docs/PRD.md` §7; PRD/REQ-033 ("is solved and its results are shown"); `Deliverables.csv`, DEL-10-07 ("three cases are solved and shown").
- **AC-003** — The memory is the greatest, over samples taken from the request to solve until the probe's last measurement, of the physical footprints of SWBPIPE and every process it starts summed at the same sample; the record gives, at each sample, every process counted with its footprint and the sampling interval, and for each process counted its lifetime-maximum physical footprint as the operating system reports it, with their sum, which bounds the peak from above (it adds peaks that need not coincide, and covers time before the request) and is not §7's measure, and says whether every process started within that span was observed while it ran, and how that is known, names apart any process the operating system started to serve the window, and names any harness that was running, counted with SWBPIPE's, or says, from that process list, that none was. Source: REQ-001; `docs/PRD.md` §7; PRD/REQ-033 ("at any moment"); section 18, UB-10; section 14, IF-23.
- **AC-004** — With the results open and the rack coloured on the 3D view by a result, at least 100 frames are timed while the view is turned, each from one drawn frame to the next; the instrument sends a step of turning input to the view between each pair of timed frames, recorded with each frame, and captures the view's region of the window as the operating system composites it at each timed frame, the rack itself, as drawn in each captured image, having moved from the one before, and not only something else in the view's region; the record gives each frame's time and the share within 33.3 milliseconds. Source: REQ-001; `docs/PRD.md` §7; PRD/REQ-033; section 16, DEL-10-07's row; section 18, UB-13.
- **AC-005** — The probe record, in the pull request with the samples each value is computed from, states each value beside its limit (60 seconds; 8 GiB; 33.3 milliseconds for at least 95% of the frames) and whether it is met, a value beyond its limit stated as not met and taken to whoever integrates, the memory limit stated as met only when every process started within the span is shown observed and the bound, the sum of the lifetime maxima, is within 8 GiB, as not met when the sampled peak is beyond it, and otherwise as not shown either way, which is taken to whoever integrates as a value beyond its limit is (TBD-003); names the build, the machine as its operating system reports it, and the instrument; and names each of section 7's nine measurements the probe does not make, with why: the three differences and the sort, filter and search of the largest table because they are not yet possible (DEL-04-01, DEL-07-02) and are first measured at DEL-12-05, and selection during and after the solve and frames during the solve because section 16 does not name them for the probe. Source: REQ-002; section 16; section 21, DL-41; `docs/PRD.md` §7; `AGENTS.md`, "Verification" and "What the repository keeps".
- **AC-006** — The build the probe measures is one at which no piece of work of phase 4 has landed. Source: REQ-003; section 19, UB-13; section 9; `Deliverables.csv` (phase of each piece).
- **AC-007** — The probe record names, as its instrument, row P-56's performance runner in the new structure, started from the file whose history `git log --follow` traces to `apps/desktop/native-smoke/perf.mjs` at `a47e75ffc9`; files of that runner there have histories reaching `perf.mjs`, `perf-driver.js` and `perf-sampler.py` of that folder at `a47e75ffc9`, one each; and every other file of that runner there either has a history that `git log --follow` traces to a file of `apps/desktop/native-smoke/` at `a47e75ffc9` or is new and is not one of that folder's files written again. Source: REQ-004; PRD/CON-07; `EarlierVersionAccount.csv` row P-56; section 11.
- **AC-008** — The regression solves the committed rack's three cases on the development machine, in the solve process (MOD-18) as the product starts it, and reports the time of the solve and the peak physical footprint of SWBPIPE's processes that take part, the solve process among them, summed at the same sample; it opens the committed rack and no other model; and it is cheap, quick enough to run on every change. Source: REQ-005; `Deliverables.csv`, DEL-10-07; section 16 ("Cheap"); `docs/PRD.md` §7; SOW-096 ("SWBPIPE, with every process it starts"); section 14, IF-23 ("its memory counted toward the 8 GiB").
- **AC-009** — A change to any part that, by what section 13 says it does, defines a case, forms, holds, stores or shows a result, or forms a combination, runs the regression: the model records (MOD-02), the solver kernel (MOD-03), result records (MOD-04), loads (MOD-05), stress recovery (MOD-06), case solving (MOD-07), combinations (MOD-08), hanger sizing (MOD-13), the project store (MOD-14), the solve process (MOD-18), the application core (MOD-19, which "Holds the open model, its history and results"), the 3D view (MOD-23, which draws "its results"), and the result tables DEL-07-01 and DEL-07-02 add to the window shell (MOD-25) through IF-28; it runs through DEL-01-02's selection, before it merges, and its two values are in that change's pull request. Source: REQ-005; section 16, "What follows it", item 2 ("every change that bears on results, cases, combinations or storage"); section 13, "What it does" of each part named; section 15, "CON-01 travels with consequence" ("a path a recorded result passes through on its way to the person") and Allocation (DEL-07-01 and DEL-07-02 add to MOD-25 through IF-28); PRD/CON-04; DEL-01-02/CLM-003; `AGENTS.md`, "Verification".
- **AC-010** — The regression fails a change by the criterion TBD-002 decides, and passes one that meets it. Source: REQ-005; TBD-002.
- **AC-011** — The work contains none of the acts CLM-004 gives to other pieces of work, and does not move row P-56's performance runner until TBD-001 is settled. Source: REQ-006; CLM-004; TBD-001.

## Production and Verification Method — Praxeology

Choices that define the work:

- The probe is made once, on the least machine; it is not cheap (section 16,
  DEL-10-07's row: "the probe is not; the regression is"). The regression is
  cheap and runs on every change that bears on it.
- The probe measures what section 7 defines, not a proxy: the clock stops
  when results are shown, not when the solve ends, and memory counts every
  process SWBPIPE starts, the solve process among them (IF-23).
- The probe is not held to meet the limits: its value "is to show early
  whether the limits are within reach" (section 16). A value beyond its limit
  is a finding, stated and taken to whoever integrates; the limits are shown
  met at DEL-12-05 (section 16, OBJ-009's check). Nothing here counts a value
  beyond its limit as met.
- The record goes in the pull request, not the repository (`AGENTS.md`,
  "What the repository keeps").

- **VER-001** — Judgment by the independent reviewer of the pull request (reads the probe record against `docs/PRD.md` §7 and PRD/REQ-033, taking the nine measurements from §7 and not from the record): confirms from the hardware the operating system reported at the run, as the instrument captured it, that the machine is a MacBook Air with an Apple M3 and 16 GB, that the build is the named commit, the model opened is byte for byte DEL-02-05's committed rack at that commit, with 1,000 nodes, the three cases were asked for in the window with each case's outcome given, the results asked for are every kind of result the build declares (its result declarations, IF-05, at that commit) for each of the three cases, a request for fewer failing it, each process counted and each harness or its absence is shown in the per-sample list, the processes the operating system started to serve the window appear there named apart, at least 100 frames were timed with the rack coloured by a result, each following a step of turning input, and, from the captured images, the rack itself moved between each pair of timed frames, not only something else in the view, and each of the nine measurements is either made or named as not made with the reason AC-005 gives; any other measurement missing fails it. Until TBD-001 is settled and the runner is carried, the probe cannot be made, and this entry cannot be examined and is not passed.
- **VER-002** — Executable check (the instrument's controls, run with the runner on the development machine against a stand-in application outside the product whose behaviour the check sets, so no product code is changed): a stand-in that shows its results a known time after its solve ends gives a measured time that includes that time, so an instrument that stops its clock at the end of the solve fails; one whose solve runs in a child process holding a known allocation, and again in a child of that child, gives a peak that includes it each time, so one that counts the application's own process alone, or its direct children alone, fails; one whose helper process, started for it by the operating system's service launcher and not as its child, holds a known allocation gives a list in which that helper appears at every sample it runs, named apart, and a peak with it that includes the allocation, so one that walks only the application's own process tree fails; one that maps and reads a large file read-only gives a peak that does not rise by that file's size, so one that sums resident memory in place of physical footprint fails; one whose child holds a known allocation for less than the sampling interval, at a moment the instrument is not told, gives a sum of lifetime maxima that includes it, so one that reads only its own samples fails; one that, at moments the instrument is not told, starts a child whose whole life, raising its footprint by a known amount, is shorter than the sampling interval gives a record that either includes that child in the bound or says not every process was observed and does not state the memory limit met, so an instrument that states it met while missing a child it never saw fails; one that delays every tenth drawn frame by 50 milliseconds only while its view is being turned gives at least one frame in ten above 33.3 milliseconds, so one that times anything but drawn frames of a turning view fails; one whose rack stays still under the turning input while something else animates inside the view, where the rack is drawn, gives a record that does not count those frames as frames of a turning view, and the same stand-in with its rack turning gives one that does, so an instrument that takes any change in the view's region for the rack turning fails; each is also run without its delay or allocation and the reading moves back; with judgment by the independent reviewer, who reads how the runner decides, in the rebuilt application, that the results asked for can be read in the tables and seen on the 3D model. Until TBD-001 is settled and the runner is carried, the probe cannot be made, and this entry cannot be examined and is not passed.
- **VER-003** — Judgment by the independent reviewer (recomputes from the record's samples, not from its stated values): the time; the peak taken together, both with and without the processes the operating system started to serve the window; the sum of the lifetime maxima; and the share of frames within 33.3 milliseconds; compares each with the value the record states and with PRD/REQ-033's limit, and confirms that each value beyond its limit is stated as not met and that the memory limit is stated as AC-005 says, "met" only where the record shows every process started within the span observed. Until TBD-001 is settled and the runner is carried, the probe cannot be made, and this entry cannot be examined and is not passed.
- **VER-004** — Judgment by the independent reviewer (reads the history of `main` up to the probe's commit against the pieces of work whose phase in `Deliverables.csv` is 4): confirms none of them had landed at that commit. Until TBD-001 is settled and the runner is carried, the probe cannot be made, and this entry cannot be examined and is not passed.
- **VER-005** — Executable check (runs `git log --follow` on every file of the performance runner in the new structure, the files taken from the runner's folder and every file outside it that the runner imports, starts or reads, not from a list the pull request makes), with judgment by the independent reviewer: each file whose history does not reach a file of `apps/desktop/native-smoke/` at `a47e75ffc9` is read against that folder's files at `a47e75ffc9`, the `perf` files of CLM-002 and the files `perf.mjs` imports among them (`perf-sampler.py` is started, not imported), and any that is one of them written again fails, as does a runner in which no file's history reaches `perf.mjs`, `perf-driver.js` or `perf-sampler.py`, a probe started from any file but the one whose history reaches `perf.mjs`, and a probe record that names another instrument; until TBD-001 is settled and the runner moved, this entry cannot be examined and AC-007 is not passed.
- **VER-006** — Executable check (the regression run on the development machine, with its controls): it solves the committed rack's three cases and reports each case's outcome, the solve time, the peak footprint summed at each sample and its own run time, and the solve process's identifier is among the processes counted during the solve, so a regression that calls case solving inside a test binary fails; a model other than the committed rack at the run's commit is refused; against a stand-in solve outside the product whose behaviour the check sets, one that takes a known time longer lengthens the reported time by at least that time, and one that holds a known allocation in a child process raises the reported peak by at least that size; and a run in which no measurement is made does not pass.
- **VER-007** — Executable check (DEL-01-02's selection, given a synthetic change to each source file of MOD-02, MOD-03, MOD-04, MOD-05, MOD-06, MOD-07, MOD-08, MOD-13, MOD-14, MOD-18, MOD-19 and MOD-23 in turn, and to each file of the result tables DEL-07-01 and DEL-07-02 add to MOD-25, the parts taken from section 13 as AC-009 says, the files from each part's location in `execution/PRODUCT_STRUCTURE.md` §13 and, for the result tables, from the pull requests that add them, and not from the regression's declaration; the result tables' files are examined once each has landed): each selects the regression, and the selection without the regression's declaration selects it for none of them, so a regression that is never selected fails; with judgment by the independent reviewer, who confirms the pull request of this piece shows the regression's two values from a run before merge.
- **VER-008** — Executable check (the regression's failure, once TBD-002 decides its criterion): a planted change that crosses the criterion fails the regression, and the same change undone passes; until TBD-002 is decided this entry cannot be run, and AC-010 is not passed.
- **VER-009** — Judgment by the independent reviewer (reads the pull request's diff against CLM-004 and TBD-001, and names any act that belongs to another piece of work, and any move of the performance runner before TBD-001 is settled).

## Governing Values and Decisions — Axiology

- **AX-001** — Better is a probe that shows sooner, and more exactly as `docs/PRD.md` §7 defines it, whether the limits are within reach. That may never be gained by measuring another model than the committed rack, another machine than the least one, a clock that stops before the results are shown, fewer processes than SWBPIPE and every process it starts, or by stating a value beyond its limit as met.
- **AX-002** — Better is less: the carried runner and driver used rather than new instruments, and a regression cheap enough that every relevant change runs it. That may never be gained by a smaller model than the rack, by leaving the solve process out of the memory counted, or by a regression that cannot fail.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-009 | REQ-001, CLM-003 | AC-001 | VER-001 | The model is compared byte for byte with DEL-02-05's rack at the measured commit, so a smaller model or a rack edited for the run fails; the machine is read from the record against PRD/REQ-033, not from a list the probe makes. A case that does not solve is recorded with its outcome, not dropped. Waits on TBD-001 for its instrument. |
| OUT-001 | OBJ-009 | REQ-001, CLM-005 | AC-002, AC-003, AC-004 | VER-001, VER-002, VER-003 | VER-002's stand-in places each known delay or allocation where a wrong instrument would miss it: after the solve but before display, in a child process, in drawn frames; each is removed to show the reading moves back. How the runner recognises results shown in the rebuilt application is the reviewer's reading, since a stand-in cannot show it. VER-002 also fails an instrument that walks only the application's process tree (a helper started by the service launcher), sums resident memory (a file mapped read-only), misses a peak between samples (a brief allocation, caught by the lifetime maxima) or times frames of a still view (a cost only while the view is turned). VER-001 fails a request for fewer results than the build gives, and a frame series with no turning input or in which the rack itself does not move; VER-002's still rack under an animation fails an instrument that takes any change in the view for turning, and an instrument that follows the rack's own drawing passes it. No scope promises that the 3D view reports its angle, so the turning is taken from what the instrument sends and sees. VER-003 recomputes from samples, so a stated value the samples do not bear out fails. Whether processes the operating system starts for the window count is not settled (ontology); the peak is computed both ways. Not examinable, and not passed, until TBD-001 is settled. |
| OUT-001 | OBJ-009 | REQ-002 | AC-005 | VER-001, VER-003 | The nine measurements come from `docs/PRD.md` §7, not from the record, so a record that leaves one out without its reason fails. A value beyond its limit stated as met, or not stated, fails VER-003, as does memory stated met on the bound when the record does not show every process observed; a correct instrument that cannot show it states "not shown either way" and passes. The bound is an upper bound, not §7's measure, so a limit met by §7's words can end "not shown either way"; that outcome is taken to whoever integrates, and what follows from it is TBD-003. Meeting the limits is not required of the probe (praxeology); DEL-12-05 shows them met. |
| OUT-001 | OBJ-009 | REQ-003 | AC-006 | VER-004 | The phase-4 pieces come from `Deliverables.csv`, not from what the pull request lists, so a probe made after one of them landed fails. |
| OUT-001 | OBJ-009 | REQ-004, CLM-002, TBD-001 | AC-007 | VER-005 | The files examined are found in the runner's folder and by what it imports, starts or reads, so a runner with one file moved and the rest written afresh fails on each fresh file that is one of the earlier files written again, and a new instrument none of whose files carries the history of `perf.mjs`, `perf-driver.js` and `perf-sampler.py` fails outright. Not examinable, and not passed, until TBD-001 is settled. Who moves the runner is TBD-001; the check passes whichever piece moved it. The account does not list the runner's files, so whether a new file is an old one written again is the reviewer's reading. |
| OUT-002 | OBJ-009 | REQ-005 | AC-008 | VER-006 | A regression that solves outside the solve process, in a test binary, fails because the solve process is not among the processes counted. A regression that times a smaller model is refused; one that stops before the solve ends, or counts one process alone, misses the stand-in's known time or allocation; one that passes when nothing is measured fails. Whether it runs in the real window, and whether it forms the differences after DEL-04-01, are not settled (ontology) and not examined. |
| OUT-002 | OBJ-009 | REQ-005, CLM-003 | AC-009 | VER-007 | The parts come from what section 13 says each does, not from section 15's list for CON-01, so a selection that leaves out the solver kernel or the solve process, where solve time and memory are spent, fails, and so does one that leaves out the application core, where a change that keeps a second whole copy of each result page would be made; a correct selection declared over those parts' locations and the result tables' files passes; every file of each part is changed in turn, the files found from the parts' locations, so a selection that omits a file of one fails; removing the regression's declaration shows the selection is what selects it. Other parts are neither required nor forbidden (ontology). Where the regression runs is not settled; its values in the pull request are examined. |
| OUT-002 | OBJ-009 | REQ-005, TBD-002 | AC-010 | VER-008 | The criterion is undecided (TBD-002): this cannot be examined until the owner decides it, and is not passed meanwhile. |
| OUT-001 | OBJ-009 | REQ-006, CLM-004, TBD-001 | AC-011 | VER-009 | The owners come from sections 15 to 17, `Deliverables.csv` and `EarlierVersionAccount.csv`. The reviewer's reading establishes the boundary; no test does. |
