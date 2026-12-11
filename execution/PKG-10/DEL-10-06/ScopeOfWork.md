---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-10-06
package_id: PKG-10
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-001, SOW-016, SOW-208, SOW-209]
package_objective_refs: [OBJ-001, OBJ-017]
---

# The window rebuilt around what works

## Purpose and Objective Traceability

SWBPIPE is a desktop application in which a piping engineer models a piping
system and solves it (`docs/PRD.md` §1). This piece gives that application
its window: the shell that arranges what the person works in, built around
the parts of the earlier version that work, with every later panel added to
it in files of its own. In the register's words: "The shell is written again
around the carried view, tables and layout table, with panels added through
one extension point, the setup step and solve reachable, and the panels the
PRD does not ask for left." (`Deliverables.csv`, DEL-10-06). The interface
"is improved from what works in it and is not begun again" (PRD/CON-10).

The piece of work is DEL-10-06 in PKG-10, "The application window", of the
[accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 13 to 16). It is in phase 2, thin path, and of
size M. It is on the thin end-to-end path (section 16).

| Scope item | What this piece contributes | Objectives | PRD |
|---|---|---|---|
| SOW-001 | The window of the desktop application, in which the person enters, solves and reads a model. | OBJ-001 (activity A works from start to finish in the real window) | `docs/PRD.md` §1 |
| SOW-016 | The setup step, whose panel DEL-05-05 adds through IF-28, is reachable in the window, and a solve can be requested without passing through it. The item is shared with DEL-05-05 (the setup step) and DEL-03-14 ("The solver's admission check, complete", which, "run alone without solving, gives every refusal a solve makes", `Deliverables.csv`) (`ScopeLedger.csv`). | OBJ-001 | PRD/REQ-004 |
| SOW-208 | The design tokens with their generator, and the context menu, moved with their history; the shell written again around the carried view and tables. | OBJ-017 (what works is adapted, each carried part moved with its history, nothing excluded back) | PRD/CON-10; PRD/CON-07 |
| SOW-209 | The shell is written again around what works in the interface; the panels the PRD does not ask for are left. | OBJ-017 | PRD/CON-10 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with three of this
piece's own:

- The **shell** is MOD-25, window shell: it "Arranges the panels, holds the
  shared selection and gives it to the view and the tables, holds the
  conversation panel, and adds panels through one extension point", and
  hides "How the window is arranged" (section 13). This piece adds it; the
  shared selection and the conversation panel come to it later (CLM-003).
- A **panel** is anything the window presents for the person to work in.
  The 3D view (MOD-23) and the layout table (MOD-24), which the shell
  depends on (section 13), are arranged by the shell itself; every other
  panel is added through IF-28.
- An **extension point** is "A published entry through which other work adds
  to a part in files of its own" (section 3).
- The **moved parts** are what row P-53 of `EarlierVersionAccount.csv` says
  is moved: "the design tokens and their generator, and the context menu".
  At `a47e75ffc9` these are the files `apps/desktop/src/design/tokens.json`,
  `apps/desktop/src/design/TOKENS_SOURCE.md`,
  `apps/desktop/src/design/tokens.test.ts`, `apps/desktop/src/tokens.css`,
  `apps/desktop/scripts/generate-tokens.mjs`, and the five files of
  `apps/desktop/src/features/workspace/contextMenu/` (`ContextMenu.tsx`,
  `ContextMenu.test.tsx`, `EntityContextMenu.tsx`,
  `EntityContextMenu.test.tsx`, `menuFocus.ts`).
