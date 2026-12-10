---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-12-05
package_id: PKG-12
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-095, SOW-096, SOW-097, SOW-098, SOW-100]
package_objective_refs: [OBJ-009]
---

# Section 7's measurement, final

## Purpose and Objective Traceability

PRD/REQ-033 sets limits on time, memory and responsiveness on the least
machine, "a MacBook Air with an Apple M3 and 16 GB of memory", and
`docs/PRD.md` §7 says how each is measured, on one committed model, the
1,000-node rack. This piece of work makes those measurements in full, once,
at the end (`Deliverables.csv`, DEL-12-05): "At the end of the work, with
every capability in place, section 7's measurements are made on the 16 GB
MacBook Air: the 1,000-node rack solves and shows within 60 seconds, the
whole stays under 8 GiB, and selection, frames and table operations meet
their limits." An early probe and a cheap regression come before it
(DEL-10-07); "The final measurement is DEL-12-05, with everything in place,
before the interface is scored (DEL-12-04)" (decomposition section 16, "What
follows it", item 2).

The piece of work is DEL-12-05 in PKG-12, "Release and fitness for use", of
the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md). It is of
size M, in phase 5, "release", and its type is a test suite. It serves
OBJ-009, that the limits of PRD/REQ-033 on time, memory and responsiveness
"are met on the least machine, measured on the committed 1,000-node model as
section 7 says" (section 4). OBJ-009's check is "Section 7's measurements on
the least machine, with the regression between", carried by DEL-12-05 and
DEL-10-07 (section 16). Completing this piece accepts nothing: acceptance and
the verdict on the product are the owner's, and "Completed work, checks,
reviews and merges never imply acceptance" (`AGENTS.md`, "The owner's").

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-095 | The rack's time, from the request to solve until every result asked for can be read in the tables and seen on the 3D model, measured on the least machine against the 60 seconds, with every capability in place. DEL-10-07 probes it first. | OBJ-009 | PRD/REQ-033; `docs/PRD.md` §7 |
| SOW-096 | The peak physical footprint of SWBPIPE and every process it starts, taken together, measured against the 8 GiB from the request to solve until the last measurement. DEL-07-01 (results read in pages) and DEL-10-07 (probe and regression) share the item. | OBJ-009 | PRD/REQ-033; `docs/PRD.md` §7 |
| SOW-097 | Selection and frames measured while the solve runs, against the 100 milliseconds and the 33.3 milliseconds, each met by at least 95% of its measurements. | OBJ-009 | PRD/REQ-033; `docs/PRD.md` §7 |
| SOW-098 | Selection and frames measured again afterwards, with the results open and one shown in colour, and a sort, a filter and a search of the largest table of results against the one second, each met by at least 95% of its measurements. | OBJ-009 | PRD/REQ-033; `docs/PRD.md` §7 |
| SOW-100 | Each limit measured as `docs/PRD.md` §7 defines it, with at least 100 measurements of each responsiveness operation in each phase it applies to. | OBJ-009 | `docs/PRD.md` §7 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), and as DEL-10-07's scope
uses them where the two pieces meet, with these of this piece's own:

- **The rack** is the invented 1,000-node pipe rack of `docs/PRD.md` §7,
  committed by DEL-02-05 in the rebuilt model format: "an invented pipe rack
  of 1,000 nodes with bends, committed to the repository, in which under its
  loads some gaps close, some rests lift off and some friction supports
  slide. It is solved for one sustained case, two operating cases and the
  three differences between them" (`docs/PRD.md` §7). **Its three cases** are
  the sustained case and the two operating cases. **The three differences**
  are combinations of them (section 3, "combination"), formed by DEL-04-01.
- **The least machine** is "A MacBook Air with an Apple M3 and 16 GB"
  (section 3; PRD/REQ-033). It is NI-08, "Linked to the development host",
  standing "Available" (section 7).
- **With every capability in place** is `Deliverables.csv`'s phrase for the
  build measured. Phase 4 of `Deliverables.csv` is "capability"; this piece
  is in phase 5, "release". Here it means a build at which every piece of
  work of phases 1 to 4 has landed.
