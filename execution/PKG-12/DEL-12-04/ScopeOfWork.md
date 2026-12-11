---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-12-04
package_id: PKG-12
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-220, SOW-221, SOW-222]
package_objective_refs: [OBJ-010]
---

# Interface criteria and scoring

## Purpose and Objective Traceability

`docs/PRD.md` §7, "That it is fit to use", says how the product is known to
be fit to use: "The owner works a real system through activities A to E and
the report, and says yes or no. Before the owner is asked, two independent
reviewers score the interface from 1 (novice) to 5 (professional grade)
against one set of criteria written down before either scores, and each
criterion must reach 4 from both. The reviewers are two fresh agents on
different models, neither of which built the interface. The criteria are
written by an agent that did not build it, and are fixed in the repository
before either reviewer scores."

This piece of work does the part of that which is work: "Criteria for the
interface are written by an agent that did not build it and fixed in the
repository; two fresh agents on different models score against them; the
owner's trial of a real system is prepared" (`Deliverables.csv`, DEL-12-04).
The trial itself, and its yes or no, are the owner's: "The work is to make
that trial possible; the yes or no is the owner's" (`ScopeLedger.csv`,
SOW-222, notes). The verdict on the product is the owner's (`AGENTS.md`,
"The owner's"); this piece gives no agent that verdict.

The piece of work is DEL-12-04 in PKG-12, "Release and fitness for use", of
the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md). It is of
size S, in phase 5, "release", and its type is a test suite. It serves
OBJ-010, "The product is fit to use. Two fresh reviewer agents score every
interface criterion at 4 or more, against criteria fixed beforehand. Then the
owner works a real system through activities A to E and the report and says
yes" (section 4). OBJ-010's check is "Two scores of 4 or more on each
criterion, then the owner's trial", carried by "DEL-12-04; the owner"
(section 16).

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-220 | The one set of criteria for scoring the interface, written by an agent that did not build the interface and fixed in the repository before either reviewer scores. | OBJ-010 | `docs/PRD.md` §7 |
| SOW-221 | The two scorings, by fresh agents on different models, neither of which built the interface, each criterion scored from 1 to 5 and reaching 4 from both, before the owner is asked. | OBJ-010 | `docs/PRD.md` §7 |
| SOW-222 | The owner's trial made possible; the owner's working of a real system through activities A to E and the report, and the yes or no, stay the owner's. | OBJ-010 | `docs/PRD.md` §7; `docs/PRD.md` §3 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with these of this
piece's own:

