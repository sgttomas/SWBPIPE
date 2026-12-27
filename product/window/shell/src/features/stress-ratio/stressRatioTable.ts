import type { ResultNames, SelectionKey } from "@swbpipe/app";
import type { Session } from "../../session.js";
import { belongsTo } from "../result-export/csvProvenance.js";
import type { Job, Source } from "../result-export/csvTable.js";

export const KINDS = ["looks_wrong", "exceeding", "within", "no_outcome"] as const;
export type Kind = typeof KINDS[number];

type Amount = Readonly<{ value: number; unit: string }>;
export type RatioRow = Readonly<{
  position: number;
  kind: Kind;
  cells: readonly string[];
  places: readonly Readonly<{ entity_ref: string; location?: string }>[];
  readings: readonly Readonly<{ input_id: string; row_id: string; read: Amount }>[];
  entered?: readonly Readonly<{ input_id: string; read: Amount }>[];
}>;

/** What the native evaluation came to. The window adds no number, order or word of its own. */
export type RatioTable = Readonly<{
  identity: Source;
  current: boolean;
  pack: Readonly<{ name: string; revision: number; sha256: string; status: string }>;
  summary: Readonly<{ statements: readonly string[] }>;
  offset: number;
  total: number;
  columns: readonly (readonly [key: string, title: string])[];
  rows: readonly RatioRow[];
  names: ResultNames;
}>;

export type RatioView = Readonly<{ offset: number; limit: number; show?: Kind }>;
export const firstView: RatioView = { offset: 0, limit: 25 };

export function rangeText(page: RatioTable) {
  if (!page.total) return "No matching rows";
  return (page.offset + 1) + "–" + (page.offset + page.rows.length) + " of " + page.total;
}

export function turn(view: RatioView, forward: boolean): RatioView {
  const offset = Math.max(0, view.offset + (forward ? view.limit : -view.limit));
  return { ...view, offset };
}

export const shownKinds = (view: RatioView) => view.show && { show: [view.show] };

export async function evaluateRules(session: Session, { solve, revision }: Job, view: RatioView): Promise<RatioTable> {
  const query = { offset: view.offset, limit: view.limit, ...shownKinds(view) };
  const page = await session.send("evaluate_rules", JSON.stringify({ solve, revision, query })) as RatioTable;
  if (!belongsTo(page.identity, { solve, revision }) || typeof page.current !== "boolean" || !page.pack.name.trim()) {
    throw Error("The outcomes belong to another solve or to no rule pack");
  }
  const count = Math.min(view.limit, Math.max(0, page.total - view.offset));
  if (page.offset !== view.offset || page.rows.length !== count) throw Error("The page of outcomes is incomplete");
  const ratio = page.columns.findIndex(([key]) => key === "ratio");
  for (const row of page.rows) {
    if (row.cells.length !== page.columns.length || !row.cells[ratio]?.trim()) throw Error("An outcome is incomplete");
    if (view.show && row.kind !== view.show) throw Error("The page holds an outcome that was not asked for");
  }
  return page;
}

/** The records a row is about, as the model that was solved names them. */
export function recordsOf(page: RatioTable, row: RatioRow): SelectionKey[] {
  return row.places.flatMap(({ entity_ref: id }) => {
    const known = Object.hasOwn(page.names, id) ? page.names[id] : undefined;
    return known ? [{ kind: known.kind, id: known.member ?? id }] : [];
  });
}

const ALWAYS_SHOWN = new Set(["outcome", "ratio", "rule", "case", "place", "value", "unit", "relation", "limit", "limit_unit"]);

/** The columns with something to say on this page. The inputs stand with the chosen row. */
export function shownColumns(page: RatioTable) {
  return page.columns.flatMap(([key, title], index) =>
    ALWAYS_SHOWN.has(key) || (key !== "inputs" && page.rows.some(row => row.cells[index])) ? [{ key, title, index }] : []);
}