- **Section 7's measurements** are those `docs/PRD.md` §7 defines, nine in
  all: the time; the memory; a selection and a frame during the solve; and,
  afterwards with the results open, a selection and a frame with a result
  shown in colour, and a sort, a filter and a search of the largest table of
  results. As §7 defines them: "The time runs from the person's request to
  solve until every result asked for can be read in the tables and seen on
  the 3D model." "Memory is the peak physical footprint of SWBPIPE and every
  process it starts, taken together, from that request until the last
  measurement below is made." "A selection is of one node, member or table
  row, timed from the person's action until it is shown in both the tables
  and the 3D view." "A frame is timed from one drawn frame to the next while
  the view is turned." "A table operation is a sort, a filter or a search of
  the largest table of results, timed from the person's action until the
  changed rows are shown." "Selection and frames are measured during the
  solve, on the model, and again afterwards with the results open and one
  shown in colour; a sort, a filter and a search are each measured
  afterwards." "For selection, frames, sorting, filtering and searching, at
  least 100 measurements are taken for each in each phase it applies to, and
  at least 95% of all the measurements for each in that phase must meet its
  limit."
- **The two phases** are §7's: during the solve, on the model; and
  afterwards, with the results open.
- **The limits** are PRD/REQ-033's own numbers, cited here and not set here:
  shown "within 60 seconds of the person asking"; "no more than 8 GiB of that
  memory at any moment" (8 × 2^30 bytes); "a selection shows within 100
  milliseconds"; the 3D view "draws a frame within 33.3 milliseconds as it is
  turned"; a table of results "sorted, filtered or searched within one
  second"; "Each limit on responsiveness is met by at least 95% of its
  measurements." `Deliverables.csv` says "the whole stays under 8 GiB"; the
  PRD's "no more than" governs.
- **The measurement record** is what the measurement shows: every value, how
  each was taken, its limit and whether it is met. `Deliverables.csv` names
  it as this piece's artifact. It is kept in the pull request that lands the
  work, with the samples each value is computed from: the repository keeps
  the work and "the pull request that records it", and no run records
  (`AGENTS.md`, "What the repository keeps" and "Verification").
- **The performance runner** is the part of `EarlierVersionAccount.csv` row
  P-56 that row keeps, with the real-window driver, "as section 7's
  instrument" (CLM-002).

Outputs:

- **OUT-001** — Section 7's nine measurements of the rack on the least machine, with every capability in place, and their record in the pull request, taken with the performance runner, to which this piece adds any of the nine it does not yet make. It is a measurement, not product code, and has no location in the product (section 15, "none (measurement)"); the performance runner has no location named (CLM-002). Serves SOW-095, SOW-096, SOW-097, SOW-098 and SOW-100.

Claims:

