import {useState} from "react";
import type {TableRow} from "@swbpipe/tables";
import {Commit, Current, Input, numeric, quantity, text} from "../entry/controls.js";
import {RecordOptions, identityLabel, identityValue, listIdentityLabel} from "../entry/recordOptions.js";
import type {Change, Entry, EntryProps} from "../entry/types.js";
import {field, type Records} from "../geometry-tools/batchFormSupport.js";

/** A bend at a corner is inserted with exact tangent points. A bend with
 * an arc span is realized in place. No modifier is suggested or defaulted. */
export const K_HINT = "k multiplies the bend's bending flexibility. A value of 1 means no extra flexibility beyond the curved beam. Enter your own values for both planes.";
export const SIF_HINT = "Optional directional SIFs multiply the in-plane and out-of-plane bending moments. Enter both or neither, with their location and source.";
export const SIF_PAIR_REFUSAL = "Enter both directional SIFs (finite and positive), or neither.";

const isBend = (component: TableRow) => component.kind === "bend";
const realized = (component: TableRow) => isBend(component) &&
  component.fields.flexibility_in_plane?.entered && component.fields.flexibility_out_of_plane?.entered;

export function cornerContext(model: Records, node: string) {
  return {
    node: model.find(item => item.kind === "node" && item.id === node),
    pipes: model.filter(pipe => pipe.kind === "pipe" && (field(pipe,"from_node") === node || field(pipe,"to_node") === node)),
    markers: model.filter(component => isBend(component) && field(component,"from_node") === node && !field(component,"to_node"))
  };
}

function flexibilityValue(raw: string) {
  if (!(Number(raw) > 0)) throw new Error("Enter the bend's flexibility factor k (finite and positive).");
  return {value:numeric(raw),unit:"1"};
}

/** The directional pair as entered. Neither value is supplied from the flexibility factors. */
export function directionalPair(inPlane: string, outOfPlane: string) {
  if (inPlane.trim() === "" && outOfPlane.trim() === "") return;
  const factor = (raw: string) => {
    const value = Number(raw);
    if (!Number.isFinite(value) || value <= 0) throw new Error(SIF_PAIR_REFUSAL);
    return { value:numeric(raw), unit:"1" };
  };
  return {in_plane:factor(inPlane),out_of_plane:factor(outOfPlane)};
}

export function realizedBendAfter(data: FormData) {
  return {
    flexibility_in_plane:flexibilityValue(text(data,"in_plane")),
    flexibility_out_of_plane:flexibilityValue(text(data,"out_of_plane")),
    modifier_source:text(data,"modifier_source"),
  };
}

function FlexibilityFields({prefix}: {prefix:string}) {
  return <>
    <Input label={prefix+" flexibility in plane"} name="in_plane" required/>
    <Input label={prefix+" flexibility out of plane"} name="out_of_plane" required/>
    <p>{K_HINT}</p>
    <Input label={prefix+" source of k"} name="modifier_source" required/>
  </>;
}

function MemberReadings({row}: {row:TableRow}) {
  // Why: One end ID containing a comma can otherwise look like two ends.
  const ends = row.fields.ends;
  const entry = ends?.entered;
  let display = row;
  if (entry && Array.isArray(entry.value)) {
    const value = entry.value.map(id => listIdentityLabel(id));
    const fields = {...row.fields,ends:{...ends,entered:{...entry,value}}};
    display = {...row,fields};
  }
  return <Current row={display} recordPrompt="Choose…"
    referenceFields={["from_node","to_node","material","section","line","centre","tangent"]}/>;
}

export function BendRealizationForm({component,records}: {component:TableRow; records:Records}) {
  const intensifications = records.filter(row => row.kind === "intensification" && field(row,"element") === component.id);
  const [location,setLocation] = useState("");
  function realize(data: FormData): Change[] {
    const target = component.id;
    const edits: Change[] = [{operation:"set_field",arguments:{target,record:"bend",values:realizedBendAfter(data)}}];
    const pair = directionalPair(String(data.get("ip") ?? ""),String(data.get("op") ?? ""));
    if (pair) {
      const id = text(data,"factors");
      const place = text(data,"place");
      const values = {element:target,place,...pair,...(place === "along" ? {distance:quantity(data,"distance")} : {})};
      edits.push({operation:"create_intensification",arguments:{target:id,position:records.length,values}});
      for (const key of ["in_plane","out_of_plane"]) {
        edits.push({operation:"set_source_note",arguments:{target:id,field:key,note:text(data,"sif_source")}});
      }
    } else if (["factors","place","sif_source"].some(key => data.get(key))) {
      throw Error(SIF_PAIR_REFUSAL);
    }
    return edits;
  }
  return <section aria-label="Bend realization" data-testid="bend-realization-form">
    <h3>Bend realization</h3>
    <MemberReadings row={component}/>
    {intensifications.map(row => <Current key={row.id} row={row} recordPrompt="Choose…" referenceFields={["element"]}/>)}
    <Commit label={realized(component) ? "Update bend realization" : "Realize bend"} build={realize}>
      <FlexibilityFields prefix="Bend"/>
      <fieldset>
        <legend>Directional SIFs</legend>
        <p>{SIF_HINT}</p>
        <p>Whole bend applies to the full arc and both ends. Local pairs can be saved, but solving them is not yet supported.</p>
        <Input label="Bend in-plane SIF i_ip" name="ip"/>
        <Input label="Bend out-of-plane SIF i_op" name="op"/>
        <Input label="SIF pair ID" name="factors"/>
        <Input label="Source of SIFs" name="sif_source"/>
        <label>Location
          <select name="place" aria-label="SIF location" value={location} onChange={event => setLocation(event.target.value)}>
            <option value="">Choose…</option>
            {["start","end","along"].map(place => <option key={place}>{place}</option>)}
            <option value="whole_bend">Whole bend including both ends</option>
          </select>
        </label>
        {location === "along" && <Input name="distance" label="SIF distance" units={["m","mm","ft","in"]} required/>}
      </fieldset>
    </Commit>
  </section>;
}

