import {assert,cell,choose,click,row,screen,test,trial} from "./trial.js";

test("refusal, undo and redo display only the value at the latest native revision",async()=>{
  const before=row("project","study");
  const after=row("project","study",{near_node_distance:cell({value:8,unit:"mm"})});
  const {actions,publish,session,calls}=await trial(after);
  assert.ok(Object.isFrozen(after.fields.near_node_distance.entered?.value));
  actions.error="Tolerance refused";
  choose("Node-proximity tolerance","-9");
  choose("Node-proximity tolerance unit","in");
  await click("Set tolerance");
  assert.match(screen.getByRole("alert").textContent!,/Tolerance refused/);
  assert.equal((screen.getByLabelText("Node-proximity tolerance") as HTMLInputElement).value,"");
  const stored=()=>screen.getByLabelText("study · Near node distance").textContent;
  assert.equal(stored(),"8 mm");
  await publish(before);
  assert.equal(stored(),"Not entered");
  await publish(after);
  assert.equal(stored(),"8 mm");
  assert.equal(session.snapshot().view?.revision,3);
  assert.equal(calls.length,1);
});
