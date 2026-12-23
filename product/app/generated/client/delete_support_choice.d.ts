// Why: Verify the exact declaration by SHA-256 9fcfa4e06c6c10b5a5f0718da2006bfb17e635ea525b9c78bf4bb41d96c62db3
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "delete_support_choice": {"description": "Remove the selected support choice if no remaining record needs it.","layers": ["window","assistant"],"operation": {"action": "delete","record": "support_choice"}};
  }
}
