import {RecordOptions} from "../entry/recordOptions.js";
import { createContext, useContext, useEffect, useId, useMemo, useState, type ReactNode } from "react";
import {fieldLabel, type TableRow} from "@swbpipe/tables";
import type {Entry, EntryProps} from "../entry/types.js";
import {Current} from "../entry/controls.js";
import {DISPLAY_TARGETS, displayDimension, projectTarget, type DisplayUnitPreference} from "./targets.js";
export {DISPLAY_TARGETS, type DisplayUnitPreference} from "./targets.js";

export type DisplayQuantityRequest = {id:string; value:number; from_unit:string; to_unit:string; dimension_id:string};
export type DisplayQuantityResult =
  | {id:string; status:"converted"; value:number; unit:string}
  | {id:string; status:"unavailable"; message?:string};
type Converter = (items:DisplayQuantityRequest[]) => Promise<DisplayQuantityResult[]>;

export type DisplaySourceQuantity = Readonly<{ value: number | string; unit: string; dimension_id: string }>;
export type DisplayQuantity = { value: number | string; unit: string; status: "entered" | "pending" | "converted" | "unavailable"; notice?: string };

// Why: Retaining settled entries would keep quantities from an earlier revision.
function makeBatcher(converter: Converter) {
  const outstanding = new Map<string, Promise<DisplayQuantityResult>>();
  let pending: { request: DisplayQuantityRequest; resolve: (result: DisplayQuantityResult) => void }[] = [];
  let counter = 0;
  return (input: Omit<DisplayQuantityRequest, "id">): Promise<DisplayQuantityResult> => {
    const key = JSON.stringify([input,Object.is(input.value,-0)]);
    const existing = outstanding.get(key);
    if (existing) return existing;
    const promise = new Promise<DisplayQuantityResult>((resolve) => {
      pending.push({ request: { ...input, id: `display-${++counter}` }, resolve });
      if (pending.length !== 1) return;
      queueMicrotask(async () => {
        const batch = pending;
        pending = [];
        let results: DisplayQuantityResult[];
        const unavailable = "Conversion service unavailable or returned an incomplete response.";
        try {
          results = await converter(batch.map((entry) => entry.request));
          if (!Array.isArray(results)) results = [];
        }
        catch {
          results = [];
        }
        for (const { request, resolve: finish } of batch) {
          const matches = results.filter((result) => result && result.id === request.id);
          finish(matches.length === 1 ? matches[0] : { id: request.id, status: "unavailable", message: unavailable });
        }
      });
    });
    outstanding.set(key, promise);
    void promise.then(() => outstanding.delete(key));
    return promise;
  };
}
type DisplayContext = { preference: DisplayUnitPreference; setPreference: (value: DisplayUnitPreference) => void; convert: ReturnType<typeof makeBatcher>; project?: TableRow };
const Context = createContext<DisplayContext | null>(null);

export function DisplayUnitsProvider({ children, initialPreference = "entered", converter, project }: {
  children: ReactNode; initialPreference?: DisplayUnitPreference; converter: Converter; project?: TableRow;
}) {
  const [preference, setPreference] = useState(initialPreference);
  const convert = useMemo(() => makeBatcher(converter), [converter]);
  const context = useMemo(() => ({ preference, setPreference, convert, project }), [preference, convert, project]);
  return <Context.Provider value={context}>{children}</Context.Provider>;
}
export function useDisplayUnits() {
  const context = useContext(Context);
  return { preference: context?.preference ?? "entered", setPreference: context?.setPreference ?? (() => {}) };
}
const DISPLAY_UNITS_NOTE = "Conversions use the native unit catalog. Editing keeps the entered value and unit.";
export function DisplayUnitSelector({ id = "display-unit-preference" }: { id?: string }) {
  const { preference, setPreference } = useDisplayUnits();
  return <div><label htmlFor={id}>Display units</label>{" "}
    <select id={id} value={preference} onChange={(event) => setPreference(event.target.value as DisplayUnitPreference)}>
      <option value="entered">Entered</option><option value="project">Project</option>
      <option value="SI">SI</option><option value="US">US</option>
    </select><p>{DISPLAY_UNITS_NOTE}</p></div>;
}
/** The catalog target of a quantity under a preference, or undefined (entered, or none). */
export function displayTarget(dimensionId: string, preference: DisplayUnitPreference, project?:TableRow): string | undefined {
  if (preference === "project") return projectTarget(project,dimensionId);
  return preference === "entered" ? undefined : DISPLAY_TARGETS[dimensionId]?.[preference];
}