- The **left panels** are those rows P-57 and P-37b of the account leave:
  P-57's twenty folders under `apps/desktop/src/features/` (build-readiness,
  validation-evidence, export-review, run-audit, security-threat-model,
  telemetry, report-lint, adapter-framework, external-prover,
  headless-runner, design-workspace, editor-contract,
  accessibility-baseline, knowledge, native-package, handoff,
  local-fea-handoff, review-geometry, stress-neutral, export-adapter-sdk),
  and P-37b's largest-value summaries in `apps/desktop/src/features/results/`
  (`KeyResultsPanel`, `ResultsHeadline`, `resultsHeadlineValues.ts`,
  `DisplacementExtremesPanel`). **P-37b's files** are every file of that
  folder at `a47e75ffc9` whose name begins with `KeyResults`,
  `ResultsHeadline`, `resultsHeadlineValues`, `DisplacementExtremes` or
  `useKeyResultsSession`: eleven files, the session logic that computes the
  key results (`useKeyResultsSession.ts`) and the tests among them.

Outputs:

- **OUT-001** — The window shell, MOD-25, written again, at its planned location `product/window/shell/` (`execution/PRODUCT_STRUCTURE.md` §13, Locations): it arranges the 3D view and the layout table, offers the window's commands from the one capability list, and makes the solve and every panel added through IF-28, the setup step's among them, reachable. Its tests live with it, and its real-window step files are under `product/checks/real-window/steps/DEL-10-06/` ("Each capability's step files are under `steps/` there, in a folder named for the piece of work that adds the capability and writes them (`steps/DEL-nn-nn/`), so that a change to a step file is traced to its piece.", `execution/PRODUCT_STRUCTURE.md` §13, Locations). Serves SOW-001, SOW-016 and SOW-209.
- **OUT-002** — IF-28, adding a panel to the window (the panel registration), with the shell test that adds synthetic panels through it. Serves SOW-016 and SOW-209.
- **OUT-003** — The moved parts of P-53, in MOD-25 at `product/window/shell/` with their history. Serves SOW-208.
- **OUT-004** — The left panels, not carried into the new structure and not presented by the window. Serves SOW-209.

Claims:

- **CLM-001** — Where the work lands (section 15, Allocation; `execution/PRODUCT_STRUCTURE.md` §15): "MOD-25 adds, defines IF-28". MOD-25 depends on MOD-19 (application core), MOD-23 (3D view) and MOD-24 (tables), runs in the window, is not high consequence, and is built from "P-52; P-53 (written again); P-62" (section 13). It defines one published entry (section 14): IF-28, kind extension point, gives "Adding a panel to the window", must hold "A new panel needs no change to the shell", and is free to change with its users. This piece removes no departure from the order (D-1 to D-9 each have another piece of work, section 13). It carries no comparison under PRD/CON-01: section 15 does not name MOD-25 or this piece among the parts and paths that comparison travels with. It sets no tolerance or threshold. Its row of section 16: "A synthetic panel added through the extension point with no change to the shell", observed by a "shell test", cheap.
- **CLM-002** — What the account (`EarlierVersionAccount.csv`) gives this piece, with the meanings section 11 gives the dispositions ("Moved: the code goes into the new structure with its history, unchanged"; "Written again: the old code is read for what it learned, and new code replaces it"; "Left: not carried. It is removed when nothing new depends on it (DEL-01-06)"):
  - P-53, "Shell: workspace session, toolbar, panels, styles", at `apps/desktop/src/App.tsx`, `features/workspace/` (`workspaceSession.ts`, `shell/`, `contextMenu/`), `styles.css`, `tokens.css`, `design/`: written again, serving PRD 3; "Written again around the carried parts; the design tokens and their generator, and the context menu, are moved." The generator is `apps/desktop/scripts/generate-tokens.mjs` (its first line: "Generates src/tokens.css from the product's own token file, src/design/tokens.json"), a path the row's location does not name. At `a47e75ffc9` it reproduces `tokens.css` byte for byte from `tokens.json`.
  - P-57, "Panels for what the PRD does not ask for", the twenty folders the ontology lists: left; serves none.
  - P-37b, "Largest-value summaries (headline, key results, displacement extremes)": left; "none (the owner: sorting is enough, F-03)". There is no summary of largest values; reading them first is met by sorting any table of results (decomposition section 6, F-03; section 21, DL-12).
  - Inside P-53's location, other rows own `features/workspace/shell/AgentStrip.tsx` (P-62, the conversation panel, adapted by DEL-11-04 and DEL-11-03), `features/workspace/table/` (P-49, adapted by DEL-10-08), `selectionState.ts` and `selectionSessionState.ts` (P-52, adapted by DEL-10-04), `operationsSessionState.ts` and the undo and queue parts of `workspaceSession.ts` (P-25c, written again by DEL-05-03), and `workspaceSession.ts`'s direct commit path (X-10, adapted by DEL-10-08).
