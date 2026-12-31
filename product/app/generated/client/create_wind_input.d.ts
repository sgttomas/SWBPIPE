// Why: Verify the exact declaration by SHA-256 1696055b1a7c93f58d64286c6ff9a15bec07524162d82ea846df2c860c98ebaa
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "create_wind_input": {"description": "Record a wind profile or a level with its profile, elevation and wind data.","layers": ["window","assistant"],"operation": {"action": "create","record": ["wind_profile","wind_level"]}};
  }
}