- **CLM-001** — Where the work lands. DEL-12-05 lands in no part of the product: "none (measurement)" (section 15, Allocation; `execution/PRODUCT_STRUCTURE.md` §15). It defines no published entry (section 14) and removes no departure from the order (section 13). No order of section 15 names it. No row of `EarlierVersionAccount.csv` names it, and no row of `ReferenceClassification.csv`: it uses no reference package. It changes none of the parts along which PRD/CON-01's comparison travels (section 15, "CON-01 travels with consequence"), so it does not carry that comparison, and it sets no tolerance: thresholds for the reference sets' criteria and a tolerance for PRD/CON-01's comparison are to be set to engineering practice on a proposal Agent 0 owes the owner, and until the owner decides, every reference criterion stays as its reference set states it and PRD/CON-01's test stays as `docs/PRD.md` has it (section 19, "Tolerances"). It is not a change to numerical meaning, reference data, persistence, permissions or export controls, nor a destructive operation (`AGENTS.md`, "Verification"), so it names no targeted regression check under that rule.
- **CLM-002** — The instrument. Row P-56 of `EarlierVersionAccount.csv`, "Real-window test driver and performance runner", at `apps/desktop/native-smoke/`, `walkthrough/` and `e2e/` (under `apps/desktop/`) at `a47e75ffc9`, is adapted ("moved with its history, then changed as the row says", section 11) by DEL-01-04 and DEL-10-07: "The real-window driver and the performance runner are kept as section 7's instrument; release, standing and handoff journeys and the browser benchmark go." The account does not say which of the two carries the runner (TBD-003; DEL-10-07/TBD-001). `execution/PRODUCT_STRUCTURE.md` §13, Locations, names `product/checks/real-window/` for "The real-window test runner and its scripted client (DEL-01-04)" and names no place for the performance runner. At `a47e75ffc9` the runner's memory sampler reads each process's "phys_footprint and lifetime-maximum phys_footprint (`proc_pid_rusage`, RUSAGE_INFO_V4)" and counts with the application's processes the WebKit service processes that started after the launch, of which it says "WebKit starts these from launchd, not as children of the app, so a new one is attributed to the app" (`apps/desktop/native-smoke/perf-sampler.py:7-17`).
- **CLM-003** — When the work may start, and what it relies on. It is in phase 5 (`Deliverables.csv`); the build starts on the owner's word (section 1). No order of section 15 names this piece. Section 16 places it after everything is in place and before the interface is scored: "The final measurement is DEL-12-05, with everything in place, before the interface is scored (DEL-12-04)" ("What follows it", item 2; section 21, DL-33). The sources say no more of when it may start. Among the pieces it waits on, DEL-11-03, and the per-harness limits of DEL-11-02, "are held until the Engine has them" (section 19, OI-07), so this piece waits on that hold too. It uses: the committed rack (DEL-02-05); the three differences (DEL-04-01) and the sort, filter and search of a table of results (DEL-07-02), which "first become possible in phase 4 (DEL-04-01, DEL-07-02), and are measured in full at DEL-12-05" (section 16, "What follows it", item 2); the one selection shown in every view (DEL-10-04); the 3D view and its colour by a chosen quantity (DEL-10-03); results held once and read in pages (DEL-07-01, IF-04); the solve process, "Bound to one revision; its memory counted toward the 8 GiB" (DEL-10-01, IF-23); the real-window driver (DEL-01-04); and the performance runner (CLM-002). Relying on it: DEL-12-04, whose scoring comes after it (section 16); and the owner, whose the verdict on OBJ-009 is (`AGENTS.md`, "The owner's").
- **CLM-004** — What neighbouring pieces own, which a builder might take for this piece's. The early probe on the least machine and the regression of the rack's solve time and peak memory on every relevant change are `DEL-10-07`'s (section 16; `Deliverables.csv`). Committing the rack, its generator and its property check is `DEL-02-05`'s (section 16). Forming the three differences is `DEL-04-01`'s, and sorting, filtering and searching a table of results `DEL-07-02`'s (section 16, DEL-10-07's row). The one selection shown in every view is `DEL-10-04`'s, and the 3D view with its colour by a result `DEL-10-03`'s (section 15, Allocation; `Deliverables.csv`). Holding results once and reading them in pages is `DEL-07-01`'s (section 14, IF-04). The solve process, its memory grant and the measurement of its memory footprint in the product are `DEL-10-01`'s (section 15, Allocation: MOD-18 adds, defines IF-23; section 17, "carried with the solve worker by DEL-10-01"). Measuring the project file's size and memory on the rack is `DEL-06-01`'s (section 16). The real-window driver, its scripted client and running it in the change check are `DEL-01-04`'s (`Deliverables.csv`; DEL-01-04/CLM-002). The three harnesses are `DEL-11-03`'s (section 16). The signed and notarized build is `DEL-12-01`'s, and the interface criteria and their scoring `DEL-12-04`'s (section 16). Removing what row P-56 says goes, once nothing new depends on it, and the history check over every carried part are `DEL-01-06`'s (`Deliverables.csv`; section 16).
- **CLM-005** — What the decomposition says of memory. The solve's "memory is counted toward the 8 GiB limit (IF-23). The memory pool's 12 GiB default does not enforce the 8 GiB; DEL-10-07 probes it and DEL-12-05 measures it" (section 17). At `a47e75ffc9` that default is `DEFAULT_INVOCATION_BUDGET_BYTES: u64 = 12_884_901_888` (`apps/desktop/src-tauri/src/memory_pool.rs:101`). Section 17 also names "the measurement of the solve process's memory footprint, which the 8 GiB check reads, in MOD-18". A harness's memory counted with SWBPIPE's is "Untried; measured at DEL-10-07 if a harness is present" (section 18, UB-10).

Not allocated by the decomposition:

- **TBD-001** — Bringing the product within a limit this measurement finds missed. The decomposition gives the measurement to this piece and the change that would meet a missed limit to no piece of work; of frame time it says only that it "would change the 3D view's design if false" (section 18, UB-13). Each part has a steward, "the area of work that answers for what the part promises" (section 13), and of PRD/REQ-033's limits section 14 names only memory, in IF-23: "its memory counted toward the 8 GiB". `AGENTS.md` has "Whoever owns a result owns its repair", but the timing of a selection is given to no piece that lands in the selection or the view: "The decomposition gives no criterion of timing to this piece; how fast a selection shows is measured by DEL-12-05" (DEL-10-04's scope). It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give the act to a piece of work; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. Until then this piece changes no product code to meet a limit, and a limit found missed stays unmet in its criterion. Waiting on it, only where a limit is missed: the part of REQ-002 that limit falls under, and the criterion among AC-002 to AC-006 that states it.
- **TBD-002** — Keeping the committed rack, and its generator, in the rebuilt model format when a later piece of work changes the form of the model's records. It is DEL-02-05/TBD-001: section 15 names no piece that updates the rack. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. Waiting on it: REQ-001 and AC-001, if at the build measured the rack as committed does not open.
- **TBD-003** — Moving row P-56's performance runner into the new structure with its history, and where it goes. It is DEL-10-07/TBD-001: the account names DEL-01-04 and DEL-10-07 for the row and does not say which carries the runner. It is settled when the decomposition (its account), and section 15 of `execution/PRODUCT_STRUCTURE.md` with its Locations, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. This piece does not move the runner. Waiting on it: REQ-004, AC-008 and VER-005, if at the build measured the runner is not in the new structure.

