import {assert, click, enter, entered, offers, row, screen, test, trial} from "./trial.js";
import conditions from "./ConditionSetsSection.js";

const examples = [
  {ids:["a","b"], shown:"a, b"},
  {ids:['"a, b"'], shown:'"\\"a,\\u0020b\\""'},
  {ids:["a, b"], shown:'"a, b"'}
];
const set = (id:string) => row("condition",id,{name:entered("One")});
const assignment = (id:string,pipe:string) => row("operating_values",id,{element:entered(pipe),condition:entered("service")});

for (const label of ["Condition identities","Assignment identities","Pipe users","Case users"]) {
  test(label+" distinguish two IDs, a quoted lookalike and one ID containing a comma",()=>{
    const {publish,calls} = trial(conditions,[]);
    const summary = label.endsWith("identities");
    if (summary) assert.equal(screen.getByLabelText(label).textContent,"None");
    for (const {ids,shown} of examples) {
      if (label === "Condition identities") publish(ids.map(set));
      if (label === "Assignment identities") publish([set("service"),...ids.map((id,i)=>assignment(id,"p"+i))]);
      if (label === "Pipe users") publish([set("service"),...ids.map((id,i)=>assignment("v"+i,id))]);
      if (label === "Case users") publish([set("service"),...ids.map(id=>row("case",id,{temperature_condition:entered("service")}))]);
      const text = (summary ? screen.getByLabelText(label) : screen.getByRole("note")).textContent;
      assert.equal(text,summary ? shown : "In use by "+shown+". Clear assignments and case selections before removal.");
    }
    assert.deepEqual(calls,[]);
  });
}

test("summary quoting leaves each condition action bound to the original ID",async()=>{
  const literal = '"a, b"';
  const quoted = '"\\"a,\\u0020b\\""';
  const {calls} = trial(conditions,["a, b","a","b",literal].map(set),{offered:offers("update_condition_set")});
  assert.equal(screen.getByLabelText("Condition identities").textContent,'"a, b", a, b, '+quoted);
  for (const [label,id] of [["a, b","a, b"],[quoted,literal]]) {
    enter("Rename "+label,"New name");
    await click("Rename condition "+label);
    assert.deepEqual(calls.at(-1)?.changes[0].arguments,{target:id,values:{name:"New name"}});
  }
  assert.equal(calls.length,2);
});
