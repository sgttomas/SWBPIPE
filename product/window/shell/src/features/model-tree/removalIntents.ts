import type { Route, TableRow } from "@swbpipe/tables";
import type { Session } from "../../session.js";

export function removal(row:TableRow, offered:Session["offered"]) {
  for (const [command,description] of offered) {
    const operation = description.operation as {action?:string; record?:unknown} | undefined;
    if (operation?.action !== "delete") continue;
    if (["material","section","node","pipe","support"].includes(row.kind) && operation.record === row.kind) {
      return {command,args:{target:row.id}};
    }
    if (Array.isArray(operation.record) && operation.record.includes("bend") && operation.record.includes(row.kind)) {
      return {command,args:{target:row.id,record:row.kind}};
    }
  }
}

export function clearField(row: TableRow, field: string, route: Route) {
  if (route.action !== "modify" || !row.fields[field]?.entered) throw Error("No editable value to clear.");
  return JSON.stringify({target:row.id, record:row.kind, values:{}, remove:[field]});
}
