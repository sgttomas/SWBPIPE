// Why: Verify the exact declaration by SHA-256 7dfc98d414d21870df2fccafea12f6a699512e32be267f2eb41c00e26cca2368
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "set_load_case_condition_use": {"description": "Select each condition and each added load input independently for this case.","layers": ["window","assistant"],"operation": {"action": "enter","fields": ["temperature_condition","pressure_condition","contents_condition","use_added_weight","use_wind_exposure"],"record": "case","require_change": true}};
  }
}
