// The native checker returns the diagnosis. Display it without reclassifying it.
export type OperationOutcomeDiagnostic = {
  id?: string;
  severity: string;
  code: string;
  message: string;
  affected_refs?: readonly string[];
  remediation?: string;
};

/** The engine's outcome in place: each finding with the engine's own severity, code, message and references,
 * and under it the engine's remediation, verbatim, where the reply carries one (nothing where it does not). */
export function EngineFeedback({ error, notice, diagnostics, testId }: { error: string; notice: string; diagnostics: readonly OperationOutcomeDiagnostic[]; testId: string }) {
  return <>
    {error ? <p role="alert" data-testid={`${testId}-error`}>{error}</p> : null}
    {diagnostics.length > 0 ? (
      <ul aria-label="Operation engine findings" data-testid={`${testId}-diagnostics`}>
        {diagnostics.map((item, index) => (
          <li key={`${item.id}:${index}`} data-testid={`${testId}-diagnostic-${item.code}`} data-severity={item.severity}>
            <strong>{item.severity}: {item.code}</strong> — {item.message}
            {item.affected_refs?.length ? <> <span>(refers to {item.affected_refs.join(", ")})</span></> : null}
            {typeof item.remediation === "string" && item.remediation.trim() !== ""
              ? <div data-testid={`${testId}-remediation-${item.code}`}>{item.remediation}</div>
              : null}
          </li>
        ))}
      </ul>
    ) : null}
    {notice ? <p role="status" data-testid={`${testId}-notice`}>{notice}</p> : null}
  </>;
}
