import {assert,click,enter,field,row,cases,submit,test,trial} from "./trial.js";

test("fill the remaining pipes from one test input, keeping an explicit identity per target and one history entry",async()=>{
  const {sent}=trial([...cases("trial"),row("pipe","P"),row("pipe","Q")]);
  enter("Load task","Edit case");
  enter("Existing case","trial");
  click("Add test input");
  enter("Test input 1 ID","trial-p");
  enter("Test input 1 pipe","P");
  enter("Test input 1 gauge pressure value","20");
  enter("Test input 1 gauge pressure unit","bar");
  enter("Test input template","0");
  enter("Test input fill targets","missing");
  click("Fill test inputs");
  assert.equal(field("Test input 2 ID").value,"");
  assert.equal(field("Test input 2 pipe").value,"Q");
  enter("Test input 2 ID","trial-q");
  await submit("Apply test inputs");
  assert.equal(sent.length,1);
  assert.deepEqual(sent[0].changes.map(c=>c.arguments),["P","Q"].map((element,i)=>({
    target:"trial-"+element.toLowerCase(),position:3+i,values:{case:"trial",element,pressure:{value:20,unit:"bar"}}
  })));
});
