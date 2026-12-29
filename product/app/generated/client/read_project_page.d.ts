// Why: Verify the exact declaration by SHA-256 bc2e471ad53260157bbcc3b127916d70c0d64b076a08369615459254ce9efd83
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "read_project_page": {"arguments": {"query": "object","revision": "integer","solve": "text","state": "text"},"description": "Read a historical result page. Use the solve, state and original revision from read_project_history, the current model revision in expected, and the same query as read_result_page.","layers": ["window","assistant"]};
  }
}
