import { fieldType, type TableRow } from "@swbpipe/tables";

export type PrimitiveLoadCategory =
  | "concentrated_force"
  | "distributed_force"
  | "concentrated_moment"
  | "thermal"
  | "imposed_displacement";

export function primitiveLoadCategoryFromValue(value: string): PrimitiveLoadCategory {
  if (value === "concentrated_force" || value === "concentrated_moment" || value === "thermal"
    || value === "imposed_displacement" || value === "distributed_force") return value;
  throw Error("Choose the load kind.");
}

export function primitiveLoadUsesPipeTarget(category: PrimitiveLoadCategory): boolean {
  return category === "distributed_force" || category === "thermal";
}

export function primitiveLoadUsesSupportTarget(category: PrimitiveLoadCategory): boolean {
  return category === "imposed_displacement";
}

export function primitiveLoadAllowsStation(category: PrimitiveLoadCategory): boolean {
  return category === "concentrated_force" || category === "concentrated_moment";
}

export function primitiveLoadDirectionOptions(category: PrimitiveLoadCategory): string[] {
  if (category === "thermal") return [];
  if (category === "imposed_displacement") return ["UX", "UY", "UZ", "RX", "RY", "RZ"];
  return category === "concentrated_moment" ? ["rotation_x", "rotation_y", "rotation_z"] : ["global_x", "global_y", "global_z"];
}

/** The load dimensions that act along a direction; a load of any other dimension
 * (a temperature, a pressure) has none, though the document carries the member. */
const DIRECTED_LOAD_DIMENSIONS: ReadonlySet<string> = new Set(["force", "force_per_length", "moment", "displacement", "rotation", "acceleration"]);

/** A load row's Direction cell: a dash for a load whose stated dimension acts along
 * no direction; otherwise `shown` (the direction as that row writes it), so a record
 * that states no dimension reads as before. Every row that shows a load's direction
 * uses this, so no two can disagree. Display only. */
export function loadRowDirection(dimension: unknown, shown: string): string {
  return typeof dimension === "string" && !DIRECTED_LOAD_DIMENSIONS.has(dimension) ? "—" : shown;
}

export function primitiveLoadDofIsRotational(direction: string): boolean {
  return direction === "RX" || direction === "RY" || direction === "RZ";
}

export function primitiveLoadDraftDimension(category: PrimitiveLoadCategory, direction: string): string {
  if (category === "distributed_force") return "force_per_length";
  if (category === "concentrated_moment") return "moment";
  if (category === "thermal") return "temperature_interval";
  if (category === "imposed_displacement") return primitiveLoadDofIsRotational(direction) ? "rotation" : "displacement";
  return "force";
}

export const categories = ["concentrated_force", "distributed_force", "concentrated_moment", "thermal", "imposed_displacement"] as const;

export function primitiveField(category: PrimitiveLoadCategory, direction: string) {
  if (category === "thermal") return {record: "temperature_load", field: "interval"};
  if (!primitiveLoadDirectionOptions(category).includes(direction)) throw Error("Choose the direction.");
  const axis = direction.slice(-1).toLowerCase();
  if (category === "distributed_force") return {record: "distributed_load", field: axis};
  if (category === "imposed_displacement") {
    const field = (primitiveLoadDofIsRotational(direction) ? "rotation_" : "movement_") + axis;
    return {record: "imposed_motion", field};
  }
  return {record: "point_load", field: (category === "concentrated_moment" ? "moment_" : "force_") + axis};
}

export function primitiveUnitField(row: Pick<TableRow,"kind"|"fields">, field: string) {
  const spec = fieldType(row,field);
  if (spec.type !== "quantity") throw Error("Choose a quantity to edit.");
  return spec.units;
}

export function primitiveLoadUnitOptions(project: TableRow, category: PrimitiveLoadCategory, direction: string) {
  if (!direction && category !== "thermal") return [];
  const {record,field} = primitiveField(category,direction);
  return primitiveUnitField({...project,kind:record,fields:{}},field);
}

export function primitiveLoadDefaultUnitChoice(project: TableRow, category: PrimitiveLoadCategory, direction: string) {
  const units = primitiveLoadUnitOptions(project,category,direction);
  const read = (key: string) => project.fields["display_" + key]?.entered?.value;
  const dimension = primitiveLoadDraftDimension(category,direction);
  const length = read("length");
  const force = read("force");
  const symbol = dimension === "moment" ? read("moment") ?? (force && length ? force + "*" + length : undefined)
    : dimension === "force_per_length" ? (force && length ? force + "/" + length : undefined)
    : dimension === "temperature_interval" ? read("temperature")
    : dimension === "displacement" ? length : dimension === "rotation" ? read("angle") : force;
  return typeof symbol === "string" && units.includes(symbol) ? symbol : undefined;
}
