---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-07-02
package_id: PKG-07
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-003, SOW-043, SOW-104, SOW-111, SOW-113, SOW-114, SOW-115]
package_objective_refs: [OBJ-001, OBJ-006]
---

# Result tables as the engineer reads them

## Purpose and Objective Traceability

After a solve the engineer reads the results in tables, sorting any table by
any column to bring the largest values first (`docs/PRD.md` §3, activity A,
step 4). Then they hand the support loads to whoever designs the supports
(step 7). This piece of work makes the tables fit for both. Every table of
results sorts, filters and searches. A support, or every support, can be
read across every case and combination, with the greatest and the least of
each component and the case or combination that gave each: "the table
handed to the support designer, formed as an envelope" (`Deliverables.csv`,
DEL-07-02). Forces, moments and support loads can be read in the model's
axes and in the member's or the support's own, and the meaning of every sign
is stated where it is read. Every number traces to its case, its place and
the inputs it came from. Each solved case shows the sum of the support loads
beside the sum of the loads applied.

It serves two objectives of the
[decomposition](../../_Decomposition/DECOMPOSITION.md) (section 4):

- OBJ-001: activity A works from start to finish in the real window,
  including solve and read, and hand off the support loads.
- OBJ-006: the report states the results tied to one exact solve. This piece
  contributes the trace of every number to its case, place and inputs.

| Scope item | What this piece of work contributes | Objectives | PRD |
|---|---|---|---|
| SOW-003 | Every table of results sorts by any column to bring the largest values first. Beyond the greatest and least support loads, no separate summary of the largest values is given (DL-12) | OBJ-001 | `docs/PRD.md` §3 A step 4; `PRD/REQ-040` |
| SOW-043 | For each solved case, the sum of the support loads beside the sum of the loads applied, as forces along the model's axes and as moments about one stated point | OBJ-001 | `PRD/REQ-094` |
| SOW-104 | The tables of displacements and rotations, member forces and moments, stresses and support loads, for each case and combination, sort by any column, filter and search. Holding results and serving their pages is DEL-07-01's share of this item | OBJ-001 | `PRD/REQ-040` |
| SOW-111 | Every number traces to the case, the member or node, and the inputs it came from | OBJ-001, OBJ-006 | `PRD/REQ-042` |
| SOW-113 | A support, or every support, read across every case and combination: its loads in each, the greatest and least of each component, and which case or combination gave each | OBJ-001 | `PRD/REQ-045`; `docs/PRD.md` §3 A step 7 |
| SOW-114 | Forces, moments and support loads read in the model's axes and in the member's or the support's axes | OBJ-001 | `PRD/REQ-046` |
| SOW-115 | What a signed number means, stated where it is read | OBJ-001 | `PRD/REQ-046` |

The weight of the system and its centre of gravity, the other half of
`PRD/REQ-094`, are DEL-05-05's (SOW-042).

## Deliverable Definition — Ontology

A **table of results** is any table in which the person reads results:
displacements and rotations, forces and moments in every member, stresses,
and the load on every support, for each case and combination
(`PRD/REQ-040`), and the tables this piece adds. The **support table** is
the table of `PRD/REQ-045`: one support, or every support, across every case
and combination. The **totals** of this piece are the two sums of
`PRD/REQ-094` for a solved case: of the support loads, and of the loads
applied. **Model axes** and **member or support axes** are the two sets of
axes of `PRD/REQ-046` (decomposition section 3). An **envelope** is the
greatest and least value of each quantity over named cases and combinations
(section 3; `PRD/REQ-013`).

An open condition, marked `TBD`, is an act the accepted decomposition gives
to no piece of work, or gives to two places that disagree. It is settled when
the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, settle
it; a pull request then reconciles this scope and removes the entry. The
owner decides, through Agent 0. A point this scope calls **undecided** is one
the sources leave a builder to guess. This scope settles none of them.

- **OUT-001** — The tables of results, as the person reads them in the window: each sorts by any of its columns, filters and searches. Their panels are added to MOD-25, window shell, at `product/window/shell/`, through IF-28. Serves SOW-003 and SOW-104.
- **OUT-002** — The support table, added to MOD-25 through IF-28, adapted from the earlier version's support-load summary (CLM-002). It reads one support or every support across every case and combination, with the greatest and least of each component formed as an envelope and the case or combination that gave each, the state each support ended in, in words, and the support loads in the model's and the support's axes. Serves SOW-113 and SOW-114.
- **OUT-003** — The axes and sign statements: forces, moments and support loads readable in either set of axes, with the axes named and the meaning of each sign stated where the number is read. Serves SOW-114 and SOW-115.
- **OUT-004** — The trace of every number shown to its case or combination, its node, member or support and place, and its inputs. Serves SOW-111.
- **OUT-005** — The totals: for each solved case, the sum of the support loads beside the sum of the loads applied, shown in the window. Serves SOW-043.
- **OUT-006** — The change to MOD-04, result records and reader, at `product/crates/results/`: what the outputs above need of the reader beyond what DEL-07-01 gives, keeping what DEL-07-01's entries must hold and held to `PRD/CON-01` and the expected values. Serves SOW-043, SOW-104, SOW-111, SOW-113 and SOW-114.

