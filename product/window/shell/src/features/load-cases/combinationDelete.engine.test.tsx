import {assert,cases,combo,enter,screen,submit,term,test,trial} from "./trial.js";
import {combinationReferencePaths} from "./combinationDelete.js";

test("deleting a referenced combination shows every reference, including zero factors, and keeps the refusal visible",async()=>{
  const records=[...cases("A"),combo("S"),combo("second"),combo("third"),term("one","S","A",1),
    term("link","second","S",0),term("other","third","S",2)];
  assert.deepEqual(combinationReferencePaths(records,"S"),["second · link","third · other"]);
  const {sent,request}=trial(records);
  enter("Load task","Edit combination");
  enter("Existing combination","S");
  assert.ok(screen.getByText(/Referenced by second · link, third · other/));
  request.effect=async()=>{throw Error("Reference still in use");};
  await submit("Delete combination");
  assert.match(screen.getByRole("alert").textContent!,/Reference still in use/);
  assert.deepEqual(sent[0].changes,[{id:"entry-0",operation:"delete_combination",arguments:{target:"S"}}]);
});

test("a term is deleted by its own identity without reprinting the operand or factor",async()=>{
  const {sent}=trial([combo("S"),combo("A"),term("nested","S","A",1000000000000000.25)]);
  enter("Load task","Edit combination");
  enter("Existing combination","S");
  await submit("Delete term nested");
  assert.deepEqual(sent[0].changes,[{id:"entry-0",operation:"delete_combination_term",arguments:{target:"nested"}}]);
});
