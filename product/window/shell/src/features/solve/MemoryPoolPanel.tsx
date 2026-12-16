import type { Report } from "../../session.js";

function bytes(value: number | null) {
  return value === null ? "Unavailable" : value.toLocaleString("en-US") + " bytes";
}

export function MemoryPoolPanel({ resource }: Pick<Report, "resource">) {
  return <details className="solve-memory">
    <summary>Memory use</summary>
    <dl className="readings">
      <dt>Pool</dt><dd>{bytes(resource.pool_bytes)}</dd>
      <dt>Peak grant</dt><dd>{bytes(resource.worker_peak_grant_bytes)}</dd>
      <dt>Peak used</dt><dd>{bytes(resource.worker_peak_footprint_bytes)}</dd>
    </dl>
  </details>;
}
