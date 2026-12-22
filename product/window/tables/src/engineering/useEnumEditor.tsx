import { label, type TableRow } from "./tableState.js";
import { display, fieldType, initialText } from "./modelTableAdapter.js";
import { isQuantity } from "./quantitySortProjection.js";

const axes = ["+X","-X","+Y","-Y","+Z","-Z"];
const choices = new Map([
  ...display,
  ["up",axes], ["added_weight_axis",axes], ["axes",["model","local"]],
  ["shear_model",["euler_bernoulli","timoshenko_annulus_energy_v1"]],
  ["pressure_treatment",["exact_pressure_v3"]], ["nominal_system",["inch","mm"]],
  ["constitutive_basis",["homogeneous_isotropic_E_nu_v1"]],
  ["expansion_law",["engineering_secant","differential_per_datum_length","engineering_dilation","logarithmic_per_current_length"]],
  ["sense",["positive","negative","both"]], ["snubber_response",["rigid","elastic"]],
  ["stiffness_axis",["UX","UY","UZ"]], ["place",["start","end","along","header","branch","whole_bend"]],
  ["hanger_type",["variable_spring_hanger","spring_hanger","constant_effort_support"]],
  ["reference_state",["stress_free","prestressed"]], ["law",["bilateral_linear"]],
  ["pressure_model",["constant_effective_area_reference_v1","unpressurized"]],
] as [string,string[]][]);

export function FieldInput({row, field, options, prefix=""}: {
  row: TableRow; field: string; options?: readonly string[]; prefix?:string;
}) {
  const name = prefix+label(field);
  const current = row.fields[field]?.entered?.value;
  const text = initialText(current);
  const spec = fieldType(row,field);
  if (spec.type === "quantity") {
    const unit = isQuantity(current) ? current.unit : spec.units.length === 1 ? spec.units[0] : "";
    return <div className="record-quantity">
      <input aria-label={name} name="value" autoFocus defaultValue={text} onFocus={event => event.target.select()}/>
      <select name="unit" aria-label={name + " unit"} defaultValue={unit} required>
        {!unit && <option value="">Unit…</option>}
        {unit && !spec.units.includes(unit) && <option disabled>{unit}</option>}
        {spec.units.map(item => <option key={item}>{item}</option>)}
      </select>
    </div>;
  }
  const items = spec.type === "switch" ? ["true","false"] : options ?? choices.get(field);
  if (items) return <select name="value" aria-label={name} autoFocus defaultValue={text} required>
    {!text && <option value="">Choose…</option>}
    {text && !items.includes(text) && <option disabled>{text}</option>}
    {items.map(value => <option key={value} value={value}>
      {spec.type === "switch" ? (value === "true" ? "Yes" : "No") : display.has(field) ? value :
        field==="place" && value==="whole_bend" ? "Whole bend including both ends" : label(value)}
    </option>)}
  </select>;
  if (spec.type === "list" || field === "notes" || text.includes("\n")) return <>
    <textarea name="value" aria-label={name} autoFocus defaultValue={text} rows={3}/>
    {spec.type === "list" && <small>One item per line</small>}
  </>;
  return <input name="value" aria-label={name} autoFocus defaultValue={text} onFocus={event => event.target.select()}/>;
}
