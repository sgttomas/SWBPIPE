import type {TableRow} from "@swbpipe/tables";
import type {Entry, EntryProps} from "../entry/types.js";
import {Commit, Current, text} from "../entry/controls.js";
import {ProjectUnitsDialog} from "./ProjectUnitsDialog.js";
import {PROJECT_UNIT_KEYS, PROJECT_UNIT_LABELS, projectUnitChoices, type ProjectUnitKey} from "./projectUnitSelection.js";
import {projectUnitFieldPath, setProjectUnitIntent, storedProjectUnit} from "./projectUnitIntents.js";
import {missingProjectUnitText} from "./missingProjectUnit.js";

export function projectUnitRow(project: TableRow, key: ProjectUnitKey) {
  const stored = storedProjectUnit(project, key);
  if (stored === undefined) return {state: "missing", notice: missingProjectUnitText(key)};
  if (typeof stored !== "string" || !projectUnitChoices(key).includes(stored)) {
    return {state: "invalid", notice: stored === "C"
      ? "Stored as C. Use degC for a new choice." : `Choose a catalog symbol for ${key}.`};
  }
  return {state: "set", notice: null};
}

export function ProjectUnitsSection({project}: EntryProps) {
  return (
    <section className="project-units" aria-label="Project units" data-testid="project-units-section">
      <p className="model-data-note" data-testid="project-units-section-note">
        Display units only. Each quantity keeps its entered value and unit, including node positions.
      </p>
      <ProjectUnitsDialog project={project}/>
      {PROJECT_UNIT_KEYS.map((key) => {
        const row = projectUnitRow(project, key);
        const choices = projectUnitChoices(key);
        return (
          <div className="project-units-row" key={key} data-testid={`project-units-section-row-${key}`}>
            <Current row={project} fields={[projectUnitFieldPath(key)]}/>
            {row.notice && <small data-notice={row.state}>{row.notice}</small>}
            <Commit label={`Set ${key} unit`} build={data => setProjectUnitIntent(project,key,text(data,key))}>
              <label>
                {PROJECT_UNIT_LABELS[key]}
                <select
                  aria-label={`Project ${key} unit`}
                  data-testid={`project-units-section-${key}`}
                  name={key} required defaultValue=""
                >
                  <option value="">Choose a unit</option>
                  {choices.map((symbol) => <option key={symbol} value={symbol}>{symbol}</option>)}
                </select>
              </label>
            </Commit>
          </div>
        );
      })}
    </section>
  );
}

export default {title:"Project units",content:ProjectUnitsSection} satisfies Entry;
