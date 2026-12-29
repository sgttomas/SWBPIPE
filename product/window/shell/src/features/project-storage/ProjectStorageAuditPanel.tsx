import { Reading } from "../history/Reading.js";
import type { ProjectIdentity } from "../model-file/storedDocumentExport.js";

type Receipt = {summary:string; file:ProjectIdentity; uncertain?:boolean; project?:{missing:readonly string[]}};

export function ProjectStorageAuditPanel({state, receipt}: {state:string; receipt?:Receipt}) {
  return <>
    {receipt && <Reading label="Project file" text={receipt.file.name}/>}
    {receipt?.uncertain && <p role="alert">Saved. The folder sync is unconfirmed.</p>}
    {receipt?.project?.missing.map((message,index) => <p role="alert" key={index}>{message}</p>)}
    <details>
      <summary>Storage record</summary>
      <Reading label="Open model state" text={state}/>
      {receipt && <>
        <Reading label="File action" text={receipt.summary}/>
        <Reading label="File model state" text={receipt.file.state}/>
        <Reading label="File bytes" text={String(receipt.file.bytes)}/>
        {receipt.file.sha256 && <Reading label="File SHA-256" text={receipt.file.sha256}/>}
      </>}
    </details>
  </>;
}
