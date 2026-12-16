import type { Session } from "../../session.js";
import type { Job, ResultTable, View } from "./csvTable.js";
import { belongsTo } from "./csvProvenance.js";
import { requireRows } from "./resultRefLookup.js";

export async function prepareTable(session: Session, job: Job, view: View): Promise<ResultTable> {
  const { units, ...query } = view;
  const args = { solve: job.solve, revision: job.revision, units, query };
  const page = await session.send("prepare_result_table", JSON.stringify(args)) as ResultTable;
  if (!belongsTo(page.identity, job) || typeof page.current !== "boolean"
    || !Number.isSafeInteger(page.selection) || page.selection < 1) {
    throw Error("The table belongs to another solve or selection");
  }
  if (page.offset !== view.offset || !Number.isSafeInteger(page.total) || page.total < 0
    || page.rows.length !== Math.min(view.limit, Math.max(0, page.total - view.offset))) {
    throw Error("The result page is incomplete");
  }
  const columns = new Set(page.columns.map(([key]) => key));
  const required = ["quantity", "entity", "case", "station", "frame", "component",
    "value", "source_value", "kind", "id", units === "si" ? "si_unit" : "unit"];
  if (columns.size !== page.columns.length || required.some(key => !columns.has(key))
    || columns.has(units === "si" ? "unit" : "si_unit")) {
    throw Error("Missing or repeated result columns");
  }
  requireRows(page);
  return page;
}
