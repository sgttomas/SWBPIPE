export type Sort = Readonly<{ column: string; direction: "ascending" | "descending" }>;

export const RESULT_SORT_RULE_TEXT =
  "Magnitude within each stored unit. Equal magnitudes keep their original order.";

export function numericColumn(column: string) {
  return ["value", "source_value"].includes(column);
}

export function columnOrder(column: string, sort?: Sort) {
  const { column: active, direction }: Partial<Sort> = sort || {};
  return column === active ? direction : undefined;
}

export function sortBy(column: string, before?: Sort): Sort {
  const previous = columnOrder(column, before);
  const descending = previous ? previous === "ascending" : numericColumn(column);
  return { column, direction: descending ? "descending" : "ascending" };
}