- **The interface** is the product as the person works it, as `docs/PRD.md`
  §1 describes it ("Its interface is built for the engineer's judgment. It
  asks for what it needs where the thing is made, supplies nothing silently,
  and says plainly what it did"). It is not a published entry of section 14,
  which the decomposition also calls an Interface (`IF-nn`, section 3). It
  takes in at least the application window: the 3D view (MOD-23), the tables
  (MOD-24) and the window shell (MOD-25) with every panel added through
  IF-28, the conversation panel among them. How far beyond the window it
  reaches is not settled (below).
- **The pieces that build the window** are those section 15 lands in MOD-23,
  MOD-24 or MOD-25: DEL-03-10, DEL-05-05, DEL-06-01, DEL-06-02, DEL-06-03,
  DEL-07-01, DEL-07-02, DEL-07-03, DEL-08-01, DEL-08-02, DEL-09-01, DEL-09-02,
  DEL-09-03, DEL-09-04, DEL-10-02, DEL-10-03, DEL-10-04, DEL-10-05, DEL-10-06,
  DEL-10-08, DEL-10-10, DEL-11-03 and DEL-11-04 (`execution/PRODUCT_STRUCTURE.md`
  §15, Allocation).
- **The criteria** are the one set of criteria for scoring the interface
  (SOW-220), each scored on the scale from 1 (novice) to 5 (professional
  grade) (`docs/PRD.md` §7).
- **A piece of work that lands in the product** is one section 15 lands in
  any part of the product (`execution/PRODUCT_STRUCTURE.md` §15, Allocation,
  any row other than "none").
- **The writer** is the agent that writes the criteria. **A reviewer** is
  one of the two fresh agents that score the interface against them. A
  **fresh** agent is one started for that scoring with no context but its
  assignment: not a fork of another thread and not continued from one
  (`docs/PRD.md` §7, "fresh agents"). A thread that is a fork of, or
  continued from, another holds what that other held.
- **A record outside the agent's own account** is any record of how an
  agent was started, on which model, when, what it held and what it did,
  that the agent did not make about itself: the host's record of its thread,
  the assignment and choice of model made by the agent that started it, a
  provider's record of the model served, GitHub's records, or any other of
  the kind. The pull request quotes what it relies on and says where each
  record is kept. An agent's own account of itself does not alone show a
  condition. Where no such record can be read, the condition it would show
  is not shown: the criterion it bears on is neither passed nor failed on
  that account, and the point is taken to whoever integrates. No one kind
  of record is required.
- **A scoring** is one reviewer's scores of the interface against the
  criteria, as the reviewer returned it. **The build counted** and **the set
  counted** are the build of SWBPIPE and the commit of the criteria that the
  two reviewers' scorings name (AC-002, AC-006). A scoring is **of the
  build counted** where every file in every part's location
  (`execution/PRODUCT_STRUCTURE.md` §13, Locations) at the build it names is
  the same as at the build counted; any other is of another build.
- **The trial** is the owner working a real system through activities A to E
  and the report and saying yes or no (`docs/PRD.md` §7; §3). **The real
  system** is the owner's and private (section 7, NI-11).

Outputs:

- **OUT-001** — The criteria, fixed in the repository. Planned location: none named: `execution/PRODUCT_STRUCTURE.md` §13, Locations, names no place for them, and §15 has "none (criteria and scoring)". They are not in this folder, which holds only the scope of work and its needs (`AGENTS.md`, "How the work is organised"). Serves SOW-220.
- **OUT-002** — The two scorings, each against the criteria fixed before either began. Serves SOW-221.
- **OUT-003** — The trial's preparation: what makes it possible for the owner to work a real system through activities A to E and the report. Serves SOW-222.

Claims:

- **CLM-001** — Where the work lands. DEL-12-04 lands in no part of the product: "none (criteria and scoring)" (section 15, Allocation; `execution/PRODUCT_STRUCTURE.md` §15). It defines no published entry (section 14) and removes no departure from the order (section 13). No row of `EarlierVersionAccount.csv` names it, so it carries nothing of the earlier version, and no row of `ReferenceClassification.csv` names it. It changes none of the parts along which PRD/CON-01's comparison travels (`execution/PRODUCT_STRUCTURE.md`, "CON-01 travels with consequence"), so it does not carry that comparison and holds no expected value. It compares no solved result with an expected value, so PRD/CON-02's rule for agreement with expected values does not bear on it, and it sets no tolerance; a score is compared with the PRD's own bar of 4, not with an expected value. It is not a change to numerical meaning, reference data, persistence, permissions or export controls, nor a destructive operation (`AGENTS.md`, "Verification").
- **CLM-002** — When the work may start, and what it relies on. It is in phase 5 (section 10); the build starts on the owner's word (section 1). No order of section 15 names it. Section 16 orders one thing before it: "The final measurement is DEL-12-05, with everything in place, before the interface is scored (DEL-12-04)" ("What follows it", item 2). The sources say no more of when it may start. Its check is not cheap (section 16, DEL-12-04's row, "no") and is among the expensive checks, of which "the expensive run is made once at the end of the work, and a small model is used for every change" (section 19); the sources name no small model for this piece. It relies on the interface as the pieces that build it leave it, and, for the trial, on each activity working as the checks of OBJ-001 to OBJ-006 show it (section 16, "Each objective"). No piece of work declares a need on it (`python3 -m tools.deliverables --project . neighborhood DEL-12-04`). DEL-01-05's scans treat "the real system of the fitness trial" as a private input to be refused (DEL-01-05/AC-004).
- **CLM-003** — Who can hold the work. The writer and the two reviewers are agents started for the purpose; under `AGENTS.md` ("How agents are organised") a Type 2 agent "starts no agent", and "Agent 0 and a Type 1 may start a Type 1 in a new thread or delegate to Type 2 agents", so whoever starts them is Agent 0 or a Type 1. "Models and effort come from the owner's steering for the session, never from a file" (`AGENTS.md`), so this scope names no model; if the owner's steering gives no two different models, that goes to the owner.
- **CLM-004** — What neighbouring pieces own, which a builder might take for this piece's. Building the interface belongs to the pieces that land in its parts (section 15, Allocation); bringing a part a scoring finds below 4 up to 4 is given to no piece (TBD-001): the window shell and its extension point are `DEL-10-06`'s; the layout table `DEL-10-02`'s; the 3D view `DEL-10-03`'s; the shared selection and listing the model by kind `DEL-10-04`'s; entering cases and loads `DEL-10-05`'s and the thin path's load case and point load `DEL-10-10`'s; the window working from the native side `DEL-10-08`'s; the conversation panel `DEL-11-04`'s and the choice of harness `DEL-11-03`'s; each other panel added through IF-28 is the piece's that adds it, namely `DEL-03-10`, `DEL-05-05`, `DEL-06-01`, `DEL-06-02`, `DEL-06-03`, `DEL-07-01`, `DEL-07-02`, `DEL-07-03`, `DEL-08-01`, `DEL-08-02`, `DEL-09-01`, `DEL-09-02`, `DEL-09-03` and `DEL-09-04`. Section 7's final measurement is `DEL-12-05`'s; the signed and notarized application `DEL-12-01`'s; the user guide and its example models `DEL-12-02`'s; the notes on the theory `DEL-12-03`'s (`Deliverables.csv`). Showing each activity working from start to finish is carried as section 16 gives each objective: OBJ-001 by the integration owner `PKG-10`, OBJ-002 by `DEL-08-02`, OBJ-003 by `DEL-09-01` and `DEL-09-03`, OBJ-004 by `DEL-09-02` and `DEL-09-04`, OBJ-005 by `DEL-11-01` and `DEL-11-03`, OBJ-006 by `DEL-07-03`. The real-window runner is `DEL-01-04`'s and the repository scans `DEL-01-05`'s (section 16).
- **CLM-005** — What stays the owner's. The trial, the real system it is worked on (section 7, NI-11), and its yes or no (SOW-222, notes); "the verdict on the product", and acceptance (`AGENTS.md`, "The owner's"). "Completed work, checks, reviews and merges never imply acceptance" (`AGENTS.md`), so two scorings of 4 or more do not say the product is fit to use. The models the reviewers run on come from the owner's steering (CLM-003). Agent 0 holds the project with the owner (`AGENTS.md`, "How agents are organised") and brings the trial to the owner.