Definitions and boundary:

- **CLM-001** — Where this piece lands (decomposition section 15, Allocation; `execution/PRODUCT_STRUCTURE.md` §15): "MOD-04 changes; MOD-25 adds (through IF-28)".
  - MOD-04, result records and reader, "Declares every kind of result once (unit, sign meaning, axes, place, section, how it combines) and serves pages, arrays and CSV from results held once." It hides how results are stored and read, its steward is PKG-07, it depends on MOD-01, MOD-02 and MOD-03, and it is high consequence (section 13). Its planned location is `product/crates/results/` (`execution/PRODUCT_STRUCTURE.md` §13, Locations). Its three entries are DEL-07-01's, and this piece's change keeps what each must hold (section 14): IF-04, pages of result rows, "No reader parses a whole result; each number traces to case, place and inputs"; IF-05, adding a kind of result, "A new kind needs no change to existing kinds; combinations and envelopes read how to combine from the declaration"; IF-19, results tables saved as CSV, "Each table as shown, with units".
  - MOD-25, window shell, at `product/window/shell/`: this piece adds files only it writes, through IF-28, defined by DEL-10-06, which must hold "A new panel needs no change to the shell" (section 14).
  - It uses, without landing in them: IF-06, solving a case, which gives results "in model and member or support axes" (section 14; DEL-03-09 produces them in the member's and support's own axes, `Deliverables.csv`); and IF-07, forming a combination or envelope, defined by DEL-04-01, with envelopes built by DEL-04-02.
  - It defines no published entry and removes no departure. D-2, result records depending on combinations, is DEL-07-01's to remove (section 13).
- **CLM-002** — Where the part it adapts is at the earlier version, `a47e75ffc9`. The account's row P-37a, results tables and support summaries, is `adapted`, done by this piece alone, and serves `PRD/REQ-040` to `PRD/REQ-046`, `PRD/REQ-022` and `PRD/REQ-094` (`EarlierVersionAccount.csv`). Its location is `apps/desktop/src/features/results/` (`ResultsPanel`, `NativeResultsPanel`, `resultSort`, `resultsNavigator`, `SupportLoadSummaryPanel`, `WeightSummaryPanel`, `HangerSizingPanel`) and `apps/desktop/src/features/result-export/`. What changes, in the account's words: "Standing and pressure-free branches go; member and support axes, all supports at once, and support states in words are added." The support-load summary is `SupportLoadSummaryPanel.tsx`, built on `supportLoadSummary.ts` and `supportLoadSummaryCsv.ts` in the same folder, which it imports; it is this piece's to carry. Which piece carries the rest of P-37a is open (TBD-001). The standing, integrity and pressure-free result screens beside them are P-37d, `left` (`EarlierVersionAccount.csv`). An adapted part is moved into the new structure keeping its history, and is changed only there (`PRD/CON-07`; decomposition section 11, "Adapted").
- **CLM-003** — Other pieces of work own these acts, which a builder might take for this piece's:
  - `DEL-07-01`: holding results once, the one reader and its pages, the declaration of every kind of result with its unit, sign meaning, axes, place, section and how it combines (IF-04, IF-05), saving a table of results as CSV (IF-19; SOW-112), and the carried results table it adds to MOD-25.
  - `DEL-03-09`: producing member forces and support loads in the member's and support's own axes, and the state each support that can change state ended in, with locked and left out among the states.
  - `DEL-04-01`: forming combinations, and every combined number saying what it combined, with what factors and how (IF-07).
  - `DEL-04-02`: forming envelopes, saying which case or combination gave each value, and saying when the components of one load come from different cases or combinations.
  - `DEL-03-08`: computing every stress part of `PRD/REQ-044`.
  - `DEL-05-05`: computing the weight of the system and its centre of gravity (MOD-10).
  - `DEL-03-10`: hanger sizing and the hanger schedule.
  - `DEL-07-03`: the report.
  - `DEL-10-03`: showing results on the 3D model.
  - `DEL-10-04`: the one selection shared by every view, and choosing a number in a table showing its node, member or support on the 3D model (SOW-110).
  - `DEL-10-06`: the window shell and its extension point IF-28, and leaving the largest-value summaries, P-37b.
  - `DEL-10-01`: the one capability list (IF-29), including reading results, and never presenting an old result as current.
  - `DEL-11-01`: the assistant's tools.
  - `DEL-12-05`: measuring a sort, a filter and a search of the largest table against `PRD/REQ-033`'s one second; `DEL-10-07`: the early probe on the least machine.
  - `DEL-02-01`: the earlier version's recorded results, and `PRD/CON-01`'s comparison.
  - `DEL-02-02`: the carried reference packages and benchmarks and their runner; `DEL-02-03` and `DEL-02-04`: the new expected values.
  - `DEL-01-04`: the real-window runner; `DEL-01-06`: the history check over every carried part, made when the earlier version is retired.

  Sources: decomposition sections 11, 13 to 16; `Deliverables.csv`; `EarlierVersionAccount.csv`; `ScopeLedger.csv`.
