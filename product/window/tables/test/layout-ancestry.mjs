import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {test} from "node:test";

const baseline="a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1";
const earlier="apps/desktop/src/features/model-tree/runSheet";
const tables="product/window/tables";
const current=tables+"/src/runSheet";

const names=`import json, sys
from pathlib import Path
from product.checks.changeset import earlier_names
base, head, *paths = sys.argv[1:]
print(json.dumps([name for path in paths for name in earlier_names(Path.cwd(), base, head, path)]))`;

function requireMoves(population,history) {
  for (const original of population) {
    assert.ok(history.has(original),"Missing layout history for "+original);
  }
}

export function ancestry(root,head) {
  const git=(...args)=>execFileSync("git",args,{cwd:root,encoding:"utf8"}).trim();
  const originals=git("ls-tree","-r","--name-only",baseline+":"+earlier).split("\n");
  assert.equal(originals.length,20);
  const changes=git("log","--format=%H",baseline+".."+head,"--",earlier).split("\n");
  assert.equal(changes.length,1,"Expected one move out of the earlier location");
  const move=changes[0];
  assert.equal(git("rev-parse",move+":"+current),git("rev-parse",baseline+":"+earlier),"Changed bytes in the move");
  assert.equal(git("ls-tree",head,"--",earlier),"","Old location still present");
  for (const path of git("ls-tree","-r","--name-only",head,"--",tables).split("\n")) {
    if (path.startsWith(tables+"/test/")) continue;
    const source=git("show",head+":"+path);
    assert.doesNotMatch(source,/BatchReviewPanel|operationBatchService|registerBatch|[Qq]ueuedBatch|apps\/desktop\//,path);
  }
  const history=new Set();
  const paths=git("ls-tree","-r","--name-only",head,"--",current).split("\n");
  for (const file of JSON.parse(execFileSync("python3",["-B","-c",names,baseline,head,...paths],{cwd:root,encoding:"utf8"}))) {
    if (file.startsWith(earlier+"/")) history.add(file.slice(earlier.length+1));
  }
  requireMoves(originals,history);
  return originals.length;
}

if (import.meta.main) test("history starts with the original names and refuses an unaccounted file",()=>{
  const files=["RunSheet.tsx","runSheet.test.ts"];
  requireMoves(files,new Set(files));
  assert.throws(()=>requireMoves(files,new Set(["RunSheet.tsx"])),/runSheet\.test\.ts/);
});
