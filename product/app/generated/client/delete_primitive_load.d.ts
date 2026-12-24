// Why: Verify the exact declaration by SHA-256 b1b683b607540764f8377eee0853c914d2196adb97cdc5d4aa5572eb5f2e0d98
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "delete_primitive_load": {"description": "Take a load out of every case that uses it and delete it. List all of those cases in cases, or none when no case uses the load. A load used by a single case can name it in case instead.","layers": ["window","assistant"],"operation": {"action": "delete","record": {"alternatives": ["occasional_load","distributed_load","imposed_motion","temperature_load","weight_load","wind_load","seismic_load","pressure_load"],"default": "point_load"}}};
  }
}
