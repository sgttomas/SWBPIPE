// Why: Verify the exact declaration by SHA-256 26b8a7fd0c496ecd294a4f01d412904e19e6cb13bfbeb65a790c11eedad08e5a
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "delete_pipe_run": {"description": "Delete the selected pipe run if no remaining record needs it.","layers": ["window","assistant"],"operation": {"action": "delete","record": "pipe"}};
  }
}
