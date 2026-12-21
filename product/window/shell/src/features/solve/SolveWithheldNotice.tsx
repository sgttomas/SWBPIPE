import type { Report } from "../../session.js";
import { solveRefusal } from "../../solveRefusal.js";

export function SolveWithheldNotice({ report }: { report: Report }) {
  if (report.error_message) return <p className="issue" role="alert">{report.error_message}</p>;
  if (report.state === "refused") {
    const reason = solveRefusal(report.resource_refusal);
    if (reason) return <p className="issue" role="alert">{reason}</p>;
  }
  if (!report.result_available) return <p>No preview was produced.</p>;
  return null;
}
