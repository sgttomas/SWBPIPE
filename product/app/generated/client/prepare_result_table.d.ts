// Why: Verify the exact declaration by SHA-256 31cef6ddc3cacf168d54b28cf763f49c50a17b8a2654c6a5b215be2f07922dee
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "prepare_result_table": {"arguments": {"query": "object","revision": "integer","solve": "text","units": "text"},"description": "Prepare a table page without writing a file. Use the same query as read_result_page, with offset and limit. Set units to stored or si. Match each row's cells to columns in order.","layers": ["window","assistant"]};
  }
}
