import type { Route, TableRow } from "@swbpipe/tables";

export function clearField(row: TableRow, field: string, route: Route) {
  if (route.action !== "modify" || !row.fields[field]?.entered) throw Error("No editable value to clear.");
  return JSON.stringify({target:row.id, record:row.kind, values:{}, remove:[field]});
}
