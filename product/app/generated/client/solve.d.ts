// Why: Verify the exact declaration by SHA-256 5c39ea9ac409b86174c541d4d698d91b59677b36e75d65cbff6d4fdf902d3719
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "solve": {"arguments": {"mode": "text"},"description": "Start a solve at the expected model revision. Set mode to sparse_interactive for the standard sparse solve or dense_scrutiny for a dense solve. Pass the returned job_id as the solve argument to solve_status.","layers": ["window","assistant"]};
  }
}
