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
a file the person keeps only when the person saves it (PRD/REQ-076). A clean
model says nothing about unsaved pack drafts or project records.

The piece of work is DEL-06-02 in PKG-06, "Projects, history and libraries",
of the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 14 to 16). It is in phase 4, capability, and of
size L. Recovery across documents and backup across all file writers share
the native storage boundary but require separate failure tests.

| Scope item | What this piece contributes | Objectives | PRD |
|---|---|---|---|
| SOW-155 | Unsaved work held for crash recovery includes the assistant's changes, and holding or recovering it writes nothing into a file the person keeps: what the assistant changed reaches such a file only when the person saves it. | OBJ-005 (activity E: files stay with the person) | PRD/REQ-076; PRD/REQ-081 |
| SOW-166 | SWBPIPE recovers unsaved work, and its change history, after a crash. | OBJ-001 (activity A works from start to finish) | PRD/REQ-081 |
| SOW-167 | SWBPIPE keeps a backup of the file it replaces when it overwrites a file. | OBJ-001 | PRD/REQ-081 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with four of this
piece's own:

- **Unsaved work** includes the open model even if never saved, pack drafts,
  history and acknowledged additions to the project, including recorded
  solves and their results, outcomes, imports and export records. A change
  acknowledged in any one survives even when the model itself is clean.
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
- **OUT-002** — File protection in MOD-14's atomic writer at
  `product/crates/project-store/`. MOD-19 requires every current
  writer to refuse an occupied name and request Save As to a new one.
  For any future safe overwrite it routes the file through MOD-14 first
  for an exact backup in SWBPIPE's own local folder only. Serves SOW-167.
- **OUT-003** — The checks that show OUT-001 and OUT-002: the recovery and
  backup tests, which are this piece's targeted regression checks, and this
  piece's step file for the real-window runner, in this piece's own folder
  `product/checks/real-window/steps/DEL-06-02/` (`execution/PRODUCT_STRUCTURE.md`,
  Locations), which names the requirements it shows, PRD/REQ-081 and
  PRD/REQ-076 among them. Serves SOW-155, SOW-166 and SOW-167.

Claims:

- **CLM-001** — Where the work lands (section 15). DEL-06-02 changes MOD-14,
  the project store, adds through IF-29 and changes file acts in MOD-19, and
  adds to MOD-25, the window shell, through IF-28. It defines no published
  entry (section 14) and removes no departure from the order (section 13).
  MOD-14 and MOD-19 are high consequence (section 13). DEL-10-01 defines
  IF-29. Each capability is declared once with its permitted layers. File
  acts belong to the person. Undeclared calls are refused. IF-28 allows
  adding a panel without changing the shell. The extension point is
  defined by DEL-10-06. DEL-06-04 defines IF-15 for models. DEL-06-01
  changes it to the project file holding results and the other records
  required by PRD/REQ-080. This piece leaves that content intact. Section 17
  lists "the file-cloning call used by backups, in MOD-14" among the three
  places what is macOS-only is kept, behind their own entries (PRD/CON-08).
- **CLM-002** — When the work may start, and what waits on it. It is in
  phase 4 (`Deliverables.csv`). MOD-14 order: DEL-06-04 > DEL-06-01 >
  DEL-06-02 > DEL-09-01 > DEL-09-03 (section 15). So DEL-06-04, which opens
  and saves a model file with the atomic write carried, and DEL-06-01, which
  makes it the project file, land in MOD-14 before this piece; DEL-09-01
  (export to CAEPIPE 15.10) and DEL-09-03 (CAEPIPE results side by side) land
  in MOD-14 after it. MOD-19 file acts follow DEL-10-01 and DEL-06-01. Other entries
  used for both checks are defined in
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
    PRD/REQ-081 and PRD/REQ-076. Include history, attribution, drafts and
    project records even without a model edit.
  - P-28b, "Backup on overwrite, and the atomic writer", at
    `apps/desktop/src-tauri/src/backup.rs` and
    `apps/desktop/src-tauri/src/atomic_report_package_save.rs` at
    `a47e75ffc9`. DEL-06-04 moves the writer first. This piece moves
    `backup.rs` and tests it separately. Keep the exact prior bytes for
    any future overwrite under REQ-005. The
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
  Under section 15, run both PRD/CON-01 and PRD/CON-02 through the changed
  numerical paths, including separate reads after Save As, after each
  supported overwrite and after recovery. Release nothing here. Honour
  only individual results already released by case, quantity and
  requirement with independent evidence. No state is released. Refer
  uncovered results and changed states to the owner, with the check unmet.
