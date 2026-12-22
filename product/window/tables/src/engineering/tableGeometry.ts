export function adjacentRow(index: number, key: string, count: number, page: number) {
  const last = count - 1;
  switch (key) {
    case "Home": return 0;
    case "End": return last;
    case "ArrowUp": return Math.max(0, index - 1);
    case "ArrowDown": return Math.min(last, index + 1);
    case "PageUp": return Math.max(0, index - page);
    case "PageDown": return Math.min(last, index + page);
  }
}

export function pageRows(list: HTMLElement, item: HTMLElement) {
  return Math.max(1, Math.floor(list.clientHeight / Math.max(item.offsetHeight, 1)) - 1);
}
