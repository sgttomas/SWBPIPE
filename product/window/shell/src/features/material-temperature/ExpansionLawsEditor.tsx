import type { TableRow } from "@swbpipe/tables";
import { Commit, Current, Input, text } from "../entry/controls.js";
import { expansionUnits, optionalQuantities } from "../pressure-authoring/PressureAuthoringPanel.js";

const DEFINITIONS = [
  "engineering_secant", "engineering_dilation", "differential_per_datum_length", "logarithmic_per_current_length",
] as const;
const fields = ["expansion_law","datum_temperature","expansion_coefficient"];

/** IF-02 records one definition on the material and separate table points. */
export function ExpansionLawsEditor({material}:{material:TableRow}) {
  const stored = fields.filter(key => material.fields[key]?.entered);
  return <section aria-label="Material expansion laws" data-testid="expansion-laws-editor">
    <h3>Expansion law</h3>
    <Current row={material} recordPrompt="Choose…" fields={fields}/>
    <p>Enter each datum, value and unit explicitly. Use temperature points to enter tabulated coefficients or engineering strain.</p>
    <Commit label="Apply expansion law" build={data => {
      const values = optionalQuantities(data,["datum_temperature","expansion_coefficient"]);
      if (data.get("expansion_law")) values.expansion_law = text(data,"expansion_law");
      if (!Object.keys(values).length) throw Error("Enter an expansion law or change one of its properties.");
      return {operation:"set_field",arguments:{target:material.id,record:"material",values}};
    }}>
      <Input name="expansion_law" label="Expansion law definition" options={DEFINITIONS}/>
      <Input name="datum_temperature" label="Expansion law datum temperature" units={["K","C","degC","degF","degR"]}/>
      <Input name="expansion_coefficient" label="Expansion law constant coefficient" units={expansionUnits}/>
    </Commit>
    {stored.length > 0 && <Commit label={"Remove "+stored.map(key => key.replaceAll("_"," ")).join(", ")}
      build={() => ({operation:"set_field",arguments:{target:material.id,record:"material",values:{},remove:stored}})}/>}
  </section>;
}