- **CLM-005** — What neighbouring pieces own, which a builder might take for
  this piece's: the operations, their one list and the recording of each
  change's author, request and origin (IF-08) are `DEL-05-02`'s; the change
  history itself, with undo, redo and request groups (IF-09), is
  `DEL-05-03`'s. This piece keeps it through crash recovery outside the
  project file, which holds the history of saved states. The model file,
  the atomic writer, open and save
  and the re-open check are `DEL-06-04`'s; the project file, what it holds
  (IF-15), its reader, and the history of saved states are `DEL-06-01`'s; the
  close guard, which asks the native side about unsaved work (P-28c), the
  native side that holds the open model, the boundary IF-22 and the
  capability list IF-29 itself are `DEL-10-01`'s; the window shell and IF-28
  are `DEL-10-06`'s; the CAEPIPE model file's export with its atomic write,
  read-back and prior backup for any future replacement (P-42) is
  `DEL-09-01`'s. Refusing the assistant the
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
- **CLM-007** — A miss a piece did not cause, as Agent 0 settled it: "A piece is stopped by an expected value that agreed at its base and misses at its head, and by a miss at its base that is larger at its head. A miss present and no larger at both is reported by name with both values and stays unmet for the product; it stops the piece unless it is on a list of misses the owner has let stand for the time being, kept in the repository with the owner's decision beside each entry. Nothing goes on that list except by the owner's decision, which CON-02 already brings about: the measurement reports each miss to the owner with its cause. A miss on the list that grows fails." Its reason: "letting a known miss stand is accepting a risk, which is the owner's; and without such a list CON-04's check could pass no change while any inherited miss exists." The authority: `AGENTS.md`, "The owner's" (HELP_HUMAN "may settle a matter of precision or detail that cannot otherwise be resolved, by a practical resolution within normative engineering practice, recording the resolution and its reason in the governing scope"). It concerns PRD/CON-02's expected values only; the comparison with the earlier version's recorded results under PRD/CON-01 stays blocking (AC-010). DEL-02-01 keeps that list with its references and applies it in the comparison. Only the owner adds or removes entries.
 — DEL-02-01 keeps the inherited-miss list with the references and the comparison reads it. A new, growing or unlisted expected-value miss stops the work. A listed miss no larger than at base is reported by name with both values and remains unmet for the product. Only the owner adds or removes entries, with the decision beside each, because accepting risk is reserved to the owner. No exception applies to PRD/CON-01.
- **CLM-008** — On 31 December 2026 the owner decided, “Keep the strict
  guarantee. Require Save As to a new name whenever a safe overwrite
  cannot be guaranteed.” No current writer can guarantee an exact
  prior backup through replacement. All must refuse occupied names.
  A last check followed by overwrite can miss another program's final
  write. Inspection after exchange is too late, even if the files are
  swapped back. None of these methods is allowed. A future replacement
  requires independent evidence of the guarantee before use. Keep each
  backup in SWBPIPE's own local folder only, never beside a destination.
  The separate demonstrations on project, CSV, report and rule pack in
  decomposition §16 remain due. Refusal, saving under a new name and a
  separate test of the backup operation cannot establish an overwrite.

Not settled by the sources, and stated here as such:

- Whether recovery is offered to the person after a crash, for the person
  to accept, or made automatically when SWBPIPE starts again. Every check
  here holds either way: where recovery is offered, it accepts the offer as
  the person.
- Whether SWBPIPE writes or edits library files. The scope of DEL-06-03,
  library files, records it as not settled: PRD/REQ-009 asks that the
  person keep and use them, and "no source asks SWBPIPE to write them"
  (bears on REQ-006).
- What becomes of recovery data once the work is saved, or once the person
  declines to recover it.
- How many backups are kept, and for how long.
- What the window shows of backups.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Recover all acknowledged unsaved work after a crash, in
  every document, record and field, including every recorded solve even
  when there is no unsaved model edit. This holds for a project saved before and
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
  IF-09, and pending marks and confirmations across model and pack. The origin and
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
  the documents and project records it holds; the window holds no model of its own and supplies none
  for recovery. Source: IF-22, what must hold ("The window holds no model of
  its own"; section 14); decomposition section 17 (one native authority
  holds the open model, its history and its results).