- **CLM-003** — When the work may start, and what waits on it. It is in phase 2 (`Deliverables.csv`); the build starts on the owner's word (section 1). MOD-25 order: DEL-10-06 > DEL-10-04 > DEL-10-08 (section 15): this piece adds MOD-25 first; DEL-10-04 (one selection, and the model by kind, phase 3) then changes it to hold the shared selection, and DEL-10-08 (the window works from the native side, phase 3) changes it after that. The order orders changes to MOD-25; the sources say no more of when this piece may start. The sources give no order between this piece and DEL-10-02 (the layout table, which adds MOD-24) and DEL-10-03 (the 3D view, which adds MOD-23), all in phase 2, though MOD-25 depends on both parts (section 13). Additions through IF-28 are not contention; IF-28 "is relied on by many later pieces of work, so the piece of work that defines it shows a second, synthetic addition in its own check" (section 15). The pieces that add to MOD-25 through IF-28 are DEL-03-10, DEL-05-05, DEL-06-01, DEL-06-02, DEL-06-03, DEL-07-01, DEL-07-02, DEL-07-03, DEL-08-01, DEL-08-02, DEL-09-01, DEL-09-02, DEL-09-03, DEL-09-04, DEL-10-05, DEL-10-10, DEL-11-03 and DEL-11-04 (section 15, Allocation). The thin path runs through this piece; its carrier is the integration owner, PKG-10, with DEL-01-04's runner (section 16).
- **CLM-004** — What this piece relies on as others define it: IF-22, the boundary from window to native side, where "The window holds no model of its own" (section 14), and IF-29, the one capability list, where "Commands and tools are served from the list, never declared again; a capability not on the list cannot be called" (section 14), both DEL-10-01's; the real-window runner and its step files, DEL-01-04's.
- **CLM-005** — What neighbouring pieces own, which a builder might take for this piece's: the native side that holds the open model, the boundary IF-22 and the capability list IF-29 are `DEL-10-01`'s; the layout table (MOD-24) is `DEL-10-02`'s; the 3D view (MOD-23) and its symbols are `DEL-10-03`'s; the shared selection held by the shell (P-52), listing the model by kind and going from a number to its place are `DEL-10-04`'s; the engineering table (P-49), the model tree and inspector (P-51), the window reading the native side's view and committing directly, leaving the queue screens (X-09) and the standing, integrity and pressure-free result screens (P-37d), and the preview of X-10 are `DEL-10-08`'s; answering natively what the window computed with the browser copy of the core is `DEL-10-09`'s; the entry of cases and loads is `DEL-10-05`'s, and the thin path's load case and point load `DEL-10-10`'s; speed and memory are `DEL-10-07`'s and `DEL-12-05`'s; the conversation panel (P-62, `AgentStrip.tsx` among it) is `DEL-11-04`'s, with the choice of harness `DEL-11-03`'s; the setup step, its panel and its bypass are `DEL-05-05`'s; undo and redo (P-25c) are `DEL-05-03`'s and the operations `DEL-05-02`'s; opening and saving the model file are `DEL-06-04`'s; the carried results table is `DEL-07-01`'s and the other tables of results `DEL-07-02`'s; each panel added through IF-28 is the piece's that adds it (CLM-003); the real-window runner is `DEL-01-04`'s; the build-order check is `DEL-01-03`'s and the check of generated files against their generators `DEL-01-02`'s; removing the earlier version's code, the left panels' files among it, once nothing new depends on it, and the history check over every carried part are `DEL-01-06`'s; the criteria and scores of the interface are `DEL-12-04`'s; walking the thin path is the integration owner's, `PKG-10` (sections 11, 15, 16; `Deliverables.csv`; `EarlierVersionAccount.csv`).