Not allocated by the decomposition:

- **TBD-001** — Bringing a part of the interface that a scoring finds below 4 up to 4. The decomposition gives the criteria and the scoring to this piece and the change that would raise a score to no piece of work. Section 15 says where each piece lands, not who answers for a finding made after it lands; each part has a steward, "the area of work that answers for what the part promises" (section 13), and no entry of section 14 promises a score. `AGENTS.md` has "Whoever owns a result owns its repair", but no scope of a piece that lands in the window holds a criterion on the interface's score: DEL-10-06's gives "the criteria and scores of the interface" to this piece (DEL-10-06/CLM-005). DEL-12-05's scope finds the same of a limit its measurement finds missed (DEL-12-05/TBD-001). It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give the act to a piece of work; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. Until then this piece changes no product code to raise a score, and a criterion scored below 4 stays unmet. Waiting on it, only where a criterion is scored below 4: AC-004, AC-005 and AC-010, with VER-005, VER-006 and VER-011.

Not settled by the sources, and stated here as such:

- How far "the interface" reaches beyond the window: whether it takes in
  the report's PDF, what the assistant does as seen through the conversation
  panel, or the native side's behaviour as the person meets it. DEL-07-03's
  scope, on whether the report's tables and type are proper, says "the
  interface criteria of DEL-12-04 come later" (its matrix, the row of
  DEL-07-03/AC-013). An agent that held one of the pieces that build the
  window fails AC-001 or AC-003 under either reading. An agent that held
  another piece of work that lands in the product is not judged here: AC-001
  or AC-003 is then stated as neither met nor failed, and the point goes to
  the owner, through Agent 0.
- What the criteria must cover, and how many there are. `docs/PRD.md` §7
  leaves them to the writer. This scope requires the PRD's conditions on
  who writes them, when they are fixed and how they are scored, and nothing
  of their content.
- Whether "fixed in the repository" means committed and pushed to
  `sgttomas/SWBPIPE` or merged to `main`. AC-002 passes either.
- Where the criteria and the scorings are kept. No location is named (OUT-001);
  `Deliverables.csv` names "criteria; two scorings; trial preparation" as the
  artifacts, and `AGENTS.md` ("What the repository keeps") keeps no run
  records. Each is kept where a reader of the repository or its pull requests
  can find it.
- Whether "different models" asks for models from different providers.
  AC-003 requires two identifiers that resolve to different models and
  records each provider, so either reading can be judged.
- Whether the writer may be one of the reviewers. AC-003 records whether it
  is.