Not settled by the sources, and stated here as such. For each, the record
gives what is needed to judge it under every reading; where the readings give
different verdicts on a limit, that criterion is neither passed nor failed and
the point goes to the owner, through Agent 0 (AC-007):

- Whether "every process it starts" (`docs/PRD.md` §7) takes in processes the
  operating system starts to serve the window. DEL-10-07's scope says the
  same. The record names those processes apart, so that the peak is computed
  both ways. The carried runner counts them with the application's (CLM-002).
- Whether the measurement is made with an assistant harness running. Section
  18 lists "A harness's memory counted with SWBPIPE's stays within 8 GiB"
  (UB-10), "measured at DEL-10-07 if a harness is present"; the sources say
  no more for this piece. The record names each harness process apart, or says from the
  process list that none ran.
- How often memory is sampled, against "at any moment" (PRD/REQ-033). The
  record gives the interval and each process's lifetime-maximum footprint
  where the operating system reports it (the carried sampler reads it,
  CLM-002), so that the peak can also be bounded from above.
- Which table of results is "the largest": the one with the most rows, or
  with the most values. Where the two differ, both are measured.
- What "can be read in the tables and seen on the 3D model" requires of the
  window at the moment the clock stops. The record says what the instrument
  took as that moment; the reviewer judges it against §7.
- Whether the measurements during the solve may come from more than one
  solve. The record says how many solves they came from; each is timed within
  a solve.
- Which nodes, members and rows are selected, and in which view each
  selection is made; which columns are sorted, and what each filter and
  search takes. The record names each.
- Whether search and filter are distinct operations of a table is
  DEL-07-02's matter; the record names the control and the input used for
  each.
- Whether the build measured must be DEL-12-01's signed and notarized one, and
  whether the measurement is made again after a later change. This scope
  neither requires nor forbids either; the record names the commit measured.
- Section 7, NI-01, names "The invented 1,000-node pipe-rack model, and the
  tools used for the PRD's measurements", held by Agent 0 outside the
  repository, for DEL-02-05 and DEL-10-07. Whether those tools are other
  than row P-56's runner, and whether they are committed, the sources do not
  say. This scope requires the values to be taken with the runner row P-56
  keeps "as section 7's instrument" (AC-008), and neither requires nor
  forbids other tools beside it.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — On the least machine, in the real application window, at a build with every capability in place, the committed rack is opened from its file, its three cases are solved and its three differences formed, and all nine of section 7's measurements are made, each as `docs/PRD.md` §7 defines it. Source: SOW-095; SOW-096; SOW-097; SOW-098; SOW-100; `Deliverables.csv`, DEL-12-05; section 16, DEL-12-05's row ("Section 7's measurements on the least machine, with every capability in place"; observes "time, memory, selection, frames, table operations") and "What follows it", item 2; `docs/PRD.md` §7; PRD/REQ-033; OBJ-009.
