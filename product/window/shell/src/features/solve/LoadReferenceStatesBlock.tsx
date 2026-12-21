import { useId } from "react";
import type { Run } from "../../session.js";

export function LoadReferenceStatesBlock({ run, revision }: { run: Run; revision?: number }) {
  const current = run.outcome?.current && run.revision === revision;
  const job = useId();
  const model = useId();
  const preview = useId();
  return <dl className="readings">
    <dt id={model}>Model revision</dt><dd aria-labelledby={model}>{run.revision}</dd>
    <dt id={job}>Job</dt><dd aria-labelledby={job}>{run.id}</dd>
    {run.previewName && <><dt>Result</dt><dd>{run.previewName}</dd></>}
    {run.outcome?.report.result_available && <>
      <dt id={preview}>Preview</dt><dd aria-labelledby={preview}>{current ? "Current revision" : "Earlier revision"}</dd>
    </>}
  </dl>;
}