- Whether, once a scoring finds a criterion below 4, the criteria may be
  written again; and whether a scoring beyond the two counted, of the build
  counted against the set counted, bears on "from both". AC-004 holds the
  two counted scorings to 4. A scoring of another build is kept with the
  build it was given to and does not bear on AC-004: `docs/PRD.md` §7 asks 4
  "from both" reviewers of the interface scored before the owner is asked.
  Where any scoring was made against another set (AC-002), or any scoring
  other than the two counted, of the build counted, gave a criterion below 4
  (AC-005), AC-002 or AC-004 is stated as neither met nor failed, and the
  point goes to the owner, through Agent 0.
- What the reviewers score the interface on (which models of piping, by
  what means) beyond the build each names (AC-006). A score that rests on
  nothing of the named build fails under either reading; one that rests on
  something other than the reviewer's own use of that build (its code, the
  guide, pictures of it) is stated as neither met nor failed, and the point
  goes to the owner, through Agent 0 (AC-013).
- What the preparation consists of beyond making the trial possible, and
  whether the build put before the owner must be the signed and notarized
  application of DEL-12-01.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The criteria are written by an agent that did not build the interface. Source: SOW-220; `docs/PRD.md` §7; `Deliverables.csv`, DEL-12-04.
- **REQ-002** — The criteria are one set, fixed in the repository before either reviewer scores, and both reviewers score against that set. Source: SOW-220; SOW-221; `docs/PRD.md` §7 ("one set of criteria written down before either scores"; "fixed in the repository before either reviewer scores"); section 16, DEL-12-04's row ("Criteria fixed in the repository before scoring").
- **REQ-003** — Two independent reviewers, fresh agents on different models, neither of which built the interface, score it. Source: SOW-221; `docs/PRD.md` §7; `Deliverables.csv`, DEL-12-04; OBJ-010.
- **REQ-004** — Each reviewer scores the interface against every criterion from 1 (novice) to 5 (professional grade), and each criterion reaches 4 from both. A scoring that does not reach it is reported as it is, not set aside. Source: SOW-221; `docs/PRD.md` §7; section 16, DEL-12-04's row ("two scores of 4 or more on each criterion"); OBJ-010; `AGENTS.md`, "How the work is organised" ("Never weaken its check, build around it or present an unmet criterion as passed").
- **REQ-005** — The interface is scored after DEL-12-05's final measurement, with everything in place. Source: section 16, "What follows it", item 2.
- **REQ-006** — The owner's trial is prepared: made possible, so that the owner can work a real system through activities A to E and the report; it is not put to the owner before REQ-004 holds; nothing of the real system enters the repository or a pull request. Source: SOW-222 and its notes; `docs/PRD.md` §7 ("Before the owner is asked"); `docs/PRD.md` §3 ("Each must work from start to finish"); section 7, NI-11; PRD/CON-05; OBJ-010's check (section 16, "then the owner's trial").
- **REQ-007** — Nothing this piece produces gives or states the owner's verdict: none of it says that the product is fit to use, accepted, or that the owner said yes. Source: SOW-222, notes; `AGENTS.md`, "The owner's"; CLM-005.
- **REQ-008** — DEL-12-04 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-004 belong to `DEL-10-06`, `DEL-10-02`, `DEL-10-03`, `DEL-10-04`, `DEL-10-05`, `DEL-10-10`, `DEL-10-08`, `DEL-11-04`, `DEL-11-03`, `DEL-03-10`, `DEL-05-05`, `DEL-06-01`, `DEL-06-02`, `DEL-06-03`, `DEL-07-01`, `DEL-07-02`, `DEL-07-03`, `DEL-08-01`, `DEL-08-02`, `DEL-09-01`, `DEL-09-02`, `DEL-09-03`, `DEL-09-04`, `DEL-12-05`, `DEL-12-01`, `DEL-12-02`, `DEL-12-03`, `PKG-10`, `DEL-11-01`, `DEL-01-04` and `DEL-01-05`; each is cited to its owner in CLM-004. Source: decomposition section 15, Allocation; section 16; `Deliverables.csv`.

