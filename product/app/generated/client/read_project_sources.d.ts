// Why: Verify the exact declaration by SHA-256 d6ce3fc14b49207d1a841f14ee6f3ae4c62875b253df38aa36217c1e608f46f4
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "read_project_sources": {"arguments": {"query": "object","state": "text"},"description": "Read recorded sources for a history state. Query with kind library, runs or evaluations, offset and limit (1\u20138). Runs and evaluations need solve and its revision. Evaluations also need run. Supply the open revision in expected.model.","layers": ["window","assistant"]};
  }
}
