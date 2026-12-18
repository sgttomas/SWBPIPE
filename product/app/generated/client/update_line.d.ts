// Why: Verify the exact declaration by SHA-256 d6014bef675928254fc0d8e07726eaaef8b31c09f3b42c834589306c62cccaed
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "update_line": {"description": "Change the ordered members or labels of a line.","layers": ["window","assistant"],"operation": {"action": "enter","fields": ["elements","number","name","tags","notes"],"record": "line","require_change": true}};
  }
}
