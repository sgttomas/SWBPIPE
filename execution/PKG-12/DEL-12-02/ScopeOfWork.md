---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-12-02
package_id: PKG-12
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-013, SOW-224]
package_objective_refs: [OBJ-011, OBJ-014]
---

# User guide

## Purpose and Objective Traceability

The first release is for the owner's own use, "as a signed and notarized
macOS application with a user guide and notes on the theory it implements"
(`docs/PRD.md` §9). This piece of work writes the user guide, and the example
models it works through: "A user guide takes an engineer through activities A
to E and the report on invented example models that say they are invented"
(`Deliverables.csv`, DEL-12-02). The activities are the product: "These five
activities are the product. Each must work from start to finish" (`docs/PRD.md`
§3). The guide is how an engineer other than the product's authors learns to
do them.

The piece of work is DEL-12-02 in PKG-12, "Release and fitness for use", of
the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 10, 15 and 16). It is in phase 5, release, and of
size M. It serves OBJ-014, "The first release is a signed and notarized macOS
application for macOS 15 or later on Apple silicon, with a user guide and
notes on its theory, built so that Windows is not made harder", whose check is
"A signed and notarized build on macOS 15; the guide and notes reviewed",
carried by DEL-12-01 to DEL-12-03 (section 16). It serves OBJ-011, "The
engineer stays responsible and informed. […] Nothing is taken from a published
standard. […] A rule outcome is the person's. Nothing claims code compliance"
(section 4), through its example models and its words.

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-013 | Any example model uses invented values and says so. | OBJ-011 | PRD/REQ-002 |
| SOW-224 | The first release has a user guide. | OBJ-014 | `docs/PRD.md` §9 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with these of this piece's
own:

- **The activities** are activities A to E and the report as `docs/PRD.md` §3
  states them: A, model and solve a system, in seven steps (enter the line;
  audit it; set up the cases; solve and read; change and solve again; size the
  hangers; hand off); B, check the engineer's own criteria; C, have the results
  checked independently; D, bring an existing model in; E, work with the
  assistant; and the report that follows from all of them. VER-001 writes out
  the items of each as section 3 gives them.
- **The guide** is the user guide this piece writes. It "takes an engineer
  through" the activities (`Deliverables.csv`): an engineer who follows it can
  do each of them in the application.
- **An example model** is a model the guide works through: each model file
  the guide gives the engineer to open, each file it gives for import in
  activity D (a CAEPIPE model batch file, MBF, and a PCF file), and any model
  the guide has the engineer build from values it gives in its text.
- **Engineering data** is what `docs/PRD.md` §4.1 (PRD/REQ-002) names: pipe
  dimensions, material properties, flexibility factors and stress
  intensification factors, and the other values the person enters
  (section 3, "engineering data").
- **Invented** means written for the purpose and taken from no published code
  or standard, no vendor catalogue and no real project, and from none of the
  owner's private files (PRD/REQ-002; PRD/CON-05; `docs/PRD.md` §7;
  `docs/IP_AND_DATA_BOUNDARY.md` §2, "invented example data with clear
  notices", and §3). An **invented file** of CAEPIPE's results is a results
  file whose every value is invented and none printed by CAEPIPE, as DEL-09-03's
  scope defines it.
- **The walkthrough** is the check section 16 gives this piece: "An agent that
  did not write it follows the guide through activities A to E on the example
  models" (it observes the "walkthrough"; it is not cheap).

Outputs:

- **OUT-001** — The user guide, at `product/docs/user-guide/`, "The user guide (DEL-12-02)" (`execution/PRODUCT_STRUCTURE.md`, Locations, outside the product and belonging to no part). Serves SOW-224.
- **OUT-002** — The example models, written again in the rebuilt product's format, invented and saying so, with any rule pack, results file or file for import the guide gives beside them (`Deliverables.csv`, DEL-12-02, anticipated artifacts "user guide; example models"; P-68). Serves SOW-013.

Claims:

