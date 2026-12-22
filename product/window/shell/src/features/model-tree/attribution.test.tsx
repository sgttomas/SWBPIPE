import {act,assert,click,edit,entered,input,quantity,row,screen,source,test,trial,type} from "./trial.js";

const press = (name:string) => act(async()=>{ click(name); });
const saved = (label:string) => screen.getByLabelText(label).textContent;

test("source notes distinguish equal values, follow native revisions and never confirm a pending entry", async()=>{
  const origin = {kind:"library",version:"2",file:"Lab",record:"test"};
  const pending = {origin,author:"assistant",pending:true};
  const node = (x?:string,y?:string) => row("node","n",{
    x:entered({value:1,unit:"m"},{...pending,note:x}),y:entered({value:1,unit:"m"},{...source,note:y}),
    z:quantity(1,"m"),
  });
  const t = await trial([node()],node());
  click("Add source note for X");
  type("Source note for X","  fixture A  ");
  await press("Save note");
  assert.equal(screen.queryByText("fixture A"),null);
  await t.publish([node("  fixture A  ")]);
  assert.equal(saved("X source note"),"  fixture A  ");
  assert.equal(saved("X review"),"Pending");
  assert.equal(saved("X origin"),"Library · assistant · Lab · 2 · test");
  click("Add source note for Y");
  type("Source note for Y","sample B");
  await press("Save note");
  const both = node("  fixture A  ","sample B");
  await t.publish([both]);
  assert.equal(saved("Y source note"),"sample B");
  assert.equal(saved("Z origin"),"Entered · person");
  assert.equal(screen.queryByLabelText("Z source note"),null);
  click("Edit source note for X");
  assert.equal(input("Source note for X").value,"  fixture A  ");
  await press("Remove note");
  await t.publish([node(undefined,"sample B")]);
  assert.equal(saved("X review"),"Pending");
  assert.equal(screen.queryByLabelText("X source note"),null);
  await press("Undo");
  await t.publish([both]);
  assert.equal(saved("X source note"),"  fixture A  ");
  assert.deepEqual(t.edits.map(({name,expected,args})=>[name,expected,args]),[
    ["annotate",{model:4},{target:"n",field:"x",note:"  fixture A  "}],
    ["annotate",{model:5},{target:"n",field:"y",note:"sample B"}],
    ["erase_annotation",{model:6},{target:"n",field:"x"}],
    ["undo",{model:7,pack:7},{}],
  ]);
});

test("a refusal shows the stored value beside a draft, stale notes retire and an offer needs a choice",async()=>{
  const first = row("node","n",{number:{offered:"75"},x:quantity(2,"in")});
  const t = await trial([first],first);
  assert.equal(t.edits.length,0);
  await press("Use offered Number");
  assert.deepEqual(t.edits[0].args,{target:"n",field:"number"});
  assert.equal(t.edits[0].name,"choose_value");
  t.actions.apply=()=>{throw Error("Refused");};
  await edit("X","4","ft");
  assert.equal(input("X").value,"4");
  assert.equal(saved("Property edit"),"Refused");
  assert.equal(saved("Stored X"),"2 in");
  assert.equal(document.querySelector('[data-field="x"] .record-value')!.textContent,"2 in");
  click("Cancel");
  click("Add source note for X");
  type("Source note for X","Never sent");
  await t.publish([row("node","n",{x:quantity(5,"mm")})]);
  assert.equal(screen.queryByText("Save note"),null);
  screen.getByText("5 mm");
  assert.equal(t.edits.length,2);
});

test("a label edit is a single field operation against the selected stable identity",async()=>{
  const records=[row("node","joint"),row("support","stop",{node:entered("joint")}),
    row("line","L",{elements:entered(["p"])})];
  const t=await trial(records,records[0]);
  await edit("Number","0100");
  click("Select support stop");
  await edit("Tags","Guide\nWest");
  click("Select line L");
  await edit("Name","Return");
  assert.deepEqual(t.edits.map(e=>[e.name,e.args]),[
    ["label_node",{target:"joint",values:{number:"0100"}}],
    ["label_support",{target:"stop",values:{tags:["Guide","West"]}}],
    ["label_line",{target:"L",values:{name:"Return"}}],
  ]);
});

test("the inspector reports the loads named by the native up edit at its applied revision only",async()=>{
  const t=await trial([]);
  click("Project");
  t.actions.apply=()=>({model:5,changes:[{affected_loads:["weight","gust"]}]});
  await edit("Up","-Y");
  assert.deepEqual(t.edits[0].args,{target:"study",values:{up:"-Y"}});
  await t.publish([]);
  screen.getByText("Affected loads · weight, gust");
  await t.publish([]);
  assert.equal(screen.queryByText(/Affected loads/),null);
});

test("table edits send the original digits and chosen units and refuse to retarget revision or selection",async()=>{
  const initial=row("node","n",{x:quantity(8,"mm")});
  const other=row("node","other",{x:quantity(1,"ft")});
  const t=await trial([initial,other],initial);
  type("Table field","x");
  assert.equal(input("Cell X").value,"8");
  type("Cell X","9007199254740993");
  type("Cell X unit","in");
  await press("Apply cell");
  assert.match(t.edits[0].source,/"x":\{"value":9007199254740993,"unit":"in"\}/);
  assert.equal(t.edits[0].expected.model,4);
  screen.getByText("X 8 mm");
  type("Table field","x");
  type("Cell X","11");
  t.select(other);
  assert.equal(screen.queryByLabelText("Cell X"),null);
  type("Table field","x");
  type("Cell X","7");
  t.actions.apply=()=>{throw Error("No entry");};
  await press("Apply cell");
  assert.match(screen.getByRole("alert").textContent!,/No entry/);
  screen.getByText("X 1 ft");
  const updated=(value:number,unit:string)=>row("node","other",{x:entered({value,unit},{
    origin:{kind:"entered_by_assistant"},author:"assistant",pending:true})});
  for (const [value,unit] of [[15,"in"],[400,"mm"]] as const) {
    await t.publish([initial,updated(value,unit)]);
    assert.equal(screen.queryByLabelText("Cell X"),null);
    screen.getByText("Pending · X "+value+" "+unit);
    type("Table field","x");
    assert.equal(input("Cell X").value,String(value));
    assert.equal(input("Cell X unit").value,unit);
  }
  assert.equal(t.edits.length,2);
});