- **REQ-002** — Each measurement meets its limit under PRD/REQ-033: the time within 60 seconds; the memory no more than 8 GiB at any moment; and for selection, frames, and the sort, filter and search of the largest table, at least 100 measurements in each phase it applies to, of which at least 95% meet 100 milliseconds, 33.3 milliseconds and one second respectively. Source: `Deliverables.csv`, DEL-12-05 ("the 1,000-node rack solves and shows within 60 seconds, the whole stays under 8 GiB, and selection, frames and table operations meet their limits"); SOW-095; SOW-096; SOW-097; SOW-098; SOW-100; PRD/REQ-033; `docs/PRD.md` §7; TBD-001.
- **REQ-003** — The measurement record, in the pull request with the samples each value is computed from, states each value beside its limit and whether it is met, and what was measured, where and with what. A value beyond its limit is stated as not met, is never counted as met, and is taken to whoever integrates the work. Source: `Deliverables.csv` ("measurement record"); `AGENTS.md`, "Verification", "What the repository keeps" and "How the work is organised" ("Never weaken its check, build around it or present an unmet criterion as passed"); section 19, "Expensive checks".
- **REQ-004** — The values are taken with row P-56's performance runner in the new structure; a measurement of the nine that the runner does not yet make is added to it there, and the runner is changed only there. Source: `EarlierVersionAccount.csv` row P-56 ("kept as section 7's instrument"); PRD/CON-07 ("What is kept is moved into the new structure, keeping its history, and is changed only there"); PRD/CON-10; section 11 ("Adapted: moved with its history, then changed as the row says"); CLM-002; TBD-003.
- **REQ-005** — DEL-12-05 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-004 belong to `DEL-10-07`, `DEL-02-05`, `DEL-04-01`, `DEL-07-02`, `DEL-10-04`, `DEL-10-03`, `DEL-07-01`, `DEL-10-01`, `DEL-06-01`, `DEL-01-04`, `DEL-11-03`, `DEL-12-01`, `DEL-12-04` and `DEL-01-06`; each is cited to its owner in CLM-004. The acts of TBD-001, TBD-002 and TBD-003 are not taken by this piece until they are settled. Source: decomposition section 15, Allocation; section 16; section 17; `Deliverables.csv`; `EarlierVersionAccount.csv`.