- **CLM-004** — When the work may start, and what waits on it.
  - MOD-04's order is "DEL-03-01 > DEL-07-01 > DEL-07-02" (section 15). It is an order of changes to MOD-04: this piece's change there starts after DEL-07-01's has landed. This piece is in phase 4, capability (`Deliverables.csv`). It is not in MOD-25's order; it adds there through IF-28, which must exist (DEL-10-06, phase 2). The sources say no more about when its work may start.
  - It relies on DEL-03-09 (phase 3) for results in each set of axes and the support states, and on DEL-04-02's envelopes (phase 4). The sources set no order between this piece and DEL-04-02, DEL-04-01, DEL-03-08 or DEL-03-03, which are also in phase 4.
  - Waiting on it: the sort, filter and search of the largest table are first possible with this piece and DEL-04-01, and "are first measured at DEL-12-05" (section 16, DEL-10-07); DEL-01-06's history check needs P-37a carried with its history (its declared need on this piece, `execution/PKG-01/DEL-01-06/deliverable.yaml`).

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Every table of results can be sorted by any of its columns, filtered and searched. That covers the tables of `PRD/REQ-040`'s list, for each case and each combination, and the tables this piece adds. The person finds the largest values by sorting; beyond the greatest and least support loads of `PRD/REQ-045`, SWBPIPE gives no separate summary of them. The sources do not say what a filter or a search takes. Holding results and serving their pages, with the query semantics (filter, sort, locate) the account keeps as the reader's specification (P-36a), is DEL-07-01's. The time limit on a sort, a filter or a search is `PRD/REQ-033`'s, measured by DEL-12-05. Source: SOW-003, SOW-104; `PRD/REQ-040`; DL-12; `Deliverables.csv`, DEL-07-02; decomposition section 16.
- **REQ-002** — The person can read one support, or every support at once, across every case and combination: its loads in each, the greatest and the least of each component, and which case or combination gave each. This is the table handed to whoever designs the support.
  - The greatest and the least are formed as an envelope (`Deliverables.csv`, DEL-07-02; section 16, "A support across every case as an envelope"), the envelope of `PRD/REQ-013` that MOD-08 forms (IF-07; DEL-04-02). So the table says when the components of one support's load come from different cases or combinations, so that they are not read as one load acting at one time. How an envelope among the combinations, or an absolute sum or square root of the sum of squares, enters the greatest and least is as that envelope takes it. The sources do not say whether this envelope is held in the model as a combination, and nothing here requires it.
  - For each case, the table says in words the state in which the support ended, where it can change state: a rest resting or lifted off, a gap open or closed, a friction support holding, sliding or out of contact; a support locked or left out in that case is shown as such (`PRD/REQ-023`; P-37a). DEL-03-09 produces the states.
  - The support loads can be read in the model's axes and in the support's own (REQ-003).
  - The table can be saved as CSV, as shown, with units (`PRD/REQ-043`; IF-19).

  Source: SOW-113, SOW-114; `PRD/REQ-045`, `PRD/REQ-013`, `PRD/REQ-023`, `PRD/REQ-043`; `Deliverables.csv`; `EarlierVersionAccount.csv`, P-37a; decomposition sections 14 and 16.
