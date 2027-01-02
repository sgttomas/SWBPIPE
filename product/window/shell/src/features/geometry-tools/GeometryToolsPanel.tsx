import { useEffect, useMemo, useState } from "react";
import type { Entry, EntryProps } from "../entry/types.js";
import { Commit, Current } from "../entry/controls.js";
import { identityLabel } from "../entry/recordOptions.js";
import { TextField, field, issue } from "./batchFormSupport.js";
import { DirectionEntry } from "./DirectionEntry.js";
import { SplitIntoPartsPanel } from "./SplitIntoPartsPanel.js";
import { reconnectOperationExample } from "./reconnectExample.js";
import { engineConvert, exactCoordinateText, type Vec3 } from "./directionArithmetic.js";
import { positionIn } from "./splitIntoParts.js";
import { buildGeometryBatch, copyLabel, emptyGeometryDraft, emptyIdentity, geometryPayload, orphanCleanupNode, selectedGeometry, sourceKinds, type GeometryDraft, type NewIdentity } from "./geometryDraft.js";
export { buildGeometryBatch, geometryPayload } from "./geometryDraft.js";
export type { GeometryDraft } from "./geometryDraft.js";

function IdentityFields({ label, value, onChange }: { label: string; value: NewIdentity; onChange: (next: NewIdentity) => void }) {
  return <fieldset>
    <legend>{label}</legend>
    {(["id", "label", "provenance"] as const).map(key => <TextField
      key={key}
      label={`${label} ${key === "id" ? "ID" : key === "provenance" ? "label source note" : key}`}
      value={value[key]}
      onChange={next => onChange({ ...value, [key]: next })}
    />)}
  </fieldset>;
}
export function GeometryToolsPanel(props: EntryProps) {
  const {records,selected,read} = props;
  const [draft, setDraft] = useState(emptyGeometryDraft);
  const [equal, setEqual] = useState(false);
  const [example, setExample] = useState("");
  const invalid = useMemo(() => issue(() => geometryPayload(records, draft)), [draft, records]);
  const pipes = useMemo(() => records.filter(row => row.kind === "pipe"), [records]);
  const sources = useMemo(() => records.filter(row => sourceKinds(draft.action).includes(row.kind)), [records, draft.action]);
  const offered = sourceKinds(draft.action);
  const nodes = useMemo(() => records.filter(row => row.kind === "node"), [records]);
  const reconnectSource = draft.action === "reconnect" && draft.pipeRefs.length === 1
    ? pipes.find(pipe => pipe.id === draft.pipeRefs[0]) : undefined;
  const orphan = orphanCleanupNode(records, draft);
  // Why: The unchanged end is the origin for the new point.
  const fixedEndId = reconnectSource && draft.reconnectEnd
    ? field(reconnectSource,draft.reconnectEnd === "to" ? "from_node" : "to_node") : null;
  const fixedEnd = nodes.find(node => node.id === fixedEndId);
  const selectedNode = selected?.kind === "node" ? selected.id : "";
  const convert = useMemo(() => engineConvert(read), [read]);
  const [start,setStart] = useState<{id:string;unit:string;position:Vec3}>();
  const [reason,setReason] = useState("");
  useEffect(() => {
    let live = true;
    setStart(undefined);
    setReason("");
    const unit = draft.pointUnit;
    if (fixedEnd && draft.toNewPoint && unit) {
      positionIn(fixedEnd,unit,convert).then(position => {
        if (live) setStart({id:fixedEnd.id,unit,position});
      }, error => { if (live) setReason(String(error)); });
    }
    return () => { live = false; };
  },[fixedEnd,draft.pointUnit,draft.toNewPoint,convert]);
  const copyRows = useMemo(() => [
    ...draft.copyNodes.map((value) => ({ kind: "copyNodes" as const, value })),
    ...draft.copyPipes.map((value) => ({ kind: "copyPipes" as const, value }))
  ], [draft.copyNodes, draft.copyPipes]);
  const set = <K extends keyof GeometryDraft>(key: K, value: GeometryDraft[K]) => setDraft(previous => ({ ...previous, [key]: value }));
  function selectPipes(refs: string[]) {
    // Populate source identities only. New IDs, labels and provenance stay blank.
    let selected: ReturnType<typeof selectedGeometry> = { nodes: [], pipe_segments: [], joinable:new Set() };
    try { if (refs.length) selected = selectedGeometry(records, refs, sourceKinds(draft.action)); }
    catch { /* Retain selected IDs; the visible draft validation explains missing source records. */ }
    setDraft(previous => {
      const priorNodes = new Map(previous.copyNodes.map((row) => [row.source_ref, row]));
      const priorPipes = new Map(previous.copyPipes.map((row) => [row.source_ref, row]));
      return { ...previous, pipeRefs: refs, deleteOrphan:false, joinSource:"", joinTarget:"",
        copyNodes: selected.nodes.map(n => ({ ...(priorNodes.get(n.id) ?? emptyIdentity()), source_ref:n.id, joinable:selected.joinable.has(n.id) })),
        copyPipes: selected.pipe_segments.map(p => priorPipes.get(p.id) ?? { source_ref: p.id, ...emptyIdentity() })
      };
    });
  }
  return <section id="geometry-tools" tabIndex={-1} aria-labelledby="geometry-tools-title">
    <h2 id="geometry-tools-title">Geometry tools</h2>
    <p>Split a straight run or transform explicitly selected geometry. Undo restores the entire change.</p>
    <TextField label="Geometry tool" value={equal ? "equal parts" : draft.action}
      choices={["split", "equal parts", "translate", "rotate", "mirror", "reconnect"]}
      onChange={value => {
        setEqual(value === "equal parts");
        setDraft({ ...emptyGeometryDraft(), action: value === "equal parts" ? "" : value as GeometryDraft["action"] });
      }}/>
    {equal && <SplitIntoPartsPanel {...props}/>}
    {draft.action && <Commit key={draft.action}
      label={draft.action === "reconnect" ? "Reconnect pipe" : draft.action === "split" ? "Split pipe" : "Transform run"}
      build={() => buildGeometryBatch(records,draft)}>
      <fieldset>
        <legend>Source pipe runs</legend>
        {draft.action === "split" || draft.action === "reconnect"
          ? <TextField label="Source pipe run" recordIds choices={pipes.map(row => row.id)} value={draft.pipeRefs[0] ?? ""}
              onChange={id => selectPipes(id ? [id] : [])}/>
          : <>
            <TextField label={offered.length > 1 ? "Add source pipe or component" : "Add source pipe"} value=""
              choices={sources.map(row => row.id).filter(id => !draft.pipeRefs.includes(id))}
              recordIds onChange={id => id && selectPipes([...draft.pipeRefs,id])}/>
            {draft.pipeRefs.map(id => <button key={id} type="button"
              onClick={() => selectPipes(draft.pipeRefs.filter(other => other !== id))}>Remove {identityLabel(id)} from run</button>)}
          </>}
        <button disabled={!selected || !offered.includes(selected.kind)} type="button"
          onClick={() => selected && selectPipes([selected.id])}>{offered.length > 1 ? "Use selected pipe or component" : "Use selected pipe"}</button>
        {draft.pipeRefs.map(id => <Current key={id} row={sources.find(row => row.id === id)}
          recordPrompt="Choose…"/>)}
      </fieldset>
      {draft.action === "reconnect" ? <>
        <p data-testid="reconnect-current-ends">{reconnectSource
          ? `Current ends of ${identityLabel(reconnectSource.id)}: from ${identityLabel(field(reconnectSource,"from_node"))}, to ${identityLabel(field(reconnectSource,"to_node"))}.`
          : "Select exactly one source pipe."}</p>
        <p>The pipe keeps its ID. Preview the checked change before reconnecting.</p>
        <button type="button" onClick={() => void reconnectOperationExample(props).then(setExample)}>Find a reconnect example</button>
        {example && <p>{example}</p>}
        <TextField label="Reconnect end" value={draft.reconnectEnd} choices={["from", "to"]} onChange={value => setDraft(previous => ({ ...previous, reconnectEnd: value as GeometryDraft["reconnectEnd"], deleteOrphan: false }))} />
        <button type="button" aria-pressed={draft.toNewPoint}
          onClick={() => set("toNewPoint",!draft.toNewPoint)}>To a new point</button>
        {draft.toNewPoint ? <>
          <IdentityFields label="New node" value={draft.newNode} onChange={value => set("newNode", value)} />
          <fieldset>
            <legend>New point</legend>
            <TextField label="New point unit" value={draft.pointUnit} choices={["m","mm","in","ft"]}
              onChange={unit => set("pointUnit",unit)}/>
            {(["x", "y", "z"] as const).map(key => <TextField key={key} label={`New point ${key.toUpperCase()}`}
              value={draft.newPoint[key]} onChange={value => set("newPoint", { ...draft.newPoint, [key]: value })} />)}
          </fieldset>
          <DirectionEntry
            context="Reconnect point"
            projectLengthUnit={draft.pointUnit} convert={convert}
            start={start && start.id === fixedEnd?.id && start.unit === draft.pointUnit ? start : null}
            startReason={reason || (fixedEnd ? "Choose a new point unit." : "Choose the source pipe and which end moves. The end that stays is the start.")}
            onUse={(position) => set("newPoint", { x: exactCoordinateText(position.x), y: exactCoordinateText(position.y), z: exactCoordinateText(position.z) })}
          />
        </> : <fieldset>
          <legend>Target node</legend>
          <TextField label="Target node" recordIds choices={nodes.map(node => node.id)} value={draft.targetNode} onChange={value => set("targetNode", value)}/>
          <Current recordPrompt="Choose…" row={nodes.find(node => node.id === draft.targetNode)}/>
          <button
            type="button"
            disabled={!selectedNode}
            title={selectedNode ? "Use the currently selected node as the target." : "Select a node first."}
            onClick={() => set("targetNode", selectedNode)}
          >Use selected node</button>
        </fieldset>}
        <fieldset>
          <legend>Optional y_reference (leave blank to keep the pipe's own)</legend>
          {(["x", "y", "z"] as const).map(key => <TextField key={key} label={`Y reference ${key.toUpperCase()}`}
            value={draft.yReference[key]} onChange={value => set("yReference", { ...draft.yReference, [key]: value })} />)}
        </fieldset>
        {orphan ? <button type="button" aria-pressed={draft.deleteOrphan}
          onClick={() => set("deleteOrphan",!draft.deleteOrphan)}>Also delete node {identityLabel(orphan)}</button> : null}
        {orphan && draft.deleteOrphan && <p>Node {identityLabel(orphan)} will be removed in this change.</p>}
      </> : draft.action === "split" ? <>
        <TextField label="Split fraction" value={draft.fraction} onChange={value => set("fraction", value)} />
        <p>Fraction measured from the source start node; original pipe ID remains on the first half. The new node uses the start node’s units.</p>
        <IdentityFields label="New node" value={draft.newNode} onChange={value => set("newNode", value)} />
        <IdentityFields label="New pipe" value={draft.newPipe} onChange={value => set("newPipe", value)} />
      </> : draft.action && <>
        <TextField label="Transform mode" value={draft.mode} choices={["copy", "in_place"]} onChange={value => set("mode", value as GeometryDraft["mode"])} />
        <TextField label="Geometry coordinate system" value={draft.coordinateSystem} choices={["global"]} onChange={value => set("coordinateSystem", value)} />
        <fieldset>
          <legend>{draft.action === "translate" ? "Translation vector" : draft.action === "rotate" ? "Rotation pivot" : "Mirror plane origin"}</legend>
          {(["x", "y", "z", "unit"] as const).map(key => <TextField key={key}
            label={`Geometry ${key === "unit" ? "length unit" : key.toUpperCase()}`}
            value={draft.vector[key]} onChange={value => set("vector", { ...draft.vector, [key]: value })} />)}
        </fieldset>
        {draft.action !== "translate" && <fieldset>
          <legend>{draft.action === "rotate" ? "Rotation axis direction" : "Mirror plane normal"}</legend>
          {(["x", "y", "z"] as const).map(key => <TextField key={key} label={`Direction ${key.toUpperCase()}`}
            value={draft.direction[key]} onChange={value => set("direction", { ...draft.direction, [key]: value })} />)}
        </fieldset>}
        {draft.action === "rotate" && <>
          <TextField label="Rotation angle" value={draft.angle.value} onChange={value => set("angle", { ...draft.angle, value })} />
          <TextField label="Rotation angle unit" value={draft.angle.unit} onChange={unit => set("angle", { ...draft.angle, unit })} />
        </>}
        {draft.mode === "copy" && copyRows.length > 0 ? <section aria-label="Copied entity identities">
          <TextField label="Join copied end (optional)" recordIds choices={draft.copyNodes.filter(node => node.joinable).map(node => node.source_ref)}
            value={draft.joinSource} onChange={joinSource => setDraft(old => ({...old,joinSource,joinTarget:""}))}/>
          {draft.joinSource && <TextField label="Join to existing node" recordIds choices={nodes.map(node => node.id)}
            value={draft.joinTarget} onChange={id => set("joinTarget",id)}/>}
          {copyRows.map(row => {
            const id = row.value.source_ref;
            if (id === draft.joinSource) return null;
            const kind = row.kind === "copyNodes" ? "node" : sources.find(member => member.id === id)?.kind;
            if (!kind) return null;
            const label = copyLabel(kind,id);
            const update = (value: NewIdentity) => set(row.kind, draft[row.kind].map(old =>
              old.source_ref === id ? { ...value, source_ref:id } : old));
            // Why: These records have no label edit on the operation list.
            return ["cap","olet","instrument","unclassified"].includes(kind)
              ? <TextField key={id} label={label+" ID"} value={row.value.id} onChange={id => update({...row.value,id})}/>
              : <IdentityFields key={id} label={label} value={row.value} onChange={update}/>;
          })}
        </section> : null}
      </>}
      {invalid && <p id="geometry-draft-reason" role="status">{invalid}</p>}
      <button type="button" onClick={() => setDraft(emptyGeometryDraft())}>Clear geometry draft</button>
    </Commit>}
  </section>;
}

export default {title:"Geometry tools",content:GeometryToolsPanel} satisfies Entry;