- **AC-001** — The measurement is made on a MacBook Air with an Apple M3 and 16 GB of memory, in the real application window of the build at the commit the record names, at which every piece of work whose phase in `Deliverables.csv` is 1 to 4 has landed; the model opened from its file is, byte for byte, the rack DEL-02-05 commits at that commit, with 1,000 nodes; its three cases and three differences are asked for in the window, and the record gives each case's outcome and whether each difference was formed, as the product states them, and, from the solve measured, the gaps that close, the rests that lift off and the friction supports that slide as the product shows them, at least one of each. Source: REQ-001; PRD/REQ-033; PRD/REQ-030; PRD/REQ-031; `docs/PRD.md` §7; `Deliverables.csv`; section 16.
- **AC-002** — The time is measured from the person's request to solve, made in the window, until every result of the three cases and the three differences can be read in the tables and seen on the 3D model; every such run made for the measurement is in the record, and each is within 60 seconds. Source: REQ-001; REQ-002; SOW-095; `docs/PRD.md` §7; PRD/REQ-033.
- **AC-003** — The memory is the greatest, over samples taken from the first request to solve until the last of the nine measurements, of the physical footprints of SWBPIPE and every process it starts summed at the same sample, and is no more than 8 GiB; the record gives at each sample every process counted with its footprint, the sampling interval, each process's lifetime-maximum footprint where the operating system reports it, and names apart any process the operating system started to serve the window and any harness process, or says from the process list that there was none. Source: REQ-001; REQ-002; SOW-096; `docs/PRD.md` §7; PRD/REQ-033 ("at any moment"); section 14, IF-23; section 17; section 18, UB-10.
- **AC-004** — During the solve, on the model, and again afterwards with the results open and a result shown in colour on the 3D view, at least 100 selections in each phase are each of one node, member or table row and are each timed from the person's action until it is shown in both the tables and the 3D view; each selection during the solve falls between a request to solve and the end of that solve; in each phase at least 95% are within 100 milliseconds; the record names, for each, what was selected, the view the action was made in, its time and, afterwards, the quantity shown in colour as the 3D view reports it. Source: REQ-001; REQ-002; SOW-097; SOW-098; SOW-100; `docs/PRD.md` §7; PRD/REQ-033.
- **AC-005** — During the solve, on the model, and again afterwards with the results open and a result shown in colour on the 3D view, at least 100 frames in each phase are each timed from one drawn frame to the next while the view is turned, the view's orientation as it reports it changing across the frames measured; each frame during the solve falls between a request to solve and the end of that solve; in each phase at least 95% are within 33.3 milliseconds; the record gives each frame time and, afterwards, the quantity shown in colour as the 3D view reports it. Source: REQ-001; REQ-002; SOW-097; SOW-098; SOW-100; `docs/PRD.md` §7; PRD/REQ-033; section 18, UB-13.
- **AC-006** — Afterwards, with the results open, at least 100 sorts, 100 filters and 100 searches of the largest table of results are each timed from the person's action until the changed rows are shown, each operation changing which rows are shown or their order and showing at least one row; at least 95% of each are within one second; the record names the table, gives the rows and columns of it and of every other table of results of the rack, and where the table with the most rows is not the one with the most values, measures both. Source: REQ-001; REQ-002; SOW-098; SOW-100; `docs/PRD.md` §7 ("until the changed rows are shown"); PRD/REQ-033; PRD/REQ-040; PRD/REQ-045.
- **AC-007** — The measurement record is in the pull request with the samples each value is computed from; it states each of the nine values beside its limit and whether it is met; names the build's commit, the machine as its operating system reports it, and the instrument; for each point this scope states as not settled, gives the value under each reading, and where the readings give different verdicts states that criterion as neither met nor failed and takes the point to the owner, through Agent 0; states each value beyond its limit as not met and takes it to whoever integrates; and states no value beyond its limit as met. Source: REQ-003; `Deliverables.csv`; `AGENTS.md`, "Verification", "What the repository keeps", "How the work is organised" and "The owner's".
- **AC-008** — The record names, as its instrument, row P-56's performance runner at its place in the new structure at the commit measured; every measurement this piece adds to it is added there, in files whose history `git log --follow` traces to their place before this piece's change or which are new; and this piece's change puts no copy of a file of the runner anywhere else. Source: REQ-004; PRD/CON-07; `EarlierVersionAccount.csv` row P-56; section 11; TBD-003.
- **AC-009** — The work contains none of the acts CLM-004 gives to other pieces of work, changes no file in the location of a part of the product, and takes none of the acts of TBD-001, TBD-002 or TBD-003. Source: REQ-005; CLM-001; CLM-004; TBD-001; TBD-002; TBD-003.

## Production and Verification Method — Praxeology

Choices that define the work:

