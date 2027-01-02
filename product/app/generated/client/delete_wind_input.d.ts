// Why: Verify the exact declaration by SHA-256 a38a90efe8dc52ecd4c2bbbacdf5174ac5858fb4229553b55e1078f9d338948a
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "delete_wind_input": {"description": "Remove a wind level or an unreferenced wind profile.","layers": ["window","assistant"],"operation": {"action": "delete","record": ["wind_profile","wind_level"]}};
  }
}
