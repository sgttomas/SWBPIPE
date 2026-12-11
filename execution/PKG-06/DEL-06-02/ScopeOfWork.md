---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-06-02
package_id: PKG-06
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-155, SOW-166, SOW-167]
package_objective_refs: [OBJ-001, OBJ-005]
---

# Crash recovery and backups

## Purpose and Objective Traceability

Work is not lost. After a crash, SWBPIPE gives back the work the person had
not saved, with its change history, the assistant's changes included; and
when SWBPIPE writes over a file, it keeps a backup of the file it replaced
(`docs/PRD.md` §4.9, PRD/REQ-081). What the assistant changed still reaches
a file the person keeps only when the person saves it (PRD/REQ-076). In the
register's words: "Unsaved work and its change history, the assistant's
included, are recovered after a crash, and overwriting a file keeps a backup
of the file replaced" (`Deliverables.csv`, DEL-06-02).

The piece of work is DEL-06-02 in PKG-06, "Projects, history and libraries",
of the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 14 to 16). It is in phase 4, capability, and of
size M.

| Scope item | What this piece contributes | Objectives | PRD |
|---|---|---|---|
| SOW-155 | Unsaved work held for crash recovery includes the assistant's changes, and holding or recovering it writes nothing into a file the person keeps: what the assistant changed reaches such a file only when the person saves it. | OBJ-005 (activity E: files stay with the person) | PRD/REQ-076; PRD/REQ-081 |
| SOW-166 | SWBPIPE recovers unsaved work, and its change history, after a crash. | OBJ-001 (activity A works from start to finish) | PRD/REQ-081 |
| SOW-167 | SWBPIPE keeps a backup of the file it replaces when it overwrites a file. | OBJ-001 | PRD/REQ-081 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with four of this
piece's own:

- **Unsaved work** is the open model as it stands, with every change applied
  to it since it was last saved, or since it was made if it was never saved.
- The **change history** is IF-09, the change history (undo, redo, groups
  for one request), defined by DEL-05-03 in MOD-09, operations and history;
  its kind is "in-process; kept through crash recovery (DEL-06-02)"
  (section 14), so this piece keeps it through a crash. Each change on it carries the author, the request and the origin of its
  values that IF-08, the one list of operations, records (section 14). It is
  not the history of the model's saved states (PRD/REQ-035), which is the
  project file's (DEL-06-01).
- A **crash** is SWBPIPE stopping without an orderly close. A **simulated
  crash** ends the application's processes abruptly, with no close guard and
  no shutdown code run.
- **Recovery data** is what SWBPIPE holds on the machine so that unsaved work
  can be recovered. A **backup** is a copy of a file, made before SWBPIPE
  writes over it, holding that file as it was.

Outputs:

- **OUT-001** — Crash recovery: holding unsaved work and its change history
  as recovery data, and recovering them after a crash, in MOD-14, the project
  store (which "Keeps the model file, then the project file: states, recorded
  solves, exports, imported results; recovery and backups beside it", and
  hides where and how a project is stored), with the capabilities it adds to
  MOD-19, the application core, through IF-29, the one capability list, and
  what it adds to the window through IF-28, adding a panel to the window, in
  MOD-25, the window shell. Planned code locations:
  `product/crates/project-store/`, `product/app/` and `product/window/shell/`
  (`execution/PRODUCT_STRUCTURE.md`, Locations). Serves SOW-155 and SOW-166.
- **OUT-002** — Backup on overwrite, and the atomic writer, in MOD-14 at
  `product/crates/project-store/`: before a file is written over, a backup of
  it is kept. Serves SOW-167.
- **OUT-003** — The checks that show OUT-001 and OUT-002: the recovery and
  backup tests, which are this piece's targeted regression checks, and this
  piece's step file for the real-window runner, in this piece's own folder
  `product/checks/real-window/steps/DEL-06-02/` (`execution/PRODUCT_STRUCTURE.md`,
  Locations), which names the requirements it shows, PRD/REQ-081 and
  PRD/REQ-076 among them. Serves SOW-155, SOW-166 and SOW-167.

Claims:

- **CLM-001** — Where the work lands (section 15). DEL-06-02 changes MOD-14,
  the project store; adds to MOD-19, the application core, through IF-29; and
  adds to MOD-25, the window shell, through IF-28. It defines no published
  entry (section 14) and removes no departure from the order (section 13).
  MOD-14 and MOD-19 are high consequence (section 13). IF-29, as the register
  gives it: "The one capability list: each capability declared once with
  which layers may serve it (window command, assistant tool); file acts
  declared for the person only"; what must hold: "Commands and tools are
  served from the list, never declared again; a capability not on the list
  cannot be called"; defined by DEL-10-01. IF-28: "Adding a panel to the
  window"; what must hold: "A new panel needs no change to the shell";
  defined by DEL-10-06. IF-15, the model file, then the project file, is
  DEL-06-04's and DEL-06-01's; it reopens to the same model and results and holds
  what PRD/REQ-080 says (section 14), and this piece does not change what it
  holds. The macOS-only call used by backups sits in MOD-14: section 17
  lists "the file-cloning call used by backups, in MOD-14" among the three
  places what is macOS-only is kept, behind their own entries (PRD/CON-08).
- **CLM-002** — When the work may start, and what waits on it. It is in
  phase 4 (`Deliverables.csv`). MOD-14 order: DEL-06-04 > DEL-06-01 >
  DEL-06-02 > DEL-09-01 > DEL-09-03 (section 15). So DEL-06-04, which opens
  and saves a model file with the atomic write carried, and DEL-06-01, which
  makes it the project file, land in MOD-14 before this piece; DEL-09-01
  (export to CAEPIPE 15.10) and DEL-09-03 (CAEPIPE results side by side) land
  in MOD-14 after it. The order orders changes to MOD-14; the sources say no
  more about when this piece may start. The entries it uses are defined in
  phase 2: IF-08 (DEL-05-02), IF-09 (DEL-05-03), IF-22, the window to native
  side boundary, and IF-29 (DEL-10-01), IF-28 (DEL-10-06), and the real-window
  runner with its scripted client (DEL-01-04); the earlier version's results
  are recorded in phase 1 (DEL-02-01). DEL-01-06 (the earlier version
  retired, phase 5) relies on this piece for the history of P-28a and P-28b
  (DEL-01-06/AC-007). This piece keeps the change history through a crash,
  so that undo and redo work on it as before (IF-09's kind, section 14;
  P-25c; DL-49 (5) and (6)), which DEL-05-03/REQ-006 leaves to this piece.
