/** Step without wrapping. When no row has focus, start at the nearest end. */
export function stepIndex(length: number, index: number, forward: boolean): number | null {
  if (length <= 0) return null;
  if (index < 0 || index >= length) return forward ? 0 : length - 1;
  const next = forward ? index + 1 : index - 1;
  return next < 0 || next >= length ? null : next;
}

export function rangeText(page: Readonly<{ total: number; offset: number; rows: readonly unknown[] }>) {
  if (!page.total) return "No matching rows";
  return [page.offset + 1, page.offset + page.rows.length].join("–") + " of " + page.total;
}

export function turn<T extends Readonly<{ offset: number; limit: number }>>(view: T, forward: boolean): T {
  const offset = forward ? view.offset + view.limit : Math.max(0, view.offset - view.limit);
  return { ...view, offset };
}
