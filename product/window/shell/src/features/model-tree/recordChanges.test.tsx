import {act,assert,click,input,row,screen,test,trial,type} from "./trial.js";

test("create only the explicit section and material properties at the end of the current document",async()=>{
  const t=await trial([row("node","a")]);
  type("New record","section");
  type("Section ID","size");
  type("Outside diameter","100");
  type("Outside diameter unit","mm");
  type("Wall thickness",".2");
  click("Create section");
  assert.equal(t.edits.length,0);
  type("Wall thickness unit","in");
  await act(async()=>{click("Create section");});
  assert.deepEqual(t.edits[0].args,{target:"size",position:1,values:{
    outside_diameter:{value:100,unit:"mm"},wall_thickness:{value:.2,unit:"in"},
  }});
  assert.equal(t.edits[0].name,"add_section");
  assert.equal(t.edits[0].expected.model,4);
  await t.publish([row("node","a"),row("section","size")]);
  type("New record","material");
  type("Material ID","alloy");
  type("Elastic properties","poisson_ratio");
  type("Elastic modulus","200");
  type("Elastic modulus unit","GPa");
  assert.equal(input("Poisson ratio unit").value,"");
  type("Poisson ratio",".3000000000000000001");
  type("Poisson ratio unit","1");
  await act(async()=>{click("Create material");});
  assert.match(t.edits[1].source,/0.3000000000000000001/);
  assert.equal(t.edits[1].name,"add_material");
  assert.equal(t.edits[1].expected.model,5);
  assert.deepEqual(t.edits[1].args,{target:"alloy",position:2,values:{
    elastic_modulus:{value:200,unit:"GPa"},poisson_ratio:{value:.3,unit:"1"},
    constitutive_basis:"homogeneous_isotropic_E_nu_v1",
  }});
});

test("direct removal uses each declared kind, with undo and redo left to native history",async()=>{
  const records=["support","node","pipe","valve"].map(kind=>row(kind,kind+"1"));
  const t=await trial(records);
  for (const record of records) {
    click("Select "+record.kind+" "+record.id);
    await act(async()=>{click("Delete "+record.kind+" "+record.id);});
    screen.getByText(record.kind+"1");
  }
  assert.deepEqual(t.edits.map(e=>[e.name,e.args]),[
    ["remove_support",{target:"support1"}],["remove_node",{target:"node1"}],
    ["remove_pipe",{target:"pipe1"}],["remove_component",{target:"valve1",record:"valve"}],
  ]);
  await t.publish(records.slice(0,-1));
  assert.equal(screen.queryByText("valve1"),null);
  await act(async()=>{click("Undo");});
  await t.publish(records);
  screen.getByText("valve1");
  await act(async()=>{click("Redo");});
  await t.publish(records.slice(0,-1));
  assert.equal(screen.queryByText("valve1"),null);
});
