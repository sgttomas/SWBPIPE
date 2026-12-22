import { useId, useState } from "react";
import {fieldType, type TableRow} from "@swbpipe/tables";
import {Commit} from "../entry/controls.js";
import {projectUnitChanges} from "./projectUnitIntents.js";
import {
  PROJECT_UNIT_KEYS, PROJECT_UNIT_LABELS, PROJECT_UNIT_PRESETS,
  composedDefaultsFor, projectUnitChoices, projectUnitPresetFor, projectUnitSelectionProblems,
  type ProjectUnitKey, type ProjectUnitMap, type ProjectUnitPresetId
} from "./projectUnitSelection.js";

const empty: ProjectUnitMap = {length:"",force:"",moment:"",pressure:"",stress:"",temperature:"",angle:""};
const composedFields = {distributed_force:"added_weight",linear_stiffness:"stiffness",thermal_expansion:"expansion_coefficient"};

export function ProjectUnitsDialog({project}: {project: TableRow}) {
  const [units, setUnits] = useState<ProjectUnitMap>(empty);
  const [preset, setPreset] = useState<ProjectUnitPresetId | "">("");
  const catalog = useId();
  const problems = projectUnitSelectionProblems(units);
  const composed = composedDefaultsFor(units);

  function choosePreset(value: string) {
    const chosen = PROJECT_UNIT_PRESETS.find((candidate) => candidate.id === value);
    if (chosen) {
      setUnits({ ...chosen.units });
      setPreset(chosen.id);
    } else {
      setUnits(empty);
      setPreset(value === "custom" ? "custom" : "");
    }
  }

  function chooseUnit(key: ProjectUnitKey, symbol: string) {
    const next = { ...units, [key]: symbol };
    setUnits(next);
    setPreset(projectUnitPresetFor(next));
  }

  return <div className="project-units-dialog" data-testid="project-units-dialog">
    <label className="project-units-preset">
      <span>Unit preset</span>
      <select aria-label="Unit preset" data-testid="project-units-preset" value={preset}
        onChange={(event) => choosePreset(event.target.value)}>
        <option value="">Choose a preset…</option>
        {PROJECT_UNIT_PRESETS.map((candidate) => (
          <option key={candidate.id} value={candidate.id}>{candidate.label}</option>
        ))}
        <option value="custom">Custom</option>
      </select>
    </label>
    {preset && <Commit label="Apply unit preset" build={() => projectUnitChanges(project,units)}>
      <table className="project-units-table" data-testid="project-units-table">
        <tbody>
          {PROJECT_UNIT_KEYS.map((key) => (
            <tr key={key}>
              <th scope="row">{PROJECT_UNIT_LABELS[key]}</th>
              <td>
                <input aria-label={`${PROJECT_UNIT_LABELS[key]} unit`} required list={catalog+key}
                  autoComplete="off" autoCapitalize="none" spellCheck={false}
                  data-testid={`project-units-${key}`} value={units[key]}
                  onChange={(event) => chooseUnit(key, event.target.value)}/>
                <datalist id={catalog+key}>
                  {projectUnitChoices(key).map((symbol) => <option key={symbol} value={symbol}/>)}
                </datalist>
                <small>{problems.find(problem => problem.key === key)?.message}</small>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {composed.length > 0 && <div data-testid="project-units-composed">
        <small>Derived symbols for reference only</small>
        <ul>
          {composed.map(({kind,label,symbol}) => {
            const spec = fieldType(project,composedFields[kind]);
            return <li key={kind}>
              {label} · {symbol}
              {spec.type === "quantity" && spec.units.includes(symbol) ? "" : " (unavailable)"}
            </li>;
          })}
        </ul>
      </div>}
      <button type="button" onClick={() => choosePreset("")}>Cancel preset</button>
    </Commit>}
  </div>;
}