- **REQ-003** — Forces, moments and support loads can be read in the model's axes and in the axes of the member or the support, as the person chooses, and the set of axes a number is shown in is named where it is read. What a signed number means is stated where it is read: which body the load acts on, which end of the member and which axis; for each normal stress, the radial stress included, which sign is tension; and for a torsional stress, the axis and which direction is positive. The statement comes from the one declaration of the kind's sign meaning and axes in MOD-04 (IF-05). A support's own axes are those DEL-03-09 produces and states; how they are fixed for each kind of support is undecided until it states them (`execution/PKG-02/DEL-02-03/ScopeOfWork.md` says the same). Which piece of work first runs DEL-02-03's expected values for support loads in the support's own axes against the rebuilt solver is given to no piece (`DEL-02-03/TBD-001`); this piece does not take that act. It runs those values, where they are runnable when it lands, with the other expected values, as section 15 asks of every piece that carries `PRD/CON-01`'s comparison (REQ-007). Source: SOW-114, SOW-115; `PRD/REQ-046`; decomposition sections 13 and 14.
- **REQ-004** — Every number shown can be traced to the case or combination, the node, member or support and the place on it, and the inputs it came from. At least, the inputs are the solve and the model state the page names (IF-04), and, for a number from a combination, what it combined, with what factors and how (`PRD/REQ-011`; IF-07). Whether "the inputs" asks for more, such as each entered value the number rests on, is undecided. Source: SOW-111; `PRD/REQ-042`; IF-04, IF-07.
- **REQ-005** — For each solved case SWBPIPE shows the sum of the support loads beside the sum of the loads applied, as forces along the model's axes and as moments about one stated point. The point is stated where the totals are shown. Which point is undecided. DEL-02-04's subject (g) holds independent expected values for these sums. Which piece of work first runs them against the rebuilt solver is undecided (`execution/PKG-02/DEL-02-04/ScopeOfWork.md` says the same); this piece runs them as section 15 asks of every piece that carries `PRD/CON-01`'s comparison (REQ-007), which either answer leaves standing. Source: SOW-043; `PRD/REQ-094`; decomposition sections 15 and 16; `Deliverables.csv`, DEL-02-04.
- **REQ-006** — How the work lands. Its change to MOD-04 keeps what IF-04, IF-05 and IF-19 must hold. Its panels are added to MOD-25 through IF-28 in files of their own, with no change to the shell. The support-load summary of P-37a (CLM-002) is moved into the new structure keeping its history and changed only there. In the files this piece carries, the standing and pressure-free branches go, and member and support axes, all supports at once, and support states in words are added (P-37a). Source: CLM-001, CLM-002; `PRD/CON-07`, `PRD/CON-03`; decomposition sections 11, 14 and 15.
- **TBD-001** — Which piece of work carries the rest of P-37a with its history. The account gives all of P-37a to this piece alone (`EarlierVersionAccount.csv`, P-37a). The decomposition elsewhere places parts of it with other pieces:
  - the results table (`ResultsPanel`, `NativeResultsPanel`, `resultSort`, `resultsNavigator`): section 15 lands DEL-07-01, phase 2, in MOD-25 "(through IF-28; the carried results table)", and section 16's thin path reads results in the results table at the end of phase 2; section 15 lands this piece in MOD-25 only as "adds", files only it writes, so changing a table DEL-07-01 carried is outside its landing;
  - `HangerSizingPanel`: hanger sizing and its schedule are DEL-03-10's (SOW-085 to SOW-087), which also adds to MOD-25 through IF-28 (section 15);
  - `WeightSummaryPanel`: the weight and centre of gravity are DEL-05-05's (SOW-042), whose scope records which piece carries their display as undecided;
  - `features/result-export/`: saving a table as CSV is DEL-07-01's (SOW-112, IF-19, P-36b).

  `execution/PKG-07/DEL-07-01/ScopeOfWork.md` records the same disagreement for the results table. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, say which piece carries each, and whether this piece changes the carried results table. The owner decides, through Agent 0. Waiting on it: AC-013 for these files, and where REQ-001's sorting, filtering and searching of the carried results table lands. REQ-001's property itself does not wait. DEL-01-06's declared need on this piece for P-37a can be met only once this is settled.
