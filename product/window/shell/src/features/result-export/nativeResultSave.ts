import type { Session } from "../../session.js";
import type { ResultTable, Source } from "./csvTable.js";

export type Receipt = Readonly<{
  outcome: string;
  durability: "synced" | "uncertain";
  identity: Source;
  file_name: string;
  byte_count: number;
  rows: number;
}>;

/** The installed window supplies only the native selection and the solve it was read from. */
export async function saveSelection(session: Session, page: ResultTable): Promise<Receipt | null> {
  const { solve, revision } = page.identity;
  const request = { solve, revision, selection: page.selection };
  return await session.send("save_result_table", JSON.stringify(request)) as Receipt | null;
}
