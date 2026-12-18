// Why: Verify the exact declaration by SHA-256 19b97f425012de0a939a678a9a931fb983703b32f99632a90da19a21b7f40829
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "rename_node": {"description": "Change a node's number, name or tags. References keep the node identity.","layers": ["window","assistant"],"operation": {"action": "enter","fields": ["number","name","tags"],"record": "node"}};
  }
}
