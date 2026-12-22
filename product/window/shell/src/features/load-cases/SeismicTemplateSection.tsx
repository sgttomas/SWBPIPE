import type {EntryProps} from "../entry/types.js";
import {Commit, Input, text} from "../entry/controls.js";
import {SEISMIC_AXES, seismicTemplateIntents, type SeismicTemplateDraft} from "./seismicTemplate.js";

export function SeismicTemplateSection({records}: EntryProps) {
  const cases = records.filter(row=>row.kind==="case").map(row=>row.id);
  return <Commit label="Create seismic combinations" build={data=>{
    const fields = (key:string) => ({x:text(data,key+"x"),y:text(data,key+"y"),z:text(data,key+"z")});
    const draft: SeismicTemplateDraft = {
      baseId:text(data,"base"), add:text(data,"add"), subtract:text(data,"subtract"),
      axisIds:fields("case"),differenceIds:fields("difference"),factors:fields("factor"),
      combinationId:text(data,"total"), basis:text(data,"method")==="SRSS" ? "srss" : "absolute"
    };
    return seismicTemplateIntents(records,draft);
  }}>
    <p>Choose a complete base case and three complete axis states. Each difference subtracts the base from one axis state.
      The three differences and their unsigned combination are applied together.</p>
    <Input name="base" label="Base case" options={cases} required/>
    <Input name="add" label="Axis-state factor (+1)" required/>
    <Input name="subtract" label="Base factor (−1)" required/>
    {SEISMIC_AXES.map(axis=><fieldset key={axis}>
      <legend>{axis.toUpperCase()} axis</legend>
      <Input name={"case"+axis} label={axis.toUpperCase()+" axis-state case"} options={cases} required/>
      <Input name={"difference"+axis} label={axis.toUpperCase()+" difference ID"} required/>
      <Input name={"factor"+axis} label={axis.toUpperCase()+" difference factor (dimensionless)"} required/>
    </fieldset>)}
    <Input name="total" label="Unsigned combination ID" required/>
    <Input name="method" label="Unsigned method" options={["SRSS","Absolute sum"]} required/>
  </Commit>;
}
