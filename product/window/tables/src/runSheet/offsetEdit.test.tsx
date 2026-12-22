import { RunSheet } from "./RunSheet.js";
import { act, assert, fireEvent, button, cell, example, fill, model, node, pipe, press, read, ready, render, row, screen, trial, waitFor } from "./test/actions.js";

function branch(closed = false) {
  const nodes = ["a","b","c","d","e","f","spare"];
  const members = [
    pipe("last","d","e"), pipe("feed","a","b"), pipe("side","c","f"),
    pipe("leg","b","c"), pipe("rise","d","c"),
  ];
  if (closed) members.push(pipe("return","f","a"));
  const data = model([...nodes.map(id=>node(id)), ...members, row("support","seat",{node:"c"})], 7);
  const coordinates = [[0,0,0],[2,0,0],[2,1,0],[2,1,3],[6,1,3],[1,1,0],[2,1,0]];
  const points = nodes.map((id,i)=>({id,metres:coordinates[i]}));
  const connections = members.map(({kind,id,fields})=>({kind,id,nodes:{
    from_node:String(fields.from_node.entered!.value), to_node:String(fields.to_node.entered!.value),
  }}));
  const sheet = {...data,geometry:{revision:7,points,connections}};
  const app = trial(sheet);
  app.offered.set("edit_field",{operation:{action:"modify", records:{node:["x","y","z"]}}});
  return {...app,sheet};
}

example("offset entry identifies pending coordinates of the measured and moving nodes by axis",async()=>{
  const app=branch();
  const source={author:"assistant",pending:true,origin:{kind:"entered_by_assistant"}};
  const find=(id:string)=>app.sheet.document.records.find(row=>row.id===id)!;
  for (const id of ["b","f","spare"]) find(id).fields.x={entered:{source,value:{value:2,unit:"m"}}};
  render(<RunSheet {...app.props}/>);
  await ready();
  press("Inspect leg");
  press("Change offset");
  const mark=read("Offset X source")!;
  assert.match(mark,/Pending · b · X 2 m/);
  assert.match(mark,/f · X 2 m/);
  assert.doesNotMatch(mark,/spare/);
  assert.equal(read("Offset Y source"),"Current 1 m");
});

example("a signed offset moves the end and every connected branch once in one revision-bound edit",async()=>{
  const app = branch();
  render(<RunSheet {...app.props}/>);
  await ready();
  press("Inspect leg");
  press("Change offset");
  assert.equal(read("Nodes to move"),"4");
  assert.ok(screen.getByText("Offset of leg"));
  assert.ok(screen.getByText("Measure from b. Leave a component blank to keep it. This moves c and all branches beyond it."));
  assert.equal(read("Offset X source"),"Current 0 m");
  assert.equal(read("Offset Y source"),"Current 1 m");
  assert.equal(read("Offset Z source"),"Current 0 m");
  assert.deepEqual(["X","Y","Z"].map(axis=>cell("Offset "+axis).name),["dx","dy","dz"]);
  assert.equal(cell("Offset X").value,"");
  assert.equal(cell("Offset Y").value,"");
  assert.equal(cell("Offset Z").value,"");
  fill("Offset unit","mm");
  fill("Offset Y","-500");
  fill("Offset Z","250");
  press("Apply offset");
  await waitFor(()=>assert.deepEqual(app.selected,[{kind:"pipe",id:"leg"}]));
  assert.deepEqual(app.calls.map(({name,revision})=>[name,revision]),
    [["read_model",7],["convert_quantities",7],["apply_changes",7]]);
  assert.deepEqual(JSON.parse(app.calls[1].source),{items:[
    {id:"y",value:-500,from_unit:"mm",to_unit:"m",dimension_id:"length"},
    {id:"z",value:250,from_unit:"mm",to_unit:"m",dimension_id:"length"},
  ]});
  const {changes} = JSON.parse(app.calls[2].source);
  assert.equal(changes.length,4);
  assert.deepEqual(changes.sort((a:{id:string},b:{id:string})=>a.id.localeCompare(b.id)),
    ["c","d","e","f"].map(id=>({id,operation:"edit_field",arguments:{target:id,record:"node",values:{
      y:{value:-0.5,unit:"m"},z:{value:id==="d"||id==="e"?3.25:0.25,unit:"m"},
    }}})));
});

