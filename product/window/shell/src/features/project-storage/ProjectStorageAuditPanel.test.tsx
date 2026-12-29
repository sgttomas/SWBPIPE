import { assert,example,read,render,file,screen } from "../model-file/test/window.js";
import { ProjectStorageAuditPanel } from "./ProjectStorageAuditPanel.js";

example("an opened file keeps its identity separate from later edits without inventing a file hash",async()=>{
  const receipt={summary:"Opened project",file:{...file,sha256:undefined},project:{missing:["Lost solve"]}};
  const panel=render(<ProjectStorageAuditPanel state="edited" receipt={receipt}/>);
  assert.equal(await read("Open model state"),"edited");
  assert.equal(await read("File model state"),file.state);
  assert.equal(screen.getByRole("alert").textContent,"Lost solve");
  assert.equal(screen.queryByLabelText("File SHA-256"),null);
  panel.rerender(<ProjectStorageAuditPanel state="edited" receipt={{file,summary:"Saved",uncertain:true}}/>);
  assert.equal(await read("File SHA-256"),file.sha256);
  assert.match(screen.getByRole("alert").textContent!,/unconfirmed/);
});
