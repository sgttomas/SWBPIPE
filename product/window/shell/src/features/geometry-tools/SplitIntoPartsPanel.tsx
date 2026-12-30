import { useEffect, useMemo, useState } from "react";
import type { EntryProps } from "../entry/types.js";
import { Commit, Current } from "../entry/controls.js";
import { identityLabel } from "../entry/recordOptions.js";
import { TextField } from "./batchFormSupport.js";
import { engineConvert, exactCoordinateText } from "./directionArithmetic.js";
import {
  MAX_PARTS,
  NUMBER_TOKEN,
  buildSplitIntoPartsBatch,
  emptySplitPartsRequest,
  planSplitIntoParts,
  type SplitPartsPlan,
  type SplitPartsRequest
} from "./splitIntoParts.js";

const TEXT_FIELDS: Array<[keyof SplitPartsRequest, string]> = [
  ["parts", "Number of equal parts"],
  ["nodeIdPattern", "New node ID pattern"],
  ["nodeLabelPattern", "New node label pattern"],
  ["pipeIdPattern", "New pipe ID pattern"],
  ["pipeLabelPattern", "New pipe label pattern"],
  ["firstNumber", "First number"],
  ["step", "Number step"],
  ["provenance", "Source note for new labels"]
];

export function SplitIntoPartsPanel({records,read,selected}: EntryProps) {
  const [request, setRequest] = useState<SplitPartsRequest>(() => emptySplitPartsRequest());
  const [planned, setPlanned] = useState<{plan: SplitPartsPlan; request: SplitPartsRequest}>();
  const convert = useMemo(() => engineConvert(read), [read]);
  useEffect(() => {
    let live = true;
    planSplitIntoParts(records, request, convert).then(plan => { if (live) setPlanned({plan, request}); });
    return () => { live = false; };
  }, [records, request, convert]);

  const plan = planned?.request === request ? planned.plan : null;
  const blocked = !plan ? "Checking the split…" : plan.ok ? null : plan.reason;
  const set = (key: keyof SplitPartsRequest, value: string) => setRequest(previous => ({ ...previous, [key]: value }));
  return (
    <Commit label="Split into equal parts" build={() => {
      if (!plan) throw Error("Checking the split…");
      return buildSplitIntoPartsBatch(plan);
    }}>
      <p>Splits one pipe into N equal parts. The original pipe keeps its ID on the first part. Each new pipe carries the source’s data. Node k is placed at A + (B − A) · (k / N) in the units of A, without display rounding. {NUMBER_TOKEN} in a pattern is replaced by first + (k − 1) · step.</p>
      <TextField label="Pipe to split" recordIds choices={records.filter(row => row.kind === "pipe").map(row => row.id)}
        value={request.pipeId} onChange={value => set("pipeId",value)}/>
      <button type="button" disabled={selected?.kind !== "pipe"}
        onClick={() => selected && set("pipeId", selected.id)}>Use selected pipe</button>
      <Current row={records.find(row => row.id === request.pipeId)}
        recordPrompt="Choose…" referenceFields={["from_node","to_node","material","section","line"]}/>
      {TEXT_FIELDS.map(([key, label]) => (
        <label key={key}>{label}
          <input aria-label={label} inputMode={key === "parts" || key === "firstNumber" || key === "step" ? "numeric" : undefined}
            value={request[key]} onChange={(event) => set(key, event.target.value)} />
        </label>
      ))}
      <p>At most {MAX_PARTS} parts in one batch.</p>
      {plan?.ok ? (
        <>
          <table data-testid="split-parts-nodes">
            <caption>New nodes</caption>
            <thead><tr><th scope="col">k</th><th scope="col">ID</th><th scope="col">Label</th><th scope="col">X ({plan.units.x})</th><th scope="col">Y ({plan.units.y})</th><th scope="col">Z ({plan.units.z})</th></tr></thead>
            <tbody>{plan.nodes.map((node) => (
              <tr key={node.id}><td>{node.k}</td><td>{identityLabel(node.id)}</td><td>{node.label}</td>
                <td>{exactCoordinateText(node.position.x)}</td><td>{exactCoordinateText(node.position.y)}</td><td>{exactCoordinateText(node.position.z)}</td></tr>
            ))}</tbody>
          </table>
          <table data-testid="split-parts-pieces">
            <caption>Pipes after the split</caption>
            <thead><tr><th scope="col">ID</th><th scope="col">From</th><th scope="col">To</th></tr></thead>
            <tbody>{plan.pieces.map((piece) => <tr key={piece.id}>
              <td>{identityLabel(piece.id)}</td><td>{identityLabel(piece.from)}</td><td>{identityLabel(piece.to)}</td>
            </tr>)}</tbody>
          </table>
          <p data-testid="split-parts-summary">{plan.parts - 1} splits{plan.corrections ? ` and ${plan.corrections} exact placement${plan.corrections === 1 ? "" : "s"}, where a split rounds a coordinate differently from the stated position` : ""}.</p>
        </>
      ) : null}
      {blocked && <p id="split-parts-blocked" data-testid="split-parts-blocked">{blocked}</p>}
    </Commit>
  );
}
