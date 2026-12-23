// Why: Verify the exact declaration by SHA-256 340b47218eedd203fdde98e02143f6916911410c163fed21294468f76e1606e2
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "delete_envelope": {"description": "Remove the selected envelope if no remaining record needs it.","layers": ["window","assistant"],"operation": {"action": "delete","record": "envelope"}};
  }
}
