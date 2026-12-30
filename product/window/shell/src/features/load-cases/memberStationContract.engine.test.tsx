import {assert,cases,cell,click,enter,field,row,screen,submit,test,trial} from "./trial.js";

function stationDraft() {
  const metres = (value:number)=>cell({value,unit:"m"});
  const node = (id:string,x:number)=>row("node",id,{x:metres(x),y:metres(0),z:metres(0)});
  const records = [
    node("a",-3),node("b",0),node("c",10),
    row("pipe","other",{from_node:cell("a"),to_node:cell("b")}),
    row("pipe","span",{from_node:cell("b"),to_node:cell("c")}),
    ...cases("A","B"),
  ];
  const attempt = trial(records,{project:row("project","study",{display_length:cell("mm"),display_force:cell("N")})});
  enter("Load case","B");
  enter("Load ID","pull");
  enter("Load kind","concentrated_force");
  click("Place along a member");
  enter("Target member","span");
  enter("Direction","global_y");
  enter("Axes","model");
  return attempt;
}

for (const {distance,force} of [
  {distance:{value:7,unit:"m"},force:{value:1,unit:"kN"}},
  {distance:{value:7/0.3048,unit:"ft"},force:{value:1000/4.4482216152605,unit:"lbf"}},
]) test("one member load request preserves the chosen case, span and entered "+force.unit+" and "+distance.unit,async()=>{
  const {sent} = stationDraft();
  enter("Distance from start",String(distance.value));
  enter("Distance from start unit",distance.unit);
  enter("Magnitude",String(force.value));
  enter("Magnitude unit",force.unit);
  await submit("Add load");
  assert.equal(sent.length,1);
  assert.equal(sent[0].name,"apply_changes");
  assert.deepEqual(sent[0].expected,{model:4});
  assert.deepEqual(sent[0].changes,[{id:"entry-0",operation:"create_primitive_load",arguments:{
    target:"pull",position:7,case:"B",record:"point_load",
    values:{element:"span",distance,axes:"model",force_y:force}
  }}]);
});

test("member choices and measurement ends distinguish lookalike IDs from one another and the prompt",()=>{
  const ends = {from_node:cell("N 1"),to_node:cell("N  1")};
  trial([row("node","N 1"),row("node","N  1"),row("pipe","Span 1"),row("pipe","Span  1",ends),
    row("bend","Choose…"),...cases("Run A","Run  A")]);
  const labels = (name:string)=>Array.from(field(name).querySelectorAll("option"),option=>option.label);
  assert.deepEqual(labels("Load case"),["Choose…","Run A",'"Run\\u0020\\u0020A"']);
  enter("Load kind","concentrated_force");
  assert.deepEqual(labels("Target node"),["Choose…","N 1",'"N\\u0020\\u00201"']);
  click("Place along a member");
  assert.deepEqual(labels("Target member"),["Choose…","Span 1",'"Span\\u0020\\u00201"','"Choose…"']);
  enter("Target member","Span  1");
  assert.equal(field("Target member").value,"Span  1");
  assert.ok(screen.getByText('Measure along the pipe from N 1 toward "N\\u0020\\u00201".'));
});

test("display escapes never enter the case or target sent with a station load",async()=>{
  const {sent} = trial([row("pipe","\uFEFF"),...cases("Run  A")]);
  enter("Load case","Run  A");
  enter("Load ID","pull");
  enter("Load kind","concentrated_force");
  click("Place along a member");
  enter("Target member","\uFEFF");
  enter("Direction","global_y");
  enter("Axes","model");
  enter("Distance from start","7");
  enter("Distance from start unit","m");
  enter("Magnitude","1");
  enter("Magnitude unit","kN");
  await submit("Add load");
  assert.equal(sent.length,1);
  assert.equal(sent[0].changes[0].arguments.case,"Run  A");
  assert.deepEqual(sent[0].changes[0].arguments.values,{
    element:"\uFEFF",distance:{value:7,unit:"m"},axes:"model",force_y:{value:1,unit:"kN"}
  });
});

