import type { Session } from "../../session.js";
import { csvReceipt } from "../result-export/csvSave.js";
import type { Receipt } from "../result-export/nativeResultSave.js";
import { shownKinds, type RatioTable, type RatioView } from "./stressRatioTable.js";

/** Save every outcome of the shown kind. The native side chooses the file and writes the words. */
export async function saveOutcomes(session: Session, page: RatioTable, view: RatioView): Promise<string> {
  const { solve, revision } = page.identity;
  const request = { solve, revision, evaluated_pack: page.pack.sha256, query: { ...shownKinds(view) } };
  const receipt = await session.send("save_rule_outcomes", JSON.stringify(request)) as (Receipt & { pack: string }) | null;
  if (receipt === null) return "Save cancelled";
  if (receipt.pack !== page.pack.sha256) {
    throw Error("The save receipt does not match the outcomes shown");
  }
  return csvReceipt(receipt, page, "the outcomes shown");
}