Not settled by the sources:

- How the 3D view and the tables come by the design tokens and the context menu. Section 15 lands this piece in MOD-25 alone, so the moved parts land there, at `product/window/shell/`. At `a47e75ffc9` the view and the tables use them: `apps/desktop/src/features/viewport/viewportPalette.ts:1` imports `design/tokens.json`, and `ContextMenu.tsx` is imported by `features/model-tree/runSheet/RunSheet.tsx:15`, `features/viewport/PipeViewport.tsx:29`, `features/workspace/table/EngineeringTable.tsx:2` and `features/model-tree/ModelTree.tsx:14`. Section 13 lets MOD-23 and MOD-24 depend on MOD-19 alone, and DEL-01-03's build-order check fails an import against that order. The sources do not say how the view and the tables, as DEL-10-02, DEL-10-03 and DEL-10-08 carry them, come by the tokens and the menu without such an import. DEL-10-04's scope reads the selection (P-52), which the same view and tables use, the same way: in MOD-25, and given to them.
- Whether the moved context menu's files may change after their move. Section 11 says moved code goes into the new structure "unchanged", and PRD/CON-07 says what is kept "is changed only there". `EntityContextMenu.tsx` imports, at lines 2 to 8, `services/hashService`, the window's own model type `PreviewModel`, `model-tree/removalIntents`, `toolkit/GuardedRemoval`, `viewport/viewportSelection`, `workspace/modelIndex` and `workspace/selectionState`, and `menuFocus.ts:1` imports `workspace/surfaceReveal`; these are written again, adapted by later pieces (`selectionState.ts` and `viewportSelection.ts` by DEL-10-04, in phase 3) or named by no row. No check of this scope passes or fails on whether the context menu's content changes after the move. The token file and the generator's output are held as they are (AC-007).
- Whether two tests that read the token file beside other code are among the moved parts: `apps/desktop/src/design/themeAttribute.test.tsx`, which renders `App` (written again), and `apps/desktop/src/features/workspace/statusLabels.tokens.test.ts`, which holds `tokens.json`'s `labels` to `statusLabels.ts`. No check of this scope requires or forbids moving them.
- Which piece carries P-55's solve panels (`apps/desktop/src/features/solve/`): the account gives P-55 to DEL-05-05, DEL-03-10 and DEL-06-01 together and does not say which moves `solve/` (`EarlierVersionAccount.csv`, P-55). This piece makes the solve reachable through the shell's command (REQ-003) and does not take them.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The shell is written again, not moved, around the carried view and tables: it arranges the 3D view (MOD-23) and the layout table (MOD-24) in the window together, so that the person typing a run row by row sees it take shape as they go. The engineering table joins MOD-24 and the shell when DEL-10-08 changes them (CLM-003, CLM-005). Source: `Deliverables.csv`, DEL-10-06; section 13, MOD-25; `EarlierVersionAccount.csv`, P-53; `docs/PRD.md` §3, activity A step 1 ("sees it take shape as they go"); SOW-001; SOW-209.
- **REQ-002** — The shell defines IF-28 and adds every panel other than the 3D view and the layout table through it, the one extension point: a new panel is added in files of its own and needs no change to the shell. Source: section 14, IF-28; section 13, MOD-25 ("adds panels through one extension point"); section 3, "extension point"; section 15 (the defining piece "shows a second, synthetic addition in its own check"); `Deliverables.csv`, DEL-10-06.
- **REQ-003** — The setup step and the solve are reachable in the window. The commands the shell offers are served from the one capability list (IF-29), none declared again in the shell; the person can request a solve through the shell without first opening the setup step or any other panel; and a panel added through IF-28, as the setup step's is (DEL-05-05), is reached by the person through the shell. Source: `Deliverables.csv`, DEL-10-06 ("the setup step and solve reachable"); SOW-016; PRD/REQ-004 ("takes the person to each item, and can be bypassed"); section 14, IF-29; CLM-004.
- **REQ-004** — The moved parts of P-53 are in the new structure with their history, each file's history reaching its path at `a47e75ffc9`; `tokens.json` is unchanged, and `tokens.css` is still the generator's output from it. They land in MOD-25, at `product/window/shell/`, and no part of the window depends on them against section 13's order (CLM-001). Source: `EarlierVersionAccount.csv`, P-53; section 15, Allocation; section 13; section 11 ("Moved"); PRD/CON-07; PRD/CON-04 ("Generated files are checked against their generators"); SOW-208; OBJ-017.
- **REQ-005** — The left panels are not carried: no file of the new structure has history reaching a left panel's location, and the window presents none of them, nor any summary of largest values. Removing their files at the old locations is DEL-01-06's (CLM-005). Source: `EarlierVersionAccount.csv`, P-57 and P-37b; section 11 ("Left"); decomposition section 6, F-03, and section 21, DL-12; `Deliverables.csv`, DEL-10-06 ("the panels the PRD does not ask for left"); SOW-209; OBJ-017.
- **REQ-006** — The shell holds no model of its own: what it shows of the model it takes from the native side's read-only view for the current revision through IF-22. Source: section 14, IF-22 ("The window holds no model of its own"); section 17 ("One native authority"); CLM-004.
- **REQ-007** — DEL-10-06 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-005 belong to `DEL-10-01`, `DEL-10-02`, `DEL-10-03`, `DEL-10-04`, `DEL-10-08`, `DEL-10-09`, `DEL-10-05`, `DEL-10-10`, `DEL-10-07`, `DEL-12-05`, `DEL-11-04`, `DEL-11-03`, `DEL-05-05`, `DEL-05-03`, `DEL-05-02`, `DEL-06-04`, `DEL-07-01`, `DEL-07-02`, `DEL-01-04`, `DEL-01-03`, `DEL-01-02`, `DEL-01-06`, `DEL-12-04` and `PKG-10`, and each panel added through IF-28 to the piece that adds it (CLM-003); each is cited to its owner in CLM-005. Source: decomposition section 15, Allocation; `Deliverables.csv`; `EarlierVersionAccount.csv`.

