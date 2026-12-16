// Why: Verify the exact declaration by SHA-256 9d3d1a40bd1e3da4b47883286fb5f26f7bce60d4b371cf4756ff7acfc3403bb8
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "delete_joint_input": {"description": "Remove an unused frame or tie rod.","layers": ["window","assistant"],"operation": {"action": "delete","record": ["joint_axes","tie_rod"]}};
  }
}