test("the form reports a refused station without fabricating a stored load",async()=>{
  const {sent,request} = stationDraft();
  enter("Distance from start","10.000000000000002");
  enter("Distance from start unit","m");
  enter("Magnitude","-1");
  enter("Magnitude unit","kN");
  request.effect=async()=>{throw Error("pull.distance is beyond the end of span");};
  await submit("Add load");
  assert.match(screen.getByRole("alert").textContent!,/pull\.distance is beyond the end of span/);
  assert.match(sent[0].source,/"value":10\.000000000000002,/);
  assert.match(field("Load inventory").textContent!,/0 loads/);
});

test("an explicit zero remains a member station",async()=>{
  const {sent} = stationDraft();
  enter("Magnitude","-1");
  enter("Magnitude unit","kN");
  enter("Distance from start unit","m");
  enter("Distance from start","0");
  await submit("Add load");
  assert.deepEqual(sent[0].changes,[{id:"entry-0",operation:"create_primitive_load",arguments:{
    target:"pull",position:7,case:"B",record:"point_load",
    values:{element:"span",distance:{value:0,unit:"m"},axes:"model",force_y:{value:-1,unit:"kN"}}
  }}]);
});

test("a member moment needs an explicit member, distance, length unit and magnitude",async()=>{
  const records = [row("node","n"),row("bend","turn",{from_node:cell("n"),to_node:cell("end")}),...cases("A")];
  const {sent} = trial(records,{selected:{kind:"node",id:"n"}});
  enter("Load case","A");
  enter("Load ID","couple");
  enter("Load kind","concentrated_moment");
  enter("Target node","n");
  click("Place along a member");
  assert.equal(screen.queryByLabelText("Target node"),null);
  for (const name of ["Target member","Distance from start","Distance from start unit","Magnitude","Magnitude unit"]) {
    assert.equal(field(name).value,"");
  }
  enter("Direction","rotation_z");
  enter("Axes","model");
  enter("Magnitude","-2");
  enter("Magnitude unit","lbf*ft");
  enter("Distance from start","120");
  enter("Distance from start unit","mm");
  await submit("Add load");
  assert.equal(sent.length,0);
  enter("Target member","turn");
  assert.ok(screen.getByText("Measure along the bend from n toward end."));
  assert.equal(field("Distance from start").value,"");
  assert.equal(field("Distance from start unit").value,"");
  enter("Distance from start unit","mm");
  await submit("Add load");
  assert.equal(sent.length,0);
  enter("Distance from start","85");
  enter("Distance from start unit","");
  await submit("Add load");
  assert.equal(sent.length,0);
  enter("Distance from start unit","mm");
  enter("Magnitude","");
  await submit("Add load");
  assert.equal(sent.length,0);
  enter("Magnitude","-2");
  await submit("Add load");
  assert.deepEqual(sent[0].changes[0].arguments.values,{
    element:"turn",distance:{value:85,unit:"mm"},axes:"model",moment_z:{value:-2,unit:"lbf*ft"}
  });
});

test("switching location or load kind discards abandoned targets and distances",async()=>{
  const {sent,publish} = stationDraft();
  enter("Distance from start","7");
  enter("Distance from start unit","m");
  enter("Target member","other");
  assert.equal(field("Distance from start").value,"");
  enter("Distance from start","9");
  enter("Distance from start unit","ft");
  click("Place at a node");
  assert.equal(field("Target node").value,"");
  assert.equal(screen.queryByLabelText("Distance from start"),null);
  enter("Target node","b");
  enter("Magnitude","-2");
  enter("Magnitude unit","kN");
  await submit("Add load");
  assert.deepEqual(sent[0].changes[0].arguments.values,{node:"b",axes:"model",force_y:{value:-2,unit:"kN"}});
  click("Place along a member");
  assert.equal(field("Target member").value,"");
  enter("Target member","span");
  enter("Load kind","distributed_force");
  assert.equal(field("Target pipe").value,"");
  assert.equal(field("Magnitude").value,"");
  assert.equal(screen.queryByLabelText("Target member"),null);
  assert.equal(screen.queryByRole("button",{name:"Place along a member"}),null);
  publish();
  assert.equal(field("Load kind").value,"");
  assert.equal(field("Target node").value,"");
});
