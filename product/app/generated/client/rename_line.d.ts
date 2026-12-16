// Why: Verify the exact declaration by SHA-256 4048337756ef1099b8377ea26c1ef1c93cce1c1b9bb09dd49bc52aa8c3f44a52
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "rename_line": {"description": "Change a line's number, name or tags.","layers": ["window","assistant"],"operation": {"action": "enter","fields": ["number","name","tags"],"record": "line"}};
  }
}