- **REQ-005** — Protect the project file in MOD-14's atomic writer. With
  installed settings and no opt-in, on the volume holding SWBPIPE's
  own folder and every other volume, refuse any occupied destination
  and direct the person to Save As with a new name (CLM-008).
  Write the whole file privately on the destination volume. Flush it,
  sync it to disk, successfully close the writing handle and verify
  the staged file, including any required re-open check. Only then
  place it atomically and exclusively. Placement itself must fail if
  the name is taken, even at that instant. After placement attempt a
  bounded folder sync. If it fails or cannot complete, log it and report
  the file saved with durability uncertain. Never retry placement or
  remove a file at the chosen name as cleanup.
  On cancellation, conflict, refusal or failure preserve the source file,
  the open model and pack, history, unsaved changes and each document's
  clean or changed status, the original destination and any new claimant.
  Leave a still-free name empty on failure before placement. Keep the
  work available to save. Report any completed placement accurately.
  No current writer may overwrite. Before adding replacement, prove
  independently that the writer first keeps and verifies an exact copy
  of the existing file and guarantees through replacement that it is
  replacing that very file and those bytes. If either step fails, refuse.
  Never check then overwrite, exchange and swap back, or use after-the-fact
  inspection as proof. Each backup stays in a separate file in SWBPIPE's
  own local folder on the person's machine, never in the project, beside
  any destination or sent anywhere.
  Basis in PRD/REQ-080 and REQ-081, SOW-167, P-28b, `Deliverables.csv`
  DEL-06-02 and decomposition §12.
