import type {PanelProps} from "../../panels.js";
import support from "../support-configuration/SupportConfigurationForm.js";
import component from "../component-creation/RigidDraftFields.js";
import {PipeConditionSetField} from "../condition-sets/PipeConditionSetField.js";
import type {EntryProps} from "./types.js";
import {EntryHost} from "./EntryHost.js";

function SelectedPipe(props: EntryProps) {
  return <PipeConditionSetField {...props} scope="selected"/>;
}

export function RecordEntry({kind,...props}: Pick<PanelProps,"session"|"snapshot"|"selected"> & {
  kind: "support" | "component" | "conditions";
}) {
  const entry = kind === "conditions" ? {
    title:"Pipe conditions",content:SelectedPipe,
  } : kind === "support" ? support : component;
  return <EntryHost {...props} entry={entry}/>;
}
