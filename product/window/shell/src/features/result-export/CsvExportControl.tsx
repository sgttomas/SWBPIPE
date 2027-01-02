import { useRef, useState } from "react";
import type { Session } from "../../session.js";
import type { ResultTable } from "./csvTable.js";
import { csvFailure, saveCsvTable } from "./csvSave.js";

export function CsvExportControl({ session, page }: { session: Session; page: ResultTable }) {
  const running = useRef(false);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [failure, setFailure] = useState("");
  const save = async () => {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    setFailure("");
    setMessage("");
    try {
      setMessage(await saveCsvTable(session, page));
    } catch (error) {
      setFailure(csvFailure(error));
    } finally {
      running.current = false;
      setBusy(false);
    }
  };
  return <div className="csv-action" aria-busy={busy}>
    {failure && <p role="alert">{failure}</p>}
    {message && <span><span id="csv-save-label">CSV save</span> <output aria-labelledby="csv-save-label">{message}</output></span>}
    <button type="button" aria-label="Save CSV" className="primary" disabled={busy} onClick={save}>
      <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.5">
        <path d="M8 1v9m-4-4 4 4 4-4M2 10v4h12v-4" />
      </svg>
      {busy ? "Saving…" : "Save CSV"}
    </button>
  </div>;
}
