import type {PanelProps} from "../../panels.js";
import support from "../support-configuration/SupportConfigurationForm.js";
import component from "../component-creation/RigidDraftFields.js";
import {EntryHost} from "./EntryHost.js";

export function RecordEntry({kind,...props}: Pick<PanelProps,"session"|"snapshot"|"selected"> & {
  kind: "support" | "component";
}) {
  return <EntryHost {...props} entry={kind === "support" ? support : component}/>;
}
