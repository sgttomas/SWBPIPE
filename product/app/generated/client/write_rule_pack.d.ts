// Why: Verify the exact declaration by SHA-256 0614920548d5ac85cc4b3569f09943e0fbfd76cd5718fcaff2a34e1345238487
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "write_rule_pack": {"description": "Write the whole working rule pack as one JSON document. It takes the place of the pack that is open. Evaluation says what an unfinished pack still lacks. Only the person can instead supply values.confirm true to confirm a pending change.","layers": ["window","assistant"],"operation": {"action": "other","fields": ["text","confirm"]}};
  }
}
