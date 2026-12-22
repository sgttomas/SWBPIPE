// Structured operations for the model-data slots. IF-08 writes a patch
// against a revision, so no draft needs to copy a stored record.
import {routes, type TableRow} from "@swbpipe/tables";
import type {Change, EntryProps} from "../entry/types.js";

export type AnnotationField = "tags" | "notes";

export const RECORD_FAMILIES = {
  line: {create: "create_line", update: "update_line", remove: "delete_line", label: "line"},
  rulePackRef: {create: "add_rule_pack_ref", update: null, remove: "remove_rule_pack_ref", label: "rule-pack reference"}
} as const;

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

type Family = typeof RECORD_FAMILIES[keyof typeof RECORD_FAMILIES];

export function recordIntent(
  family: Family, action: "create" | "update" | "delete", target: string,
  values?: Record<string, unknown>, position?: number
): Change {
  const operation = action === "delete" ? family.remove : family[action];
  if (!operation) throw Error(`A ${family.label} is not updated in place; remove and add it again.`);
  if (action === "create" && position === undefined) throw Error("Missing record position.");
  if (action !== "delete" && !values) throw Error("Enter values for this record.");
  return {operation, arguments: {target, ...(values && {values}), ...(position !== undefined && {position})}};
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
