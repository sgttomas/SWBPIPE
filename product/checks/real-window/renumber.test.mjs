import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { checkHistory, checkModel, verifyRenumberWindow } from "./renumber.mjs";

test("a neighbouring window launch cannot substitute for renumber", () => {
  const file="steps/DEL-10-05/keep-unanswered.json";
  const launches=[{file,failures:[],actions:[]}];
  assert.throws(()=>verifyRenumberWindow({window:"product",launches,steps:[]}),/renumber launch/);
});

test("the initial coordinates and the document hash must both match the entered fixture", () => {
  const source={author:"person",pending:false,origin:{kind:"entered"}};
  const quantity=(value,unit)=>({value,unit});
  function row(kind,id,values,notes={}) {
    const fields={};
    for (const [key,value] of Object.entries(values)) {
      fields[key]={entered:{value,source:notes[key] ? {...source,note:notes[key]} : source}};
    }
    return {kind,id,fields,source};
  }
  const node=(id,x,number,notes,extra)=>row("node",id,{
    x:quantity(x,"m"),y:quantity(0,"m"),z:quantity(0,"m"),number,...extra,
  },notes);
  const pipe=id=>row("pipe",id,{
    from_node:id[0],to_node:id[1],material:"M",section:"S",
    local_y_x:quantity(0,"1"),local_y_y:quantity(1,"1"),local_y_z:quantity(0,"1"),
  });
  const records=[
    row("material","M",{constitutive_basis:"homogeneous_isotropic_E_nu_v1",elastic_modulus:quantity(200,"GPa"),
      poisson_ratio:quantity(0.3,"1")}),
    row("section","S",{outside_diameter:quantity(200,"mm"),wall_thickness:quantity(10,"mm"),corrosion_allowance:quantity(0,"mm")}),
    node("c",4,"40"),node("a",0,"20",{y:"Survey a",number:"Previous drawing"}),
    node("spare",8,"30"),node("b",2,"10",{y:"Survey b"},{name:"Junction"}),pipe("bc"),pipe("ab"),
  ];
  const document={schema_version:"1.0.0",project:row("project","project",{}),records};
  const opening={revision:2,document,state:"edb7a2d2c27d9de2edd621bdb366ef6841eeb5c24a271342634a609a956314e2"};
  checkModel("opening",opening);
  assert.throws(()=>checkModel("opening",{...opening,state:"0".repeat(64)}),/opening state/);
  records[2].fields.x.entered.value.value=999;
  assert.throws(()=>checkModel("opening",opening),/opening document/);
});

test("restoring the panel step keeps it undone through the entire tool edit", () => {
  const {setup,steps}=JSON.parse(readFileSync(new URL("./steps/DEL-05-04/renumber.json",import.meta.url)));
  const {operation}=steps.find(s=>s.id==="tool-preview").call.arguments.arguments.changes[0];
  const common={documents:{model:true,pack:false},author:"person",scope:null};
  const fixture={...common,request:"fixture",step:1,applied:true,
    changes:setup.map(({id,operation,arguments:{target}})=>({id,operation,target}))};
  const change=id=>({id,operation,target:"a",values:{range:["a","b","c"],first:"10",step:"10"}});
  for (const [phase,model] of [["panel-restore",6],["tool",7],["tool-undo",8],["tool-redo",9]]) {
    const panel={...common,request:"window",step:2,applied:false,changes:[change("entry-0")]};
    const history={model,pack:1,steps:[fixture,panel]};
    if (model>6) history.steps.push({...common,author:"assistant",request:"number-tool-apply",step:3,
      scope:{session:"window",sequence:13},applied:model!==8,changes:[change("tool-apply")]});
    const id=phase+"-history";
    checkHistory(id,history,13);
    panel.applied=true;
    assert.throws(()=>checkHistory(id,history,13),new RegExp(id));
  }
});
