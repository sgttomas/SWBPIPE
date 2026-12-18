// Why: Verify the exact declaration by SHA-256 130fe469f96f18422402f7844a87740cd0dc3559fdcdeafce5338b5f4272db0e
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "remove_rule_pack_ref": {"description": "Remove a reference without changing the rule pack.","layers": ["window","assistant"],"operation": {"action": "delete","record": "rule_pack_ref"}};
  }
}
