import type { Panel, PanelProps } from "../../panels.js";
import { saveAsHint } from "../model-file/modelDocumentSave.js";
import { Reading } from "../history/Reading.js";
import { useModelStateHistory, type ModelState } from "../history/useModelStateHistory.js";
import { ProjectStorageAuditPanel } from "./ProjectStorageAuditPanel.js";
import registration from "./panel.json" with { type:"json" };

export function projectSavedLine(state?:ModelState) {
  if (!state?.saved) return "This model state is not saved in the project.";
  if (!state.saves.length) return "Recorded in the project without a separate model save.";
  return "Last saved in this state on " + state.saves.at(-1);
}

export function ProjectPage(props:PanelProps) {
  const {states, error, refresh, lastProject} = useModelStateHistory(props);
  const view = props.snapshot.view;
  if (error) return <div><p role="alert" className="issue">Cannot read project history. {error}</p>
    <button type="button" onClick={refresh}>Try again</button></div>;
  if (!view || !states) return <p aria-busy="true">Reading project…</p>;
  const current = states.find(item => item.state === view.state);
  const solves = states.flatMap(item => item.solves);
  const unsaved = solves.filter(run => !run.saved).length;
  return <div className="project-page">
    <Reading label="Open model" text={"Revision " + view.revision}/>
    <p>{projectSavedLine(current)}</p>
    <Reading label="Project states" text={String(states.length)}/>
    <Reading label="Project saves" text={String(states.reduce((sum,item) => sum + item.saves.length,0))}/>
    <Reading label="Project solves" text={String(solves.length)}/>
    <Reading label="Solves not saved" text={String(unsaved)}/>
    <p>Use Panels → History to inspect the model state and results of each recorded solve.</p>
    <p>Use Commands → Save project to keep the open model and its history in one file. {saveAsHint}</p>
    <ProjectStorageAuditPanel state={view.state} receipt={lastProject}/>
  </div>;
}

export default {...registration, content:ProjectPage} satisfies Panel;
