import {routes, type TableRow} from "@swbpipe/tables";
import type {Change, EntryProps} from "../entry/types.js";

export type AnnotationField = "tags" | "notes";

export const REDISTRIBUTION_STATUSES = ["private_only", "unknown", "public_permissive", "protected_suspected", "invented_non_engineering_example"] as const;

/** Tags as the user typed them (comma or newline separated): trimmed, blank
 * entries dropped, repeats dropped, order kept. Length is the validator's. */
export function parseTags(text: string): string[] {
  const seen = new Set<string>();
  const tags: string[] = [];
  for (const raw of text.split(/[,\n]/)) {
    const tag = raw.trim();
    if (tag && !seen.has(tag)) {
      seen.add(tag);
      tags.push(tag);
    }
  }
  return tags;
}

export function annotationIntent(
  offered: EntryProps["offered"], row: TableRow, field: AnnotationField, next: string | string[] | null
): Change {
  const route = routes(offered, row.kind).fields.get(field);
  if (!route) throw Error("This record has no editable " + field + ".");
  if (next === null && (route.action !== "modify" || !row.fields[field]?.entered)) {
    throw Error("There is no editable value to clear.");
  }
  if (next !== null && !next.length) throw Error("Enter " + field + ".");
  return {
    operation: route.command,
    arguments: {
      target: row.id,
      ...(route.action === "modify" ? {record: row.kind} : {}),
      ...(next === null ? {values:{}, remove:[field]} : {values:{[field]:next}})
    }
  };
}

export function createLine(target:string, values:Record<string,unknown>, position:number):Change {
  return {operation:"create_line",arguments:{target,position,values}};
}

export function changeLine(target:string, values:Record<string,unknown>):Change {
  return {operation:"update_line",arguments:{target,values}};
}

export function removeLine(target:string):Change {
  return {operation:"delete_line",arguments:{target}};
}

export function referencePack(target:string, values:ReturnType<typeof rulePackReference>, position:number):Change {
  return {operation:"add_rule_pack_ref",arguments:{target,position,values}};
}

export function removeReference(target:string):Change {
  return {operation:"remove_rule_pack_ref",arguments:{target}};
}

/** The line a pipe belongs to, if any. */
export function lineOfPipe(lines: readonly TableRow[], pipeId: string) {
  return lines.find(line => {
    const members = line.fields.elements?.entered?.value;
    return Array.isArray(members) && members.includes(pipeId);
  });
}

export function orderedElements(input: string): string[] {
  const ids = input.split(/[,\n]/).map(item => item.trim());
  if (ids.some(id => !id)) throw Error("Enter one identity for each element.");
  if (new Set(ids).size !== ids.length) throw Error("An element cannot appear twice.");
  return ids;
}

/** A rule-pack reference carries a checksum, never a copy of the rules. */
export function rulePackReference(name: string, version: string, checksum: string, status: string) {
  if (!/^[0-9a-f]{64}$/.test(checksum)) {
    throw Error("Enter the stamped SHA-256 checksum from the stored pack.");
  }
  return {name, version, checksum, redistribution_status: status};
}
