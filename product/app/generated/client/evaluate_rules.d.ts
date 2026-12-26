// Why: Verify the exact declaration by SHA-256 74334180fd736cf2a36fe3a22c1ebd8f778bf970380c1a106ab88f146f3849c0
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "evaluate_rules": {"arguments": {"query": "object","revision": "integer","solve": "text"},"description": "Evaluate the working rule pack on a solve. Each outcome reads within or exceeding the person's own limit, or says why there is none. It never states compliance with a code. Rows come worst first. Set query.offset and query.limit, and query.show to any of looks_wrong, exceeding, within and no_outcome.","layers": ["window","assistant"]};
  }
}
