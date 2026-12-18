import type { Session } from "../../session.js";
import type { ResultTable } from "./csvTable.js";
import { sameSource } from "./csvProvenance.js";
import { saveSelection } from "./nativeResultSave.js";

export async function saveCsvTable(session: Session, page: ResultTable) {
  const receipt = await saveSelection(session, page);
  if (receipt === null) return "Save cancelled";
  if (receipt.outcome !== "saved" || !sameSource(receipt.identity, page.identity)
    || receipt.rows !== page.total || !receipt.file_name.trim()
    || !Number.isSafeInteger(receipt.byte_count) || receipt.byte_count < 1) {
    throw Error("The save receipt does not match the prepared table");
  }
  return "Saved " + receipt.rows + (receipt.rows === 1 ? " row to " : " rows to ") + receipt.file_name;
}