/** Retain the original value and its own unit when conversion is unavailable. */
export function settledDisplayQuantity(quantity: DisplaySourceQuantity, preference: DisplayUnitPreference, result: DisplayQuantityResult | null, project?:TableRow): DisplayQuantity {
  const { value, unit, dimension_id } = quantity;
  if (preference === "entered") return { value, unit, status: "entered" };
  const target = displayTarget(dimension_id, preference, project);
  const fallback = (notice: string): DisplayQuantity => ({ value, unit, status: "unavailable", notice: `Entered value shown · ${notice}` });
  const valid = typeof value === "number" && Number.isFinite(value) && !!target;
  if (!valid) return fallback(!target ? `no ${preference} catalog target for ${dimension_id || "unknown dimension"}.` : "quantity is not a finite numeric value.");
  if (!result) return { value, unit, status: "pending", notice: "Conversion pending. Entered value shown." };
  if (result.status !== "converted") return fallback(result.message ?? "conversion unavailable.");
  if (!Number.isFinite(result.value) || result.unit !== target) return fallback("invalid conversion response.");
  return { value: result.value, unit: result.unit, status: "converted" };
}

export function useDisplayQuantity(quantity: DisplaySourceQuantity): DisplayQuantity {
  const context = useContext(Context);
  const preference = context?.preference ?? "entered";
  const { value, unit, dimension_id } = quantity;
  const target = displayTarget(dimension_id, preference, context?.project);
  const valid = typeof value === "number" && Number.isFinite(value) && !!target;
  const key = JSON.stringify([preference, value, Object.is(value,-0), unit, dimension_id, target]);
  const [resolved, setResolved] = useState<{ key: string; convert: DisplayContext["convert"]; result: DisplayQuantityResult }>();
  const convert = context?.convert;
  useEffect(() => {
    let active = true;
    if (preference !== "entered" && valid && convert && target && typeof value === "number") {
      void convert({ value, from_unit: unit, to_unit: target, dimension_id }).then((result) => {
        if (active) setResolved({ key, convert, result });
      });
    }
    return () => { active = false; };
  }, [key, preference, valid, convert, target, value, unit, dimension_id]);
  const settled = resolved && resolved.key === key && resolved.convert === convert ? resolved.result : null;
  return settledDisplayQuantity(quantity, preference, settled, context?.project);
}
export function QuantityReadout({ quantity, labelledBy }: { quantity: DisplaySourceQuantity; labelledBy?: string }) {
  const display = useDisplayQuantity(quantity);
  return <span aria-labelledby={labelledBy} aria-busy={display.status === "pending"} data-display-status={display.status}>
    {Object.is(display.value, -0) ? "-0" : display.value} {display.unit}{display.notice && <small role="status"> ({display.notice})</small>}
  </span>;
}

const recordPrompt = "Choose a record…";

function RecordQuantities({row}: {row:TableRow}) {
  const {preference} = useDisplayUnits();
  const id = useId();
  const quantities = Object.entries(row.fields).flatMap(([field,cell]) => {
    const value = cell.entered?.value;
    if (typeof value !== "object" || !("unit" in value)) return [];
    return [{field, quantity:{...value, dimension_id:displayDimension(field,value.unit)}}];
  });
  return <>
    <Current row={row} recordPrompt={recordPrompt} referencePrompt={recordPrompt}/>
    {quantities.length === 0 ? <small>No entered quantities on this record.</small> :
      preference !== "entered" && <dl>
        {quantities.map(({field,quantity}) => <div key={field}>
          <dt id={id+field}>Displayed {fieldLabel(row.kind,field)}</dt>
          <dd><QuantityReadout labelledBy={id+field} quantity={quantity}/></dd>
        </div>)}
      </dl>}
  </>;
}

export function DisplayUnits({read, project, records, selected}: EntryProps) {
  const [picked,setPicked] = useState<string>();
  const id = picked ?? selected?.id ?? "";
  const row = id === project.id ? project : records.find(record => record.id === id);
  const converter = useMemo<Converter>(() => async items => {
    const response = await read("convert_quantities",{items}) as {items:DisplayQuantityResult[]};
    return response.items;
  },[read]);
  return <DisplayUnitsProvider converter={converter} project={project}>
    <DisplayUnitSelector/>
    <label>Display record
      <select value={row?.id ?? ""} onChange={event => setPicked(event.target.value)}>
        <RecordOptions ids={[project,...records].map(record => record.id)} prompt={recordPrompt}/>
      </select>
    </label>
    {row && <RecordQuantities key={row.id} row={row}/>}
  </DisplayUnitsProvider>;
}

export default {title:"Display units",content:DisplayUnits} satisfies Entry;
