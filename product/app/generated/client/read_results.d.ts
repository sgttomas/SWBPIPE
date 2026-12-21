// Why: Verify the exact declaration by SHA-256 bc2201a823e4bdd07e7d330e1d050cf28593d37abd8e713632d0d8358e085d47
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "read_results": {"arguments": {"revision": "integer","solve": "text"},"description": "Read the solve outcome and result availability at the solved revision. Use read_result_page for individual values.","layers": ["window","assistant"]};
  }
}
