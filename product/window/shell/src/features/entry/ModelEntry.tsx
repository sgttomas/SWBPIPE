import {useState} from "react";
import type {Panel,PanelProps} from "../../panels.js";
import {revisions} from "../../session.js";
import settings from "../model-settings/ModelSettingsSection.js";
import units from "../project-units/ProjectUnitsSection.js";
import display from "../display-units/index.js";
import geometry from "../geometry-tools/GeometryToolsPanel.js";
import bends from "../bend-authoring/BendAuthoringForms.js";
import components from "../component-creation/RigidDraftFields.js";
import supports from "../support-configuration/SupportConfigurationForm.js";
import boundaries from "../boundary-authoring/BoundaryAuthoringPanel.js";
import loads from "../load-cases/LoadCaseManagerPanel.js";
import temperature from "../material-temperature/MaterialTemperatureForm.js";
import pressure from "../pressure-authoring/PressureAuthoringPanel.js";
import conditions from "../condition-sets/ConditionSetsSection.js";
import weight from "../self-weight-authoring/SelfWeightPlanPanel.js";
import wind from "../wind-exposure/WindExposureForm.js";
import data from "../model-data/LinesSection.js";
import bulk from "../bulk-change/BulkChangePanel.js";
import {EntryHost} from "./EntryHost.js";
import registration from "./panel.json" with {type:"json"};

export const entries = [settings,units,display,data,geometry,bends,components,supports,boundaries,
  temperature,loads,pressure,conditions,weight,wind,bulk];

export function ModelEntry(props: PanelProps) {
  const {session,snapshot} = props;
  const [choice,setChoice] = useState(settings.title);
  const [failure,setFailure] = useState("");
  const [busy,setBusy] = useState(false);
  const selected = entries.find(item => item.title === choice)!;
  async function travel(command: string) {
    setBusy(true);
    setFailure("");
    try { await session.send(command,"{}",revisions(snapshot)); }
    catch (reason) { setFailure(String(reason)); }
    finally { setBusy(false); }
  }
  return <div className="native-entry">
    <div className="entry-toolbar">
      <label>Entry form<select value={choice} onChange={event => setChoice(event.target.value)}>
        {entries.map(item => <option key={item.title}>{item.title}</option>)}
      </select></label>
      {["undo","redo"].map(name => <button type="button" key={name} disabled={busy || !session.offered.has(name)}
        onClick={() => void travel(name)}>{name === "undo" ? "Undo" : "Redo"}</button>)}
    </div>
    {failure && <p role="alert">{failure}</p>}
    <EntryHost {...props} entry={selected} key={choice}/>
  </div>;
}

export default {...registration,content:ModelEntry} satisfies Panel;
