---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-08-02
package_id: PKG-08
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-116, SOW-120, SOW-125, SOW-226, SOW-124]
package_objective_refs: [OBJ-002, OBJ-011]
---

# Rule packs as files

## Purpose and Objective Traceability

The person writes their own rule pack: named limits, the data they need, and
expressions that test results against them. They save it as a file of its own
that they control, and use it again in any project, as they do a library
(`docs/PRD.md` §4.6, PRD/REQ-050; §4.1, PRD/REQ-009). For each outcome a rule
pack gave, the project records its exact source file or draft and the version that gave
it (`docs/PRD.md` §4.9, PRD/REQ-080). SWBPIPE ships no rule pack that
reproduces a published code or standard, and any example pack uses invented
rules (PRD/REQ-053; `docs/PRD.md` §5).

This piece of work serves two objectives (decomposition §4). OBJ-002:
activity B works from start to finish: the person, or the assistant, writes a
rule pack, SWBPIPE evaluates it, and it shows where each result is within the
person's limit and where it exceeds it. This piece carries OBJ-002's check
(decomposition §16). OBJ-011: the engineer stays responsible and informed;
nothing is taken from a published standard, a rule outcome is the person's,
and nothing claims code compliance. It lies in the area of work PKG-08, the
engineer's own rules, and is in phase 4, capability (`Deliverables.csv`;
decomposition §10).

| Scope item | What it asks | This piece contributes | Objective |
|---|---|---|---|
| SOW-116 | The person can write, save and reuse a rule pack: named limits, the data they need, and expressions that test results against them. The results a rule can test include the stress parts and the other results. | The rule pack file, its editor, and a pack able to name every kind of result as the data a rule tests. The expression language and its evaluation are DEL-08-01's | OBJ-002 |
| SOW-120 | A rule pack is a file the person controls and can use in any project, as a library is. | The rule pack file (IF-13), opened and saved by the person, used in another project | OBJ-002 |
| SOW-125 | Any example rule pack uses invented rules. | The example pack, rewritten with invented rules | OBJ-011 |
| SOW-226 | Libraries and rule packs are files of their own, and for each value taken from a library and each outcome a rule pack gave, the project records which file it came from and which version of it. | The rule pack half: each outcome identifies the actual saved or draft version and its source file where one exists. Libraries are DEL-06-03's, which shares this item; keeping the record in the project file is DEL-06-01's (CLM-003) | OBJ-002, OBJ-011 |
| SOW-124 | SWBPIPE does not ship, reproduce or interpret a published code or standard, and ships no rule pack that reproduces one. | No shipped pack reproduces a published code, shown by a search of every pack the repository holds; nothing this piece adds reproduces or interprets one. The repository scans that refuse protected standards content in any file are DEL-01-05's | OBJ-011 |

## Deliverable Definition — Ontology