Acceptance criteria:

- **AC-001** — In the real window, the 3D view and the layout table are shown together, and as the person types a run of two or more rows into the layout table, with no other action, the view shows after each row, within its drawn area on screen, the elements typed so far. Verified by VER-001.
- **AC-002** — Two synthetic panels, each in files of its own, are added through IF-28 by a change that adds files and modifies none; each is shown in the window with its own title and content and is opened by the person through the shell; with their files taken away again, the window shows neither. Verified by VER-002.
- **AC-003** — Every panel the window presents, other than the 3D view and the layout table, is one added through IF-28, and the shell's own files name no panel. Verified by VER-003.
- **AC-004** — The commands the shell offers are those the capability list declares for the window, and no others: every command of the shell that calls the native side is a capability the list declares for the window, a capability declared for the window appears, one declared for the assistant only does not, and one taken off the list disappears, each with no change to the shell's files. Verified by VER-004.
- **AC-005** — In the real window, with a solvable model open, the person requests a solve through the shell's command for it, without first opening any panel (the setup step's among them, once added), and the native side solves its current revision, the one the window shows, including after a change made since the model was opened. Verified by VER-005.
- **AC-006** — Each file of the moved parts of P-53 (as the ontology lists them) has a file under `product/window/shell/` whose history reaches its path at `a47e75ffc9`, and DEL-01-03's build-order check passes with no import of them from MOD-23 or MOD-24 and no departure added for one. Verified by VER-006.
- **AC-007** — The moved `tokens.json` is byte for byte as at `a47e75ffc9`, and the moved generator, run with the committed `tokens.css` absent, writes a `tokens.css` byte for byte equal to the one committed. Verified by VER-007.
- **AC-008** — No file of the new structure has history reaching any of P-57's twenty folders or P-37b's files (as the ontology defines them) at `a47e75ffc9`. Verified by VER-008.
- **AC-009** — The window presents none of the left panels' kinds (P-57's twenty, by the account's names) and no summary of largest values. Verified by VER-009.
- **AC-010** — The shell keeps no copy of the model: what it shows of the model comes from the native side's view for the current revision. Verified by VER-010.
- **AC-011** — The pull request performs no act CLM-005 gives to another piece of work or to PKG-10, and settles none of the points the sources leave unsettled. Verified by VER-011.

