// Why: Verify the exact declaration by SHA-256 1770f591b430abeca2a600cc0eaaae88e504682dba64668ab72d37884c5ef735
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "read_project_warnings": {"arguments": {"revision": "integer","solve": "text","state": "text"},"description": "Read warning codes that name no case or combination for one recorded solve. Use solve, state and revision from read_project_history and the open model revision in expected.model.","layers": ["window","assistant"]};
  }
}