- **REQ-007** — Because it changes MOD-04, a path a recorded result passes through on its way to the person, this piece carries `PRD/CON-01`'s comparison (section 15, "CON-01 travels with consequence"; section 16, "table content; CON-01 on every recorded value and support state, except any single result named as released"):
  - It compares with the results that DEL-02-01 records for the bound set, the groups G1 to G3 of section 11.
  - It runs the comparison through the path it changes, the reader and the tables as this piece leaves them, by `PRD/CON-01`'s test as `docs/PRD.md` states it, holding every recorded value and support state.
  - It runs it "together with the carried and new expected values" (section 15): every reference package and benchmark model, carried (DEL-02-02) or new (DEL-02-03, DEL-02-04), that is solvable when this piece lands, each through its own accepted entry point; the benchmarks that call the solver's parts directly keep their own inputs. That set is listed before the change, so a case the change breaks cannot be listed as not yet solvable. Expected values that arrive in a later phase are not a condition of this piece.
  - Combinations are not part of `PRD/CON-01`'s test. A piece that changes how they are read "carries their independent expected values instead" (section 15); among the values above, those of every combination and envelope are run through this piece's path. For combinations of support loads, and envelopes of them, no piece is given the expected values (TBD-002).
  - The requests outside the bound set, G4 and those that declare no pressure treatment, are held to their independent expected values alone (section 11; the risk R-1 of section 19).
  - Where a requirement releases a recorded result, the work names that single result, with its case and its requirement, and every other value stays held. Section 15 foresees no release for this piece.

  Two values the owner has decided on are not yet numbers: the tolerances for the reference sets' criteria, and the tolerance for `PRD/CON-01`'s comparison. Both are to be set to engineering practice, on a proposal Agent 0 owes the owner. Until the owner decides, every reference criterion stays as its reference set states it, and `PRD/CON-01`'s test stays as `docs/PRD.md` has it. Source: `PRD/CON-01`, `PRD/CON-02`; decomposition sections 11, 15, 16 and 19.
- **TBD-002** — The accepted decomposition gives no piece of work the independent expected values for combinations of support loads, and for envelopes of them, including the envelope that says a load's components come from different cases or combinations. `execution/PKG-02/DEL-02-04/ScopeOfWork.md` records the same gap for combinations of every quantity other than the stress parts. Section 16's rows for DEL-04-01 and DEL-04-02 name new expected values; `Deliverables.csv` gives DEL-02-04 those "on the stress parts". It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give the act to a piece; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. Waiting on it: in AC-003, the comparison against independent values of the support table's values for combinations, and of a greatest or least a combination gives; and that part of VER-003. The support table's values for cases, and the mixed-source statement (AC-004), do not wait.
- **REQ-008** — DEL-07-02 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-003 belong to `DEL-07-01`, `DEL-03-09`, `DEL-04-01`, `DEL-04-02`, `DEL-03-08`, `DEL-05-05`, `DEL-03-10`, `DEL-07-03`, `DEL-10-03`, `DEL-10-04`, `DEL-10-06`, `DEL-10-01`, `DEL-11-01`, `DEL-12-05`, `DEL-10-07`, `DEL-02-01`, `DEL-02-02`, `DEL-02-03`, `DEL-02-04`, `DEL-01-04` and `DEL-01-06`; each is cited to its owner in CLM-003. The acts of TBD-001 and TBD-002 are not taken by this piece until they are settled. Source: CLM-003; decomposition section 15, Allocation; `Deliverables.csv`.