- **AC-001** — The writer, counting every thread it was forked or continued from, held none of the pieces that build the window; the pull request names how it was started and every piece of work it held, shown by a record outside its own account (ontology), and quotes its assignment; where that assignment names or limits the criteria's content or number, the agent that wrote the assignment is held to this criterion as a writer too; where a writer held another piece of work that lands in the product, this criterion is stated as neither met nor failed and the point goes to the owner, through Agent 0. Source: REQ-001; `docs/PRD.md` §7 ("The criteria are written by an agent that did not build it").
- **AC-002** — Both scorings name the commit of `sgttomas/SWBPIPE` holding the criteria they scored against; the criteria at the two named commits are the same, file for file and byte for byte; each named commit was in `sgttomas/SWBPIPE` before either reviewer began scoring; the criteria the work lands are, file for file and byte for byte, those at that commit; and where any scoring made, as records outside the scorers' own accounts show (ontology), was against other criteria, this criterion is stated as neither met nor failed and the point goes to the owner, through Agent 0. Source: REQ-002; `docs/PRD.md` §7 ("one set of criteria written down before either scores").
- **AC-003** — The two reviewers are two fresh agents (ontology), on two models that resolve to different models, each reviewer's freshness, model identifier and provider shown by a record outside its own account (ontology); neither, counting every thread it was forked or continued from, held any of the pieces that build the window, and the pull request names every piece each held, if any, and whether either is the writer; neither was given the other's scores before returning its own; where a reviewer held another piece of work that lands in the product, this criterion is stated as neither met nor failed and the point goes to the owner, through Agent 0. Source: REQ-003; `docs/PRD.md` §7.
- **AC-004** — Each of the two counted scorings, of the build counted against the set counted, gives one score on the scale from 1 (novice) to 5 (professional grade) for every criterion of that set and no other, each 4 or more, kept as the reviewer returned it; a criterion scored below 4 stays unmet while TBD-001 is open. Source: REQ-004; `docs/PRD.md` §7 ("each criterion must reach 4 from both"); section 16, DEL-12-04's row; TBD-001.
- **AC-005** — Every scoring made of the interface against the criteria, by any agent started to score it, as records outside the scorers' own accounts show (ontology), is kept and reported with its scores and the build it was given to, whether or not each criterion reached 4; where any scoring other than the two counted, of the build counted (ontology), gave a criterion below 4, AC-004 is stated as neither met nor failed and the point goes to the owner, through Agent 0. Source: REQ-004; `AGENTS.md`, "How the work is organised" ("Never weaken its check, build around it or present an unmet criterion as passed"); TBD-001.
- **AC-006** — Each scoring names the build of SWBPIPE it scored, which is the commit DEL-12-05's final measurement names or a descendant of it, and that measurement had been made before either reviewer began scoring. Source: REQ-005; section 16, "What follows it", item 2 ("The final measurement is DEL-12-05, with everything in place, before the interface is scored").
- **AC-007** — On the build put before the owner, each of activities A to E and the report can be worked from start to finish. Source: REQ-006; SOW-222, notes ("make that trial possible"); `docs/PRD.md` §3; `docs/PRD.md` §7.
- **AC-008** — The preparation states, for each of activities A to E and the report, what the owner works it with: the build of SWBPIPE, and what of it the owner holds, the real system among it. Source: REQ-006; SOW-222; section 7, NI-11.
- **AC-009** — Nothing of the real system is in the repository, in any commit of the work, or in a pull request. Source: REQ-006; PRD/CON-05; section 7, NI-11; DEL-01-05/AC-004.
- **AC-010** — The owner is not asked for the trial before both counted scorings meet AC-004; where AC-002, AC-004 or AC-013 stands neither met nor failed, that point is put to the owner as such, not the trial. Source: REQ-006; `docs/PRD.md` §7 ("Before the owner is asked, two independent reviewers score the interface").
- **AC-011** — None of the criteria, the scorings, the preparation or the pull request says that the product is fit to use, accepted, or that the owner said yes, or treats the scorings as the owner's verdict. Source: REQ-007; `AGENTS.md`, "The owner's".
- **AC-012** — The work changes no file in any part's location (`execution/PRODUCT_STRUCTURE.md` §13, Locations), puts no criterion under `execution/`, and contains none of the acts CLM-004 gives to other pieces of work. Source: REQ-008; CLM-001; CLM-004; `AGENTS.md`, "How the work is organised".
- **AC-013** — Each score of each counted scoring states what the reviewer examined of the named build for that criterion and how; a score that rests on nothing of that build fails, and one that rests on anything other than the reviewer's own use of that build is stated as neither met nor failed and the point goes to the owner, through Agent 0. Source: REQ-004; `docs/PRD.md` §7 ("score the interface"); `docs/PRD.md` §1.

## Production and Verification Method — Praxeology

