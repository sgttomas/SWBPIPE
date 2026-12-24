import type { Session } from "../../session.js";
import { shownKinds, type RatioTable, type RatioView } from "./stressRatioTable.js";

type Receipt = Readonly<{
  outcome: string; solve: string; pack: string; file_name: string; rows: number; byte_count: number;
}>;

/** Save every outcome of the shown kind. The native side chooses the file and writes the words. */
export async function saveOutcomes(session: Session, page: RatioTable, view: RatioView): Promise<string> {
  const request = { solve: page.solve, revision: page.revision, pack: page.pack.sha256, query: { ...shownKinds(view) } };
  const receipt = await session.send("save_rule_outcomes", JSON.stringify(request)) as Receipt | null;
  if (receipt === null) return "Save cancelled";
  if (receipt.outcome !== "saved" || receipt.solve !== page.solve || receipt.pack !== page.pack.sha256
    || receipt.rows !== page.total || !receipt.file_name.trim() || !(receipt.byte_count > 0)) {
    throw Error("The save receipt does not match the outcomes shown");
  }
  return `Saved ${receipt.rows} ${receipt.rows === 1 ? "row" : "rows"} to ${receipt.file_name}`;
}