- **CLM-003** — Where the parts are today, and what is to change in them
  (`EarlierVersionAccount.csv`). Both rows are `adapted`: moved with their
  history, then changed as the row says (section 11).
  - P-28a, "Autosave and crash recovery", at
    `apps/desktop/src-tauri/src/autosave.rs`,
    `apps/desktop/src-tauri/src/autosave_commands.rs` and
    `apps/desktop/src/features/autosave/` at `a47e75ffc9`; serves
    PRD/REQ-081 and PRD/REQ-076. What changes: "Recovery also keeps the
    change history and who made each change."
  - P-28b, "Backup on overwrite, and the atomic writer", at
    `apps/desktop/src-tauri/src/backup.rs` and
    `apps/desktop/src-tauri/src/atomic_report_package_save.rs` at
    `a47e75ffc9`; serves PRD/REQ-081 and PRD/CON-08. What changes: "Backs up
    the file about to be overwritten, every time". At `a47e75ffc9` the
    backup's macOS file-cloning call is `fclonefileat` (`apps/desktop/src-tauri/src/backup.rs:363`), and
    the model file's save calls the atomic writer
    (`apps/desktop/src-tauri/src/model_document_save.rs:415`).
  - P-25c, "Undo, redo and the queue state", is done by DEL-05-03 and this
    piece: "Undo per change, grouped by request, held natively (DEL-05-03),
    and kept through crash recovery (DEL-06-02, P-28a)"; serves PRD/REQ-007,
    PRD/REQ-071 and PRD/REQ-081. Its disposition is written again, so no
    history reaches its locations; this piece's share is keeping the history
    through crash recovery (REQ-013).
- **CLM-004** — The comparison with the earlier version's recorded results.
  Section 15 says every piece of work that changes one of the parts it lists
  carries PRD/CON-01's comparison (DEL-02-01) "on the recorded cases it can
  affect, run through the path it changes, together with the carried and new
  expected values", and lists "the project file, which saves and reads
  results (MOD-14; DEL-06-01)". This piece changes MOD-14, and the path it
  changes is the writing of a project file over an existing one, which now
  keeps a backup, and, where recovered unsaved work holds results, recovery.
  Section 16's row for this piece names no such comparison, and OBJ-008's
  carriers name DEL-06-01 and not this piece (section 16); this scope follows
  section 15. This piece changes nothing a requirement asks to be computed
  differently, so it releases no recorded result.
- **CLM-005** — What neighbouring pieces own, which a builder might take for
  this piece's: the operations, their one list and the recording of each
  change's author, request and origin (IF-08) are `DEL-05-02`'s; the change
  history itself, with undo, redo and request groups (IF-09), is
  `DEL-05-03`'s, and this piece keeps it through crash recovery; it is stored
  in no file, the project file holding the history of saved states and not
  the change history (section 14, IF-09; DL-49 (5)); the model file, its open and save
  and the re-open check are `DEL-06-04`'s; the project file, what it holds
  (IF-15), its reader, and the history of saved states are `DEL-06-01`'s; the
  close guard, which asks the native side about unsaved work (P-28c), the
  native side that holds the open model, the boundary IF-22 and the
  capability list IF-29 itself are `DEL-10-01`'s; the window shell and IF-28
  are `DEL-10-06`'s; the CAEPIPE model file's export with its atomic write,
  backup and read-back (P-42) is `DEL-09-01`'s; refusing the assistant the
  acts on files in its tools (IF-25, which "makes no file") is `DEL-11-01`'s;
  showing the assistant's changes to the person is `DEL-11-04`'s; the
  containment checks that nothing leaves the machine but the provider
  connection are `DEL-10-01`'s and `DEL-11-02`'s (OBJ-012); the real-window
  runner and its scripted client are `DEL-01-04`'s, the hook through which
  the runner drives the product's window is carried by `DEL-10-01`, and
  pointing the scripted client at the real tool endpoint is `DEL-11-01`'s
  (`Deliverables.csv`, DEL-01-04, DEL-10-01; DL-50); the earlier version's
  recorded results, and the one comparison that applies PRD/CON-01's test
  and PRD/CON-02's rule, are `DEL-02-01`'s (DL-50), and the reference packages and expected values
  are `DEL-02-02`'s, `DEL-02-03`'s and `DEL-02-04`'s; removing the earlier
  version's code at P-28a's and P-28b's locations once nothing new depends on
  it is `DEL-01-06`'s (sections 11, 14 to 16; `Deliverables.csv`;
  `EarlierVersionAccount.csv`).
- **CLM-006** — Reserved to the owner: changes to `docs/PRD.md` and to the
  decomposition, and accepting a risk (`AGENTS.md`, "The owner's"). The
  owner decided agreement with expected values in pull request 740, written
  as one rule in PRD/CON-02, and kept PRD/CON-01's test unchanged
  (decomposition section 19, "Tolerances"; DL-50).