- **CLM-001** — Where the work lands (section 15): DEL-12-02 lands in no part of the product, "none (documentation)". It defines no published entry (section 14), removes no departure from the order (section 13), and no order of section 15 names it. Its planned location is `product/docs/user-guide/` (`execution/PRODUCT_STRUCTURE.md`, Locations). `execution/PRODUCT_STRUCTURE.md` names no location for the example models (ontology, below).
- **CLM-002** — What the accepted account says, for the one row that names this piece: P-68 of `EarlierVersionAccount.csv`, "Invented example models", at `examples/models/invented/` at `a47e75ffc9`, disposition "written again" ("the old code is read for what it learned, and new code replaces it", section 11), "Re-authored", serving PRD/REQ-002 and PRD/REQ-053. At `a47e75ffc9` that folder holds two files, `fake_rule_pack_toy_model.json` and `mechanics_only_toy_span.json`. Nothing of this piece is moved or adapted, so no history is carried (PRD/CON-07 binds what is kept, and nothing is kept); the earlier files are not edited where they stand (PRD/CON-07), and their removal from `main` is `DEL-01-06`'s, which removes every path present at `a47e75ffc9` that is still on `main`.
- **CLM-003** — When the work may start, and what waits on it. It is in phase 5, release (`Deliverables.csv`; section 10). No order of section 15 names it, and the sources say no more of when it may start. The guide takes the engineer through capabilities that other pieces of work build in phases 2 to 4 (section 16, OBJ-001 to OBJ-006), and the report through `DEL-07-03`, whose scope names this piece among what waits on it. The walkthrough is "not cheap"; section 19 ("Expensive checks") says that "the expensive run is made once at the end of the work". What waits on this piece: OBJ-014's check, "the guide and notes reviewed" (section 16), and the first release, whose publishing is the owner's (`docs/PRD.md` §9). No piece set up so far declares a need on it (`python3 -m tools.deliverables --project . neighborhood DEL-12-02`).
- **CLM-004** — What neighbouring pieces own, which a builder might take for this piece's. Making each activity work in the product belongs to the pieces section 4 lists for OBJ-001 to OBJ-006, among them `DEL-10-02` (the layout table), `DEL-05-05` (the setup step), `DEL-10-05` (cases and loads in the window), `DEL-07-02` (result tables), `DEL-03-10` (hanger sizing), `DEL-08-01` and `DEL-08-02` (rule packs), `DEL-09-01`, `DEL-09-02`, `DEL-09-03` and `DEL-09-04` (exchange with CAEPIPE and PCF import), `DEL-11-01`, `DEL-11-03` and `DEL-11-04` (the assistant), and `DEL-07-03` (the report, and its statement that it is not a statement of code compliance). The example rule pack, and the search that shows no pack shipped reproduces a published code, are `DEL-08-02`'s (P-33). The invented MBF files, invented results files and invented PCF files those pieces' own checks use are `DEL-09-01`'s, `DEL-09-02`'s, `DEL-09-03`'s and `DEL-09-04`'s; the committed 1,000-node rack is `DEL-02-05`'s. The repository scans that refuse protected standards content, private data, an evaluation of CAEPIPE, text on how CAEPIPE performs or how closely the two agree, and compliance wording are `DEL-01-05`'s. Packaging the application is `DEL-12-01`'s; the notes on the theory are `DEL-12-03`'s; the interface criteria, their scoring and the preparation of the owner's trial are `DEL-12-04`'s; removing the earlier version's files is `DEL-01-06`'s. Publishing the release, credentials, and the owner's trial of a real system are the owner's (`AGENTS.md`, "The owner's"; `docs/PRD.md` §7 and §9).
- **CLM-005** — This piece carries no comparison under PRD/CON-01 (the kept solver's results against its recorded results): it lands in no part section 15 names among those the comparison travels with, and section 16 gives it none. It uses no reference package and computes no expected value, so no reference criterion or tolerance bears on it. A number the guide shows is the product's own output for an example model; agreement with it shows consistency with the build, not correctness.

Not settled by the sources, and stated here as such:

- Where the example models live in the new structure. `execution/PRODUCT_STRUCTURE.md` names `product/docs/user-guide/` for the guide and no location for the example models; they are not written at `examples/models/invented/` (CLM-002).
- Whether the guide and the example models are packaged inside the application, or accompany it. Packaging is `DEL-12-01`'s; `DEL-01-05`'s scope leaves open whether the user guide is shipped text in P-39a's sense.
- Where the person reads an example model's statement that its values are invented: in the window, in the report, or both. The criteria require only that the model, as the application opens it, holds it.
- Whether a model the engineer builds from values the guide gives must itself say that its values are invented, or whether the guide saying so where it gives them is enough. The criteria require the guide to say so there; they pass either reading.
- How the step taken in CAEPIPE itself in activity C ("solves it there", `docs/PRD.md` §3 C) is walked. It needs CAEPIPE 15.10, which the owner holds (`docs/PRD.md` §7); the walkthrough agent does not take it, and nothing of it is committed. The results file brought back in the walkthrough is an invented file.
- Activity E needs a model provider configured with the person's key in the operating system's keychain (PRD/REQ-073). Credentials are the owner's (`AGENTS.md`, "The owner's"); the walkthrough agent holds none. Until a provider is configured on the walkthrough's machine by the owner, activity E cannot be walked, and AC-001 is not passed.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The guide, at `product/docs/user-guide/`, takes an engineer through every activity, each item of it as `docs/PRD.md` §3 states it, in the application as built, so that an agent that did not write the guide can follow it through activities A to E and the report on the example models. Source: SOW-224; `docs/PRD.md` §3 and §9; `Deliverables.csv`, DEL-12-02; section 16, DEL-12-02's row and OBJ-014's row; `execution/PRODUCT_STRUCTURE.md`, Locations.
- **REQ-002** — The guide works on example models: each activity it takes the engineer through uses an example model, a file for import, a rule pack or a results file the guide gives. Source: `Deliverables.csv`, DEL-12-02 ("on invented example models"; anticipated artifacts "user guide; example models"); section 16 ("on the example models").
- **REQ-003** — Every value of every example model is invented, its engineering data included; none comes from a published code or standard, a vendor catalogue, a real project or one of the owner's private files (the PCF files from AutoCAD Plant 3D and the CAEPIPE results files the owner supplies, and the real system of the owner's trial). Every rule pack the guide uses has invented rules. Source: SOW-013; PRD/REQ-002 ("Example models use invented values"; "SWBPIPE takes no such value from a published standard"); PRD/REQ-053 ("Example packs use invented rules"); P-68 (serving PRD/REQ-002 and PRD/REQ-053); PRD/CON-05; `docs/PRD.md` §7; section 7, NI-05 and NI-11; `docs/IP_AND_DATA_BOUNDARY.md` §3.
- **REQ-004** — Every example model says that its values are invented: a model file holds the statement in the model, so that the model as the application opens it says so; a file for import holds it in the file; where the guide gives values in its text, it says there that they are invented. Source: SOW-013; PRD/REQ-002 ("and say so"); `Deliverables.csv`, DEL-12-02 ("invented example models that say they are invented"); `docs/IP_AND_DATA_BOUNDARY.md` §2.
- **REQ-005** — Every example model file other than a file for import opens in the application; each file for import imports in activity D. The example models are written again, as new files, in the rebuilt format; the earlier files at `examples/models/invented/` are read for what they learned and are not edited where they stand. Source: P-68 ("written again"); section 11 ("Written again"); PRD/CON-07 ("That code is not edited where it stands"); section 16 (the walkthrough "on the example models").
- **REQ-006** — The guide says nothing that claims code compliance for SWBPIPE, its results, its report or a rule outcome; it reproduces and interprets no published code or standard; it calls a rule's outcome within or exceeding the person's limit and the outcome of the person's rule pack, never pass or fail or compliance. Source: `docs/PRD.md` §2 ("it never says that it does"); `docs/PRD.md` §5 ("It does not ship, reproduce or interpret published codes and standards"); PRD/REQ-052; OBJ-011; section 3 ("rule outcome").
- **REQ-007** — The guide says nothing about how CAEPIPE performs or how closely it and SWBPIPE agree, and holds no result value printed by CAEPIPE, no difference between CAEPIPE's and SWBPIPE's results, and no screenshot of CAEPIPE. It may name CAEPIPE and state file-format facts. A results file the guide uses for activity C is an invented file, and the guide says that it is invented and does not present it as CAEPIPE's output. Source: PRD/REQ-062; PRD/CON-05; `docs/PRD.md` §7 ("Any comparison with CAEPIPE's results stays private"; invented files "can be committed"); `docs/IP_AND_DATA_BOUNDARY.md` §6.2; `AGENTS.md`, Boundaries.
- **REQ-008** — DEL-12-02 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-004 belong to `DEL-10-02`, `DEL-05-05`, `DEL-10-05`, `DEL-07-02`, `DEL-03-10`, `DEL-08-01`, `DEL-08-02`, `DEL-09-01`, `DEL-09-02`, `DEL-09-03`, `DEL-09-04`, `DEL-11-01`, `DEL-11-03`, `DEL-11-04`, `DEL-07-03`, `DEL-02-05`, `DEL-01-05`, `DEL-12-01`, `DEL-12-03`, `DEL-12-04` and `DEL-01-06`, and to the owner; each is cited to its owner in CLM-004. Where the walkthrough finds that the product does not do what an activity needs, that is a finding for the piece that owns the capability, not something the guide works around. Source: decomposition section 4 (the pieces of work of OBJ-001 to OBJ-006); section 15, Allocation; `Deliverables.csv`; `EarlierVersionAccount.csv`; `AGENTS.md`, How the work is organised ("Never weaken its check, build around it").

