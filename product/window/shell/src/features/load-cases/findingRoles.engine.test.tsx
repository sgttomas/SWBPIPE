import {assert,cases,cell,row,test} from "./trial.js";
import {findingFor,readFinding} from "./findingRoles.js";
import {caseFindings} from "./hydrostaticTest.js";

const issue=(code:string,...affected_refs:string[])=>({code,message:"Invented diagnostic",severity:"blocking",affected_refs});
test("a case ID in the condition key position does not give the finding to the other case",()=>{
  const records=[...cases("A","B"),row("pipe","P"),row("condition","set")];
  const finding=issue("OPERATING_CONDITION_VALUE_MISSING","A","P","set","B","temperature");
  assert.equal(findingFor(finding,"A",records).kind,"belongs");
  assert.equal(findingFor(finding,"B",records).kind,"other");
  assert.equal(readFinding(finding,records)?.key,"B");
});

test("known roles require an actual case reference and matching load membership",()=>{
  const records=[row("case","test",{loads:cell(["weight"])}),row("pipe","pipe")];
  const first=issue("LOAD_CASE_TEST_CONTENTS_SELF_WEIGHT_INVALID","test","weight");
  const second=issue("LOAD_CASE_TEST_CONTENTS_SELF_WEIGHT_INVALID","test","pipe","other");
  const third=issue("UNKNOWN_DIAGNOSTIC","test");
  assert.deepEqual(caseFindings([first,second,third],"test",records),{named:[first],unread:[second,third]});
});
