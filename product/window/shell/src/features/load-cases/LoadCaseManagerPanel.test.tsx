import {assert,cell,cleanup,click,enter,field,loadDraft,loadModel,row,screen,submit,test,trial} from "./trial.js";

test("a new load starts without a target or magnitude, even with a selection and after changing kind",()=>{
  trial(loadModel(),{selected:{id:"n",kind:"node"}});
  for (const [kind,target] of [["","node"],["concentrated_force","node"],["distributed_force","pipe"],
    ["imposed_displacement","support"],["thermal","pipe"],["concentrated_moment","node"]]) {
    enter("Load kind",kind);
    assert.equal(field("Target "+target).value,"");
    assert.equal(field("Magnitude").value,"");
    assert.equal(field("Magnitude unit").value,"");
    enter("Magnitude","38");
    enter("Target "+target,target==="node" ? "n" : target==="pipe" ? "span" : "end");
  }
});

test("with either target or magnitude absent, submission cannot supply the other",async()=>{
  const {sent,publish}=trial(loadModel());
  loadDraft();
  enter("Magnitude","9007199254740993");
  await submit("Add load");
  assert.equal(sent.length,0);
  enter("Target node","n");
  enter("Magnitude","");
  await submit("Add load");
  assert.equal(sent.length,0);
  enter("Magnitude","9007199254740993");
  await submit("Add load");
  assert.equal(sent.length,1);
  assert.match(sent[0].source,/"value":9007199254740993,/);
  assert.equal(sent[0].name,"apply_changes");
  assert.deepEqual(sent[0].expected,{model:4});
  assert.deepEqual(sent[0].changes[0].arguments.values,{node:"n",axes:"model",force_y:{value:2**53,unit:"N"}});
  publish();
  assert.equal(field("Magnitude").value,"");
  assert.equal(field("Target node").value,"");
});

test("case creation sends one explicit empty case and no implicit metadata",async()=>{
  const {sent}=trial([]);
  enter("Load task","New case");
  enter("Case ID","first");
  enter("Category","Invented");
  enter("Initial loads","Start empty");
  await submit("Create case");
  assert.equal(sent.length,0);
  enter("Pressure regions","No pressure regions");
  await submit("Create case");
  assert.deepEqual(sent[0].changes,[{operation:"create_load_case",id:"entry-0",
    arguments:{target:"first",position:0,values:{category:"Invented",loads:[],pressure_regions:[]}}}]);
});

test("the case editor changes just the chosen field and deletes by stable identity",async()=>{
  const {sent}=trial([row("case","c",{name:cell("Working")})]);
  enter("Load task","Edit case");
  enter("Existing case","c");
  enter("Change case field","category");
  enter("New category","hot");
  await submit("Change Category");
  assert.deepEqual(sent[0].changes[0].arguments,{target:"c",record:"case",values:{category:"hot"}});
  await submit("Delete case");
  assert.deepEqual(sent[1].changes[0].arguments,{target:"c"});
});

test("a refusal never turns the proposed magnitude into a stored reading",async()=>{
  const {sent,request}=trial([row("point_load","L",{force_y:cell({value:-1,unit:"kN"})}),row("case","C",{loads:cell(["L"])})]);
  enter("Load task","Edit load");
  enter("Existing load","L");
  enter("Component","force_y");
  enter("New magnitude","200");
  enter("New magnitude unit","N");
  request.effect=async()=>{throw Error("Stale revision");};
  await submit("Change magnitude");
  assert.match(screen.getByRole("alert").textContent!,/Stale revision/);
  assert.equal(field("L · Force Y").textContent,"-1 kN");
  assert.equal(sent[0].changes[0].operation,"update_load");
  assert.deepEqual(sent[0].changes[0].arguments,{target:"L",record:"point_load",values:{force_y:{value:200,unit:"N"}}});
  await submit("Delete load");
  assert.deepEqual(sent[1].changes[0].arguments,{target:"L",cases:["C"],record:"point_load"});
});

test("a stored pressure load says where its pressure belongs before it can be deleted",async()=>{
  const load=row("pressure_load","P",{pressure:cell({value:2,unit:"bar"})});
  const {sent,publish}=trial([load,row("point_load","L"),row("case","C",{loads:cell(["P"])})]);
  const note=/Before deleting the load, make sure a pressure region holds this pressure and is listed in every case that should carry it\./;
  enter("Load task","Edit load");
  enter("Existing load","L");
  assert.ok(!screen.queryByText(note));
  enter("Existing load","P");
  assert.match(screen.getByText(note).textContent!,/Pressure is read from pressure regions, not from pressure loads\./);
  assert.equal(field("Cases that change").textContent,"C");
  assert.ok(screen.getByText("Used by C. It can only be deleted here."));
  await submit("Delete load");
  assert.equal(sent[0].changes[0].operation,"delete_primitive_load");
  assert.deepEqual(sent[0].changes[0].arguments,{target:"P",cases:["C"],record:"pressure_load"});
  publish([load,row("case","C",{loads:cell([])})]);
  enter("Load task","Edit load");
  enter("Existing load","P");
  assert.equal(field("Cases that change").textContent,"None");
  await submit("Delete load");
  assert.deepEqual(sent[1].changes[0].arguments,{target:"P",cases:[],record:"pressure_load"});
});

test("deleting a shared load shows and sends every case that uses it",async()=>{
  for (const kind of ["point_load","pressure_load"]) {
    const {sent}=trial([row(kind,"L"),row("case","A",{loads:cell(["L"])}),row("case","B",{loads:cell([])}),
      row("case","C",{loads:cell(["M","L"]),resisted_loads:cell(["L"])}),
      row("case","D",{loads:cell(["L"]),resisted_loads:{offered:["L"]}}),row("point_load","M"),
      row("case","E",{loads:cell(["L","M"]),resisted_loads:{...cell(["L"]),offered:["L"]}}),
      row("case","F",{loads:cell(["L","M"]),resisted_loads:{...cell(["M"]),offered:["M"]}})]);
    enter("Load task","Edit load");
    enter("Existing load","L");
    assert.equal(field("Cases that change").textContent,
      ["A","C (and the loads its snubbers resist)","D (and the loads offered for its snubbers, not entered)",
        "E (and the loads its snubbers resist, and those offered for them)","F"].join(", "));
    assert.ok(screen.getByText(/Deleting L takes it out of every case above\./));
    await submit("Delete load");
    assert.equal(sent.length,1);
    assert.deepEqual(sent[0].changes.map(change=>change.arguments),[{target:"L",cases:["A","C","D","E","F"],record:kind}]);
    cleanup();
  }
});

test("a factor-free envelope names only the explicitly checked operands",async()=>{
  const {sent}=trial([row("case","A"),row("case","B"),row("case","C")]);
  enter("Load task","New envelope");
  enter("Envelope ID","limits");
  await submit("Create envelope");
  assert.equal(sent.length,0);
  click("Include A");
  click("Include C");
  await submit("Create envelope");
  assert.deepEqual(sent[0].changes[0].arguments,{target:"limits",position:3,values:{operands:["A","C"]}});
});