- **CLM-007** — A miss a piece did not cause, as Agent 0 settled it: "A piece is stopped by an expected value that agreed at its base and misses at its head, and by a miss at its base that is larger at its head. A miss present and no larger at both is reported by name with both values and stays unmet for the product; it stops the piece unless it is on a list of misses the owner has let stand for the time being, kept in the repository with the owner's decision beside each entry. Nothing goes on that list except by the owner's decision, which CON-02 already brings about: the measurement reports each miss to the owner with its cause. A miss on the list that grows fails." Its reason: "letting a known miss stand is accepting a risk, which is the owner's; and without such a list CON-04's check could pass no change while any inherited miss exists." The authority: `AGENTS.md`, "The owner's" (HELP_HUMAN "may settle a matter of precision or detail that cannot otherwise be resolved, by a practical resolution within normative engineering practice, recording the resolution and its reason in the governing scope"). It concerns PRD/CON-02's expected values only; the comparison with the earlier version's recorded results under PRD/CON-01 stays blocking (AC-010). Which piece keeps the list is TBD-003.

Not allocated by the decomposition:

- **TBD-001** — No piece of work is given the act of making SWBPIPE keep a
  backup when it writes over a file other than the project file (and the
  model file before it), which this piece does in MOD-14, and the CAEPIPE
  model file, which `DEL-09-01` does (P-42). The other files the requirements
  have SWBPIPE write (REQ-006) are rule pack files (MOD-12, rules,
  DEL-08-02), results tables as CSV (IF-19, in MOD-04, result records and
  reader, DEL-07-01), the hanger schedule saved as a table, and the report
  as a PDF (MOD-17, report, DEL-07-03); library files (MOD-11, libraries,
  DEL-06-03) are among them only if SWBPIPE writes them, which is not
  settled (below). The
  decomposition disagrees with itself here: `ScopeLedger.csv` gives SOW-167
  ("SWBPIPE keeps a backup when it overwrites a file") to DEL-06-02 alone,
  while section 15 gives DEL-06-02 no landing in MOD-04, MOD-11, MOD-12,
  MOD-17, or in MOD-19, which "makes every file act the person asks for",
  beyond an addition through IF-29. It is settled when the decomposition,
  and section 15 of `execution/PRODUCT_STRUCTURE.md`, give the act to a piece
  of work; a pull request then reconciles this scope and removes this entry.
  The owner decides, through Agent 0. What waits on it here: REQ-006, AC-007
  and VER-012.
