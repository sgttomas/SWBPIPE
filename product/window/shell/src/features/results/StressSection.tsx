import { useEffect, useId, useState, type RefObject } from "react";
import type { ViewReading } from "@swbpipe/app";
import type { Session } from "../../session.js";
import { sameSource } from "../result-export/csvProvenance.js";
import type { ResultRow, ResultTable, Source } from "../result-export/csvTable.js";
import { cell, filterKey } from "../result-export/csvValues.js";

type Published = Pick<ViewReading, "ordinal" | "row">;
type Page = {
  identity: Source; current: boolean; offset: number; total: number; located: number | null;
  rows: readonly Published[];
};
type Props = {
  session: Session; page: ResultTable; item: ResultRow; revision: number;
  pending: boolean;
  available: RefObject<{ location: { source?: Source; reading?: Partial<Published> } } | undefined>;
};

function section(page: ResultTable, item: ResultRow, row: Published["row"]) {
  const key = (column: Parameters<typeof filterKey>[2]) => filterKey(page, item, column);
  const basis = row.basis_ref;
  const meta = row.metadata;
  const stored = cell(page, item, "unit");
  const source = cell(page, item, "source_value");
  const amount = source.slice(0, -row.unit.length - 1);
  if (row.kind !== key("kind") || row.entity_ref !== key("entity") || row.id !== key("id") ||
      !basis || basis.ref_type + ":" + basis.ref_id !== key("case") ||
      !Object.is(row.value, item.value) || !row.unit || (stored && stored !== row.unit) ||
      !source.endsWith(" " + row.unit) || !amount.trim() || !Object.is(Number(amount), row.value) ||
      meta?.location !== key("station") || meta.component !== key("component") ||
      (meta.coordinate_system?.trim() ? meta.coordinate_system : "unstated") !== key("frame")) {
    return "Unavailable";
  }
  // Why: The two sections can have identical values. The recovery suffix and final ID segment must agree.
  const method = meta.basis;
  if (typeof method !== "string") return "Unstated";
  const suffix = /; section_basis=(nominal|reduced|mill)_section$/.exec(method);
  if (!suffix) return "Unstated";
  const recovery = method.slice(0, suffix.index).trim();
  if (!recovery || /section_basis\s*=/i.test(recovery)) return "Unstated";
  const name = suffix[1];
  if (!row.id.endsWith(":" + name + "_section") && !row.id.endsWith(":" + name + "-section")) return "Unavailable";
  return name === "nominal" ? "Nominal" : name === "reduced" ? "Reduced" : "Mill";
}

async function read({ session, page, item, revision, available }: Omit<Props, "pending">) {
  const { solve, revision: solved } = page.identity;
  const ordinal = item.ordinal;
  const location = available.current?.location;
  const reading = location?.reading;
  if (reading?.ordinal === ordinal && reading.row && location?.source && sameSource(location.source, page.identity)) {
    return section(page, item, reading.row);
  }
  if (!session.offered.has("read_result_page")) return "Unavailable";
  // Why: An unfiltered publication offset is the original ordinal, even for a sorted page. A second preparation would retire the CSV selection.
  const query = { offset: ordinal, limit: 1, locate: ordinal };
  const raw = await session.send("read_result_page", JSON.stringify({ solve, revision: solved, query }),
    { model: revision }) as Page;
  if (!sameSource(raw.identity, page.identity) || raw.current !== (revision === solved) ||
      !Number.isSafeInteger(raw.total) || raw.total <= ordinal || raw.offset !== ordinal ||
      raw.located !== ordinal || raw.rows.length !== 1 || raw.rows[0].ordinal !== ordinal) {
    return "Unavailable";
  }
  return section(page, item, raw.rows[0].row);
}

export function StressSection(props: Props) {
  const label = useId();
  const { session, page, item, revision, pending, available } = props;
  const [value, setValue] = useState<string>();
  useEffect(() => {
    let obsolete = false;
    if (pending) return;
    read({ session, page, item, revision, available }).catch(() => "Unavailable").then(result => {
      if (!obsolete) setValue(result);
    });
    return () => { obsolete = true; };
  }, [session, page, item, revision, pending, available]);
  return <span className="result-reading" aria-busy={!value}>
    <span id={label}>Section basis</span>
    <output aria-labelledby={label}>{value ?? "Reading…"}</output>
  </span>;
}
