// Why: Verify the exact declaration by SHA-256 dd82126ebf4385261eaf08f7fefc5923ab7ebf713d4ec4273eed4d303e82b598
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "read_view_array": {"arguments": {"basis": "object","kind": "text","revision": "integer","solve": "text"},"description": "Read signed source values, SI values and display labels for one result kind. Copy row.kind and row.basis_ref from read_result_page into kind and basis for the same solve and revision. For a model reading without a row.basis_ref use {\"model\":true} as basis.","layers": ["window","assistant"]};
  }
}
