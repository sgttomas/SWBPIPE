// Why: Verify the exact declaration by SHA-256 47a24e08ede26a77d984f2c5911dd8a50b02cabafca56485d131f0926058870e
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "update_condition_set": {"description": "Edit the condition label or the values of one assignment without moving it to another element.","layers": ["window","assistant"],"operation": {"action": "modify","default_record": "condition","records": {"condition": ["name","number","tags","notes"],"operating_values": ["temperature","pressure","contents_name","contents_density","name","tags","notes"]}}};
  }
}
