import {example,model,node,pipe,trial,assert,fill,press,ready,render,screen,read,properties,cell,waitFor,q} from "./test/actions.js";
import {RunSheet} from "./RunSheet.js";
import {buildRunSheetBatch,commitRow,support} from "./runSheetBatch.js";
import {proposed} from "./test/trial.js";
import {componentFields,supportKinds,supportFields} from "./runSheetComponents.js";

example("the section choice remains the person's even above a matching pipe",async()=>{
  const sheet=model([...properties,node("base"),node("joint"),pipe("row","base","joint")]);
  const {host}=trial(sheet);
  const common={...proposed,from:"joint",rigid_body_length:"1.4 m",component_weight:"50 N",centre_of_gravity_x:"-1.3 mm",
    centre_of_gravity_y:"0 in",centre_of_gravity_z:"0 mm",end_a_size:"4 in",end_b_size:"5 in",
    stiffness_behaviour_reference:"Rigid test",geometry_source:"Measured"};
  for(const kind of ["valve","flange"]) {
    const input={...common,kind};
    await assert.rejects(buildRunSheetBatch(host,sheet,input),/whether to use a pipe section/);
    await assert.rejects(buildRunSheetBatch(host,sheet,{...input,section:"",use_pipe_section:"Use section"}),/Choose the pipe section/);
    for(const decision of ["Use section","Without section"]) {
      const draft={...input,use_pipe_section:decision};
      const {changes}=await buildRunSheetBatch(host,sheet,draft);
      const part=changes[1].arguments;
      assert.equal(part.record,kind);
      assert.equal(part.values.use_pipe_section,decision==="Use section");
      assert.equal(part.values.section,decision==="Use section"?"S":undefined);
      assert.deepEqual(part.values.rigid_body_length,q(1.4,"m"));
      assert.deepEqual(part.values.component_weight,q(50,"N"));
      assert.deepEqual(part.values.centre_of_gravity_x,q(-1.3,"mm"));
      assert.equal(part.values.stiffness_behaviour_reference,"Rigid test");
    }
  }
  const t=trial(sheet);
  render(<RunSheet {...t.props}/>);
  await ready();press("Add row");fill("Element kind","valve");
  assert.deepEqual([...(cell("Pipe section") as HTMLSelectElement).options].map(option=>option.label),
    ["Choose…","Use section","Without section"]);
  assert.ok(screen.queryByLabelText("Section")===null);
  fill("Pipe section","Use section");
  assert.equal(read("Section source"),"Carried from row");
  fill("Pipe section","Without section");
  assert.ok(screen.queryByLabelText("Section")===null);
  fill("Element kind","expansion_joint");
  assert.equal(cell("Replaced pipe ID").name,"span");
  assert.ok(cell("Work tx / tx"));
  assert.ok(cell("Work rz / rz"));
});

example("every row kind uses the registered element command with explicit fields and joint span",async()=>{
  const {host}=trial();
  const data=model(properties);
  for(const kind of ["pipe","tee","branch","rigid","flange","valve","reducer","expansion_joint","bend"]) {
    const input:Record<string,string>={...proposed,kind,span:"replace",name:"Elem 4",use_pipe_section:"Use section"};
    for(const item of componentFields(kind))input[item.key]=item.quantity?"1 m":item.choices?"false":"Example";
    const plan=await buildRunSheetBatch(host,data,input);
    const element=plan.changes.at(-1)!;
    assert.equal(element.arguments.record,kind==="pipe"?undefined:kind);
    assert.equal(element.arguments.values.name,"Elem 4");
    assert.equal(element.arguments.values.from_node,"root");
    assert.equal(element.arguments.values.to_node,"tip");
    if(kind==="expansion_joint") {
      assert.equal(plan.changes[2].arguments.target,"replace");
      assert.equal(element.arguments.values.replaces_span,"replace");
      assert.equal(element.arguments.values.includes_pressure_dependent_tangent,false);
      assert.equal(Object.keys(element.arguments.values).filter(k=>k.startsWith("work_")).length,21);
    }
  }
});

example("changing the hanger family cannot submit a choice the control no longer shows",async()=>{
  const t=trial(model([node("a")]));
  render(<RunSheet {...t.props}/>);
  await ready();
  press("Add support");
  fill("Support node","a");
  fill("Restraints","-");
  fill("Support kind","variable_spring_hanger");
  fill("Hanger type","variable_spring_hanger");
  fill("Travel","15 mm");
  fill("Support kind","constant_effort_support");
  assert.equal(cell("Hanger type").value,"");
  assert.equal(cell("Travel").value,"15 mm");
  press("Place support");
  await ready();
  const {values}=JSON.parse(t.calls.at(-1)!.source).changes[0].arguments;
  assert.deepEqual(values,{node:"a",restraints:[],family:"constant_effort_support",travel:q(15,"mm")});
});

example("support placement addresses the selected node with only explicit restraints and hardware",async()=>{
  const sheet=model([node("chosen")]);
  const t=trial(sheet);
  render(<RunSheet {...t.props} selected={{kind:"node",id:"chosen"}}/>);
  await ready();press("Add support");
  assert.equal(cell("Support node").value,"chosen");
  assert.equal(read("Support node source"),"Offered");
  assert.equal(cell("Support kind").value,"");
  assert.equal(cell("Restraints").value,"");
  fill("Support kind","anchor");
  fill("Restraints","*");
  fill("Support ID","root");
  fill("Support label","Fixed point");
  press("Place support");
  await waitFor(()=>assert.equal(t.selected.length,1));
  assert.deepEqual(t.selected,[{kind:"support",id:"root"}]);
  assert.deepEqual(JSON.parse(t.calls.at(-1)!.source),{changes:[{id:"root",operation:"restrain",arguments:{
    target:"root",position:1,values:{node:"chosen",family:"anchor",name:"Fixed point",restraints:["UX","UY","UZ","RX","RY","RZ"]}}}]});
  for(const family of supportKinds.keys()) {
    const input:Record<string,string>={family,id:"held",node:"chosen",restraints:family==="variable_spring_hanger"?"-":"UY, UZ"};
    for(const spec of supportFields(family)) input[spec.key]=spec.quantity?"1 kN":"explicit";
    const values=support(t.host,sheet,input).changes[0].arguments.values;
    assert.equal(values.family,family);
    assert.deepEqual(values.restraints,family==="variable_spring_hanger"?[]:["UY","UZ"]);
    for(const spec of supportFields(family))assert.ok(spec.key in values);
  }
  await assert.rejects(commitRow(t.host,sheet,{node:"chosen",family:"unknown",id:"test"},true),/Unknown support/);
});