- **AC-001** — In the real window, each table of results of `PRD/REQ-040`'s list (displacements and rotations, member forces and moments, stresses, support loads), for a case and for a combination, and each table this piece adds, sorts by each of its columns in both directions, narrows to exactly the rows meeting a filter the person sets, and finds by search the rows holding the text searched for. Source: REQ-001; SOW-003, SOW-104.
- **AC-002** — The work adds no summary of the largest values beyond the greatest and least support loads of `PRD/REQ-045`. Source: REQ-001; SOW-003; DL-12.
- **AC-003** — On a recorded model with several supports and cases, the support table read for one support, and for every support at once, lists every support of the model and, for each, its loads in every case and combination, the greatest and least of each component and which case or combination gave each; its values for cases, and its greatest and least over cases, match those formed from DEL-02-01's recorded values; for combinations the comparison waits on TBD-002 and is not passed meanwhile. Source: REQ-002; SOW-113; `PRD/REQ-045`.
- **AC-004** — The support table's greatest and least are those of the envelope MOD-08 forms (IF-07) over every case and combination, and the table says when the components of one support's load come from different cases or combinations. Source: REQ-002; `PRD/REQ-013`; `Deliverables.csv`, DEL-07-02; decomposition section 16.
- **AC-005** — For each case, the support table says in words the state each support that can change state ended in, each state `PRD/REQ-023` names, and shows a support locked or left out in that case as such and not as one that carried no load. Source: REQ-002; `PRD/REQ-023`; `EarlierVersionAccount.csv`, P-37a.
- **AC-006** — The support table, saved as CSV through IF-19, holds the table as shown, with units. Source: REQ-002; `PRD/REQ-043`; IF-19.
- **AC-007** — Forces, moments and support loads can be read in the model's axes and in the member's or support's axes, the axes named where read; the values in each set of axes match the recorded values that hold that set and DEL-02-03's expected values for support loads in the support's own axes, each under its own criterion. Source: REQ-003; SOW-114; `PRD/REQ-046`.
- **AC-008** — Where each force, moment, support load and stress is read, the meaning of its sign is stated as `PRD/REQ-046` lists, for every kind of result MOD-04 declares, and the sign of every value shown agrees with that statement. Source: REQ-003; SOW-115; `PRD/REQ-046`.
- **AC-009** — Every number in every table of results traces to its case or combination, its node, member or support and place, the solve and model state its page names, and, for a number from a combination, what it combined, with what factors and how. Source: REQ-004; SOW-111; `PRD/REQ-042`; IF-04.
- **AC-010** — In the real window, for each solved case of a model, the sum of the support loads is shown beside the sum of the loads applied, as forces along the model's axes and as moments about a point stated there, and both match DEL-02-04's expected values for those sums under the criterion its reference set states. Source: REQ-005; SOW-043; `PRD/REQ-094`.
- **AC-011** — The change to MOD-04 keeps what IF-04, IF-05 and IF-19 must hold, and the panels are added through IF-28 in files of their own, with no change to the shell. Source: REQ-006; CLM-001.
- **AC-012** — The files of the support-load summary (CLM-002) carried by this piece have no standing or pressure-free branch, and build with none of P-37d's files present. Source: REQ-006; `EarlierVersionAccount.csv`, P-37a, P-37d; `PRD/CON-03`.
- **AC-013** — Each file of P-37a this piece carries is in the new structure with its history reaching its location at `a47e75ffc9`; for the support-load summary this can be examined now, and for the files of TBD-001 it waits on TBD-001 and is not passed meanwhile. Source: REQ-006; CLM-002; `PRD/CON-07`.
- **AC-014** — `PRD/CON-01`'s comparison passes, through the path this piece changes, on every recorded value and support state of the bound set, before and after the change; any result released is named singly, with its case and its requirement. Source: REQ-007; decomposition sections 15 and 16.
- **AC-015** — Every carried and new reference package and benchmark model on the list made before the change, combinations and envelopes included, meets its expected values as its reference set states them, each run through its own accepted entry point. Source: REQ-007; `PRD/CON-02`; decomposition section 15.
- **AC-016** — The work contains no act that REQ-008 assigns to another piece of work, nor the acts of TBD-001 and TBD-002. Source: REQ-008; CLM-003.

## Production and Verification Method — Praxeology

Choices that define the product:

- Sign meanings and axes come from the one declaration of each kind of
  result in MOD-04 (IF-05), so a table states them without writing them again
  (section 13, MOD-04).
- The support table's greatest and least are formed by the envelope of
  MOD-08 (IF-07), not by arithmetic of its own (`Deliverables.csv`;
  section 16).
- Panels are added through IF-28, so the shell does not change (section 15).
- The support-load summary is adapted, not written again: moved with its
  history, then changed (`PRD/CON-07`, `PRD/CON-10`).
- This piece changes MOD-04, a high-consequence part, and bears on numerical
  meaning: the axes, the signs and the sums (`AGENTS.md`, "Verification").
  Its targeted regression checks are VER-007, VER-008 and VER-010; the author
  adds them. The decisive comparisons are VER-014 and VER-015; the author runs
  them, and the independent reviewer runs them again at the reviewed head.

