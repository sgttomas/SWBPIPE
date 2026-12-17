import type { Session } from "../../session.js";
import { CsvExportControl } from "./CsvExportControl.js";
import type { ResultTable } from "./csvTable.js";

export function ResultExportPanel({ session, page }: { session: Session; page: ResultTable }) {
  return <div className="result-save">
    <small>{page.total === 1 ? "1 matching row" : "All " + page.total + " matching rows in the displayed order"}</small>
    {session.offered.has("save_result_table") &&
      <CsvExportControl key={page.selection} session={session} page={page} />}
  </div>;
}
