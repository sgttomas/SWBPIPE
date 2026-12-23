// Why: Verify the exact declaration by SHA-256 fe1f1c7bdcacfedc638416c826f12abe5ea66add4dae52ff97c5adb96e7ffac7
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "read_solved_view": {"arguments": {"revision": "integer","solve": "text"},"description": "Read the selected solve's geometry, records and quantities by basis without replacing the open model. A null basis identifies a model input.","layers": ["window","assistant"]};
  }
}
