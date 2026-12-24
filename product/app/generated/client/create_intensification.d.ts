// Why: Verify the exact declaration by SHA-256 742280a4abf3ce73dc52f4b93fb215d518a5be77637164317f612631187b7798
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "create_intensification": {"description": "Supply a pair of intensification factors and their location. Only whole_bend covers a bend's full arc and both ends. It takes no distance and cannot overlap another pair on that bend.","layers": ["window","assistant"],"operation": {"action": "create","record": "intensification"}};
  }
}
