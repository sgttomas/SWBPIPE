// Why: Verify the exact declaration by SHA-256 c6b181b9f035e6578c9f13c5ef5c9f97ee2d6b5c3bab02c2058e10696566191d
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "read_result_page": {"arguments": {"query": "object","revision": "integer","solve": "text"},"description": "Read rows at the solved revision. Start with query {\"offset\":0,\"limit\":20}. Advance offset by the number returned until total. Use locate for the position of a row ordinal. Inside query, filter.set takes a bare ID and filter.case takes a qualified key such as load_case:<id>. In filter, entities is a list of node, member or support IDs. Set family to displacement for translations or reaction for support loads. Use row.kind and row.basis_ref for arrays.","layers": ["window","assistant"]};
  }
}
