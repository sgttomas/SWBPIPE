import type { Sort } from "../results/resultSort.js";
import type { ResultNames } from "@swbpipe/app";

export type Source = Readonly<{ solve: string; revision: number; state: string }>;
export type Job = Pick<Source, "solve" | "revision">;
export type Units = "stored" | "si";
export type Filter = Readonly<{
  text?: string;
  family?: string;
  frame?: string;
  case?: string;
  entities?: readonly string[];
  kinds?: readonly string[];
}>;

export type View = Readonly<{
  units: Units;
  filter: Filter;
  offset: number;
  limit: number;
  sort?: Sort;
  locate?: number;
}>;

export type ResultRow = Readonly<{
  ordinal: number;
  value: number | null;
  cells: readonly string[];
  sign: string;
  sources: readonly string[];
}>;

export type ResultTable = Readonly<{
  identity: Source;
  names?: ResultNames;
  current: boolean;
  selection: number;
  offset: number;
  total: number;
  located: number | null;
  columns: readonly (readonly [key: string, title: string])[];
  rows: readonly ResultRow[];
}>;

export function firstView(): View {
  return { units: "stored", filter: {}, offset: 0, limit: 8 };
}
