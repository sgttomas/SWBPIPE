// Why: Verify the exact declaration by SHA-256 303af9302394794e8c8612b3044d84f789bc1635076b51344a53c32703dd96cb
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "create_support_choice": {"description": "Specify the behaviour of one support in one case.","layers": ["window","assistant"],"operation": {"action": "create","fields": ["case","support","behaviour","name","tags","notes"],"record": "support_choice"}};
  }
}