- **REQ-006** — MOD-19 applies REQ-005 to every file saved or exported
  for the person. Every current writer must refuse occupied names and
  require Save As to a new name. All require successful private staging,
  flush, file sync, close and verification before exclusive placement,
  then bounded folder sync and truthful reporting of uncertainty.
  Cover the model (DEL-06-04), project (PRD/REQ-080), rule pack
  (PRD/REQ-050), CAEPIPE MBF and accompanying files (PRD/REQ-060),
  results CSV including support summaries (PRD/REQ-043),
  recorded rule outcomes CSV
  (DEL-08-01), hanger schedule (PRD/REQ-022), side-by-side CSV
  (DEL-09-03), report PDF (PRD/REQ-082) and any other writer, including
  a library writer if provided. Route every future safe replacement
  through the same prior MOD-14 backup in SWBPIPE's own local folder
  only, with no sidecar (§15, PRD/REQ-081, SOW-167). DEL-09-01 checks
  its export through this path when it lands.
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
  of any kind"). Name and falsify each observed IN item in the steps
  (§15, IF-28 and IF-29, DEL-01-04). The window tests implement `docs/PRD.md`
  §7 ("Each requirement is shown by using the product, in the real
  application window, on a model built for the purpose").
- **REQ-008** — What is macOS-only in making backups, any file-cloning call
  among it, sits inside MOD-14 behind its own entries, so that nothing
  outside MOD-14 depends on it and Windows is not made harder. Source:
  PRD/CON-08 ("Windows follows the first release and must not be made harder
  by how the first is built"); decomposition section 17; P-28b (serves
  PRD/CON-08).
- **REQ-009** — Move P-28a and the backup portion of P-28b into the new structure with their
  history. Retain the writer DEL-06-04 moved. Adapt only there, so every file their locations held at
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
  This piece releases no recorded result. Source: PRD/CON-01; decomposition section
  15 ("Numerical changes"; "What CON-01 releases").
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
  ("Numerical changes"; reference data);
  DL-50.
- **REQ-012** — DEL-06-02 shall perform no act owned by another deliverable,
  and shall perform no act owned by another package: the acts named in
  CLM-005 belong to `DEL-05-02`, `DEL-05-03`, `DEL-06-04`, `DEL-06-01`,
  `DEL-10-01`, `DEL-10-06`, `DEL-09-01`, `DEL-11-01`, `DEL-11-04`,
  `DEL-11-02`, `DEL-01-04`, `DEL-02-01`, `DEL-02-02`, `DEL-02-03`,
  `DEL-02-04` and `DEL-01-06`. Source: decomposition section 15, Allocation,
  `Deliverables.csv` and
  `EarlierVersionAccount.csv`.
- **REQ-013** — The change history is kept through crash recovery so that
  it works as before: on the recovered history, undo and redo, of one change
  or of one request's changes together, give the models and working packs they would have
  given on the history just before the crash. Source: section 14, IF-09
  (request groups across model and open rule pack), P-25c, P-28a,
  PRD/REQ-007, PRD/REQ-071 and PRD/REQ-081.

- **AC-001** — On two test models, one a project saved and then changed and one never saved, between them holding records of every record kind of DEL-05-01's definition so that each field that definition gives a kind is filled in at least one valid record of its kind (including both a value carrying the assistant's mark and a separately confirmed value carrying the confirmation without the mark) and a value of each origin DEL-05-02/REQ-005 lists (a library value with its file and version among them), each holding unsaved changes made by the person and by the assistant for two different requests (with an unrelated person edit interleaved between two changes of one assistant request) and one change undone, after a simulated crash, a restart and, where SWBPIPE offers the recovered work, the person's acceptance, the recovered model's records equal, in full and field by field, the records of the open model just before the crash. Verified by VER-001 and VER-011.
- **AC-002** — On the same two models, the recovered change history equals the change history just before the crash: the same changes in the same order, the same position in it with the undone change still waiting to be redone, each change with the same author, request and origin of its values, the same request groups, and the same marks on values the assistant entered. Verified by VER-001 and VER-011.
- **AC-003** — While unsaved work is held for recovery, after the crash and after recovery, the project file is byte for byte as at its last save and, read by its own reader together with whatever lies beside it in its folder, holds the model as saved; with the recovery data in SWBPIPE's own folder removed, SWBPIPE neither offers nor restores any of the unsaved work; after recovery and the person's save, the reopened file holds the recovered model. Verified by VER-002.
- **AC-004** — Unsaved work is held for recovery, and recovered, by the native side with no window running, and no code of the window supplies a model for recovery; no recovery data or backup is written outside SWBPIPE's own folder or into the project file, or sent over any connection. Verified by VER-001 and VER-007.
- **AC-005** — With installed settings choose a file SWBPIPE did not write, then each preceding save, for three different models in succession. Repeat on another volume. Each current attempt refuses the occupied name, leaves that file intact and succeeds under a new name. Reopen each save to the intended model. Independently require MOD-14 to keep each prior file byte for byte in a separate file in SWBPIPE's own local folder on both trials and to report a blocked copy. Any future supported replacement must prove the exact prior backup through replacement each time. Verified by VER-003 and VER-011.
- **AC-006** — After a simulated crash and restart, recover unsaved work in the real window, accepting recovery if offered. Show the person's value and the assistant's change with their labels as before the crash. With and without recovery, refuse the existing name, leave that project unchanged, save under a new name and reopen to both values. Apply REQ-005 to any future replacement. Verified by VER-005.
- **AC-007** — Every current writer in REQ-006 refuses occupied names, protects a late claimant at placement and saves the verified file under a different free name. Independently require the MOD-14 backup and blocked-copy checks. For any future replacement require an exact prior backup, refusal without loss if the copy or guarantee fails and successful Save As. Verified by VER-003 and VER-012.
- **AC-008** — Each capability this piece adds to the list that opens or deletes recovery data or a backup is declared for the person only, and called by the scripted client as the assistant it is refused and leaves recovery data and backups unchanged. Verified by VER-004.
- **AC-009** — No file of the new structure outside MOD-14's location calls a file-cloning call or any other macOS-only call used for backups, and MOD-14's entries expose nothing specific to macOS. Verified by VER-006.
- **AC-010** — On every recorded case of the bound set (G1 to G3), the results solved in the product, recorded in a project, saved under a new name and through every supported replacement path and read from the reopened file meet PRD/CON-01's test as `docs/PRD.md` states it against DEL-02-01's recorded results. Every case solved and recorded since the last save is recovered in full and read through IF-04 without a new solve, meeting the same test under CLM-004. Verified by VER-009 and VER-011.
- **AC-011** — Every file that the locations of P-28a and P-28b held at `a47e75ffc9`, a folder taken file by file, is reached by the history of a path in the locations this piece lands in (`product/crates/project-store/`, `product/app/`, `product/window/shell/`), whether that path remains or was later removed, and no file so moved and removed has its work written afresh in its place. Verified by VER-008.
- **AC-012** — Every reference package and benchmark model of REQ-011's set, fixed at the base commit, solved, recorded in a project, saved under a new name and through every supported replacement path and read from the reopened file, and separately read after crash recovery of the unsaved solve, meets its expected values by PRD/CON-02's rule through DEL-02-01's comparison, or, for what PRD/CON-02 keeps, by the criterion its reference states: a value met at the base commit and missed after fails, and so does a miss that is larger after; a miss present and no larger at both is reported by name with both values, stays unmet for the product, and fails unless it is on the list of misses the owner has let stand (CLM-007), where a listed miss that grows fails; one that solved before and does not after fails. Verified by VER-010.
- **AC-015** — On refusal, cancellation, conflict or failure preserve the source file, open model and pack, history, unsaved changes and clean or changed status, original destination and any new claimant. Before placement report that nothing was saved. For an occupied name or an unavailable backup guarantee require Save As to a new name. The person can still save the same work. Verified by VER-015.
- **AC-016** — When SWBPIPE is killed at the instant a change (or an undo or redo) is reported applied, with no further recovery write allowed to complete after that acknowledgement, every change applied before the crash, the last one and the history position included, comes back with the recovered work. Verified by VER-016.
- **AC-017** — On the recovered history of AC-002, each change undone in turn from the last, the undone change redone, and each request's changes undone together give the independently expected models: undoing one change reverses that change; redoing restores it; and undoing one assistant request's changes together reverses all of that request's changes while preserving an unrelated change the person made between them (PRD/REQ-071; IF-09), matching what the same undo and redo steps give on the pre-crash history. Verified by VER-017.
- **AC-013** — The work contains none of the acts CLM-005 gives to other pieces of work. Verified by VER-013.
- **AC-018** — With a clean model, a changed open rule pack, a recorded solve, a recorded outcome, an import and an export record each activate the native guard and survive a kill on acknowledgement, separately and together. Recover exact versions, draft status, results and comparison bindings without a solve or a write to the person's files. Saving only one document leaves all unsaved work on the others recoverable. Verified by VER-018.
- **AC-019** — After Stop, kill and recovery of one assistant request spanning a load and a rule, undo that request as one change and redo it. Preserve an intervening unrelated change by the person, attribution, origins, pending marks, confirmations and separate revisions. A dependent change must never be silently dropped or leave either document partly undone. Verified by VER-019.