example("a closed loop has no uniquely movable end",async()=>{
  const app = branch(true);
  render(<RunSheet {...app.props}/>);
  await ready();
  press("Inspect leg");
  press("Change offset");
  assert.match((await screen.findByRole("alert")).textContent!,/loop/i);
  assert.deepEqual(app.calls.map(call=>call.name),["read_model"]);
  assert.equal(button("Add row").disabled,false);
});

example("an offset cannot silently turn into an edit of a newer document",async()=>{
  const app = branch();
  const view = render(<RunSheet {...app.props}/>);
  await ready();
  press("Inspect feed");
  press("Change offset");
  assert.equal(read("Nodes to move"),"5");
  fill("Offset unit","m");
  fill("Offset X","1.25");
  app.services.set("read_model",()=>model([],8));
  view.rerender(<RunSheet {...app.props} revision={8}/>);
  await screen.findByLabelText("Offset X");
  press("Apply offset");
  assert.match((await screen.findByRole("alert")).textContent!,/model changed/);
  assert.deepEqual(app.calls.map(call=>call.name),["read_model","read_model"]);
  press("Cancel");
  await ready();
});

example("the last pipe moves just its end, preserving axes left blank or unchanged",async()=>{
  const app = branch();
  render(<RunSheet {...app.props}/>);
  await ready();
  press("Inspect last");
  press("Change offset");
  assert.equal(read("Nodes to move"),"1");
  fill("Offset unit","m");
  fill("Offset X","4");
  fill("Offset Y","2");
  assert.ok(cell("Offset unit").disabled);
  press("Apply offset");
  await ready();
  assert.deepEqual(JSON.parse(app.calls.at(-1)!.source),{changes:[
    {id:"e",operation:"edit_field",arguments:{target:"e",record:"node",values:{y:{value:3,unit:"m"}}}},
  ]});
});

example("failed offset edits retain the entry and make no partial change",async()=>{
  const app=branch();
  render(<RunSheet {...app.props}/>);
  await ready();
  press("Inspect leg");
  press("Change offset");
  const refused=async(message:string)=>{
    press("Apply offset");
    await waitFor(()=>assert.equal(screen.getByRole("alert").textContent,"Error: "+message));
    assert.deepEqual(app.selected,[]);
  };
  await refused("Enter at least one new offset.");
  fill("Offset Y","0");
  await refused("Choose an offset unit.");
  fill("Offset unit","m");
  await refused("The offset must reach a distinct end point.");
  fill("Offset Y","1");
  await refused("The offset is unchanged.");
  fill("Offset Y","abc");
  await refused("Enter a finite number for Offset Y.");
  fill("Offset Y","2");
  const correct=app.offered.get("edit_field")!;
  app.offered.set("edit_field",{operation:{action:"modify",records:{node:["x","y"]}}});
  await refused("Cannot identify the node coordinate command.");
  app.offered.set("edit_field",correct);
  app.offered.set("duplicate",correct);
  await refused("Cannot identify the node coordinate command.");
  app.offered.delete("duplicate");
  assert.ok(!app.calls.some(call=>call.name==="apply_changes"));
  app.services.set("apply_changes",()=>{ throw Error("Revision expired"); });
  await refused("Revision expired");
  assert.equal(cell("Offset Y").value,"2");
  assert.equal(app.calls.filter(call=>call.name==="apply_changes").length,1);
  press("Cancel");
  await ready();
});

example("the row menu opens the same branch offset editor and makes no change on cancel",async()=>{
  const app=branch();
  let open!:()=>void;
  render(<RunSheet {...app.props} menu={request=>{
    assert.deepEqual(request.key,{kind:"pipe",id:"leg"});
    open=request.entries.find(item=>item.label==="Change offset of leg")!.run;
  }}/>);
  await ready();
  const before=app.calls.length;
  fireEvent.contextMenu(screen.getByRole("rowheader",{name:"leg"}));
  act(open);
  assert.equal(read("Nodes to move"),"4");
  assert.ok(screen.getByText("Offset of leg"));
  fill("Offset Y","2.5");
  press("Cancel");
  assert.equal(app.calls.length,before);
  assert.equal(app.selected.length,0);
  assert.equal(read("Elements"),"5");
});
