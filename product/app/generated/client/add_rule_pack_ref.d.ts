// Why: Verify the exact declaration by SHA-256 e4b3e5fc66b26317e0a8683ac2c78729c1188f29dd8762996272b05fddf661f9
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "add_rule_pack_ref": {"description": "Record the identity, version, checksum and status of an existing rule pack.","layers": ["window","assistant"],"operation": {"action": "create","record": "rule_pack_ref"}};
  }
}
