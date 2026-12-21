export function diagnosticList(reason: unknown): string[] {
  const detail = reason instanceof Error ? reason.message : String(reason);
  const lines = detail.split("\n").map(item => item.trim()).filter(Boolean);
  return lines.length ? lines : ["The file operation could not be completed."];
}
