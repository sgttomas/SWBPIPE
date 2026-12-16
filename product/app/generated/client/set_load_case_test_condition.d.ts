// Why: Verify the exact declaration by SHA-256 53ee7d23f3761e70d7f473f0794c06bfe821d707a743327af9c41345be3a8efc
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "set_load_case_test_condition": {"description": "Specify whether this case is a hydrostatic test.","layers": ["window","assistant"],"operation": {"action": "enter","fields": ["hydrostatic"],"record": "case","require_change": true}};
  }
}
