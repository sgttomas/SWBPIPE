// Why: Verify the exact declaration by SHA-256 045a56db748b169adf5c04cf0a8e365a5b0084cda019e19e45dd1405f161299c
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "read_project_drawing": {"arguments": {"id": "text","ordinal": "integer","query": "object","revision": "integer","solve": "text","state": "text"},"description": "Draw a recorded result. Copy solve, state, revision, ordinal and row.id as id from read_project_page. Supply expected.model for the open model. Query with {view:'geometry'} or {view:'group',kind,basis} for one quantity of this solve. Use row.basis_ref or {model:true} for basis.","layers": ["window","assistant"]};
  }
}