- **AC-001** — An agent that did not write the guide, given the guide, the example models and the application built at the work's head, follows the guide through every item of activities A to E and the report that VER-001 lists, and completes each with no miss; the only step not walked is the one taken in CAEPIPE itself. The guide is at `product/docs/user-guide/`. Verified by VER-001 and VER-002.
- **AC-002** — Every example model in VER-003's population says that its values are invented: each model file as the application at the work's head opens it, each file for import in the file; and where the guide gives values in its text, it says there that they are invented. Every example model file other than a file for import opens in the application. Verified by VER-003 and VER-004.
- **AC-003** — Every value of every example model, every value the guide gives for the engineer to enter, and every rule of every rule pack the guide uses is invented, and none comes from one of the owner's private files. Verified by VER-004.
- **AC-004** — The guide claims no code compliance, reproduces and interprets no published code or standard, and calls a rule's outcome within or exceeding the person's limit, never pass, fail or compliance. Verified by VER-005 and VER-006.
- **AC-005** — The guide says nothing about how CAEPIPE performs or how closely the two agree, holds no CAEPIPE result value, difference or screenshot, and presents any results file it uses as an invented file, not as CAEPIPE's output. Verified by VER-005 and VER-006.
- **AC-006** — The work contains none of the acts CLM-004 gives to others, changes no file of the product, and edits no file of the earlier version where it stands. Verified by VER-007.