Choices that define the work:

- The criteria and the scorings are made by agents that did not build what
  they judge, as `docs/PRD.md` §7 sets out; that independence, and the
  owner's own trial, are what the evidence rests on. Nothing in this scope
  tests the content of the criteria (ontology, not settled).
- The criteria are fixed first, in the repository, and each scoring names
  the commit that holds them, so that the commit and the time it reached the
  repository show they existed before the scoring.
- What the repository cannot show (who built what, when an agent was
  started or began scoring, on which model) is shown by records outside the
  agent's own account (ontology), of whatever kind can be read, not by one
  kind required and not by an agent's account of itself.
- The two reviewers, the build they score and the set they score against
  are fixed before either scores; every other scoring made is kept, and a
  low one is taken to the owner, so no scoring can be replaced by choosing
  another.
- A score below 4 is a finding, taken to whoever integrates; raising it is
  given to no piece (TBD-001), and the work is not done until AC-004 holds.

- **VER-001** — Judgment by the independent reviewer of the pull request (reads the records outside the writer's own account (ontology), quoted in the pull request, of how the writer was started, of every thread it was forked or continued from and of every piece of work it held, and the writer's quoted assignment, against the pieces taken from `execution/PRODUCT_STRUCTURE.md` §15 and not from the record): a writer, or a thread it was forked or continued from, that held one of the pieces that build the window fails, as does an assignment that names or limits the criteria's content or number written by an agent that held one, or a quoted record that leaves out a thread another record shows; one that held another piece that lands in the product is reported as neither met nor failed; where no such record can be read, AC-001 is not shown and is neither passed nor failed.
- **VER-002** — Executable check (Git, on a clone of `sgttomas/SWBPIPE`): for every file the work lands as criteria, taken from the pull request's diff, and every criteria file named by any scoring made (AC-005), compares the blob at each commit those scorings name with each other and with the blob at the head the pull request merges; and confirms each named commit is fetchable from `sgttomas/SWBPIPE`; a criterion's text changed between the two counted scorings' commits, or after them before the merge, or a criteria file added at the head that no scoring names, fails, and any scoring made against a differing set is reported as neither met nor failed; with a control: the same comparison run on a copy with one word of one criterion changed at the head fails.
- **VER-003** — Judgment by the independent reviewer of the pull request (reads, from records outside the reviewers' own accounts (ontology), when each named commit reached `sgttomas/SWBPIPE`, such as GitHub's record of its push, and when each reviewer began scoring, such as its assignment or the start of its thread): a commit that reached the repository after either reviewer began scoring fails; where no record dates the two, AC-002's timing is not shown and is neither passed nor failed.
- **VER-004** — Judgment by the independent reviewer of the pull request (reads the records outside each reviewer's own account (ontology), quoted in the pull request, of how it was started, whether it is a fork or continued from another thread, and its model, and each reviewer's quoted assignment; resolves each model identifier, alias or suffix, to the model it names by the provider's own documentation): two identifiers that resolve to the same model, a reviewer that is a fork or continued from another thread, a reviewer that held, itself or through a thread it was forked from, any piece that builds the window (from `execution/PRODUCT_STRUCTURE.md` §15), or an assignment that carries the other reviewer's scores, fails; one that held another piece that lands in the product is reported as neither met nor failed; where no such record of a reviewer's start or model can be read, that part of AC-003 is not shown and is neither passed nor failed.
- **VER-005** — Comparison with a named reference (the criteria at the commit of the set counted, which give the population, applied to the two counted scorings as their reviewers returned them): each gives exactly one score from 1 to 5 for each criterion there, each 4 or more; a criterion with no score from either, a score outside the scale, a score below 4, or a score given against a criterion that is not in the set fails; with controls: a planted copy of a scoring with one criterion's score removed, and one with one score set to 3, each fail.
- **VER-006** — Judgment by the independent reviewer of the pull request (takes every scoring made of the interface against the criteria from records outside the scorers' own accounts (ontology), not from the scorings the pull request lists, and finds each kept with its scores and its build): a scoring missing, or reported other than as returned, fails; any scoring other than the two counted, of the build counted (ontology, compared by `git diff` of every part's location between the two builds), with a criterion below 4 is reported, with AC-004, as neither met nor failed, and one of another build is reported with its build and bears on nothing else; where no such record can be read, the report's completeness is not shown and AC-005 is neither passed nor failed.
- **VER-007** — Executable check (`git merge-base --is-ancestor` of the commit DEL-12-05's final measurement names against the build each scoring names) with judgment by the independent reviewer of the pull request (reads, from records outside the reviewers' own accounts (ontology), when DEL-12-05's final measurement was made, such as GitHub's record of the merge of its pull request, and when each reviewer began scoring): a scoring that names no build, a build that does not descend from the measured commit, or a reviewer that began scoring before that measurement was made, fails; where no record dates the two, that part is not shown and is neither passed nor failed.
- **VER-008** — Judgment by the independent reviewer of the pull request (takes the six from `docs/PRD.md` §3 and, for each of OBJ-001 to OBJ-006, the check section 16 gives it and the pieces that carry it, and reads that check's result on the build put before the owner): an activity whose objective check has not passed on that build fails.
- **VER-009** — Judgment by the independent reviewer of the pull request (reads the preparation against `docs/PRD.md` §3 for each of activities A to E and the report): an activity or the report with nothing stated, or a statement that leaves out what the activity needs that the owner holds, such as the real system, fails.
- **VER-010** — Executable check (DEL-01-05's repository scans, run by the hosted check `harness` on the pull request's head) with judgment by the independent reviewer of the pull request (reads every commit of the work and the pull request's text for anything of the real system, its files, names or values): a scan that fails, or anything of the real system found, fails.
- **VER-011** — Judgment by an agent other than the one that asks the owner for the trial (reads the record of when the owner was asked, wherever it is kept, against the counted scorings, when they were returned, and their result under VER-005): an ask made before both counted scorings met AC-004, or the trial put to the owner while AC-002, AC-004 or AC-013 stands neither met nor failed, fails; where no record dates the ask, AC-010 is not shown and is neither passed nor failed.
- **VER-012** — Judgment by the independent reviewer of the pull request (reads the criteria, the scorings, the preparation and the pull request's text for any statement that the product is fit to use or accepted, that the owner said yes, or that the scorings are the verdict): any such statement fails.
- **VER-013** — Executable check (`git diff --name-only` of the pull request against its base, compared with every part's location in `execution/PRODUCT_STRUCTURE.md` §13, Locations, and with `execution/`): a changed path under any part's location, or a criteria file under `execution/`, fails; with judgment by the independent reviewer of the pull request, who reads the diff against CLM-004 and names any act that belongs to another piece of work.
- **VER-014** — Judgment by the independent reviewer of the pull request (reads, for each score of each counted scoring, what the reviewer states it examined of the named build and how, and, where a record outside the reviewer's own account (ontology) of what it did can be read, checks the statement against it): a score that states nothing examined, rests on something of another build, or is contradicted by such a record, fails; one that rests on the build's code, the guide or pictures of it, and not on the reviewer's own use of the build, is reported as neither met nor failed.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is a judgment of the interface that rests more fully on what independent agents and the owner find in using it. That may never be gained by a writer or a reviewer that built the window, by criteria changed after a scoring against them began, by a scoring set aside or a score rounded up, or by treating scores as the owner's verdict.
- **AX-002** — Better is less: one file of criteria, scorings kept as returned, and Git and records outside each agent's own account as the evidence, rather than machinery built for scoring. That may never be gained by a check that takes its criteria, its scorings or its agents from the record the work makes of itself.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-010 | REQ-001, CLM-003 | AC-001 | VER-001 | The pieces come from section 15, and the writer's threads, with every thread it was forked or continued from, from records it did not make about itself, so a writer that built a panel, a fork of an integrator that built one, a writer told by such an agent what and how many criteria to write, or a quoted record that leaves out a thread, fails. A writer started fresh for the writing and shown so by any such record passes, whatever kind of record it is. A writer that built another part the person meets (the native side, the assistant's tools) is neither passed nor failed but taken to the owner, since the reach of "the interface" is not settled (ontology). Where no record can be read, this is not shown, which is not a failure of §7's condition. |
| OUT-001 | OBJ-010 | REQ-002 | AC-002 | VER-002, VER-003 | The files compared come from the landed diff and from every scoring made, so criteria edited between the two scorings, after them, or split into a file no scoring names, fail VER-002, whose control shows it can fail; criteria rewritten after a failing scoring and scored afresh are not passed but taken to the owner, since whether they may be rewritten is not settled. Criteria pasted into an assignment and committed after the scoring began fail VER-003; criteria pushed after a reviewer was assigned but before it began scoring pass, as §7 ("before either reviewer scores") allows. Passes whether "fixed" is read as pushed or as merged (ontology). |
| OUT-002 | OBJ-010 | REQ-003, CLM-003 | AC-003 | VER-004 | Freshness and models are read from records the reviewers did not make about themselves and resolved by the provider's documentation, so an alias and the identifier it resolves to, or one model with a context suffix, fail; a fork or a reviewer continued from earlier work fails, as does one given the other's scores. Two fresh reviewers on different models, shown by any such record (the host's, or the starting agent's assignment with its choice of model), pass. A reviewer that held another piece in the product is taken to the owner (ontology). Whether different providers are needed, and whether the writer may review, are not settled; both are recorded, not decided. Where no record can be read, this is not shown, not failed. |
| OUT-002 | OBJ-010 | REQ-004, TBD-001 | AC-004 | VER-005 | The criteria at the counted commit give the population, so a counted scoring that skips a criterion fails even if every score it gives is 4 or more; scores are read as returned, so a 3 rounded or summarised up fails. The planted controls show the comparison can fail. Whether a further scoring of the build counted bears on "from both" is not settled, so it is not held here to 4; a low one is taken to the owner by AC-005, and one of another build bears on nothing here. Where a criterion is below 4, raising it is TBD-001, and this is not passed meanwhile. |
| OUT-002 | OBJ-010 | REQ-004, TBD-001 | AC-005 | VER-006 | The scorings looked for come from records the scorers did not make about themselves, not from the pull request's list, so a low scoring left out of the report fails, and a low scoring by a third reviewer of the build counted, or of a build whose product files are the same as it (a commit that changes nothing in the product), is not passed but taken to the owner: whether such a scoring bears on the result is not settled (ontology), and no check decides it. A 3 given to an earlier build whose product files differ, followed by both counted reviewers' 4s and 5s on the changed build, passes, the 3 reported with its build. |
| OUT-002 | OBJ-010 | REQ-005, CLM-002 | AC-006 | VER-007 | The build each scoring names must descend from the commit DEL-12-05 measured, so a scoring of an older build, or of one before every piece had landed, fails even when the reviewer began after the measurement; times come from GitHub's records and records the reviewers did not make about themselves. |
| OUT-003 | OBJ-010 | REQ-006 | AC-007 | VER-008 | The six come from `docs/PRD.md` §3 and their checks from section 16, so a preparation for an activity that does not yet work, on that build, fails; a check run on an earlier build does not stand for the one put before the owner. Where part of an objective's check is the owner's and private (OBJ-003's run in CAEPIPE 15.10), the reviewer reads only that the owner reports it made, nothing of its content (`docs/PRD.md` §7). What the preparation holds beyond this is not settled (ontology). |
| OUT-003 | OBJ-010 | REQ-006, CLM-005 | AC-008 | VER-009 | The six come from `docs/PRD.md` §3, not from the preparation, so one that leaves an activity or the report out fails. Whether the owner can begin from it is the reviewer's reading, and the owner's in the trial. |
| OUT-003 | OBJ-010 | REQ-006, CLM-005 | AC-009 | VER-010 | DEL-01-05's scans refuse planted private input of this kind (DEL-01-05/AC-004); a real file the scans cannot recognise is found by the reader of every commit and the pull request's text. |
| OUT-003 | OBJ-010 | REQ-006, CLM-005, TBD-001 | AC-010 | VER-011 | Read by an agent other than the one that asks, so the owner asked for the trial while a criterion stands at 3 fails; preparation given to the owner early, with the ask made after both scorings met AC-004, passes, since §7 orders only the asking. A point standing neither met nor failed goes to the owner as that point, not as the trial. |
| OUT-002 | OBJ-010 | REQ-007, CLM-005 | AC-011 | VER-012 | A summary that calls the product fit to use, or a pull request that reads two passing scorings as acceptance, fails. The reviewer's reading establishes it; no test does. |
| OUT-001 | OBJ-010 | REQ-008, CLM-001, CLM-004 | AC-012 | VER-013 | The locations come from `execution/PRODUCT_STRUCTURE.md` §13, not from the diff, so a change that repairs a panel to raise its score fails VER-013; the owners come from section 15 and section 16. |
| OUT-002 | OBJ-010 | REQ-004 | AC-013 | VER-014 | What each score rests on is the reviewer's statement, checked against a record of what it did where one can be read, so a reviewer that names a build and scores from nothing, from another build, or against what such a record shows, fails; one that scores from the code, the guide or pictures of the build is taken to the owner, since by what means the interface is scored is not settled (ontology). |
