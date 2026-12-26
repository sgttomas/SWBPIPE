import type { Session } from "../../session.js";
import { sameSource } from "../result-export/csvProvenance.js";
import type { Source } from "../result-export/csvTable.js";
import { shownKinds, type RatioTable, type RatioView } from "./stressRatioTable.js";

type Receipt = Readonly<{
  outcome: string; identity: Source; pack: string; file_name: string; rows: number; byte_count: number;
}>;

/** Save every outcome of the shown kind. The native side chooses the file and writes the words. */
export async function saveOutcomes(session: Session, page: RatioTable, view: RatioView): Promise<string> {
  const { solve, revision } = page.identity;
  const request = { solve, revision, evaluated_pack: page.pack.sha256, query: { ...shownKinds(view) } };
  const receipt = await session.send("save_rule_outcomes", JSON.stringify(request)) as Receipt | null;
  if (receipt === null) return "Save cancelled";
  if (receipt.outcome !== "saved" || !sameSource(receipt.identity, page.identity) || receipt.pack !== page.pack.sha256
    || receipt.rows !== page.total || !receipt.file_name.trim() || !(receipt.byte_count > 0)) {
    throw Error("The save receipt does not match the outcomes shown");
  }
  return `Saved ${receipt.rows} ${receipt.rows === 1 ? "row" : "rows"} to ${receipt.file_name}`;
}