## Production and Verification Method — Praxeology

Choices that define the product:

- The shell is new code (section 11, "Written again"); the earlier version's
  shell at P-53's location is read for what it learned and is not edited
  where it stands (PRD/CON-07). Only the moved parts carry history.
- A panel reaches the window only through IF-28, in files of its own; the
  shell knows no panel by name. Commands come from the capability list
  (IF-29), so the shell declares no capability.
- The moved parts are moved with their history before any change to them
  (PRD/CON-07), so that `git log --follow` reaches their old paths.
- MOD-25 is not high consequence (section 13), and this piece changes none
  of what `AGENTS.md` (Verification) singles out: numerical meaning,
  reference data, persistence, permissions, export controls or a destructive
  operation. It names no targeted regression check under that rule. Its
  checks are cheap and run on every change that bears on the window
  (section 16). Before the pull request merges, its author uses the window
  as the change bears on, at the head commit, and records what was run and
  what it showed (`AGENTS.md`, Verification).

Verification:

- **VER-001** — Executable check (observes, in the real window through DEL-01-04's runner and this piece's step file, the elements the 3D view draws, read through the runner, and where their ends fall on screen through the view's camera, against the rows typed; the scene is a proxy for the image): with the window as it opens and no panel moved or opened by the step, the step types a run of two rows and then a third, and after each row checks, with no action but typing, that the view and the table are both on screen and unobscured, that the view's elements equal in number and end positions the rows typed so far, and that each element's two ends, projected through the view's camera, fall inside the view's drawn area on screen, which has non-zero width and height; it can be run once DEL-10-02 and DEL-10-03 have landed (CLM-003).
- **VER-002** — Executable check (a shell test of the shell as the window builds it, and the same panels in the real window through DEL-01-04's runner): the test writes two synthetic panels whose titles and content are generated when it runs, adds them through IF-28, and checks that the change adds files only, that each is shown with its generated title and content and is opened by the runner acting on the shell's own controls as the person, that a third synthetic panel file placed where IF-28 does not take it is not shown, and that with the two panels' files removed the window shows neither.
- **VER-003** — Executable check (observes the panels the real window presents against the panels IF-28 holds) and Judgment by the independent reviewer (reads the shell's files for any panel imported or named, other than the 3D view and the layout table, and the runner's list of top-level elements that carry none of the roles below): DEL-01-04's runner finds the drawn panels by a rule that does not depend on IF-28, every top-level region the window draws by its accessibility role (region, dialog, tab panel, complementary), in the window as opened and again after each command the shell offers is invoked and after each panel is opened; a region that is not the 3D view, not the layout table and not a panel added through IF-28 fails, naming it.
- **VER-004** — Executable check (observes the commands the shell offers against the capability list it is served): with a test list, served to the window through the native side as the window receives the list and not handed to the shell by the test, that adds one synthetic capability declared for the window and one declared for the assistant only, and then with the solve capability taken off, the shell must offer the first, not the second, and no solve command, with its files byte for byte unchanged; and with a test list holding only a few capabilities, the runner invokes every control the shell draws (by accessibility role: button, menu item, tab) and records the native side's calls, and the set of capabilities called must be exactly the window capabilities on that list, each control that calls anything else failing by name, and each window capability on the list having its command.
- **VER-005** — Executable check (observes, in the real window through DEL-01-04's runner and this piece's step file, the native side's solve record against the native side's current revision, both read from the native side and not from the window): with the thin path's cantilever open, a synthetic panel added through IF-28 present and left unopened, and no panel opened by the step, the scripted client changes the cantilever's force once, then the runner requests a solve through the shell's command as the person, and the native side must record a solve of its current revision, which must differ from the revision opened; the same step with the solve capability taken off the list offers no solve command.
- **VER-006** — Executable check (observes `git log --follow` of every file in `product/`, and DEL-01-03's build-order check on the window's build): the population is the ten files the ontology lists, read with `git ls-tree -r a47e75ffc9` at their paths and not from the new structure; the check fails, naming the file, for each one no file's history reaches, or whose file is outside `product/window/shell/`; the build-order check must pass, and the record of departures (`execution/PRODUCT_STRUCTURE.md` §13) must name none for MOD-23 or MOD-24 depending on MOD-25.
- **VER-007** — Executable check (observes the bytes of the moved token file and of the generator's output): the moved `tokens.json` is compared with `git show a47e75ffc9:apps/desktop/src/design/tokens.json`; the moved committed `tokens.css` is copied aside and deleted, the moved generator is run, and its output compared byte for byte with the copy; as a control, in a throwaway clone, one colour is changed in the moved `tokens.json` where it stands, the generator is run by its committed command, and the `tokens.css` it writes must differ from the committed one.
- **VER-008** — Executable check (observes `git log --follow` of every file in `product/`): the population is P-57's twenty folders as the account's row gives them and P-37b's files (every file of `apps/desktop/src/features/results/` whose name begins with `KeyResults`, `ResultsHeadline`, `resultsHeadlineValues`, `DisplacementExtremes` or `useKeyResultsSession`), all read with `git ls-tree -r a47e75ffc9`, and the check fails, naming the file, for each one any file's history in `product/` reaches.
- **VER-009** — Judgment by the independent reviewer (reads the list of panels VER-003's runner found presented in the real window, and the panels added through IF-28, against the account's names for P-57's twenty folders and against a summary of largest values, F-03): names any panel of those kinds, written afresh or moved.
- **VER-010** — Judgment by the independent reviewer (reads the shell's files for any model, or copy of the native side's view, kept beyond the revision it was sent for, or any model read from elsewhere than IF-22).
- **VER-011** — Judgment by the independent reviewer (reads the pull request's diff against CLM-005 and the points the scope says are not settled, and names any act that belongs to another piece of work or to PKG-10, or that settles an unsettled point).

## Governing Values and Decisions — Axiology

- **AX-001** — Better is a smaller shell that knows no panel by name: a panel added is new files only, and the shell holds less than the earlier version's shell did (its `workspaceSession.ts` alone 8,023 lines, `EarlierVersionAccount.csv`, P-53). That may never be gained by a panel the person cannot reach, by the solve or the setup step needing another panel first, or by the 3D view and the layout table no longer shown together.
- **AX-002** — Better is carrying what works and leaving the rest: the moved parts keep their history, and nothing the PRD does not ask for comes back. That may never be gained by writing afresh what the account says is moved, or by re-creating a left panel under another name.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001 | REQ-001, CLM-003 | AC-001 | VER-001 | A shell that puts the view and the table on separate tabs or pages fails: the step makes no action but typing and requires both on screen. A view that shows something but not the rows typed fails on the count and end positions after each of three rows, which one row could not tell apart. A view that holds every element but never reframes, so later rows fall outside what the person sees, or whose drawn area has no height, fails the projection test. It can be examined only once the layout table and the view have landed; until then it is not passed. |
| OUT-002 | OBJ-001 | REQ-002, CLM-001, CLM-003 | AC-002 | VER-002 | A shell that names its panels fails: the titles and content are made when the test runs, so it cannot know them. A registry kept in a list another file holds fails, because the addition must modify no file. A registration that works only in the test harness fails the real-window half. The unregistered third file shows the check can fail; two panels show it is not one fixed slot. |
| OUT-002 | OBJ-001 | REQ-002 | AC-003 | VER-003 | A panel built into the shell is presented but is not among IF-28's panels, and fails, naming it, even without IF-28's wrapper, because panels are found by accessibility role and not by anything IF-28 adds; one shown only behind a menu, a dialog or after a solve is found because the runner looks again after each command and each panel opened. A built-in panel drawn with no role is listed for the reviewer; one put in IF-28's list and also imported by the shell is found by the reviewer's reading. The population is what the window draws, not IF-28's own list. It runs on every change, so a later piece that builds a panel into the shell fails it too. |
| OUT-001 | OBJ-001 | REQ-003, CLM-004 | AC-004 | VER-004 | A shell that adds commands of its own beside the served list (an "Open", "Undo" or "Export" that calls the native side directly) fails on the small list, naming each control whose call is not a window capability on it; a shell with its own command list fails when the solve capability is taken off the list and its command remains, or when the window-declared synthetic capability does not appear; a shell that offers every capability fails on the one declared for the assistant only. The shell's files must be unchanged throughout, so editing the shell to pass fails. Declaring and serving the list is DEL-10-01's. |
| OUT-001 | OBJ-001 | REQ-003 | AC-005 | VER-005 | A solve command that does nothing, solves another revision, or waits until the setup step or another panel is opened fails: the step opens no panel and checks the native side's record against its own current revision after a change made since opening, so a shell that solves the revision it captured at opening fails, and one that sends no revision is held to the same record. The setup step's own panel is not in the window when this piece lands (DEL-05-05, phase 4); reaching it is shown for any panel added through IF-28 (VER-002), which is how DEL-05-05 adds it, and its bypass is also DEL-05-05's (DEL-05-05/REQ-007). |
| OUT-003 | OBJ-017 | REQ-004, CLM-001, CLM-002 | AC-006 | VER-006 | The population is the ten files at `a47e75ffc9`, not what the new structure holds, so moving one file of a location and writing the rest afresh fails, naming each fresh file; a copy made without the move fails because `git log --follow` does not reach the old path. Files moved into the view's or the tables' folders fail the location test; leaving the view or a table importing them fails the build-order check, and recording a departure to excuse it fails too. How the view and the tables do without the import is not settled and is theirs to carry. |
| OUT-003 | OBJ-017 | REQ-004, CLM-002 | AC-007 | VER-007 | A token file edited after the move fails the byte comparison. A generator that copies the committed CSS fails because the committed file is absent when it runs; a generator broken by the move (its paths are fixed relative to the package, `generate-tokens.mjs:58-60`) fails because no output, or a different one, is written. The changed-colour control, made in the moved file where it stands and run by the committed command, shows the comparison can fail, and fails a generator that reads some other token file, such as a second copy kept beside the 3D view. |
| OUT-004 | OBJ-017 | REQ-005, CLM-002 | AC-008 | VER-008 | The population is the account's rows, not the new structure, so every left file is examined; a left panel moved into the new structure fails, naming the file; P-37b's population is every file of its components, so moving `useKeyResultsSession.ts`, the session logic behind the key results, fails too. A left panel written afresh has no history and passes this check; it is found by VER-009. |
| OUT-004 | OBJ-017 | REQ-005, CLM-002 | AC-009 | VER-009 | The reviewer reads what the running window presents, so a left panel re-created without history, or a largest-value summary under a new name, is named. This is a judgment of kind against the account's names; no test decides it. |
| OUT-001 | OBJ-001 | REQ-006, CLM-004 | AC-010 | VER-010 | A shell that keeps its own model, or a copy of the view across revisions, is named by the reviewer. This is a reading of the shell's files only; that no model is held anywhere in the window is DEL-10-08's check. |
| OUT-001 | OBJ-001, OBJ-017 | REQ-007, CLM-005 | AC-011 | VER-011 | The owners come from section 15, `Deliverables.csv` and the account. The reviewer's reading establishes the boundary; no test decides it. |