Words, as the PRD and the decomposition use them (decomposition §3; each
word's source is beside it):

- A **rule pack** is the person's own rules: named limits, the data they
  need, and expressions that test results. It is a file the person controls
  (PRD/REQ-050).
- A **rule** tests results against the pack's limits by an expression, and
  says which cases and combinations it applies to, by name or by category
  (PRD/REQ-050; PRD/REQ-014).
- A **category** is a label the person gives a case or combination. SWBPIPE
  attaches no check or limit to it (PRD/REQ-014; DL-11).
- A **rule outcome** reads as within or exceeding the person's limit, never
  "pass", "fail" or compliance (PRD/REQ-052).
- The **results a rule can test** include the stress parts PRD/REQ-044 lists
  "with the other results" (PRD/REQ-044; SOW-116). Those PRD/REQ-040 names
  are displacements and rotations, forces and moments in every member,
  stresses, and the load on every support. Whether "the other results" reach
  further, to support states or the totals of PRD/REQ-094, the sources do not
  say.
- A **project** is the file the person saves, which holds the model (section
  14, IF-15: "The model file, then the project file"; DEL-06-01 changes it to
  the project file in phase 4).
- A **version** identifies the actual content even when names and version
  labels coincide. Distinguish the saved source file, an unsaved edit to
  that source and a draft that never had a file (IF-12 and IF-13).
- A **file the person controls** is, from the sources, a file of its own,
  outside the project file (PRD/REQ-080), which the person opens and saves:
  acts on files stay with the person (PRD/REQ-076). The sources say no more.

- **OUT-001** — The rule pack file and its reader and writer: the stored format IF-13 in MOD-12, rules, at the planned code location `product/crates/rules/` (`execution/PRODUCT_STRUCTURE.md`, Locations). Adapted from P-31c of `EarlierVersionAccount.csv`. Serves SOW-116, SOW-120 and SOW-226. MOD-19 in `product/app/` declares and performs open and save through IF-29 for the person only.
- **OUT-002** — The rule pack editor and run panels, added to the window through IF-28, adding a panel to the window, at the planned code location `product/window/shell/`. Adapted from P-32. Serves SOW-116, SOW-120 and SOW-226.
- **OUT-003** — The example rule pack, rewritten in the new format with invented rules and a power or a root, and the expression cases, moved. From P-33. Serves SOW-124 and SOW-125.
- **OUT-004** — The tests: the format's round trip, evaluation of one file on two models, the record of file and version, the search for every rule pack the repository holds, and the real-window step files for activity B in this piece's own folder, `product/checks/real-window/steps/DEL-08-02/`, each naming the PRD requirements it shows. Serves SOW-116, SOW-120, SOW-124, SOW-125 and SOW-226.

Where it lands, and what it rests on:

- **CLM-001** — Where the work lands (section 15, Allocation, kept current in `execution/PRODUCT_STRUCTURE.md`): "MOD-12 changes, defines IF-13; MOD-19 adds (through IF-29); MOD-25 adds (through IF-28)". MOD-12, rules, "Evaluates the person's rule packs on results and model data, reading nothing else and changing nothing"; it hides "The rule language and the pack format", its steward is PKG-08, and section 13 marks it high consequence. MOD-25 is the window shell. This piece defines one published entry (section 14): IF-13, the rule pack file, a stored format, which must hold "A file the person controls. Identify the actual content version even when labels coincide", and may change "free; versioned from the first release". It removes no departure (section 13). It rests on:
  - IF-12, the rule language and its evaluation, defined by DEL-08-01 (phase 4), which must hold "Reads only results and the data the pack names; changes nothing; within or exceeding, never pass or fail";
  - IF-28, adding a panel to the window, defined by DEL-10-06 (phase 2);
  - IF-29, the one capability list, defined by DEL-10-01 (phase 2), from which the window's commands and the assistant's tools are served and in which "file acts are declared for the person only" (`Deliverables.csv`, DEL-10-01);
  - IF-04 and IF-05, the result records and the declaration of each kind of result, defined by DEL-07-01 (phase 2);
  - IF-15, the model file and then the project file (DEL-06-04, phase 2; DEL-06-01, phase 4); AC-008 saves, moves and reopens a project holding rule outcomes, so it rests on DEL-06-01 having changed IF-15 to the project file, which must hold that it "Reopens to the same model and results" and holds what PRD/REQ-080 says (section 14, IF-15);
  - the real-window runner of DEL-01-04 (phase 2), to which "each capability adds its own step file" (section 15), each step file naming the requirements it shows; the runner drives the product's window through the hook the native side (DEL-10-01) carries into the product, the window shell's check (DEL-10-06) being the first real-window step on it, and its scripted client is the one DEL-11-01 points at the real tool endpoint (`Deliverables.csv`, DEL-01-04, DEL-10-01 and DEL-10-06; DL-50).

  In MOD-12, DEL-08-01 precedes this piece (§15). Its working pack, pure evaluation and unchanged P-31c move are prerequisites. DEL-01-06 checks history through both moves and adaptations. DEL-06-01/AC-001 tests records directly. AC-008 here proves actual outcome provenance through project save, move and reopen when both pieces are available.
- **CLM-002** — Adapt P-31c after DEL-08-01’s move. Move P-32 and P-33 with history and adapt them in the new structure (§11, `EarlierVersionAccount.csv`).
  - P-31c, rule pack document and lifecycle, at `core/rules/rule_pack_document/`, `core/rules/rule_pack_lifecycle/` and `schemas/rule_pack.schema.yaml`. Keep the numbers of limits and DEL-08-01’s case selection. Remove privacy and quarantine classes when making the pack a file. At `a47e75ffc9` these include `PrivacyClass` and `Quarantined` in `rule_pack_lifecycle/src/lib.rs:59-66` and `map_privacy_class` in `rule_pack_document/src/lib.rs:864-873`.
  - P-32, rule pack editor and run panels, at `apps/desktop/src/features/rule-packs/`, `apps/desktop/src/features/rule-check/`, `apps/desktop/src/services/rulePackService.ts` and `apps/desktop/src/services/ruleCheckService.ts`. What changes: "The person opens and saves a pack file; outcomes read within or exceeding". At `a47e75ffc9`, `aggregateLabel` in `apps/desktop/src/features/rule-check/RuleCheckRunPanel.tsx:1171-1181` returns "USER_RULE_CHECKED (pass)" and "USER_RULE_FAILED (fail)".
    The panel also showed which result rows a rule's selector matches before the pack is run. DEL-08-01 did not carry that preview with P-31d. It is recovered from `apps/desktop/src-tauri/src/rule_solver_selection.rs` at `a47e75ffc9` (`parse_preview_queries` and what follows it), with its command `preview_rule_solver_rows` in `apps/desktop/src-tauri/src/lib.rs` at the same commit. This piece gives the person that preview again, through DEL-08-01's selection.
  - P-33, example rule pack and expression cases, at `examples/rule_packs/` (one file, `invented_demo.yaml`) and `fixtures/rule_expressions/`. What changes: "Expression cases moved; the example pack rewritten in the new format, invented, with a power or root."

  At `a47e75ffc9` the window saves and opens a pack through the native commands `save_local_rule_pack` and `open_local_rule_pack` (`apps/desktop/src-tauri/src/lib.rs:5312-5384`), which keep it as a row of the table `local_rule_packs` in the application's own SQLite store under its local data folder, keyed by a project identifier and the pack's identifier (`lib.rs:598-612`, `854-861`; `upsert_rule_pack`, `lib.rs:4080-4110`). Those commands are not among the locations of P-31c, P-32 or P-33.
- **CLM-003** — What neighbouring pieces own, which a builder might take for this piece's:
  - `DEL-08-01`: the rule language and its evaluation (IF-12), with evaluating rules as a capability on the one capability list and the expression cases its evaluator's tests run, those for powers and roots with units among them (section 16): unit-aware expressions with powers and roots, conditions, minimum and maximum, interpolation and table lookup; a rule choosing its cases by name or category when evaluated; reading only results and the named data and changing nothing; reporting an outcome only when every value is present, as within or exceeding, under the pack's name; working-pack capabilities, attributed edits and history, moving P-31a, P-31b, P-31c and P-31d; the stress and ratio table (P-37c); restoring the rules half of the records' validator's vocabulary test (D-9) (`Deliverables.csv`; section 13; `EarlierVersionAccount.csv`).
  - `DEL-06-01`: the project file, which keeps through save, move and reopen "the file and version behind a library value and a rule outcome" (section 16). It asks for missing files (DEL-06-01/AC-024).
  - `DEL-06-03`: library files, and the record of which library file and version a value came from (`Deliverables.csv`; SOW-226).
  - `DEL-06-02`: recovery of all acknowledged work, protection of new names and prior backup for any future replacement, including pack files (SOW-167).
  - `DEL-10-01`: the one capability list (IF-29), with file acts declared for the person only.
  - `DEL-10-06`: the window shell and its extension point (IF-28).
  - `DEL-11-01`: the assistant's tools, served from the capability list; they reach only what is open and make no file.
  - `DEL-07-01` and `DEL-03-08`: the result records and the declaration of each kind of result (IF-04, IF-05), and all the stress parts.
  - `DEL-07-03`: the report, the rule outcomes in it among its content.
  - `DEL-01-05`: the repository scans that refuse protected standards content in any file.
  - `DEL-01-06`: removing what is left of the earlier version, and the history check over every carried part.
  - `DEL-01-04`: the real-window runner and its scripted client.

  Sources: `Deliverables.csv`; decomposition §13 to §16; `EarlierVersionAccount.csv`.
- **CLM-004** — Evaluate through IF-12 and compare the outcome against the rule and actual reader values, with no new tolerance. This format work releases no result. Any change affecting solved values, states or their interpretation carries both comparisons under §15.

Settled by HELP_HUMAN on 23 December 2026, as a detail the sources leave open
(`AGENTS.md`, "The owner's"):

- **When outcomes are recorded.** The project records a run when the person or
  the assistant explicitly runs a pack on a solve. A run holds every outcome of
  that evaluation, and every evaluation without one. Evaluating a draft while
  it is edited shows its outcomes and records nothing. The same pack content
  from the same saved or draft source, on the same solve, with the same library
  values from the same sources, is the same run and is recorded once. If
  another version of SWBPIPE gives other outcomes, that is another run, and each
  names the version that gave it. A reason, a converted number and a warning
  count as part of the outcome, not only within or exceeding. A saved
  source is known by the pack's name, its file name, its version label and its
  content. A draft is known by the pack's name, its version label, its content
  and the file it was opened from, if any. Sources that differ in any of these
  remain distinct, and so do a draft and a saved source, even when their
  content is identical. Copies that agree in all of these are one source,
  wherever they are kept. The project records file names and no folder, because
  it can be sent to others and a folder often names a person. A report or an
  export uses only a recorded run, so that what was printed can always be found
  again in the project. The reason is that a draft may be evaluated many times,
  and a recorded run can never be removed.

Not settled by the sources, and stated here as such:

- Whether the rest of a rule pack file that is partly unreadable can be used.
  Decomposition section 5, S-02, says only that what cannot be read is listed
  by name (REQ-010).
- Whether the results a rule can test reach beyond those PRD/REQ-040 and
  PRD/REQ-044 name (above). AC-003 covers those two lists.
- Where the example rule pack lives in the new structure. `execution/PRODUCT_STRUCTURE.md` names no location for it. The expression cases are tests of the rules, and "A part's tests live with the part" (Locations), so they go to `product/crates/rules/`.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The person can write a rule pack, save it and reuse it. A pack holds named limits, each with its number and its unit; the data its rules need; the expressions that test results against them; and, for each rule, the cases and combinations it applies to, chosen by name or by category. Saving a pack and reading it back gives the same pack. Refuse an occupied name, require Save As to a new name and place the identified version exclusively. Apply DEL-06-02's guard when available, including the prior backup for any future safe replacement. Source: SOW-116; PRD/REQ-050; PRD/REQ-005. P-31c and IF-12 supply the document and case selection.
- **REQ-002** — A rule pack is a file of its own, which the person controls, outside the project file, and the person can use it in any project, as a library is. Source: SOW-120; SOW-226; PRD/REQ-050; PRD/REQ-009; PRD/REQ-080; IF-13 (section 14); P-32 ("The person opens and saves a pack file").
- **REQ-003** — The results a rule can test include the stress parts and the other results: a pack can name, as the data a rule tests, every kind of result that PRD/REQ-040 and PRD/REQ-044 name. Source: SOW-116; PRD/REQ-044 ("These, with the other results, are what a rule pack can test"); PRD/REQ-040.
- **REQ-004** — Each outcome identifies its exact saved or draft source and file where one exists. Changing the file or saving a draft must never relabel an earlier outcome. Outcomes are recorded by run, as settled above. Demonstrate this through DEL-06-01's project save, move and reopen (SOW-226, PRD/REQ-080 and §12).
- **REQ-005** — The run panels show each rule outcome as within or exceeding the person's limit, labelled as the outcome of the person's rule pack by its name, and never as pass or fail or as compliance with a code. A rule missing a value it needs is shown with no outcome. Source: P-32 ("outcomes read within or exceeding"); PRD/REQ-052; PRD/REQ-051; IF-12 (section 14); OBJ-011.
- **REQ-006** — SWBPIPE ships no rule pack that reproduces a published code or standard, and nothing this piece adds reproduces or interprets one. Any example rule pack uses invented rules. The example pack is rewritten in the new format, invented, with a power or a root. Source: SOW-124; SOW-125; PRD/REQ-053; `docs/PRD.md` §5 ("It does not ship, reproduce or interpret published codes and standards"); P-33; section 16, DEL-08-02's row.
- **REQ-007** — The parts this piece carries are moved into the new structure with their history and changed only there: P-32 and P-33, preserving the earlier move of P-31c (CLM-002). The privacy and quarantine classes go. The expression cases are moved. Source: PRD/CON-07; PRD/CON-10; section 11 ("Adapted: moved with its history, then changed as the row says"); `EarlierVersionAccount.csv`, P-32 and P-33, preserving the earlier move of P-31c; DEL-01-06's need on this piece.
- **REQ-008** — Demonstrate activity B in the real window. Either actor writes and evaluates the working pack through DEL-08-01. Declare open and save once through IF-29 in MOD-19 for the person alone. The person saves, opens in another project and can reuse the pack by category. Show where each result is within or exceeds the limit. Name each demonstrated PRD requirement and IN item and show that a false observation fails the step (OBJ-002, §16, PRD/REQ-070 and PRD/REQ-076).
- **REQ-009** — DEL-08-02 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-003 belong to `DEL-08-01`, `DEL-06-01`, `DEL-06-03`, `DEL-06-02`, `DEL-10-01`, `DEL-10-06`, `DEL-11-01`, `DEL-07-01`, `DEL-03-08`, `DEL-07-03`, `DEL-01-05`, `DEL-01-06` and `DEL-01-04`; each is cited to its owner in CLM-003. Source: decomposition section 15, Allocation; `Deliverables.csv`; `EarlierVersionAccount.csv`.
- **REQ-010** — When a rule pack file is read, what in it cannot be read is listed by name, and nothing is supplied in its place. Opening the file is the person's act under IF-29. Source: decomposition section 5, S-02 ("Files from outside (MBF, CAEPIPE results, PCF, libraries, rule packs): what cannot be read is listed by name"); PRD/REQ-003 ("Nothing is supplied silently"); PRD/REQ-076.

- **AC-001** — A rule pack written by a test, holding at least two named limits with numbers in different units, at least one of them a number that a shortened decimal form does not give back exactly (such as the binary64 value nearest one third), the data its rules need, at least two rules with expressions, one rule choosing cases by name and one by category, is saved to a file and read back by a fresh reader; every limit's name, number and unit, every datum, every expression and every rule's choice of cases read back equals the pack as the test wrote it, each number exactly. Verified by VER-001.
- **AC-002** — One rule pack file is evaluated on two models whose cases have different names, each with cases of the category a rule chooses and a case of another category, and each with a case of the name the other rule chooses: in each model the category rule gives an outcome for exactly the cases of its category and the name rule for exactly the case of its name, and each outcome is within or exceeding as the result value and the limit determine. Verified by VER-002.
- **AC-003** — For every kind of result that PRD/REQ-040 and PRD/REQ-044 name, a pack naming it as the data a rule tests is saved, read back and evaluated on a model that gives that kind, with the outcome the result value of that kind and the limit determine, and not the outcome another kind's value at the same place would give. Verified by VER-003.
- **AC-004** — Each outcome from a saved source names the rule pack file and the version of it that gave the outcome: outcomes from a pack file before and after it is changed to a new version name the same file and the two different versions, each the one that gave it; an outcome from a second file holding a pack of the same name names that second file. An unsaved edit is identified as a draft even with the same labels as the disk version, and a new draft has no invented file. Evaluating a draft while it is edited records nothing in the project. Running it on a solve records one run. Repeating that run with its content, solve, library values and sources unchanged adds none. Verified by VER-004.
- **AC-005** — The run panels show, for each rule of a pack evaluated on a model, an outcome that reads, as shown, as within or as exceeding the limit, whichever the result value and the limit determine, labelled with the pack's name and with no other outcome word or symbol beside it, and show no outcome for a rule missing a value it needs; no text the editor and the run panels can show, whether held as written text or built while running, reads as pass, fail or compliance with a code. Verified by VER-005 and VER-006.
- **AC-006** — Every rule pack the repository holds is found, the example pack among them, and each uses invented rules that reproduce no published code or standard; nothing this piece adds reproduces or interprets one. Verified by VER-007 and VER-008.
- **AC-007** — The example rule pack is read by the new format's reader and holds at least one expression with a power or a root. Verified by VER-009.
- **AC-008** — In the real window the person writes a rule pack in the editor with a rule choosing cases by category, saves it as a file of its own, outside the project file, and, with the first project's file moved away, opens it in a second project whose cases of that category have other names; evaluated there, each outcome shown reads within or exceeding as the result value and the limit determine, under the pack's name, and names the file and its version; the person then saves the second project, moves its file to another folder, moves the pack file away, quits SWBPIPE, and reopens the moved project in a fresh start of SWBPIPE with its own data folder empty, and the project shows for those outcomes the same file and version as before the save. Require the same distinction between saved and draft versions after reopening offline and the missing-file prompt. Run the pack test first, repeating with the project file once available. Verified by VER-010.
- **AC-009** — The scripted client, through the assistant's tool path, writes a rule pack; the person saves it as a file; evaluated, it gives outcomes within or exceeding as the result values and the limits determine. Neither open nor save is offered to the assistant. Direct calls are refused with no file or session change. Verified by VER-011.
- **AC-010** — Every location the account gives P-31c, P-32 and P-33 at `a47e75ffc9` is reached by the history of a file in the new structure, and no file at those locations is changed in place. Verified by VER-012.
- **AC-011** — The rule pack format and its reader and writer hold no privacy class and no quarantine class. Verified by VER-013.
- **AC-012** — The work contains none of the acts REQ-009 excludes. Verified by VER-014.
- **AC-013** — Reading a test pack file with one entry that cannot be read lists that entry by name and supplies nothing for it; the same file with that one defect removed reads with nothing listed and the entry read; a file that cannot be read at all is listed by name. Verified by VER-015.
- **AC-014** — In the real window, the person opening a rule pack file with one entry that cannot be read is shown that entry by name, and nothing is supplied for it. Verified by VER-016.
- **AC-015** — Each step file of this piece names the PRD requirements it shows, and among them its steps name PRD/REQ-050, PRD/REQ-052 and PRD/REQ-080. Falsifying an observed outcome fails its step. Verified by VER-017.
- **AC-016** — The person's save writes the identified working version. When recovery and backup land, a crash before save recovers every acknowledged edit. Refusal preserves an occupied name or a late claimant byte for byte. Save As places the same working version exclusively at a free name. Any future safe replacement keeps an exact prior backup and a blocked backup leaves the file untouched. Verified by VER-018.

## Production and Verification Method — Praxeology

Choices that define the product:

- MOD-12 encodes and decodes IF-13 at `product/crates/rules/`. MOD-19
  performs file acts through IF-29. The editor and run panels use
  IF-28 in files of their own (section 15; `execution/PRODUCT_STRUCTURE.md`,
  Locations).
- Every limit, value and expression in the fixtures and the example pack is
  invented (PRD/REQ-053). An expected outcome in these checks is computed by
  the check from the result value and the invented limit, never taken from
  the evaluator, and the limits are set on either side of the result values
  the fixture's model gives. An expected value is never changed to make a
  check pass (`AGENTS.md`, Verification).
- IF-13 is a stored format, so this is a change to persistence (`AGENTS.md`,
  Verification). VER-001 and VER-004 are the targeted regression checks the
  author adds. The decisive comparison is VER-001, the pack read back by a
  fresh reader against the pack as written, item by item, with VER-004's
  record of file and version; the reviewer runs both at the reviewed head. Also repeat
  VER-010, VER-011 and VER-018 at the applicable head.

- **VER-001** — Executable check (observes the pack read back from its file): writes AC-001's pack from the test's own definition to a file on disk, reads it with a fresh reader, and compares every limit's name and unit, its number bit for bit, every datum, every expression and every rule's choice of cases with the test's definition, not with the writer's output.
- **VER-002** — Executable check (observes outcomes on two models): evaluates one pack file on AC-002's two models, compares the cases each rule gave an outcome for with the cases of its category or name in that model, and compares each outcome with within or exceeding as computed by the check from the result value and the limit.
- **VER-003** — Executable check (observes outcomes per kind of result): takes its list of kinds from PRD/REQ-040 and PRD/REQ-044, each stress part PRD/REQ-044 lists among them, writes a pack naming each kind, reads it back and evaluates it twice, with the limit set once on each side of that kind's value at the tested place and with no other kind's value there lying between the two limits, expects within once and exceeding once, and fails naming each kind a pack cannot name, a model cannot give at the head, or whose outcomes do not follow its own value; the fixture's model is first checked to give each kind a value at that place differing from every other kind's, and the check fails on the fixture where it does not.
- **VER-004** — Executable check (observes the file and version each outcome names): evaluates a pack file, changes it to a new version and evaluates again, then evaluates a second file holding a pack of the same name, and compares the file and version each outcome names with the file and version that gave it. Keep file name, pack name and version label fixed. For result 90 and an inclusive upper limit of 100, change only the limit to 80 in the working pack. Verify within against the original saved identity, exceeding against the new draft, unchanged disk bytes and distinct draft and saved status even after the person saves 80. Include a never-saved draft. Compare identities against the actual test inputs, including same-named files of different content at different locations. Count the runs after several draft previews, an explicit run, an unchanged repeat, and separate changes to the content, a library value or the solve. Run identical content from two files of different names, from copies of one file in two folders, and from a draft before and after saving it unchanged. Verify that the different names stay distinct, that the draft and saved sources stay distinct, and that the copies are one source. Fail if the project records either folder's name, a source path or any identifier derived from that path. Compare the stored source records for the two copies and require them to be identical. Verify that each distinct source remains identifiable after reopening offline and that no earlier outcome is relabelled.
- **VER-005** — Executable check, a real-window step (observes the outcomes shown in the run panel): evaluates a pack with a rule within its limit, a rule exceeding its limit and a rule missing a value on a model, and compares the text each rule's outcome shows on screen, with its label, against the panels' own forms for within and for exceeding (whichever the check computes) and the pack's name, failing on any other word or symbol in it, and the incomplete rule against no outcome shown.
- **VER-006** — Judgment by the reviewer of the pull request: reads the panels' forms for within and for exceeding, and every text the editor and run panels can show, the texts built while running from a status value among them, for anything that reads as pass, fail or compliance with a code, such as "OK", "NG", a tick or a cross, "satisfied", "acceptable", "compliant" or "conforms", and names each place found.
- **VER-007** — Executable check (observes the repository's rule packs): reads every file of the repository with the rule pack reader and lists each one that is a rule pack, and also lists every file the reader rejects that bears the pack file's extension or holds the pack format's top-level keys anywhere in its text (a pack written as text inside a test among them), each with its location, so that the population is what the repository holds and not what the reader accepts.
- **VER-008** — Judgment by the reviewer of the pull request: reads every pack VER-007 lists, and the text this piece adds, and confirms that each pack's limits, data and expressions are invented and taken from no published code or standard, and that nothing added reproduces or interprets one.
- **VER-009** — Executable check (observes the example pack): reads the example pack with the new format's reader and finds an expression with a power or a root in it.
- **VER-010** — Executable check, a real-window step by DEL-01-04's runner (observes the outcomes shown in the second project): carries out AC-008's steps and compares each outcome shown, with its label, its file and its version, with within or exceeding as computed by the check, the pack's name, and the file and version saved, then, as the person, saves the second project, moves it and the pack file to other folders, quits SWBPIPE, starts it afresh with its own data folder empty, reopens the moved project, and compares the file and version shown for the outcomes with those read before the save. Include VER-004's saved and draft outcomes, saving the project with the draft still unsaved. Reopen the project alone offline without re-evaluation. Check original content identities and status, require a prompt naming the missing saved source and its version, cancel and keep the outcomes readable. Offer changed content under the old label and detect any silent substitution. Use DEL-06-01/AC-024 on first availability.
- **VER-011** — Executable check, a real-window step by DEL-01-04's runner with its scripted client, pointed at the real tool endpoint by DEL-11-01 (observes the pack written and its outcomes): the scripted client writes a pack through the tool path, the step saves it as the person, and compares the saved pack with what the client wrote and each outcome with within or exceeding as computed by the check. Check IF-29 declarations and both served lists. Attempt open and save through scripted tools, including direct calls. Compare existing and absent destinations, working revision and history before and after refusal.
- **VER-012** — Executable check (traces Git history across all merge parents for the files in the new structure): fails, naming the location, for any location of P-31c, P-32 or P-33 at `a47e75ffc9` that no file's history reaches, and for any file at those locations changed in place; it is shown to fail on a branch where a carried file is replaced by a copy with no history. Verify P-31c ancestry through DEL-08-01. Run the carried expression corpus from P-33 against the moved evaluator and repeat the D-9 vocabulary check after format adaptation.
- **VER-013** — Judgment by the reviewer of the pull request: reads the rule pack format's definition and its reader and writer for any privacy class or quarantine class, the classes of `PrivacyClass` and `quarantined` among them (CLM-002).
- **VER-014** — Judgment by the reviewer of the pull request: reads the diff against REQ-009 and CLM-003, and confirms that no act CLM-003 gives a neighbour is in it.
- **VER-015** — Executable check (observes the reader's list of what could not be read, and the pack read): reads a test file with one unreadable entry, its control with that defect removed, and a file that cannot be read at all, and fails if the entry is not listed by name, if a value is supplied for it, if the control lists anything or loses the entry, or if the unreadable file is not listed by name.
- **VER-016** — Executable check, a real-window step by DEL-01-04's runner (observes what the window shows on opening the file): the person opens AC-014's file and the step compares the names shown with the entry that cannot be read, and fails if a value is shown for it.
- **VER-017** — Executable check (observes the requirements each step file in `product/checks/real-window/steps/DEL-08-02/` names): fails naming each step file that names no requirement of the PRD, and each of PRD/REQ-050, PRD/REQ-052 and PRD/REQ-080 that no step file of this piece names. For each named IN item, falsify its observed outcome and require step failure.
- **VER-018** — Executable check (observes pack bytes and native revisions). Save the draft through the person's command and compare it with the identified version. As soon as DEL-06-02 is available, separately kill after acknowledged edits with a clean model and recover without changing disk bytes. Independently of recovery choose an occupied name, then have another writer take a free name at placement. Verify refusal, original and competing files unchanged and the draft still open and unsaved. Use Save As to save that draft under another free name and verify its identity. When available apply DEL-06-02/VER-012 and VER-015 through the same writer, including the exact prior and blocked backup checks on any future replacement.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is less: one pack format, read and written by one part, with the carried lifecycle, privacy and quarantine machinery deleted rather than kept, and the build's own tests in place of checks of its own. That may never be gained by losing any item of a pack through save and reopen, or the file and version behind an outcome.
- **AX-002** — Better is a pack and an outcome the person can trace: every limit, datum and expression is the person's, and every outcome names its pack, file and version and reads within or exceeding. That may never be gained by shipping a rule taken from a published code or standard, or by wording an outcome as pass, fail or compliance.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-002 | REQ-001, CLM-001, CLM-002 | AC-001 | VER-001 | A writer or reader that drops or changes a limit's number or unit, a datum, an expression or a rule's choice of cases fails, because the comparison is with the test's own definition; a writer and reader that both drop the same item fail too. A writer that shortens a number gives back round numbers unchanged, so the limit a shortened decimal form does not give back exactly fails it on the bit-for-bit comparison. |
| OUT-001 | OBJ-002 | REQ-002, REQ-001 | AC-002 | VER-002 | Because the two models name their cases differently and each holds a case of another category, a pack that keeps case names where it should keep a category, or a rule that reaches a case of another category, fails; an outcome is checked against the check's own comparison, not the evaluator's. |
| OUT-001 | OBJ-002 | REQ-003 | AC-003 | VER-003 | The list of kinds is taken from PRD/REQ-040 and PRD/REQ-044, not from what the result records declare, so a kind a pack cannot name fails by name. A pack that names one kind and reopens bound to another, such as radial stress read as hoop stress, fails: the two limits bracket the named kind's value and no other kind's, so the other kind's value gives the same outcome at both limits where within then exceeding is expected. A stress part not yet given at the head (DEL-03-08, phase 4) cannot be examined until it is and is not passed meanwhile. |
| OUT-001 | OBJ-002, OBJ-011 | REQ-004 | AC-004 | VER-004 | An outcome naming only the pack's name fails on the second file of the same name; one naming a fixed or latest version fails on the earlier outcome. Using a label as identity or turning a previous draft outcome into a saved one fails. VER-004 reads the record before a save and after an offline reopening; its survival through save, move and reopen by the real route is AC-008's. |
| OUT-002 | OBJ-002, OBJ-011 | REQ-005 | AC-005 | VER-005, VER-006 | A panel showing pass or fail, "OK" or "NG", a tick or a cross, or any other word or symbol beside the outcome, showing an outcome for the incomplete rule, mislabelling the pack, or showing within where the check computes exceeding, fails VER-005, which compares the text as shown, so a word built while running from a status value is caught too. A within or exceeding form that itself reads as pass, fail or compliance ("satisfied", "compliant"), and such wording elsewhere in the editor and panels, is found by the reviewer's reading under VER-006, by meaning and not by a list of words. |
| OUT-003 | OBJ-011 | REQ-006 | AC-006 | VER-007, VER-008 | The population is every file the repository holds that reads as a rule pack, and every file the reader rejects that bears the pack's extension or its top-level keys, so a pack outside the known locations, a pack in another form that keeps those marks, and a pack written as text inside a test are each listed for the reviewer. A code's rules written in a form with neither mark are outside the search; only the reviewer's reading of the text this piece adds reaches them, and DEL-01-05's scans, which refuse planted protected text, do not judge whether a rule reproduces a published code. Whether a rule is invented is the reviewer's judgment. |
| OUT-003 | OBJ-011 | REQ-006, CLM-002 | AC-007 | VER-009 | An example pack left in the earlier format is not read, and one without a power or a root fails. |
| OUT-004 | OBJ-002 | REQ-008, REQ-002 | AC-008 | VER-010 | With the first project's file moved away, a pack held inside the project and not as a file of its own cannot be opened in the second; a pack keeping case names fails on the second project's names. Each shown outcome is compared with its label, not only found. The file and version are read as the person reads them in a fresh start of SWBPIPE with its own data folder empty, from the moved project, with the outcomes produced by evaluating the pack and not written into the project: an application that keeps them in memory, in a cache of the running process, or in SWBPIPE's own data folder rather than the project file, fails; with the pack file moved away, one that shows the version by reading the pack file at reopen fails too. Failure to ask for the missing file or substitution of a same-labelled version fails. The project round trip requires DEL-06-01. |
| OUT-004 | OBJ-002 | REQ-008 | AC-009 | VER-011 | A pack the assistant cannot write, or one saved differently from what it wrote, fails. An offered or callable file act fails independently. |
| OUT-001 | OBJ-002 | REQ-007, CLM-002 | AC-010 | VER-012 | The locations are the account's, so a part written afresh, or a copy with no history, fails by location; an edit in place at the old location fails. A folder reached by one file passes, so a part moved in part and rewritten in part is for the reviewer to read. |
| OUT-001 | OBJ-011 | REQ-007, CLM-002 | AC-011 | VER-013 | A class kept under another name is found by reading, not by a search for the old names. |
| OUT-004 | OBJ-002 | REQ-009, CLM-003 | AC-012 | VER-014 | An act that belongs to a neighbour is found by reading the diff against CLM-003. |
| OUT-001 | OBJ-002, OBJ-011 | REQ-010 | AC-013 | VER-015 | A reader that stops at the defect, skips it silently or fills it in fails; the control shows the listing comes from the one defect, so a reader refusing the file for another reason fails the control. Whether the rest of a partly unreadable pack is usable the sources do not say, and it is not examined. |
| OUT-002 | OBJ-002, OBJ-011 | REQ-010 | AC-014 | VER-016 | A window that drops the reader's list, or shows a value for the unreadable entry, fails. |
| OUT-004 | OBJ-002 | REQ-008 | AC-015 | VER-017 | A step file that names no requirement, or a set of steps naming none of the three requirements its steps show (VER-005 shows PRD/REQ-052; VER-010 shows PRD/REQ-050 and PRD/REQ-080), fails. Steps that name them as VER-005 and VER-010 show them pass. Whether a named requirement is really exercised is what DEL-01-04's runner reports, by observing its outcome and being shown to fail when that outcome is made false. |
| OUT-001 | OBJ-002 | REQ-001, REQ-008, CLM-003 | AC-016 | VER-018 | Verify the saved working version after refusal and Save As. Loss of an earlier file or late claimant, stale content and lost edits fail. Separately check recovery and, for any future replacement, exact prior bytes and refusal on blocked backup. |
