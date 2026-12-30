import { references } from "./generated/model/references.ts";

export function referenceShape(kind: string, field: string, side: "entered" | "offered") {
  const match = references.find(([record, key]) => record === kind && key === field);
  if (match && (side === "entered" || (side === "offered" && match[3]))) return match[2];
}

// Why: Ambient declarations invalidate the client on additions and removals in incremental builds.
type Capabilities = SWBPIPE.WindowCapabilities;

export type Invoke = (command: string, original: Uint8Array) => Promise<unknown>;
export type Send = (source: string) => Promise<unknown>;
export type SelectionKey = Readonly<{kind: string; id: string}>;
export type NativePoint = Readonly<{id: string; metres: readonly (number|null)[]}>;
export type NativeConnection = SelectionKey & Readonly<{nodes: Readonly<Record<string,string>>}>;
export type NativeGeometry = Readonly<{
  revision: number;
  points: readonly NativePoint[];
  ends: readonly NativePoint[];
  connections: readonly NativeConnection[];
}>;
export type NativeRecord = SelectionKey & Readonly<{
  fields: Readonly<Record<string, Readonly<{entered?: Readonly<{value: unknown}>}>>>;
}>;
export type NativeModelView = Readonly<{
  revision: number;
  state: string;
  geometry: NativeGeometry;
  document: Readonly<{project: NativeRecord; records: readonly NativeRecord[]}>;
}>;
export type SolveIdentity = Readonly<{solve: string; state: string; revision: number}>;
export type ResultNames = Readonly<Record<string, Readonly<{kind: string; member?: string}>>>;

/** A solver component and its editable member have different identities in the same solve. */
export function resultPlace(names:ResultNames|undefined, entity:string, kind:string, station?:string) {
  const member=names && Object.hasOwn(names,entity) ? names[entity].member : undefined;
  if (kind==="curved_bend_macro_element_review") {
    return member && member!==station ? undefined : station;
  }
  return member ?? entity;
}

export type ViewQuantity = Readonly<{
  basis: ResultBasis | null;
  kind: string;
  quantity: string;
  units: Readonly<Record<string, Readonly<{dimension: string; family?: string}>>>;
  place: string;
  axes: string;
  section: string;
  sign: string;
  combine: ViewArray["combine"];
  count: number;
}>;
export type SolvedView = NativeModelView & SolveIdentity & Readonly<{
  current: boolean;
  quantities?: readonly ViewQuantity[];
}>;
export type ResultBasis = Readonly<{ref_type: string; ref_id: string}>;
export type ViewReading = Readonly<{
  ordinal: number;
  shown: string | null;
  si_value: number | null;
  si_unit: string;
  si_shown: string | null;
  row: Readonly<{
    id: string; kind: string; entity_ref: string; basis_ref?: ResultBasis;
    value: number | null; unit: string; source_result_refs?: readonly string[];
    metadata?: Readonly<{
      component: string; coordinate_system: string; location: string; basis: string; sign_convention: string;
    }>;
  }>;
}>;
export type ViewArray = Readonly<{
  identity: SolveIdentity;
  names?: ResultNames;
  current: boolean;
  quantity: string;
  sign: string;
  place: string;
  combine: "signed_component" | "magnitude" | "recover_at_station" | "state" | "separate";
  entries: readonly ViewReading[];
}>;
type Methods = { readonly [K in keyof Capabilities]: Send };

type Listen = (name: string, handler: (event: { payload: unknown }) => void,
  options: { target: string }) => Promise<() => void>;

/** Subscribe before reading the opening view. Dispose the listener when the view closes. */
export function observeSession(listen: Listen, receive: (message: unknown) => void) {
  return listen("session-change", ({ payload }) => receive(payload), { target: "main" });
}

/** Bind the commands advertised by this session. Send original numeric tokens to native validation. */
export async function connect(invoke: Invoke) {
  const encode = new TextEncoder();
  const request = JSON.stringify({ id: "catalogue", request: "startup", arguments: {} });
  const available = await invoke("read_capabilities", encode.encode(request)) as Capabilities;
  const methods = Object.keys(available).map((key) => [
    key,
    (source: string) => invoke(key, encode.encode(source)),
  ]);
  const commands = Object.fromEntries(methods) as Methods;
  return { commands: { ...commands }, descriptions: { ...available } };
}
