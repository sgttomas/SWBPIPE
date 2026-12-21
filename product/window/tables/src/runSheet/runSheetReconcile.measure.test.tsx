import {test} from "node:test";
import assert from "node:assert/strict";
import {model,pipe,node,row} from "./test/trial.js";
import {rowsOf} from "./runSheetView.js";

test("read 500 connected rows in model order with more than 5,000 records",()=>{
  const rows=Array.from({length:4500},(_,i)=>row("section","s"+i));
  for(let i=0;i<=500;i++) rows.push(node("n"+i));
  for(let i=0;i<500;i++)rows.push(pipe("p"+i,"n"+i,"n"+(i+1)));
  for(let revision=1;revision<=100;revision++){
    const view=rowsOf(model(rows,revision));
    assert.equal(view.length,500);
    assert.equal(view[499].start,"n499");
    assert.deepEqual(view[499].delta,["1","0","0"]);
  }
});
