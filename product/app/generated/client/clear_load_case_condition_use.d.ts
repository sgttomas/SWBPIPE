// Why: Verify the exact declaration by SHA-256 78c937ebbc7170a33fc4dc2610e4d6276569a3f386c77ed76a0c8cb8abdc56ba
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "clear_load_case_condition_use": {"description": "Clear one selected condition field, or all choices in this group when no field is specified.","layers": ["window","assistant"],"operation": {"action": "clear_fields","fields": ["temperature_condition","pressure_condition","contents_condition","use_added_weight","use_wind_exposure"],"record": "case"}};
  }
}