- **VER-001** — Executable check (DEL-01-04's runner, with a step file of its own in the real window, on a solved model with two cases and a combination of each kind): for each table of `PRD/REQ-040`'s list, for a case and for a combination, and each table this piece adds, it sorts by every column both ways and compares the order shown with the order of the page's rows by that column, sets a filter and compares the rows shown with exactly those meeting it, and searches for text that some rows hold and compares the rows found with exactly those holding it; a table of the list that cannot be opened fails.
- **VER-002** — Judgment by the independent reviewer of the pull request, who examines the diff and the window for any summary of the largest values beyond `PRD/REQ-045`'s greatest and least support loads.
- **VER-003** — Comparison with a named reference (the earlier version's recorded results, as DEL-02-01 records them, for a recorded model of the bound set with at least two supports and at least three cases in which the greatest of different components come from different cases): it observes the support table for each support and for every support at once, against the model's list of supports and the values, greatest, least and attributions formed by the check from the recorded values; for combinations it reports the comparison as waiting on TBD-002.
- **VER-004** — Executable check (it observes the support table and the envelope IF-07 forms over every case and combination of a model built so that one support's greatest Fx and greatest Fy come from different cases, and, as a control, of the same model with one case giving both): the table's greatest, least and attributions equal the envelope's, and the statement of mixed sources is shown on the first model and not on the control.
- **VER-005** — Executable check (it observes the support table on models built so that, across their cases, a rest rests and lifts off, a gap opens and closes, a friction support holds and slides, and a spring is locked in one case and left out in another): each state is said in words in its case, and the locked or left-out support is shown as such and not as carrying no load; a state no landed piece of work yet produces is reported as not yet examinable, and not passed.
- **VER-006** — Executable check (it saves the support table, for one support and for every support, through IF-19): it compares each file's rows, columns, values and units with the table as shown when it was saved.
- **VER-007** — Comparison with a named reference (the recorded results of DEL-02-01, in the set of axes each recorded value states, under `PRD/CON-01`'s test, and DEL-02-03's expected values for support loads in the support's own axes, under the criterion its set states), with an executable part: on a model with a member inclined to every model axis and a support whose own axes, as DEL-03-09 states them, differ from the model's, each force, moment and support load is read in both sets, the axes are named where read, and the two sets show different values; values in a set of axes that neither reference holds are listed as without a reference.
- **VER-008** — Executable check (it observes the sign statements and signs shown, on models built for it: a cantilever with a force and then a moment at its tip, each along a model axis; a closed pipe under internal pressure; and a member under a torque about its own axis; each solved again with the load reversed): for every kind MOD-04 declares, a statement of sign meaning covering what `PRD/REQ-046` lists for it is shown where it is read, the sign of each shown value is the one the statement gives for the known sense of the load, and reversing the load reverses it; a declared kind with no statement fails, and a stress part not yet declared is reported, not passed.
- **VER-009** — Executable check (it observes every row of every table of `PRD/REQ-040`'s list, and of each table this piece adds, on a solved model with two cases and a combination of each kind): each row names its case or combination, its node, member or support and place, and its section where it has one; its page names the solve and the model state; and each number from a combination says what it combined, with what factors and how.
- **VER-010** — Comparison with a named reference (DEL-02-04's expected values for the sums of `PRD/REQ-094`, subject (g), under the criterion its reference set states, the expected moments carried to the point the product states where the set states another), with an executable part in the real window through DEL-01-04's runner: on each model of subject (g), every solved case shows both sums, forces along the model's axes and moments about a stated point, each under its label; a solved case without them fails.
- **VER-011** — Executable check (DEL-07-01's reader checks, run unchanged at this piece's head, DEL-01-03's build-order check, and a search of the diff): what IF-04, IF-05 and IF-19 must hold still holds, and the panels are in files of their own with no change to the shell's files.
- **VER-012** — Executable check (a build of MOD-25 with none of P-37d's files present, and a search of the carried files for the standing and pressure-free branches, a proxy for their absence): the carried files build, and no such branch is found.
- **VER-013** — Executable check (this piece's own, observing Git history): `git log --follow` on each file this piece carries from P-37a reaches its location at `a47e75ffc9`; for the files of TBD-001 it reports them as waiting. It does not wait on DEL-01-06, which makes the same check for every carried part when the earlier version is retired.
- **VER-014** — Comparison with a named reference (the earlier version's recorded results, as DEL-02-01 records them for the bound set G1 to G3): it observes `PRD/CON-01`'s four clauses on every recorded case, read through the reader and tables as this piece leaves them, before and after the change, and each released result named singly.
- **VER-015** — Comparison with a named reference (every carried and new reference package and benchmark model on the list made before the change, DEL-02-02's, DEL-02-03's and DEL-02-04's, each under the criterion its set states): it observes each, run through its own accepted entry point, with every combination and envelope among them read through this piece's path.
- **VER-016** — Judgment by the independent reviewer of the pull request, who examines the diff against REQ-008 and CLM-003 and names any act that belongs to another piece of work or to TBD-001 or TBD-002.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is one place that says what a result means: sign meaning and axes declared once for each kind (IF-05) and shown from that declaration, and the support envelope formed by MOD-08's envelope rather than again. Less code is better, and so is adapting the carried support-load summary over writing a new one. This may never be gained by leaving a number shown without its axes, its sign meaning or its trace, or by any change to a value `PRD/CON-01` or the expected values hold.
- **AX-002** — Better is a table the engineer can hand on without rework: every support at once, every case and combination, the greatest and least with what gave each, in the axes the support designer needs. This may never be gained by a summary that ranks or judges results, or by any statement of compliance.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001 | REQ-001 | AC-001 | VER-001 | The tables are taken from `PRD/REQ-040`'s list, not from what the window shows, so a missing table fails. An order that differs from the rows sorted by the column, a filter that keeps a row not meeting it, or a search that misses a row holding the text, fails. What a filter or a search takes is not said by the sources, and the check accepts any filter the person can set. Where the carried results table's files land waits on TBD-001; the property does not. |
| OUT-001 | OBJ-001 | REQ-001 | AC-002 | VER-002 | A panel or row that ranks the largest values outside sorting, other than `PRD/REQ-045`'s greatest and least, fails review. |
| OUT-002 | OBJ-001 | REQ-002 | AC-003 | VER-003 | The supports come from the model, and the reference values from DEL-02-01's record, so a missing support or a wrong value or attribution fails. The model's extremes come from different cases, so an attribution to one case fails. Agreement shows consistency with the earlier version. For combinations the check cannot be examined until TBD-002 is settled, and is not passed meanwhile. |
| OUT-002 | OBJ-001 | REQ-002 | AC-004 | VER-004 | A table forming its own extremes that differ from IF-07's envelope fails. The control fails a statement shown when one case gives both components, and the first model fails a table that never shows it. |
| OUT-002 | OBJ-001 | REQ-002 | AC-005 | VER-005 | The states come from `PRD/REQ-023`'s list. A state not said in words, or a locked or left-out support shown as carrying no load, fails. A state not yet produced by a landed piece cannot be examined and is not passed. |
| OUT-002 | OBJ-001 | REQ-002 | AC-006 | VER-006 | A file whose rows, values or units differ from the table shown fails. |
| OUT-003 | OBJ-001 | REQ-003 | AC-007 | VER-007 | The member and support are set off every model axis, so model-axes values shown under a member or support label differ from the references and fail. Values with no reference are listed, and no criterion of agreement is supplied for them. How a support's own axes are fixed is undecided until DEL-03-09 states them. |
| OUT-003 | OBJ-001 | REQ-003 | AC-008 | VER-008 | The kinds come from MOD-04's declarations and the items from `PRD/REQ-046`. A fixed sign fails the reversed load. A sign that contradicts its statement fails. A missing statement fails. Signs only are compared, so no threshold is needed. |
| OUT-004 | OBJ-001, OBJ-006 | REQ-004 | AC-009 | VER-009 | Every row of every table is examined, not a sample. A row without its case, place, solve or model state, or a combined number without what it combined, fails. Whether "the inputs" asks for more is undecided, and this check examines only what either reading requires. |
| OUT-005 | OBJ-001 | REQ-005 | AC-010 | VER-010 | DEL-02-04's values are produced without product code. A sum missing for a solved case, a moment with no stated point, or a value differing from the set under its stated criterion fails. Where the set states no criterion, agreement is undecided and is not passed. Which point is used is undecided; the check carries the expected moments to the stated one. |
| OUT-006 | OBJ-001 | REQ-006, CLM-001 | AC-011 | VER-011 | DEL-07-01's checks run unchanged, so a reader that now parses a whole result, or a changed CSV, fails them. A change to the shell's files fails. |
| OUT-002 | OBJ-001 | REQ-006, CLM-002 | AC-012 | VER-012 | P-37d's files are absent, so a carried file that still needs them fails to build. The search is a proxy for the property. |
| OUT-002 | OBJ-001 | REQ-006, CLM-002 | AC-013 | VER-013 | The locations at `a47e75ffc9` come from the account (P-37a), not from the new structure. A file written afresh, with no history reaching its old location, fails. For the files of TBD-001 it cannot be examined until TBD-001 is settled, and is not passed meanwhile. |
| OUT-006 | OBJ-001 | REQ-007 | AC-014 | VER-014 | The reference is DEL-02-01's record for the bound set, read through this piece's path. Agreement shows consistency with the earlier version, not correctness. Requests outside the bound set are held to expected values alone, and a difference in them is not detected (R-1). |
| OUT-006 | OBJ-001 | REQ-007 | AC-015 | VER-015 | The list is made before the change, so a case the change breaks cannot be dropped as not yet solvable. A set missing from the list, or one failing its stated criterion, fails. Combinations of support loads have no independent values until TBD-002 is settled. |
| OUT-006 | OBJ-001 | REQ-008, CLM-003 | AC-016 | VER-016 | The owners come from decomposition sections 11 and 13 to 16 and the registers. A diff that writes another piece's act, or takes TBD-001's or TBD-002's, fails review. |
