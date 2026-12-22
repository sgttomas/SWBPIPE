// Why: Verify the exact declaration by SHA-256 5cecf863cb0c9e5f6682ceb7ce9b11809a613d3b4cbd778e4c8a721658a0ae3e
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "delete_pressure_region": {"description": "Remove the selected pressure region if no remaining record needs it.","layers": ["window","assistant"],"operation": {"action": "delete","record": "pressure_region"}};
  }
}
