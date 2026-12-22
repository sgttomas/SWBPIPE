// Direct edits use Commit. Only the read-only diagnostic request needs a
// local outcome, and a late response belongs to its original revision.
import {useEffect, useRef, useState} from "react";
import type {EntryProps} from "../entry/types.js";
import {modelDocumentDiagnostics} from "./documentDiagnostics.js";

type Diagnostics = Awaited<ReturnType<typeof modelDocumentDiagnostics>>;
export function useModelDataCheck(props: EntryProps) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [diagnostics,setDiagnostics] = useState<Diagnostics>();
  const live = useRef(false);
  const pending = useRef(false);
  const latest = useRef(props.revision);
  latest.current = props.revision;
  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
    };
  }, []);

  async function check() {
    if (pending.current) return;
    pending.current = true;
    setBusy(true);
    setError("");
    setDiagnostics(undefined);
    try {
      const findings = await modelDocumentDiagnostics(props);
      if (live.current && props.revision === latest.current) setDiagnostics(findings);
    } catch (caught) {
      if (live.current && props.revision === latest.current) setError(caught instanceof Error ? caught.message : String(caught));
    } finally {
      pending.current = false;
      if (live.current) setBusy(false);
    }
  }
  return {busy, error, diagnostics, check};
}