## Production and Verification Method — Praxeology

Choices that define the product:

- Recovery reads and restores the records IF-08 and IF-09 already keep for
  each change; it keeps no second record of who made a change. This piece
  uses MOD-09 and does not land in it (section 15: "Using a part is not
  landing in it").
- Test recovery, MOD-14 backup success and failure, and the current
  MOD-19 file acts independently. Require occupied-name refusal and
  exclusive Save As on every current writer. Exercise the prior and
  blocked backup paths through each future safe replacement too.
  Exercise the shared path at this change with direct project records
  and the IF-09 second document if necessary. Require actual writers and
  pack operations at first availability. Their absence never counts as
  evidence for those routes.
- Move P-28a and P-28b’s backup with history, using the already moved writer
  (section 11); the earlier version's code is not edited where it stands
  (PRD/CON-07).
- This piece bears on persistence and on a destructive operation, writing
  over a file (`AGENTS.md`, Verification). The author adds VER-001 and
  VER-003 as the targeted regression checks, and the reviewer runs VER-011,
  the decisive comparisons, at the reviewed head. The recovery and backup
  tests are cheap and run on every change that bears on them (section 16).

- **VER-001** — Executable check (observes the recovered model's records and change history against those captured just before the crash, natively with no window process): the test models are a saved-then-changed project and a never-saved model, between them holding records of every record kind enumerated from DEL-05-01's definition so that each field that definition gives a kind is filled in at least one valid record of its kind (including both a value carrying the assistant's mark and a separately confirmed value carrying the confirmation without the mark), and a value of each origin enumerated from DEL-05-02/REQ-005's list, a library value with its file and version among them, with unsaved changes by the person and by the assistant for two requests (including an unrelated person change between two changes of one assistant request) and one change undone, the model and expected selective-undo states recorded before the crash, and the check fails, naming it, for a kind with no record, a field left unfilled in every valid record of its kind, or an origin with no value; after the last change the check makes no call into the store or the recovery code and, as soon as that change is reported applied, kills SWBPIPE's processes with no orderly close, starts SWBPIPE again, accepts any offer of the recovered work as the person, and compares in full, field by field, the records with the origin and mark held on each value, the changes, the history's position and the change waiting to be redone, the authors, requests, origins, request groups and marks.
- **VER-002** — Executable check (observes the project file's bytes, its content as its own reader reads it with whatever lies beside it, and where the recovered work comes from): while work is held, after the crash and after recovery, the project file's bytes are compared with those after its last save and a copy of its whole folder as it then stands is opened by the project file's reader and its model compared with the model saved; SWBPIPE started after the crash with the recovery data in its own folder removed must neither offer nor restore any of the unsaved work; after recovery the person saves and the reopened file's model is compared with the recovered one.
- **VER-003** — Executable checks on the volume holding SWBPIPE's own folder and on another volume. With installed settings, start with known bytes SWBPIPE did not write. For three different models in succession choose that file first, then the preceding save. Require refusal and Save As under VER-015, check each old file unchanged and reopen each new one to the intended model. Separately exercise MOD-14's backup operation on each prior file. Compare each copy immediately with independent prior bytes, verify its location and separation and check no sidecar. Then block the copy and require failure. If replacement is added, establish independently how the guarantee holds, repeat the sequence through each such path and check the exact copy before replacement and its retention afterwards. Challenge it with another writer changing the file after backup. Any loss of the guarantee must prevent replacement. Report refusal, new saves, copies, blocked copies and actual replacements separately on each volume.
- **VER-004** — Executable check (observes the capability list's declarations and the scripted client's calls): the capabilities this piece adds are read from the list itself, each that opens or deletes recovery data or a backup must be declared for the person only, and each is called by the scripted client as the assistant, which must be refused with recovery data and backups unchanged.
- **VER-005** — Executable check in the real window. Use DEL-01-04's runner and this piece's step file in `product/checks/real-window/steps/DEL-06-02/`, naming PRD/REQ-081 and PRD/REQ-076. Enter one value as the person and have the scripted client change another as the assistant. Kill on acknowledgement and continue in a fresh process (DEL-01-04/AC-001). Accept any recovery offer as the person. Compare both shown values and labels with the entries. Check the old project file lacks the assistant's change. Choose that file to save the recovered work. Verify refusal, unchanged file and retained work, then save under a new name. Check the backup and replacement separately if supported in future. Reopen and check both values. Repeat the file checks in a fresh session without recovery. Falsify each shown outcome and require the corresponding step to fail.
- **VER-006** — Executable check (searches every file of the new structure outside `product/crates/project-store/` for any file-cloning call and other macOS-only calls used for backups) and Judgment by the independent reviewer (reads MOD-14's entries for anything specific to macOS).
- **VER-007** — Judgment by the independent reviewer (reads the recovery and backup code for any write outside SWBPIPE's own folder or into the project file, any connection, and any model supplied by the window for recovery).
- **VER-008** — Executable check (traces Git history across all merge parents for every path, kept or since removed, in `product/crates/project-store/`, `product/app/` and `product/window/shell/`) and Judgment by the independent reviewer (reads each path the check reports as moved and later removed, and names any whose work was written afresh in its place rather than adapted): the files are listed with `git ls-tree -r a47e75ffc9` for each location of P-28a and P-28b read from `EarlierVersionAccount.csv`, and the check fails, naming the file, for each one no path's history reaches.
- **VER-009** — Comparison with a named reference (DEL-02-01's recorded results of the earlier version at `a47e75ffc9`, for the bound set G1 to G3): every recorded case solved in the product, recorded in a project, saved under a new name and through every supported replacement path and read from the reopened file, and every recorded case solved again after the last save, followed by a simulated crash and recovery, with the recovered work read through the result reader (IF-04) and all expected outputs present without re-solving, held to PRD/CON-01's four clauses as `docs/PRD.md` states them; run by the author and again by the reviewer at the reviewed head.
- **VER-010** — Comparison with a named reference (the independent expected values of the carried and new reference packages and benchmark models, DEL-02-02 to DEL-02-04, held to PRD/CON-02's rule through DEL-02-01's comparison, and by its reference's own criterion only where PRD/CON-02 keeps that criterion): each model of the set fixed at the base commit is solved by its own accepted entry point, recorded in a project, saved under a new name and through every supported replacement path, read from the reopened file, and separately recovered after a kill on acknowledgement of an unsaved solve, read through IF-04 without re-solving and compared against base and head under CLM-007's rule (a value met at base and missed after, a miss larger after, a model that no longer solves, or any inherited miss not on the owner's list maintained by DEL-02-01 fails; a miss present and no larger at both is reported by name with both values).
- **VER-011** — Executable check and comparison with the named references of VER-009 and VER-010 (independent reviewer at the reviewed head). Repeat VER-001, VER-003, VER-009, VER-010, VER-012 and VER-015 to VER-019 as applicable. Report recovery, Save As and overwrite results separately.
- **VER-012** — Executable check independent of recovery. Enumerate every native file act under REQ-006 and IF-29. At first availability exercise each through the real window, including model, project, ordinary results and support summary CSV, recorded rule CSV, hanger schedule, side-by-side CSV, report PDF, pack, MBF and accompanying files. Use distinct known bytes. Follow VER-015 on each writer. Trace the private write, flush, file sync, close, verification, exclusive placement and bounded folder sync. Force failures at those stages. Demonstrate that each fault was reached. Check saved bytes and uncertainty after an incomplete folder sync. Repeat with a second writer taking a free name after choice, after staging and at placement. Check its bytes even after cleanup. Retry with another free name and compare the complete output. Either actor can prepare content. Only the person saves. Require scripted file acts as the assistant to fail without effects. Test MOD-14 separately under VER-003. If safe replacement is added, verify each writer's exact backup before replacement, its retention, the new bytes and refusal on a blocked backup. No early refusal counts for any later stage or backup. A missing writer remains unproved.
- **VER-015** — Executable check with clean and changed work. Prevent writing to SWBPIPE's own folder, choose an occupied name and require refusal. Restore access and require the same refusal from every current writer. Check the instruction to use Save As, cancellation and a successful retry of the same work at a free name. On every conflict, refusal, cancellation and failure compare the source file, open model and pack, history, unsaved changes and clean or changed status, original destination and any new claimant to independent snapshots. Check files byte for byte, including a late claimant's own bytes. Check a still-free name remains empty before placement. Verify both files after retry. If replacement becomes safe, force backup failure on that route, verify refusal and preservation, then restore the folder and check successful replacement and the exact prior backup.
- **VER-016** — Executable check (observes the recovered work when execution is stopped deterministically at the acknowledgement of an applied change, an undo, and a redo, with no subsequent write to recovery storage able to complete before termination): VER-001's models are changed, and at the exact return of the applied acknowledgement (using a test-only hold or publication gate before killing the process—leaving production crash-recovery behaviour unchanged—so an asynchronous write scheduled after acknowledgement cannot race the kill) SWBPIPE is killed, started again, and the recovered work compared with the open model and history position just before the crash, including the last change and again after killing right after an undo and right after a redo; as a failing control, a stand-in that acknowledges before committing its recovery record must fail the check, while an implementation that commits recovery data before acknowledging passes.
- **VER-017** — Executable check (observes the models undo and redo give on the recovered history against independently computed expected states and against the same undo/redo sequence on the pre-crash history): on the recovered two-request history containing an assistant request A editing X, an intervening person edit to unrelated Y, assistant request A editing Z, a second assistant request B making changes of its own, and one already-undone change, the check undoes each change in turn from the last, redoes the undone change, and (from fresh recoveries of the same history) invokes group undo for **both** request A and request B — comparing each resulting model field by field with its independently expected state (in particular verifying that undoing request A reverses both X and Z while preserving the person's intervening edit Y and request B's changes, and that undoing request B reverses all of request B's changes while preserving request A's changes and Y, rather than restoring a pre-request snapshot or dropping the second request's group index).
- **VER-013** — Judgment by the independent reviewer (reads the pull request's diff against CLM-005 and names any act that belongs to another piece of work or is unallocated).
- **VER-018** — Executable check (compares acknowledged work with native and window state after restart). Record IF-12 outcomes outside pure evaluation. Run each AC-018 variant using VER-016's deterministic kill, including a never-saved pack, a pack changed without changing its labels, and an assistant edit. Cancel close first in a separate guard control. Recover with all source files unavailable. Compare IF-09 position, marks, exact versions, model and pack revision bindings, case outcomes, every IF-04 value and state, applied-load basis, exports, imports, matches and person-chosen mappings against the independent input inventory. Check saved files and side files as in VER-002. Kill again after saving only one document. Fail on any omitted record, lost association, stale edit accepted, unwanted save or new solve.
- **VER-019** — Executable check (observes the real model and open pack before and after recovery). In the real window using DEL-11-01's scripted tools let request A edit a load, the person edit an unrelated field, then A change a rule. Stop A. Kill immediately on acknowledgement of Stop, before any further recovery write. Separately kill on acknowledgement of the rule edit before Stop. Recover, reject stale calls and compare each document and history entry against the edits acknowledged. Undo A once and redo, checking both documents against independently derived states, preserving the unrelated edit. Exercise a later dependent personal edit too. Require explicit conflict handling without silent loss or partial application. Falsify a recovered mark and a request binding to demonstrate step failure. DEL-11-04/AC-014 integrates the Stop path when all parts are available.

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
| OUT-002 | OBJ-001 | REQ-005, CLM-003, CLM-008 | AC-005 | VER-003, VER-011 | On each volume three refusals and fresh saves must preserve the prior files and reopen correctly. Separately copying each distinct predecessor, starting with outside bytes, detects a missing, stale, same-volume-only or opt-in backup. Compare at creation in SWBPIPE's own folder, excluding a sidecar or embedded copy. Block the copy separately. For future replacement also prove continuity and retention. Report §16 demonstrations separately. |
| OUT-003 | OBJ-001, OBJ-005 | REQ-001, REQ-003, REQ-005, REQ-007 | AC-006 | VER-005 | Compare both actors' shown values and labels and the untouched original. Exercise refusal, Save As and reopen with and without recovery. Falsify each observation. A backup for any future replacement must precede that replacement. |
| OUT-002 | OBJ-001 | REQ-005, REQ-006 | AC-007 | VER-003, VER-012 | For each native act and its caller require refusal, late-claimant protection through cleanup, private sync and close, exclusive placement, bounded folder sync and fresh-name retry. Separate MOD-14 backup controls and future actual replacement tests prevent early refusal masking failure. Missing paths and assistant writes fail. |
| OUT-001 | OBJ-005 | REQ-007 | AC-008 | VER-004 | The capabilities are taken from the list, not from a list the check writes; a capability that opens or deletes recovery data or a backup and is served as an assistant tool fails, and so does one the scripted client can call with effect. |
| OUT-002 | OBJ-001 | REQ-008, CLM-001 | AC-009 | VER-006 | A call outside MOD-14's location fails the search; an entry of MOD-14 that only macOS could serve is the reviewer's reading. |
| OUT-003 | OBJ-001 | REQ-010, CLM-004, CLM-006 | AC-010 | VER-009, VER-011 | A recorded case that no longer solves, loses a value, ends in another support state, or differs beyond PRD/CON-01's test after Save As or any supported replacement fails. A lost or re-solved result after recovery also fails. AC-012 checks expected values separately. |
| OUT-001 | OBJ-001 | REQ-009, CLM-003 | AC-011 | VER-008 | The check covers every file of the locations of both P-28a (OUT-001) and P-28b (OUT-002), listed from the tree at `a47e75ffc9`, not from what was moved. A fresh rewrite at the new location has no history reaching the old path and fails, naming the file; so does moving one file of a folder and writing the rest afresh. A file moved and then removed, with its work written afresh in its place, passes the history and is named by the reviewer. DEL-01-06's later check relies on this. |
| OUT-003 | OBJ-001 | REQ-011, CLM-004, CLM-007 | AC-012 | VER-010 | The set is fixed at the base commit, so a model the change breaks is a failure, not "not yet solvable". Benchmarks that call the solver's parts directly never pass through the project store and are outside the set. Each is held to PRD/CON-02's rule (decomposition section 3; DL-50); no threshold is set here. A result changed in passing through the save and reopen beyond the rule fails, a miss larger at head fails, and an inherited miss present and no larger at both is reported by name with both values and fails unless on the owner's list (CLM-007), and a result missing for an expected value of a quantity a requirement asks for fails. |
| OUT-002 | OBJ-001 | REQ-005 | AC-015 | VER-015 | With clean and changed work verify all file and session snapshots on refusal, cancellation, conflict and failure, with the backup folder blocked and writable. Retry detects blanket refusal. Exercise each future replacement with the backup blocked and available. |
| OUT-001 | OBJ-001, OBJ-005 | REQ-001 | AC-016 | VER-016 | A product that holds recovery data at intervals, or after some delay, loses the last change and fails; a product that holds each change as it is reported applied passes. This is Agent 0's settled reading of PRD/REQ-081 (REQ-001). The check kills SWBPIPE's processes; a power failure or a failure of the machine is not examined, a limit of the check and not of the requirement. |
| OUT-001 | OBJ-001, OBJ-005 | REQ-013, CLM-002, CLM-003 | AC-017 | VER-017 | The expected models are independently computed expected states (and the same undo/redo sequence on the pre-crash history), not pre-request snapshots captured as changes were made — so a selective undo of assistant request A that reverses X and Z while preserving an intervening person edit Y passes, whereas restoring a pre-A snapshot loses Y and fails. Invoking group undo for both assistant request A and assistant request B from fresh recoveries catches a recovered group index that works only for one request, as well as a recovery that restores the history as a list of entries undo cannot use or loses what undo needs to take a change back. |
| OUT-003 | OBJ-001, OBJ-005 | REQ-012, CLM-005 | AC-013 | VER-013 | The owners come from section 15, `Deliverables.csv` and the account. The reviewer's reading establishes the boundary; no test does. |
| OUT-001 | OBJ-001, OBJ-005 | REQ-001, REQ-002, REQ-003, REQ-004 | AC-018 | VER-018 | Isolated changes catch a model-only trigger. Combined changes expose recovery of one document at another’s expense. |
| OUT-003 | OBJ-001, OBJ-005 | REQ-002, REQ-007, REQ-013 | AC-019 | VER-019 | An undo limited to the last document, a snapshot losing the person’s change, stale edit or incorrect mark fails. |