- The measurement is made once, on the least machine, at the end; it is not
  cheap (section 16, DEL-12-05's row: "no"). "In each case the expensive run
  is made once at the end of the work, and a small model is used for every
  change" (section 19); the regression between is DEL-10-07's.
- It measures what §7 defines, not a proxy: the clock stops when results are
  shown, not when the solve ends; memory counts every process SWBPIPE starts,
  the solve process among them (IF-23); a selection is timed until it shows
  in both the tables and the 3D view; a table operation until the changed
  rows are shown.
- Unlike the probe, the measurement is held to the limits. A value beyond its
  limit is a finding, stated and taken to whoever integrates; nothing here
  counts it as met, and the change that would meet it is not this piece's
  (TBD-001).
- An undecided reading is never resolved to the side that passes: the record
  gives both, and a verdict that depends on the reading goes to the owner.
- The record goes in the pull request, not the repository (`AGENTS.md`,
  "What the repository keeps").

Verification:

- **VER-001** — Judgment by the independent reviewer of the pull request (reads the record against `docs/PRD.md` §7 and PRD/REQ-033, taking the nine measurements from §7 and not from the record): confirms from the hardware the operating system reported at the run, as the instrument captured it, that the machine is a MacBook Air with an Apple M3 and 16 GB; that the build is the named commit; that the digest of the model file the instrument opened equals that of DEL-02-05's committed rack read with `git show` at that commit, and the product shows 1,000 nodes; that the three cases and three differences were asked for in the window, each with its outcome or formation given; that at least one gap closes, one rest lifts off and one friction support slides in the solve measured; that all nine measurements are made, none named as not made; and that the record names the instrument; any of these missing fails it.
- **VER-002** — Executable check (the instrument's controls, run with the runner on the development machine against a stand-in application outside the product whose behaviour each control sets): a stand-in that shows its results a known time after its solve ends gives a time that includes it; one whose solve runs in a child process holding a known allocation, and again in a child of that child, gives a peak that includes it each time; one that shows a web view gives at least one process named apart as started by the operating system to serve its window; one that shows a selection in its table a known 150 milliseconds after its 3D view, and again the other way round, gives selection times of at least 150 milliseconds each time; one that delays every tenth drawn frame by 50 milliseconds gives at least one frame in ten above 33.3 milliseconds, and one whose view does not turn gives no frame counted; one that shows a table's changed rows a known 1.5 seconds after it acknowledges the action gives times of at least 1.5 seconds, and one whose filter shows no row is refused as a measurement; each control is also run without its delay or allocation and the reading moves back; with judgment by the independent reviewer, who reads how the runner decides, in the rebuilt application, that the results asked for can be read in the tables and seen on the 3D model, and that a selection is shown in each.
- **VER-003** — Judgment by the independent reviewer (recomputes from the record's samples, not from its stated values): each run's time; the peak summed at each sample, with and without the processes named apart as started by the operating system for the window and as a harness, and the sum of the lifetime maxima; that the first memory sample is no later than the first request and the last no earlier than the last measurement; for each of selection, frames, sort, filter and search in each phase it applies to, the count (at least 100) and the share within its limit; that each measurement during the solve falls within a solve; that the table measured has the most rows, and the most values, of the tables the record lists, and that the list holds each table of PRD/REQ-040 (displacements and rotations, forces and moments, stresses, support loads) for each of the three cases and three differences and the table of PRD/REQ-045, beside any other table of results the window shows, with the row counts the record gives checked against the counts of nodes, members and supports of the committed rack read from its file; compares each with the value and verdict the record states and with PRD/REQ-033's limit, and confirms that each value beyond its limit is stated as not met and each verdict that differs between readings is stated as neither.
- **VER-004** — Judgment by the independent reviewer (reads the history of `main` up to the commit measured against the list of pieces of work whose phase in `Deliverables.csv` is 1 to 4, taken from that file and not from the pull request): confirms each had landed at that commit, and names any that had not.
- **VER-005** — Executable check (runs `git log --follow` on every file of the performance runner that this pull request changes or adds, the files taken from the pull request's diff and from the runner's folder, and lists every file of the diff outside that folder): each changed file's history reaches its place in the runner's folder before this pull request, each added file is in that folder, and a file of the runner copied outside it fails; with judgment by the independent reviewer, who reads each listed file outside the folder and fails any that measures, and confirms the record names that runner as its instrument at the commit measured.
- **VER-006** — Executable check (lists the files the pull request changes against every part's location in `execution/PRODUCT_STRUCTURE.md` §13, Locations, the locations read from that file): none is in a part's location; as control, the same listing given one planted path under `product/crates/` reports it; with judgment by the independent reviewer, who reads the diff against CLM-004 and TBD-001 to TBD-003 and names any act that belongs to another piece of work or that those entries leave unallocated.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is a measurement that shows more exactly, as `docs/PRD.md` §7 defines it, whether SWBPIPE meets PRD/REQ-033 on the least machine with everything in place. That may never be gained by measuring another model than the committed rack, another machine than the least one, a build with a capability missing, a clock that stops before the results are shown, fewer processes than SWBPIPE and every process it starts, fewer than 100 measurements in a phase, a reading of an unsettled point chosen because it passes, or by stating a value beyond its limit as met.
- **AX-002** — Better is less: the carried runner used, and added to only where it lacks one of the nine measurements, rather than a new instrument. That may never be gained by a measurement whose instrument has no control that shows it can fail.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-009 | REQ-001, CLM-003, TBD-002 | AC-001 | VER-001, VER-004 | Wrong implementations: a smaller or edited model, which fails the digest compared with the rack read from Git at the commit; a run on another Mac, which fails the hardware reading; a build before a phase-4 piece landed, which VER-004 finds from `Deliverables.csv`, not from the pull request; a run with friction or lift-off disabled, which fails the support states of the solve measured; a case that does not solve, which is recorded with its outcome, not dropped. If the rack as committed does not open, the criterion waits on TBD-002 and is not passed. |
| OUT-001 | OBJ-009 | REQ-001, REQ-002, CLM-003, TBD-001 | AC-002 | VER-002, VER-003 | Wrong implementations: a clock that stops when the solve ends, which misses the stand-in's known delay; a best of several runs reported, which fails where the record holds the others, each held to 60 seconds, though a run left out of the record altogether is not detected by these checks; a time stated that the samples do not bear out, which fails the recomputation. A run beyond 60 seconds fails; its repair waits on TBD-001. |
| OUT-001 | OBJ-009 | REQ-001, REQ-002, CLM-002, CLM-005, TBD-001 | AC-003 | VER-002, VER-003 | Wrong implementations: counting the application's process alone, or its direct children alone, which misses the stand-in's allocation in a child and a grandchild; missing the processes the operating system starts for a web view, which the web-view stand-in exposes; reading the product's own report of its memory rather than the operating system's, which gets nothing from the stand-in; sampling only during the solve, which fails the first and last sample times against the request and the last measurement; leaving out the window's or a harness's processes unnamed, which the per-sample list exposes. Whether those count, and how often to sample, are not settled (ontology): the peak is recomputed each way and bounded by the lifetime maxima, and a verdict that differs is stated as neither. A peak beyond 8 GiB fails; its repair waits on TBD-001. |
| OUT-001 | OBJ-009 | REQ-001, REQ-002, TBD-001 | AC-004 | VER-002, VER-003 | Wrong implementations: timing until the selection shows in one view only, which misses the stand-in's 150 milliseconds in either order; selections "during the solve" taken after it, which fail the timestamps against the solve; fewer than 100 in a phase, or a share stated that the samples do not bear out, which fail the recomputation. Which items are selected is not settled (ontology); the record names them. A share below 95% fails; its repair waits on TBD-001. |
| OUT-001 | OBJ-009 | REQ-001, REQ-002, TBD-001 | AC-005 | VER-002, VER-003 | Wrong implementations: timing callbacks rather than drawn frames, which misses the stand-in's delayed tenth frame; frames timed while the view is still, which the stand-in's still view and the orientation in the record expose; afterwards frames with no result in colour, which fails the quantity the record takes from the 3D view; frames "during the solve" taken after it, which fail the timestamps. A share below 95% fails; its repair waits on TBD-001. |
| OUT-001 | OBJ-009 | REQ-001, REQ-002, TBD-001 | AC-006 | VER-002, VER-003 | Wrong implementations: timing until the action is acknowledged, which misses the stand-in's 1.5 seconds; a filter or search that shows no row, which the stand-in shows refused; a smaller table measured, which fails against the tables listed, a list that leaves out a table of PRD/REQ-040 or PRD/REQ-045 for one of the six, which fails against the list the reviewer builds from those requirements, and a row count understated, which fails against the rack's own counts. Which table is largest is not settled (ontology); both are measured where they differ. A share below 95% fails; its repair waits on TBD-001. |
| OUT-001 | OBJ-009 | REQ-003 | AC-007 | VER-001, VER-003 | The nine come from `docs/PRD.md` §7, not from the record, and none may be named as not made, so a record that leaves one out fails. Stated values and verdicts are recomputed from samples, so a value beyond its limit stated as met, a missing reading of an unsettled point, or a verdict that differs between readings stated as met, fails. |
| OUT-001 | OBJ-009 | REQ-004, CLM-002, TBD-003 | AC-008 | VER-005 | The files examined come from the diff and the runner's folder, so a measurement written into a new instrument elsewhere, a helper outside the folder that measures, or a runner file copied out and changed, fails. Whether the runner itself arrived with its history is DEL-10-07's and DEL-01-04's check (TBD-003); if at the commit measured it is not in the new structure, this criterion waits on TBD-003 and is not passed. |
| OUT-001 | OBJ-009 | REQ-005, CLM-001, CLM-004, TBD-001, TBD-002, TBD-003 | AC-009 | VER-006 | The parts' locations come from `execution/PRODUCT_STRUCTURE.md`, and the planted path shows the listing can fail, so a change to product code made to meet a limit fails. The acts of other pieces are the reviewer's reading against CLM-004; no test establishes them. |
