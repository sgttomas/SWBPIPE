// Why: Verify the exact declaration by SHA-256 b25d81511b79f86341e8144eca53cfe1fe372678646b6c1868a5e09ee1bbb95e
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "set_case_friction": {"description": "Set friction_active on a case or friction_override on one support_choice. To inherit the case choice, remove friction_override with empty values.","layers": ["window","assistant"],"operation": {"action": "modify","records": {"case": ["friction_active"],"support_choice": ["friction_override"]}}};
  }
}