## Production and Verification Method — Praxeology

Choices that define the product:

- The guide is checked by use, not by reading alone: an agent that did not write it follows it in the application (section 16). The items it must cover are written into VER-001 from `docs/PRD.md` §3, not taken from the guide's own contents, so a step the guide leaves out is a miss and not an absence.
- The walkthrough is made once, at the end of the work, on the application built at the head of the pull request that carries the guide, with every capability the activities use in place (section 19, "Expensive checks"; CLM-003). Its record goes in the pull request, as `AGENTS.md` ("Verification") asks of what the author ran; the repository keeps no run record (`AGENTS.md`, "What the repository keeps"). VER-003 is cheap and can run on every change that touches the example models.
- Activity C's step in CAEPIPE is not walked by the agent; the results file it brings back is an invented file (ontology). Activity E is walked on a machine where the owner has configured a model provider; the agent never holds a key (ontology).
- Whether a value is invented cannot be shown from the value: a made-up value that happens to equal a published table's entry, and a value copied from one, read alike. The reviewer's reading (VER-004) is the examination, and that limit stands.
- This piece changes no numerical meaning, reference data, persistence, permissions or export control, and performs no destructive operation (`AGENTS.md`, Verification); it carries no targeted regression check under that rule.

- **VER-001** — Judgment by the walkthrough agent, an agent that did not write the guide, given only the guide, the example models and the application built at the work's head, and given this list of items from `docs/PRD.md` §3 (not from the guide): A1 enter the line, by typing it row by row and by drawing it; A2 list what was entered by kind, and pass through the setup step; A3 define the operating conditions, the load cases and the combinations; A4 solve, read the results in a table sorted by a column to bring the largest first and on the 3D model, and go from a number to its place in the model; A5 change a support, solve again, and keep the change or undo it; A6 size the hangers; A7 give the support loads to whoever designs the supports; B write a rule pack, have it evaluated, and read where each result is within the limit and where it exceeds it; C export an example model to CAEPIPE's file format, bring a results file back, and see the two sets side by side; D import a CAEPIPE model and import the layout of a line from a PCF file, and continue working on each; E ask the assistant to do a part of the work, see each change as it is made, stop it, undo one change, and undo everything it did for one request, the file being saved by the engineer and not the assistant; the report, produced as a PDF with the parts the engineer chooses; for each item the agent records the guide's place it followed, what it did and what the application showed, and records as a miss each item the guide does not take it through, each place it needed anything beyond the guide, and each place where what the guide says the engineer will see differs from what the application shows (a number compared as displayed, by the same build, PRD/REQ-034); the step taken in CAEPIPE itself is not walked; the walkthrough passes only with no miss.
- **VER-002** — Judgment by the independent reviewer of the pull request: reads the walkthrough record against VER-001's list and the guide at the reviewed head, and confirms that every item of the list is in the record, that the guide's place recorded for each holds that step, that the walkthrough agent is not among the guide's authors as the pull request records them, that the build walked is the reviewed head's, and that no item is excused but the step taken in CAEPIPE itself; an item missing, excused or tied to a place that does not hold it fails.
- **VER-003** — Executable check (observes each example model as the application at the work's head opens it): the population is the union of every file under the guide's location and wherever the example models are kept, every file the guide names, and every file VER-001's record says the agent opened or imported, and a file named by the guide or the record that is not committed fails by name; each model file other than a file for import (an MBF or PCF file the guide gives for activity D, which VER-001 imports) is opened by the application's own reader and the statement that its values are invented is read from the opened model, and each file for import is read for the statement in the file; a model file that does not open, whatever its format, or a file that lacks the statement, fails by name; files of other kinds (a rule pack, a results file) are listed for VER-004; as a control, a copy of one model file with the statement removed from the model and placed only in a file beside it fails, and the committed file passes.
- **VER-004** — Judgment by the independent reviewer of the pull request: for every file VER-003 lists, every value the guide gives in its text for the engineer to enter, and every rule pack the guide uses, reads every value and rule (dimensions, material properties, flexibility factors, stress intensification factors, temperatures, pressures, loads, support data, limits and expressions) and confirms each is invented, none from a published code or standard, a vendor catalogue, a real project or the owner's private files, a value or set of values the reviewer recognises as a published table's entry not confirmed; and confirms that where the guide gives values in its text it says there that they are invented.
- **VER-005** — Executable check (observes the verdict of `DEL-01-05`'s repository scans, run by the hosted check `harness` on the change that adds the guide and the example files, a proxy that recognises only the forms those scans were built for, their own tests showing each refuses a planted item): the change passes them.
- **VER-006** — Judgment by the independent reviewer of the pull request: reads the whole guide, every page and every image, and names each place that claims code compliance, reproduces or interprets a published code or standard, calls a rule outcome pass, fail or compliance, holds a result value printed by CAEPIPE, a difference between CAEPIPE's and SWBPIPE's results or a screenshot of CAEPIPE, says how CAEPIPE performs or how closely the two agree, or presents a results file as CAEPIPE's output or without saying it is invented; any such place fails.
- **VER-007** — Judgment by the independent reviewer of the pull request: reads the pull request's diff against CLM-004 and names any act that belongs to another piece of work, any file it changes in the location of a part of the product (`execution/PRODUCT_STRUCTURE.md`, Locations), and any file present at `a47e75ffc9` it edits in place.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is a shorter guide, in the product's own words (`docs/PRD.md` §3; decomposition section 3), with the fewest example models that carry every activity, and no tool of its own beyond the application and the checks the project already has. That may never be gained by leaving out an item of the activities, by a step the engineer cannot follow from the guide alone, or by a value that is not invented.
- **AX-002** — Better is an example the engineer can tell at once is invented. That may never be traded for an example that is more like a real plant.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-014 | REQ-001, REQ-002, CLM-001, CLM-003 | AC-001 | VER-001, VER-002 | The list of items is written from `docs/PRD.md` §3 into VER-001, so a guide that leaves out a step (hanger sizing, the PCF import, undoing one request) is a miss, not an absence. An agent that improvises past a gap records a miss; one that already knows the product is excluded by its not having written the guide and by VER-002's reading of the record. A guide that describes what the build does not do fails where the application shows otherwise. A record that excuses an item, or ties it to a place that does not hold it, fails VER-002. Activity E is not passed until a provider is configured by the owner (ontology). |
| OUT-002 | OBJ-011 | REQ-004, REQ-005 | AC-002 | VER-003, VER-004 | The population comes from the guide, the record of what was opened and the files committed, so a model the guide uses outside the examples' location, or one opened but not named, is in it. A statement kept only in a file beside the model fails the control; a model in the earlier format, or one the application cannot read, does not open and fails, and no format exempts a model file from being opened; only a file the guide gives for import in activity D is read in the file instead, and VER-001 imports it. Where the person reads the statement is undecided (ontology); the check reads it from the opened model, which either reading passes. Values given in the guide's text are read by VER-004. |
| OUT-002 | OBJ-011 | REQ-003 | AC-003 | VER-004 | A value taken from a standard's table, a vendor catalogue or a real project, or a file of the owner's, fails where the reviewer recognises it. A made-up value equal to a published entry cannot be told from a copied one by reading; that limit is stated (praxeology). Rule packs the guide brings are read; `DEL-08-02`'s example pack is also judged in its own piece. |
| OUT-001 | OBJ-011 | REQ-006 | AC-004 | VER-005, VER-006 | The scans fail a guide holding the forms `DEL-01-05` refuses; the reviewer's reading of the whole guide, images included, reaches wording the scans do not, such as a rule outcome called a pass, or a sentence interpreting a code. A guide checked only by the scans, or only in part, does not pass. |
| OUT-001 | OBJ-011 | REQ-007 | AC-005 | VER-005, VER-006 | The scans fail planted forms of agreement and performance text; the reviewer fails a side-by-side presented as CAEPIPE's output, an unlabelled results file, or a screenshot of CAEPIPE, which the scans may not recognise. |
| OUT-002 | OBJ-011 | REQ-008, CLM-002, CLM-004, CLM-005 | AC-006 | VER-007 | The owners come from section 4, section 15, `Deliverables.csv` and `EarlierVersionAccount.csv`. A change to the product made to fit the guide, or new example files written over `examples/models/invented/`, is named by the reviewer and fails. The reviewer's reading establishes the boundary; no test does. |