- **TBD-002** — The decomposition gives moving the atomic writer
  (`atomic_report_package_save.rs`, in P-28b) to this piece, in phase 4,
  while DEL-06-04, in phase 2, opens and saves a model file "with the atomic
  write and the re-open check carried from the earlier version"
  (`Deliverables.csv`, DEL-06-04; P-27, "the atomic write, the re-open check
  and the file hash are kept"), and the model file's save calls that writer
  (CLM-003). Which piece moves the atomic writer into MOD-14 is not settled.
  It is settled when the decomposition, and section 15 of
  `execution/PRODUCT_STRUCTURE.md`, say which; a pull request then
  reconciles this scope and removes this entry. The owner decides, through
  Agent 0. Nothing in this scope waits on it: REQ-009 and AC-011 hold
  whichever piece moves the writer, and the backup is added to it in MOD-14
  by this piece (REQ-005).
- **TBD-003** — The list of misses the owner has let stand, and the piece that
  keeps it and makes DEL-02-01's comparison read it. Agent 0 decided how a
  miss a piece did not cause is treated (CLM-007); the accepted decomposition
  places the list with no piece. It is settled when the decomposition, and
  section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to a piece; a pull
  request then reconciles this scope and removes this entry. The owner
  decides, through Agent 0. What waits on it here: AC-012's and VER-010's
  exception for a miss on that list; until the list exists no miss is on it.

Not settled by the sources, and stated here as such:

- Whether recovery is offered to the person after a crash, for the person
  to accept, or made automatically when SWBPIPE starts again. Every check
  here holds either way: where recovery is offered, it accepts the offer as
  the person.
- Whether recovered unsaved work holds the results of solves made since the
  last save. VER-009 reads the recovered work through the result reader, so
  it holds whichever way this is settled.
- Whether SWBPIPE writes or edits library files. The scope of DEL-06-03,
  library files, records it as not settled: PRD/REQ-009 asks that the
  person keep and use them, and "no source asks SWBPIPE to write them"
  (bears on REQ-006).
- What becomes of recovery data once the work is saved, or once the person
  declines to recover it.
- How many backups are kept, and for how long.
- What SWBPIPE tells the person, or offers, when it cannot make a backup
  before overwriting a file. That it does not then overwrite the file is
  settled (REQ-005).
- Whether writing over SWBPIPE's own recovery data keeps a backup of it.
- What the window shows of backups.
- Whether this piece must also show its step file failing when the outcome
  it observes is made false, which the real-window runner asks of a step
  before a requirement leaves its report (`Deliverables.csv`, DEL-01-04);
  the sources do not say whether each piece that adds a step does this.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — After a crash, SWBPIPE recovers unsaved work: the open model,
  in every record and every field. This holds for a project saved before and
  changed since, and for a model never saved. After SWBPIPE's process is
  killed, every change reported applied comes back, the last one included.
  Agent 0 settled this reading, because "PRD 'Work is not lost' gives no
  interval, so the reading that loses nothing is the one its words carry,
  and the change history already records each change as applied" (a matter
  of precision settled by HELP_HUMAN, which "may settle a matter of
  precision or detail that cannot otherwise be resolved, by a practical
  resolution within normative engineering practice, recording the resolution
  and its reason in the governing scope": `AGENTS.md`, "The owner's"). A
  power failure or a failure of the machine is not examined: that is a limit
  of the checks, not of the requirement. Whether recovery is offered or made
  on start is not settled (ontology). Source: PRD/REQ-081 ("Work is not
  lost: SWBPIPE recovers unsaved work after a crash"); SOW-166;
  `Deliverables.csv`, DEL-06-02; section 16, DEL-06-02's row; Agent 0's
  settlement, above.
- **REQ-002** — The change history is recovered with the unsaved work, the
  assistant's changes included, and its position, with any change undone and
  waiting to be redone: each change with its author, its request and
  the origin of its values as IF-08 records them, the request groups of
  IF-09, and the mark on each value the assistant entered. The origin and
  the mark are held with the value in the model's records and saved with
  the model, and the change history also records each change's origin
  (section 15, MOD-02's treatment; IF-02; DL-49 (B)). Source: P-28a ("Recovery also
  keeps the change history and who made each change"); PRD/REQ-076 (unsaved work held for crash recovery
  includes the assistant's); PRD/REQ-071; SOW-155; `Deliverables.csv`,
  DEL-06-02; section 16, DEL-06-02's row; IF-08 and IF-09 (section 14).
- **REQ-003** — Holding unsaved work for recovery, and recovering it, write
  nothing into a file the person keeps: recovered work is unsaved until the
  person saves it, and what the assistant changed reaches such a file only
  when the person saves it. Recovery data is kept on the person's machine,
  in SWBPIPE's own folder, not in the project file, and is never sent
  anywhere. Source: PRD/REQ-076; SOW-155; PRD/REQ-080 (what is held for
  crash recovery, and backups, are kept on the person's machine and not in
  the project file); decomposition section 12 ("in SWBPIPE's own folder on
  the machine, and never sent anywhere"; DL-34).
- **REQ-004** — Unsaved work is held for recovery by the native side, from
  the model it holds; the window holds no model of its own and supplies none
  for recovery. Source: IF-22, what must hold ("The window holds no model of
  its own"; section 14); decomposition section 17 (one native authority
  holds the open model, its history and its results).
- **REQ-005** — Whenever SWBPIPE writes a project file over an existing
  file, it first keeps a backup of the file replaced: a copy holding that
  file exactly as it was. It does so every time, with no setting for the
  person to turn on, wherever the file replaced lies, on the volume that
  holds SWBPIPE's own folder or another. It does not write over a file of
  which it has not kept a backup: when the backup cannot be made, the file
  is left as it was. The backup is kept on the person's machine, in
  SWBPIPE's own folder, not in the project file, and is never sent anywhere.
  The atomic writer in MOD-14 is where this is done. Source: PRD/REQ-081;
  SOW-167 ("SWBPIPE keeps a backup when it overwrites a file"); P-28b
  ("Backs up the file about to be overwritten, every time");
  `Deliverables.csv`, DEL-06-02 ("overwriting a file keeps a backup of the
  file replaced"); PRD/REQ-080; decomposition section 12.
- **REQ-006** — Every file SWBPIPE writes over keeps a backup as REQ-005
  says. The files the requirements have SWBPIPE write are the project file
  (PRD/REQ-080), rule pack files (PRD/REQ-050), the CAEPIPE model file
  (PRD/REQ-060), results tables as CSV (PRD/REQ-043), the hanger schedule
  saved as a table (PRD/REQ-022) and the report as a PDF (PRD/REQ-082).
  Library files are among them only if SWBPIPE writes them, and SWBPIPE's
  own recovery data only if PRD/REQ-081 reaches it; neither is settled
  (ontology). The project file is this piece's (REQ-005); the CAEPIPE model
  file is DEL-09-01's (P-42); for the rest, which piece makes their writers
  keep a backup is TBD-001. Source: PRD/REQ-081 ("keeps a backup when it
  overwrites a file"); SOW-167; the requirements named.
- **REQ-007** — Each capability this piece adds to the one capability list
  (IF-29) that opens or deletes recovery data or a backup is declared for the
  person only, since recovery data and backups are files kept in SWBPIPE's
  folder and acts on files stay with the person. The person can recover
  unsaved work in the real window, through what this piece adds to the
  window through IF-28, and this piece adds its own step file to the
  real-window runner, naming the requirements it shows: PRD/REQ-081, and
  PRD/REQ-076, for which the step's unsaved work includes a change the
  assistant made and the project file does not hold it until the person
  saves. Source: PRD/REQ-076 ("Acts on files stay with the
  person: opening, importing, saving, exporting, printing and deleting a file
  of any kind"); IF-29 ("file acts declared for the person only"); section 4
  (the assistant is refused the acts on files PRD/REQ-076 keeps with the person);
  section 15 (MOD-19 adds through IF-29; MOD-25 adds through IF-28; "The
  real-window runner: each capability adds its own step file");
  `Deliverables.csv`, DEL-01-04 ("Each later capability adds its own step
  file, which names the requirements it shows"); `docs/PRD.md`
  §7 ("Each requirement is shown by using the product, in the real
  application window, on a model built for the purpose").
- **REQ-008** — What is macOS-only in making backups, any file-cloning call
  among it, sits inside MOD-14 behind its own entries, so that nothing
  outside MOD-14 depends on it and Windows is not made harder. Source:
  PRD/CON-08 ("Windows follows the first release and must not be made harder
  by how the first is built"); decomposition section 17; P-28b (serves
  PRD/CON-08).
- **REQ-009** — P-28a and P-28b are moved into the new structure with their
  history and changed only there: every file their locations held at
  `a47e75ffc9` (CLM-003) is reached by the history of a path in the parts
  this piece lands in, and what works in them is adapted, not written
  afresh.
  Source: PRD/CON-07 ("What is kept is moved into the new structure, keeping
  its history, and is changed only there"); PRD/CON-10 ("What works is
  adapted, not started over"); section 11
  (adapted); `EarlierVersionAccount.csv`, P-28a and P-28b; DEL-01-06's need
  on this piece.
- **REQ-010** — This piece carries PRD/CON-01's comparison on the recorded
  cases it can affect, run through the path it changes (CLM-004): the
  results the product gives for the recorded cases, read after they have
  passed through that path, are compared with the results that DEL-02-01,
  the piece that records the earlier version's results, records for the
  bound set (the groups G1 to G3 of decomposition section 11), by PRD/CON-01's
  test as `docs/PRD.md` states it. Combinations are not part of that test.
  No recorded result is released. Source: PRD/CON-01; decomposition section
  15 ("CON-01 travels with consequence"; "What CON-01 releases").
- **REQ-011** — The comparison with independent expected values stands
  beside PRD/CON-01's test and is not replaced by it. Every carried and new
  reference package and benchmark model whose results can reach the project
  store, and which is solvable through the product at this piece's base
  commit, meets its independent expected values after passing through the
  same path, each solved by its own accepted entry point. A solved result is
  held to PRD/CON-02's rule, through DEL-02-01's comparison, in place of any
  tolerance its reference states; what PRD/CON-02 keeps stands: a quantity
  formed without a solve, and the forming of a combination from given
  results, keep the criterion their reference states and take the rule
  where it states none; where along a member a stress is greatest keeps its
  reference's own criterion; and a reference that, as carried, says it
  asserts no accuracy is not held to the rule. The set is fixed at the base
  commit, before the change, so that a model the change breaks cannot be
  listed as not yet solvable. Expected values that arrive after this piece
  lands are not a condition of it. Source: PRD/CON-01 ("The comparison with
  independent expected values (CON-02) stands beside this test"); PRD/CON-02;
  decomposition section 3 (reference packages, benchmark models); section 15
  ("together with the carried and new expected values"; reference data);
  DL-50.
- **REQ-012** — DEL-06-02 shall perform no act owned by another deliverable,
  and shall perform no act owned by another package: the acts named in
  CLM-005 belong to `DEL-05-02`, `DEL-05-03`, `DEL-06-04`, `DEL-06-01`,
  `DEL-10-01`, `DEL-10-06`, `DEL-09-01`, `DEL-11-01`, `DEL-11-04`,
  `DEL-11-02`, `DEL-01-04`, `DEL-02-01`, `DEL-02-02`, `DEL-02-03`,
  `DEL-02-04` and `DEL-01-06`; each is cited to its owner in CLM-005. The
  acts given to no piece (TBD-001) it neither takes nor gives to
  another. Source: decomposition section 15, Allocation; `Deliverables.csv`;
  `EarlierVersionAccount.csv`.
- **REQ-013** — The change history is kept through crash recovery so that
  it works as before: on the recovered history, undo and redo, of one change
  or of one request's changes together, give the models they would have
  given on the history just before the crash. Source: section 14, IF-09
  (kind "in-process; kept through crash recovery (DEL-06-02)"; what must
  hold, "Every change can be undone, whoever made it; one request's changes
  undo together"); `EarlierVersionAccount.csv`, P-25c ("kept through crash
  recovery (DEL-06-02, P-28a)"); DL-49 (6) ("surviving recovery is crash
  recovery's work (P-28a)"); PRD/REQ-007; PRD/REQ-071; PRD/REQ-081.

- **AC-001** — On two test models, one a project saved and then changed and one never saved, between them holding records of every record kind of DEL-05-01's definition so that each field that definition gives a kind is filled in at least one valid record of its kind (including both a value carrying the assistant's mark and a separately confirmed value carrying the confirmation without the mark) and a value of each origin DEL-05-02/REQ-005 lists (a library value with its file and version among them), each holding unsaved changes made by the person and by the assistant for two different requests (with an unrelated person edit interleaved between two changes of one assistant request) and one change undone, after a simulated crash, a restart and, where SWBPIPE offers the recovered work, the person's acceptance, the recovered model's records equal, in full and field by field, the records of the open model just before the crash. Verified by VER-001 and VER-011.
- **AC-002** — On the same two models, the recovered change history equals the change history just before the crash: the same changes in the same order, the same position in it with the undone change still waiting to be redone, each change with the same author, request and origin of its values, the same request groups, and the same marks on values the assistant entered. Verified by VER-001 and VER-011.
- **AC-003** — While unsaved work is held for recovery, after the crash and after recovery, the project file is byte for byte as at its last save and, read by its own reader together with whatever lies beside it in its folder, holds the model as saved; with the recovery data in SWBPIPE's own folder removed, SWBPIPE neither offers nor restores any of the unsaved work; after recovery and the person's save, the reopened file holds the recovered model. Verified by VER-002.
- **AC-004** — Unsaved work is held for recovery, and recovered, by the native side with no window running, and no code of the window supplies a model for recovery; no recovery data or backup is written outside SWBPIPE's own folder or into the project file, or sent over any connection. Verified by VER-001 and VER-007.
- **AC-005** — Writing a project file over an existing file three times in succession, starting from a file SWBPIPE did not write, with SWBPIPE's settings as installed, and once more over a file on a volume other than the one holding SWBPIPE's own folder, keeps at each overwrite a backup equal, byte for byte, to the file that overwrite replaced; each backup is a file of its own in SWBPIPE's own folder; and the project file written each time reopens to the model saved. Verified by VER-003 and VER-011.
- **AC-006** — In the real window, after a simulated crash and a restart, the person recovers the unsaved work, which includes a change the assistant made, accepting it where it is offered; the window shows the value the person entered and the value the assistant changed before the crash, each with its label, equal to them; the project file holds the assistant's change only once the person saves; and writing the project over its file from the window then keeps a backup equal to the file replaced. Verified by VER-005.
- **AC-007** — For each kind of file REQ-006 lists as written by SWBPIPE, writing it over an existing file keeps a backup equal to the file replaced. Verified by VER-012.
- **AC-008** — Each capability this piece adds to the list that opens or deletes recovery data or a backup is declared for the person only, and called by the scripted client as the assistant it is refused and leaves recovery data and backups unchanged. Verified by VER-004.
- **AC-009** — No file of the new structure outside MOD-14's location calls a file-cloning call or any other macOS-only call used for backups, and MOD-14's entries expose nothing specific to macOS. Verified by VER-006.
- **AC-010** — On every recorded case of the bound set (G1 to G3), the results solved in the product, recorded in a project, written over an existing project file and read from the reopened file meet PRD/CON-01's test as `docs/PRD.md` states it against DEL-02-01's recorded results; and every result that the recovered work, read through the result reader after the case is solved since the last save, a simulated crash and recovery, yields meets the same test. No recorded result is released. Verified by VER-009 and VER-011.
- **AC-011** — Every file that the locations of P-28a and P-28b held at `a47e75ffc9`, a folder taken file by file, is reached by the history of a path in the locations this piece lands in (`product/crates/project-store/`, `product/app/`, `product/window/shell/`), whether that path remains or was later removed, and no file so moved and removed has its work written afresh in its place. Verified by VER-008.
- **AC-012** — Every reference package and benchmark model of REQ-011's set, fixed at the base commit, solved, recorded in a project, written over an existing project file and read from the reopened file, meets its expected values by PRD/CON-02's rule through DEL-02-01's comparison, or, for what PRD/CON-02 keeps, by the criterion its reference states: a value met at the base commit and missed after fails, and so does a miss that is larger after; a miss present and no larger at both is reported by name with both values, stays unmet for the product, and fails unless it is on the list of misses the owner has let stand (CLM-007; TBD-003), where a listed miss that grows fails; one that solved before and does not after fails. Verified by VER-010.
- **AC-015** — When the backup cannot be made, a project file written over an existing file leaves that file byte for byte as it was. Verified by VER-015.
- **AC-016** — When SWBPIPE is killed at the instant a change (or an undo or redo) is reported applied, with no further recovery write allowed to complete after that acknowledgement, every change applied before the crash, the last one and the history position included, comes back with the recovered work. Verified by VER-016.
- **AC-017** — On the recovered history of AC-002, each change undone in turn from the last, the undone change redone, and each request's changes undone together give the independently expected models: undoing one change reverses that change; redoing restores it; and undoing one assistant request's changes together reverses all of that request's changes while preserving an unrelated change the person made between them (PRD/REQ-071; IF-09), matching what the same undo and redo steps give on the pre-crash history. Verified by VER-017.
- **AC-013** — The work contains none of the acts CLM-005 gives to other pieces of work, and takes none of the acts TBD-001 leaves unallocated. Verified by VER-013.

## Production and Verification Method — Praxeology

Choices that define the product:

- Recovery reads and restores the records IF-08 and IF-09 already keep for
  each change; it keeps no second record of who made a change. This piece
  uses MOD-09 and does not land in it (section 15: "Using a part is not
  landing in it").
- The backup is made by the atomic writer in MOD-14, before the writer
  replaces the file, so that every writer that calls it keeps a backup.
- P-28a and P-28b are moved with their history and adapted where they land
  (section 11); the earlier version's code is not edited where it stands
  (PRD/CON-07).
- This piece bears on persistence and on a destructive operation, writing
  over a file (`AGENTS.md`, Verification). The author adds VER-001 and
  VER-003 as the targeted regression checks, and the reviewer runs VER-011,
  the decisive comparison, at the reviewed head. The recovery and backup
  tests are cheap and run on every change that bears on them (section 16).

- **VER-001** — Executable check (observes the recovered model's records and change history against those captured just before the crash, natively with no window process): the test models are a saved-then-changed project and a never-saved model, between them holding records of every record kind enumerated from DEL-05-01's definition so that each field that definition gives a kind is filled in at least one valid record of its kind (including both a value carrying the assistant's mark and a separately confirmed value carrying the confirmation without the mark), and a value of each origin enumerated from DEL-05-02/REQ-005's list, a library value with its file and version among them, with unsaved changes by the person and by the assistant for two requests (including an unrelated person change between two changes of one assistant request) and one change undone, the model and expected selective-undo states recorded before the crash, and the check fails, naming it, for a kind with no record, a field left unfilled in every valid record of its kind, or an origin with no value; after the last change the check makes no call into the store or the recovery code and, as soon as that change is reported applied, kills SWBPIPE's processes with no orderly close, starts SWBPIPE again, accepts any offer of the recovered work as the person, and compares in full, field by field, the records with the origin and mark held on each value, the changes, the history's position and the change waiting to be redone, the authors, requests, origins, request groups and marks.
- **VER-002** — Executable check (observes the project file's bytes, its content as its own reader reads it with whatever lies beside it, and where the recovered work comes from): while work is held, after the crash and after recovery, the project file's bytes are compared with those after its last save and a copy of its whole folder as it then stands is opened by the project file's reader and its model compared with the model saved; SWBPIPE started after the crash with the recovery data in its own folder removed must neither offer nor restore any of the unsaved work; after recovery the person saves and the reopened file's model is compared with the recovered one.
- **VER-003** — Executable check (observes each backup's bytes against the file each overwrite replaced): with SWBPIPE's settings as installed and none changed, a project file is written over a file of bytes SWBPIPE did not write, then over its own earlier saves twice more with three different models, then over a file on a second volume, other than the one holding SWBPIPE's own folder, each backup compared byte for byte with the file it should hold and its folder checked, and each written project file reopened and its model compared with the model saved.
- **VER-004** — Executable check (observes the capability list's declarations and the scripted client's calls): the capabilities this piece adds are read from the list itself, each that opens or deletes recovery data or a backup must be declared for the person only, and each is called by the scripted client as the assistant, which must be refused with recovery data and backups unchanged.
- **VER-005** — Executable check (observes, in the real window through DEL-01-04's runner and this piece's step file in `product/checks/real-window/steps/DEL-06-02/`, which names PRD/REQ-081 and PRD/REQ-076, the values shown with their labels after recovery, the project file before the person's save, and the backup's bytes after a save over the file): the step enters a value as the person and has the scripted client, as the assistant, change another, crashes and restarts SWBPIPE, accepts any offer of the recovered work as the person, reads both shown values and labels against the values entered, finds the assistant's change absent from the project file until the person saves, then saves over the project file and compares the backup with the file replaced.
- **VER-006** — Executable check (searches every file of the new structure outside `product/crates/project-store/` for any file-cloning call and other macOS-only calls used for backups) and Judgment by the independent reviewer (reads MOD-14's entries for anything specific to macOS).
- **VER-007** — Judgment by the independent reviewer (reads the recovery and backup code for any write outside SWBPIPE's own folder or into the project file, any connection, and any model supplied by the window for recovery).
- **VER-008** — Executable check (observes `git log --follow` of every path, kept or since removed, in `product/crates/project-store/`, `product/app/` and `product/window/shell/`) and Judgment by the independent reviewer (reads each path the check reports as moved and later removed, and names any whose work was written afresh in its place rather than adapted): the files are listed with `git ls-tree -r a47e75ffc9` for each location of P-28a and P-28b read from `EarlierVersionAccount.csv`, and the check fails, naming the file, for each one no path's history reaches.
- **VER-009** — Comparison with a named reference (DEL-02-01's recorded results of the earlier version at `a47e75ffc9`, for the bound set G1 to G3): every recorded case solved in the product, recorded in a project, written over an existing project file and read from the reopened file, and every recorded case solved again after the last save, followed by a simulated crash and recovery, with the recovered work read through the result reader (IF-04) and every result it yields, held to PRD/CON-01's four clauses as `docs/PRD.md` states them; run by the author and again by the reviewer at the reviewed head.
- **VER-010** — Comparison with a named reference (the independent expected values of the carried and new reference packages and benchmark models, DEL-02-02 to DEL-02-04, held to PRD/CON-02's rule through DEL-02-01's comparison, and by its reference's own criterion only where PRD/CON-02 keeps that criterion): each model of the set fixed at the base commit is solved by its own accepted entry point, recorded in a project, written over an existing project file, read from the reopened file and compared against base and head under CLM-007's rule (a value met at base and missed after, a miss larger after, a model that no longer solves, or any inherited miss not on the owner's list of TBD-003 fails; a miss present and no larger at both is reported by name with both values).
- **VER-011** — Executable check, run by the independent reviewer at the reviewed head (observes the comparisons of VER-001 and VER-003, and VER-009's comparison, rerun by the reviewer): the reviewer runs the decisive comparisons and reports any difference.
- **VER-012** — Executable check (observes, for each kind of file REQ-006 lists, the backup's bytes against the file replaced when SWBPIPE writes that kind over an existing file): which piece carries it for the kinds other than the project file and the CAEPIPE model file is TBD-001.
- **VER-015** — Executable check (observes the bytes at the destination after a write whose backup cannot be made): with SWBPIPE's own folder made unwritable, a project file is written over an existing file of known bytes and the destination is compared byte for byte with those bytes; as a control, the same write with the folder writable again replaces the file and keeps its backup.
- **VER-016** — Executable check (observes the recovered work when execution is stopped deterministically at the acknowledgement of an applied change, an undo, and a redo, with no subsequent write to recovery storage able to complete before termination): VER-001's models are changed, and at the exact return of the applied acknowledgement (using a test-only hold or publication gate before killing the process—leaving production crash-recovery behaviour unchanged—so an asynchronous write scheduled after acknowledgement cannot race the kill) SWBPIPE is killed, started again, and the recovered work compared with the open model and history position just before the crash, including the last change and again after killing right after an undo and right after a redo; as a failing control, a stand-in that acknowledges before committing its recovery record must fail the check, while an implementation that commits recovery data before acknowledging passes.
- **VER-017** — Executable check (observes the models undo and redo give on the recovered history against independently computed expected states and against the same undo/redo sequence on the pre-crash history): on the recovered two-request history containing an assistant request A editing X, an intervening person edit to unrelated Y, assistant request A editing Z, a second assistant request B making changes of its own, and one already-undone change, the check undoes each change in turn from the last, redoes the undone change, and (from fresh recoveries of the same history) invokes group undo for **both** request A and request B — comparing each resulting model field by field with its independently expected state (in particular verifying that undoing request A reverses both X and Z while preserving the person's intervening edit Y and request B's changes, and that undoing request B reverses all of request B's changes while preserving request A's changes and Y, rather than restoring a pre-request snapshot or dropping the second request's group index).
- **VER-013** — Judgment by the independent reviewer (reads the pull request's diff against CLM-005 and TBD-001 and names any act that belongs to another piece of work or is unallocated).

## Governing Values and Decisions — Axiology

- **AX-001** — Better is less code: one backing-up writer in MOD-14, and
  recovery that holds and restores the records the operations and the
  change history already keep, rather than a second record of changes or a
  backup written for each kind of file. That may never be gained by losing
  a byte of a replaced file, or a change, its author or its request, from
  recovered work.
- **AX-002** — Better is nothing for the person to set up: recovery and
  backups work as installed, every time. That may never be gained by
  writing recovery data or backups into a file the person keeps, or by
  anything of them leaving the machine.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001, OBJ-005 | REQ-001, CLM-002 | AC-001 | VER-001, VER-011 | The model captured just before the crash is the reference, which the criterion fixes. The saved-then-changed project tells recovery from reopening the saved file, which lacks the unsaved changes and fails; the never-saved model tells recovery from one keyed to a saved file; changes by both authors fail an implementation that drops the assistant's. The record kinds, their fields and the origins are enumerated from DEL-05-01's definition and DEL-05-02's list, with each field filled in at least one valid record of its kind (including both an assistant-marked value and a confirmed value without the mark), so a recovery that keeps only the kinds a test model happens to hold, drops a field a test model would have left empty, or keeps origin as a flag for the author, fails, and a kind, field or origin the check has no value for fails by name. The process is killed, not closed, so recovery data written only on an orderly close is absent and fails; deterministic holding at acknowledgement in VER-016 closes the async-write kill race. Whether recovery is offered or made on start is not settled, and the check holds either way. That the last change and history position come back is also AC-016's own criterion. |
| OUT-001 | OBJ-001, OBJ-005 | REQ-002, CLM-002 | AC-002 | VER-001, VER-011 | Two requests let the check tell request groups apart, and a change undone before the crash makes the history's position and the change waiting to be redone part of what is compared: an implementation that restores the model but not the history, drops the redo steps or the position, or loses an author, request, origin, group or the assistant's mark, differs from the captured history and fails. That undo and redo then work on the recovered history is AC-017's. |
| OUT-001 | OBJ-005 | REQ-003 | AC-003 | VER-002 | An implementation that holds unsaved work by writing the person's file changes its bytes and fails; one that holds it in a file beside the project file, such as a database's write-ahead side file, leaves the main file's bytes alone but is read by the project file's reader from the copied folder and fails; one that recovers from anything but SWBPIPE's own folder still offers or restores the work once that folder's recovery data is removed and fails. The save afterwards shows the recovered work reaches the file at the person's save. |
| OUT-001 | OBJ-001, OBJ-005 | REQ-003, REQ-004 | AC-004 | VER-001, VER-007 | Recovery that depends on the window cannot run with no window process and fails VER-001; whether the window supplies a model, and whether anything is written elsewhere or sent, is the reviewer's reading of the code. That nothing leaves the machine is also shown by DEL-10-01's and DEL-11-02's containment checks. |
| OUT-002 | OBJ-001 | REQ-005, CLM-003, TBD-002 | AC-005 | VER-003, VER-011 | Three different models make each replaced file distinct: a copy of the file just saved, a backup only of the first file, or a backup made only once a setting is turned on, differs from the file replaced and fails. Starting from bytes SWBPIPE did not write fails a backup limited to files it recognises. The file on a second volume fails a backup that works only on the volume holding SWBPIPE's own folder, such as one made only by cloning, which cannot cross volumes. A backup kept inside the project file is not a file of its own in SWBPIPE's folder and fails; VER-007 reads the code for it as well. How many backups are kept is not settled, so each is checked when it is made. |
| OUT-003 | OBJ-001, OBJ-005 | REQ-001, REQ-003, REQ-005, REQ-007 | AC-006 | VER-005 | The shown values with their labels are compared with the values entered; a window that shows the saved file's value, or nothing, or drops the assistant's change, fails, and so does a product whose project file holds the assistant's change before the person saves. Whether the step must also be shown failing when its outcome is made false is not settled (ontology). |
| OUT-002 | OBJ-001 | REQ-006, TBD-001 | AC-007 | VER-012 | The population is the files the requirements have SWBPIPE write (REQ-006), not a list of writers that happen to exist. For the project file the criterion is shown by AC-005; for the CAEPIPE model file, by DEL-09-01's work. Library files and SWBPIPE's own recovery data enter only if the points the ontology leaves open are settled so. For the other kinds the criterion cannot be examined until TBD-001 is settled, and it is not passed meanwhile. |
| OUT-001 | OBJ-005 | REQ-007 | AC-008 | VER-004 | The capabilities are taken from the list, not from a list the check writes; a capability that opens or deletes recovery data or a backup and is served as an assistant tool fails, and so does one the scripted client can call with effect. |
| OUT-002 | OBJ-001 | REQ-008, CLM-001 | AC-009 | VER-006 | A call outside MOD-14's location fails the search; an entry of MOD-14 that only macOS could serve is the reviewer's reading. |
| OUT-002 | OBJ-001 | REQ-010, CLM-004, CLM-006 | AC-010 | VER-009, VER-011 | A recorded case that no longer solves, loses a value, ends in another support state, or differs beyond PRD/CON-01's test after passing through the save over an existing file fails. Whether recovered work holds results is not settled (ontology); the check does not take it from the pull request but reads the recovered work through the result reader, so a product that recovers results and says it does not still has every result it yields compared, and a product that recovers none yields none to compare. Requests outside the bound set are held to their expected values by AC-012. |
| OUT-001 | OBJ-001 | REQ-009, CLM-003 | AC-011 | VER-008 | The check covers every file of the locations of both P-28a (OUT-001) and P-28b (OUT-002), listed from the tree at `a47e75ffc9`, not from what was moved. A fresh rewrite at the new location has no history reaching the old path and fails, naming the file; so does moving one file of a folder and writing the rest afresh. A file moved and then removed, with its work written afresh in its place, passes the history and is named by the reviewer. DEL-01-06's later check relies on this. |
| OUT-002 | OBJ-001 | REQ-011, CLM-004, CLM-007, TBD-003 | AC-012 | VER-010 | The set is fixed at the base commit, so a model the change breaks is a failure, not "not yet solvable". Benchmarks that call the solver's parts directly never pass through the project store and are outside the set. Each is held to PRD/CON-02's rule (decomposition section 3; DL-50); no threshold is set here. A result changed in passing through the save and reopen beyond the rule fails, a miss larger at head fails, and an inherited miss present and no larger at both is reported by name with both values and fails unless on the owner's list (TBD-003), and a result missing for an expected value of a quantity a requirement asks for fails. |
| OUT-002 | OBJ-001 | REQ-005 | AC-015 | VER-015 | A writer that overwrites the destination after its backup has failed leaves different bytes there and fails; the control fails a writer that never overwrites at all. What the person is told is not settled and is not examined. |
| OUT-001 | OBJ-001, OBJ-005 | REQ-001 | AC-016 | VER-016 | A product that holds recovery data at intervals, or after some delay, loses the last change and fails; a product that holds each change as it is reported applied passes. This is Agent 0's settled reading of PRD/REQ-081 (REQ-001). The check kills SWBPIPE's processes; a power failure or a failure of the machine is not examined, a limit of the check and not of the requirement. |
| OUT-001 | OBJ-001, OBJ-005 | REQ-013, CLM-002, CLM-003 | AC-017 | VER-017 | The expected models are independently computed expected states (and the same undo/redo sequence on the pre-crash history), not pre-request snapshots captured as changes were made — so a selective undo of assistant request A that reverses X and Z while preserving an intervening person edit Y passes, whereas restoring a pre-A snapshot loses Y and fails. Invoking group undo for both assistant request A and assistant request B from fresh recoveries catches a recovered group index that works only for one request, as well as a recovery that restores the history as a list of entries undo cannot use or loses what undo needs to take a change back. |
| OUT-003 | OBJ-001, OBJ-005 | REQ-012, CLM-005 | AC-013 | VER-013 | The owners come from section 15, `Deliverables.csv` and the account. The reviewer's reading establishes the boundary; no test does. |
