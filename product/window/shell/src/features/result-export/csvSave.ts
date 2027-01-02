import type { Session } from "../../session.js";
import type { ResultTable } from "./csvTable.js";
import { sameSource } from "./csvProvenance.js";
import { saveSelection, type Receipt } from "./nativeResultSave.js";

export function csvReceipt(receipt: Receipt, page: Pick<ResultTable, "identity" | "total">, source: string) {
  if (receipt.outcome !== "saved" || !receipt.identity || !sameSource(receipt.identity, page.identity)
    || (receipt.durability !== "synced" && receipt.durability !== "uncertain")
    || receipt.rows !== page.total || typeof receipt.file_name !== "string" || !receipt.file_name.trim()
    || !Number.isSafeInteger(receipt.byte_count) || receipt.byte_count < 1) {
    throw Error("The save receipt does not match " + source);
  }
  const saved = "Saved " + receipt.rows + (receipt.rows === 1 ? " row to " : " rows to ") + receipt.file_name;
  return receipt.durability === "uncertain"
    ? saved + ". Folder sync is uncertain. Check the file before saving again."
    : saved;
}

export function csvFailure(error: unknown) {
  const reason = error instanceof Error ? error.message : String(error);
  return reason === "Choose a new file name. The existing file is unchanged."
    ? "The existing file is unchanged. Choose Save CSV again and use Save As with a new name."
    : String(error);
}

export async function saveCsvTable(session: Session, page: ResultTable) {
  const receipt = await saveSelection(session, page);
  if (receipt === null) return "Save cancelled";
  return csvReceipt(receipt, page, "the prepared table");
}
