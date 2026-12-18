// Why: Verify the exact declaration by SHA-256 2e611391debbd11b0d4c54714f21bd072e28b1e3d88f0d8f3b0b9eada9370022
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "check_document": {"arguments": {"scope": "text","text": "text"},"description": "Use model to validate a complete current model. Use earlier_fields only to inspect historical fields. Empty diagnostics there can mean no fields were present. Neither scope opens the document.","layers": ["window","assistant"]};
  }
}
