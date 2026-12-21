// Why: Verify the exact declaration by SHA-256 bef5ee88bddb54a8bf34e140c333deb13fafbd3bbb9b2ce6acc34945fd8a6fe5
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "read_result_array": {"arguments": {"basis": "object","kind": "text","revision": "integer","solve": "text"},"description": "Read one kind across the places in a case or combination. From a matching read_result_page entry, copy row.kind into kind and row.basis_ref into basis, including ref_type and ref_id. Read each row's metadata for the component, axes and sign convention.","layers": ["window","assistant"]};
  }
}
