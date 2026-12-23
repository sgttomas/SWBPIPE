import type {TableRow} from "@swbpipe/tables";
import type {Reading} from "../model-tree/inspectorActions.js";

type Choices = Readonly<Record<string,string>>;
type Draft = {id:string; revision:number; fields:Choices; basis:string};

function basis(row:TableRow, project:TableRow, fields:Choices) {
  const names = "test" in fields ? ["hydrostatic"] : ["hydrostatic","temperature_condition",
    "pressure_condition","contents_condition","use_added_weight","use_wind_exposure"];
  return JSON.stringify([project.fields.pressure_treatment,...names.map(name=>row.fields[name])]);
}

// Why: Only these unsubmitted case choices can outlive the form that owns the original revision.
export function caseDraft() {
  let draft: Draft | undefined;
  return {
    get current() { return draft; },
    clear() { draft = undefined; },
    choose(row:TableRow, project:TableRow, revision:number, name:string, value:string) {
      const fields = {...(draft?.id === row.id ? draft.fields : {}),[name]:value};
      draft = Object.values(fields).some(Boolean) ? {
        id:row.id, revision, fields, basis:basis(row,project,fields),
      } : undefined;
    },
    advance({revision,document:{project,records}}:Reading) {
      if (!draft) return;
      const row = records.find(record=>record.kind === "case" && record.id === draft?.id);
      const lost = Object.entries(draft.fields).some(([name,key]) => key && name.endsWith("_condition") &&
        !records.some(record=>record.kind === "condition" && record.id === key));
      if (!row || lost || revision !== draft.revision+1 || basis(row,project,draft.fields) !== draft.basis) {
        draft = undefined;
      } else draft = {...draft, revision};
    },
  };
}
