import type {TableRow} from "./tableState.js";

export const source = {origin:{kind:"entered"},author:"person",pending:false};
export function row(kind: string, id: string, fields: TableRow["fields"] = {}): TableRow {
  return {kind,id,fields,source};
}
