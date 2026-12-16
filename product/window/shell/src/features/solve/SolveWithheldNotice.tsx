import type { Report } from "../../session.js";

export function SolveWithheldNotice({ report }: { report: Report }) {
  if (report.error_message) return <p className="issue" role="alert">{report.error_message}</p>;
  if (!report.result_available) return <p>No preview was produced.</p>;
  return null;
}
