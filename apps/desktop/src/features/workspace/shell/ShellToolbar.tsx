import type { ReactNode } from "react";
import {
  Columns2,
  MousePointer2,
  PanelRight,
  Play,
  Redo2,
  SlidersHorizontal,
  Square,
  Table2,
  Undo2,
  Box
} from "lucide-react";
import { DisplayUnitSelector } from "../../display-units";
import { inspectorToggleState, shellLocation, viewSwitchItems } from "../shellLayout";
import type { ShellView } from "../shellLayout";
import { updateUiPreferences } from "../uiPreferences";
import {
  useSessionChrome,
  useSessionModel,
  useSessionOperations,
  useSessionProject,
  useSessionResults
} from "../WorkspaceSessionContext";
import { DisabledReason } from "./DisabledReason";
import { solveWithheldReason } from "../solveGates";
import { AutosaveSettingsControl, AutosaveStatus } from "../../autosave";
import { projectStatusTitle, projectStatusWords, type StatusCommand } from "../projectOutcome";
import { useEffect, useReducer, useSyncExternalStore } from "react";
import { subscribeWindowCannotWriteStore, windowCannotWrite } from "../../../services/nativeIngress";

const VIEW_ICONS: Record<ShellView, typeof Table2> = { table: Table2, model: Box, both: Columns2 };

/**
 * The toolbar band: wordmark, project name, Undo and Redo
 * with the alert of a failed undo or redo,
 * the view switch, Run, the Inspector toggle, the display units and the
 * palette field. The one Agent control is the agent strip's (AgentStrip.tsx). Every control here maps to a session handler;
 * none mutates the model by itself. `children` is the one palette surface.
 * The Issues count is the rail's and the status bar's.
 */
