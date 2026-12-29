// Why: Verify the exact declaration by SHA-256 09018e55c2e616679ef8c1428d1def582f17a0a65004005b94b05e75dca1b7e3
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "read_project_drawing": {"arguments": {"id": "text","ordinal": "integer","query": "object","revision": "integer","solve": "text","state": "text"},"description": "Draw a recorded result. Copy solve, state, revision, ordinal and row.id as id from read_project_page. Supply expected.model for the open model. Query with {view:'geometry'} or {view:'group',kind,basis} for one quantity of this solve. Use row.basis_ref or {model:true} for basis. For large groups include page:{offset,limit} in query (zero-based, 1 to 1000 rows). Read page.array in publication order. Repeat with page.next as offset until null, checking identity and total.","layers": ["window","assistant"]};
  }
}