export function InsertBendAtCornerForm({records,node}: {records:Records;node:string}) {
  const context = cornerContext(records,node);
  const markers = context.markers.map(row => row.id);
  const pipes = context.pipes.map(pipe => pipe.id);
  const [convert,setConvert] = useState(false);
  function submit(data: FormData): Change {
    if (context.pipes.length !== 2) throw new Error("A corner joins exactly two pipes.");
    const incoming = identityValue(data.get("incoming")), outgoing = identityValue(data.get("outgoing"));
    if (incoming === outgoing) throw Error("Choose two different straight legs.");
    const radius = quantity(data,"radius");
    if (!(Number(data.get("radius")) > 0)) throw Error("Enter the bend radius R (finite and positive).");
    const target = convert ? identityValue(data.get("component")) : text(data,"component");
    const corner = {
      node,incoming,outgoing,mode:convert ? "convert" : "new",
      tangent_in:text(data,"start"),tangent_out:text(data,"end"),
      geometry_source:text(data,"geometry_source"),radius,...realizedBendAfter(data),
    };
    return {operation:"insert_bend_at_corner",arguments:{target,corner}};
  }
  return <section aria-label="Insert bend at corner" data-testid="insert-bend-at-corner-form">
    <Current row={context.node} recordPrompt="Choose…"/>
    {context.pipes.map(pipe => <details key={pipe.id}>
      <summary>{identityLabel(pipe.id)} · {identityLabel(field(pipe,"from_node"))} → {identityLabel(field(pipe,"to_node"))}</summary>
      <MemberReadings row={pipe}/>
    </details>)}
    {context.pipes.length === 2 ?
      <Commit label="Insert bend at corner" build={submit}>
        <Input name="incoming" label="Incoming pipe" options={pipes} recordIds required/>
        <Input name="outgoing" label="Outgoing pipe" options={pipes} recordIds required/>
        <Input name="radius" label="Bend radius R" units={["mm","m","in","ft"]} required/>
        <FlexibilityFields prefix="Corner bend"/>
        <Input name="start" label="Bend start node ID" required/>
        <Input name="end" label="Bend end node ID" required/>
        {markers.length > 0 && <label><input type="checkbox" checked={convert}
          onChange={event => setConvert(event.target.checked)}/> Convert an existing bend marker in place</label>}
        <Input key={String(convert)} name="component" label="Bend component ID" options={convert ? markers : undefined} recordIds={convert} required/>
        <Input label="Geometry source reference" name="geometry_source" required/>
        <p>Both pipes shorten to the tangent points. The arc joins them. Preview the change before inserting the bend.</p>
      </Commit> : <p>A corner joins exactly two pipes.</p>}
  </section>;
}

export function BendAuthoringForms({records,selected}: EntryProps) {
  const [node,setNode] = useState("");
  const [id,setId] = useState("");
  const component = records.find(item => item.id === id && isBend(item));
  return <>
    <label>Corner node
      <select aria-label="Corner node" value={node} onChange={event => {setNode(event.target.value);setId("");}}>
        <RecordOptions ids={records.filter(row => row.kind === "node").map(row => row.id)}/>
      </select>
    </label>
    <label>Existing bend
      <select aria-label="Existing bend" value={id} onChange={event => {setId(event.target.value);setNode("");}}>
        <RecordOptions ids={records.filter(isBend).map(row => row.id)}/>
      </select>
    </label>
    {selected && (selected.kind === "node" || selected.kind === "bend") &&
      <button type="button" onClick={() => {
        setNode(selected.kind === "node" ? selected.id : "");
        setId(selected.kind === "bend" ? selected.id : "");
      }}>Use selected {selected.kind}</button>}
    {component && <BendRealizationForm key={id} records={records} component={component}/>}
    {node && <InsertBendAtCornerForm key={node} records={records} node={node}/>}
  </>;
}

export default {title:"Bends",content:BendAuthoringForms} satisfies Entry;