export function ShellToolbar({ children }: { children: ReactNode }) {
  const { model } = useSessionModel();
  const { projectSummary, modelEdited, autosave, projectStatus } = useSessionProject();
  const { undoStack, redoStack, operationBusy, historyFailure, handleUndoSessionModelEdit, handleRedoSessionModelEdit } = useSessionOperations();
  const { running, solveGate, handleRun, handleCancelRun } = useSessionResults();
  // A withheld Solve stays in the tab order with its reason; pressing it names the findings in Model checks.
  const withheldReason = solveGate.kind === "withheld" ? solveWithheldReason(solveGate) : null;
  const {
    activeSection,
    stageSurface,
    stageViewMemory,
    chooseStageView,
    inspectorCollapsed,
    inspectorToggleRef,
    toggleWorkspaceRail,
    armedCreationTool,
    handleArmCreationTool,
    uiPreferences,
    setUiPreferences
  } = useSessionChrome();
  const location = shellLocation(activeSection, stageSurface);
  const segments = viewSwitchItems(location.stage, stageViewMemory);
  const view = segments.find((segment) => segment.pressed)?.view ?? "both";
  const inspector = inspectorToggleState(view, !inspectorCollapsed);
  const canUndo = undoStack.length > 0 && !operationBusy;
  const canRedo = redoStack.length > 0 && !operationBusy;
  // The save state is not shown: the session holds no cell that says whether the
  // model changed since the last save, so "saved" or "edited" could not be told truthfully.
  const projectName = projectSummary?.project_name ?? model?.project.name ?? "";
  // The save whose done is the standing outcome, whose backup line belongs to it (null otherwise).
  const standingSave = projectStatus.command?.outcome.kind === "done" ? projectStatus.backupOf : null;
  const backupStands = standingSave !== null && Boolean(autosave.backupStatusLine) && autosave.backupStatusOf === standingSave;

  return (
    <header className="shell-toolbar workspace-toolbar" data-testid="workspace-toolbar" aria-label="Toolbar">
      <div className="shell-toolbar-identity titlebar">
        <h1 className="shell-wordmark">SWBPIPE</h1>
        {/* The name gives way by ellipsis; "Edited", a status beside it, is never cut. */}
        <p className="shell-project-name" data-testid="toolbar-project-name" title={projectName}>{projectName}</p>
        {modelEdited ? <span className="shell-project-edited" data-testid="project-edited" aria-label="Unsaved model edits">Edited</span> : null}
        {/* DEL-07-11 REQ-011: the outcome of the last project command, said where the person is, on every
            page. A save's backup line is one statement with that save's done: it says "Saved. …" in place of
            the status's own word while that save's outcome stands, and goes with it. */}
        <ProjectCommandStatus command={projectStatus.command} replacedByBackup={backupStands} />
        <AutosaveStatus autosave={autosave} standingSave={standingSave} />
        {/* What the last save did not keep, for as long as that is true. */}
        <AtStakeNote />
      </div>
      <div className="shell-toolbar-group" role="group" aria-label="Editing tools">
        <button type="button" className="shell-icon-button" data-testid="workspace-undo" aria-label="Undo model edit" disabled={!canUndo} onClick={handleUndoSessionModelEdit} title={canUndo ? "Undo (⌘Z)" : "Nothing to undo"}><Undo2 size={16} aria-hidden="true" /></button>
        <button type="button" className="shell-icon-button" data-testid="workspace-redo" aria-label="Redo model edit" disabled={!canRedo} onClick={handleRedoSessionModelEdit} title={canRedo ? "Redo (⇧⌘Z)" : "Nothing to redo"}><Redo2 size={16} aria-hidden="true" /></button>
        {historyFailure ? <span className="shell-history-failure" role="alert" data-testid="workspace-history-failure" title={historyFailure}>{historyFailure}</span> : null}
        <button type="button" className="shell-icon-button shell-select-tool" data-testid="workspace-select" aria-pressed={armedCreationTool === null} onClick={() => handleArmCreationTool(null)} title="Select (⎋)"><MousePointer2 size={16} aria-hidden="true" /><span className="shell-toolbar-label">Select</span></button>
      </div>
      <div className="shell-view-switch" role="group" aria-label="View">
        {segments.map((segment) => {
          const Icon = VIEW_ICONS[segment.view];
          const reasonId = `view-switch-reason-${segment.view}`;
          return (
            <span className="shell-reason-anchor" key={segment.view}>
              <button
                type="button"
                data-testid={`view-switch-${segment.view}`}
                aria-pressed={segment.pressed}
                aria-disabled={!segment.enabled || undefined}
                aria-describedby={segment.enabled ? undefined : reasonId}
                title={segment.enabled ? segment.tooltip : segment.reason ?? undefined}
                onClick={() => { if (segment.enabled) chooseStageView(segment.view); }}
              >
                <Icon size={15} aria-hidden="true" /><span>{segment.label}</span>
              </button>
              {segment.enabled ? null : <DisabledReason id={reasonId} text={segment.reason ?? ""} />}
            </span>
          );
        })}
      </div>
      <div className="shell-toolbar-centre">
        {running ? (
          <button type="button" className="shell-run" data-testid="toolbar-stop" onClick={() => void handleCancelRun()} title="Stop"><Square size={14} aria-hidden="true" /><span>Stop</span></button>
        ) : (
          <span className="shell-reason-anchor">
            <button
              type="button"
              className="shell-run"
              data-testid="toolbar-run"
              aria-disabled={withheldReason ? true : undefined}
              aria-describedby={withheldReason ? "toolbar-run-reason" : undefined}
              onClick={() => void handleRun()}
              title={withheldReason ?? "Run"}
            ><Play size={15} aria-hidden="true" /><span>{withheldReason ? "Run withheld" : "Run"}</span></button>
            {withheldReason ? <DisabledReason id="toolbar-run-reason" text={withheldReason} /> : null}
          </span>
        )}
      </div>
      <div className="shell-toolbar-group shell-panel-toggles" role="group" aria-label="Panels">
        <span className="shell-reason-anchor">
          <button
            type="button"
            ref={inspectorToggleRef}
            className={inspector.latched ? "shell-panel-toggle latched" : "shell-panel-toggle"}
            data-testid="toggle-inspector"
            aria-label="Inspector"
            aria-controls="shell-inspector"
            aria-expanded={inspector.latched}
            aria-disabled={!inspector.enabled || undefined}
            aria-describedby={inspector.enabled ? undefined : "toggle-inspector-reason"}
            title={inspector.tooltip}
            onClick={() => { if (inspector.enabled) toggleWorkspaceRail("inspector"); }}
          ><PanelRight size={16} aria-hidden="true" /><span className="shell-toolbar-label">Inspector</span></button>
          {inspector.enabled ? null : <DisabledReason id="toggle-inspector-reason" text={inspector.reason ?? ""} />}
        </span>
      </div>
      <div className="shell-toolbar-units" title="Display units"><DisplayUnitSelector compact /></div>
      <details className="shell-appearance" data-testid="toolbar-appearance">
        <summary aria-label="Appearance" title="Appearance"><SlidersHorizontal size={16} aria-hidden="true" /></summary>
        <div className="shell-appearance-popover">
          <label>
            <span>Theme</span>
            <select
              aria-label="Appearance theme"
              onChange={(event) => setUiPreferences((current) => updateUiPreferences(current, { theme: event.target.value as typeof current.theme }))}
              value={uiPreferences.theme}
            >
              <option value="system">System</option>
              <option value="light">Light</option>
              <option value="dark">Dark</option>
            </select>
          </label>
          <label>
            <span>Density</span>
            <select
              aria-label="Workspace density"
              onChange={(event) => setUiPreferences((current) => updateUiPreferences(current, { density: event.target.value as typeof current.density }))}
              value={uiPreferences.density}
            >
              <option value="comfortable">Comfortable</option>
              <option value="compact">Compact</option>
            </select>
          </label>
          <AutosaveSettingsControl autosave={autosave} />
        </div>
      </details>
      <div className="shell-toolbar-palette">{children}</div>
    </header>
  );
}

/** The status beside the project's name (DEL-07-11 REQ-011): a short word while the last project command runs, with
 * its own sentence as the title and accessible description (Agent 0), else the words of its outcome. Not done and not
 * confirmed are announced by the band's alert, so this status is not announced again; done and cancelled are announced
 * here. */
function ProjectCommandStatus({ command, replacedByBackup }: { command: StatusCommand | null; replacedByBackup: boolean }) {
  const words = projectStatusWords(command);
  if (!command || !words || replacedByBackup) return null;
  const title = projectStatusTitle(command) ?? words;
  const description = title !== words ? title : undefined;
  const kind = command.outcome.kind;
  if (kind === "progress") {
    return <p className="shell-autosave-status shell-project-status" data-testid="toolbar-opening-status" role="status" title={title} aria-description={description}>{words}</p>;
  }
  const alerted = kind === "not-done" || kind === "unconfirmed";
  return (
    <p className="shell-autosave-status shell-project-status shell-project-outcome" data-testid="toolbar-project-status" data-outcome={kind}
      role="status" aria-live={alerted ? "off" : undefined} title={title} aria-description={description}>{words}</p>
  );
}

/** What a quit or a replacing command would ask about now, in one short line ("1 queued change not
 * saved"), with the full sentences as its title and accessible text (DEL-07-11 REQ-006). It renders
 * with the session, and again whenever the run sheet's open editor changes or the window can no longer save (DEL-07-07). */
function AtStakeNote() {
  const { atStakeNote, subscribeEnteredWork } = useSessionProject();
  const [, rerender] = useReducer((value: number) => value + 1, 0);
  useEffect(() => subscribeEnteredWork(rerender), [subscribeEnteredWork]);
  const cannotSave = useSyncExternalStore(subscribeWindowCannotWriteStore, windowCannotWrite, windowCannotWrite) !== null;
  const note = atStakeNote(cannotSave);
  if (!note) return null;
  return (
    <p className="shell-autosave-status shell-project-status shell-at-stake" data-testid="toolbar-save-not-kept" role="status" title={note.full}>
      <span aria-hidden="true">{note.short}</span>
      <span className="visually-hidden">{note.full}</span>
    </p>
  );
}
