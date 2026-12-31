import { observeDrawing } from "./observation.mjs";
import test from "node:test";
import assert from "node:assert/strict";
import { rack, workload } from "./rack.mjs";
import { chooseDrawing, drawingGroups, inspectDrawing, verifyInventory, verifyReading, verifyWitnesses } from "./drawing.mjs";
import { modelReadings } from "./audit.mjs";

const request = rack("HEAD");
const declaration = kind => request.kinds.find(d => d.kind === kind);
const bend = declaration("curved_bend_macro_element_review");
const basis = {ref_type:"load_case",ref_id:"a"};
const name = "load_case:a";

function descriptor(d, basis, count) {
  const {kind,label:quantity,place,axes,section,sign,combine} = d;
  return {basis,kind,quantity,units:structuredClone(d.units),place,axes,section,sign,combine,count};
}

test("the native inventory includes each expected kind exactly once on the correct basis", () => {
  const expected = request.cases.map(item => ({id:item.id, ...workload(request,item,item.modulus ? 2 : 1)}));
  const quantities = [descriptor(bend,null,request.count.bends)];
  for (const item of expected) {
    for (const [kind,n] of Object.entries(item.required)) {
      quantities.push(descriptor(declaration(kind),{ref_type:"load_case",ref_id:item.id},n));
    }
  }
  verifyInventory(request,expected,quantities);
  for (const damage of [q => q.shift(), q => q.pop(), q => q.push(q[0]), q => {q[0].basis = basis;},
    q => {q[1].basis = null;}, q => {q[2].count++;}, q => {q[3].axes = "wrong";},
    q => {q[4].sign = "wrong";}, q => {q[5].combine = "wrong";}, q => {q[6].section = "wrong";}]) {
    const copy = structuredClone(quantities);
    damage(copy);
    assert.throws(() => verifyInventory(request,expected,copy), /solved quantit/);
  }
});

test("each unit of a mixed quantity must retain its declared dimension and family", () => {
  const support = declaration("support_reaction_component_v2");
  const expected = [{id:"a", required:{[support.kind]:6}}];
  const model = descriptor(bend,null,request.count.bends);
  const check = units => verifyInventory(request,expected,[model,{...descriptor(support,basis,6),units}]);
  const force = {dimension:"force",family:"reaction"};
  const moment = {dimension:"moment",family:"reaction"};
  check({"N*m":moment,N:force});
  for (const units of [undefined, null, {}, {N:force}, {"N*m":moment}, {N:moment,"N*m":force},
    {N:force,"N*m":force}, {N:force,"N*m":{family:"reaction"}}, {N:force,"N*m":{...moment,family:"other"}},
    {N:force,"N*m":moment,kN:force}]) {
    assert.throws(() => check(units), /unit/);
  }
});

function entry(kind, ordinal, unit, component, location, section, value = -2) {
  const metadata = {component,location,coordinate_system:"global",basis:section ? "x; section_basis=" + section : ""};
  return {ordinal, shown:value.toFixed(5) + " " + unit,
    row:{kind,id:"row-" + ordinal,entity_ref:"support-a",basis_ref:basis,metadata,unit,value}};
}

function reading(d, source, label = name) {
  const meta = source.row.metadata;
  const physical = [d.units[source.row.unit].dimension,meta.coordinate_system,meta.component,meta.basis.split("section_basis=")[1]]
    .filter(Boolean).join(" · ").replaceAll("_"," ");
  return {solve:"fresh",case:name,physical,sign:d.sign,ordinal:String(source.ordinal),id:source.row.id,entity:source.row.entity_ref,kind:d.kind,place:d.place,
    selection:label === "Model input" ? "model:" + d.kind : d.kind,
    heading:d.label + " · " + label, value:source.shown,location:source.row.metadata?.location,
    scale:d.place !== "case", drawn:{revision:2,sequence:11,at:100,grid:true,labels:true,colours:d.place === "case" ? 0 : 1}};
}

test("separate force, moment, physical component, section, station and surface choices", async () => {
  const support = declaration("support_reaction_component_v2");
  const components = ["Fx","Fy","Fz","Mx","My","Mz"].map((c,i) =>
    entry(support.kind,i,i < 3 ? "N" : "N*m",c,"node"));
  const observations = await inspectDrawing(support,name,components,{},async (kind,choice,needed) => {
    assert.equal(kind,support.kind);
    assert.deepEqual(needed,["dimension","component"]);
    const sample = components.find(x => x.row.metadata.component === choice.component);
    assert.equal(choice.unit,sample.row.unit);
    return reading(support,sample);
  });
  assert.equal(observations.length,6);
  for (const group of drawingGroups(support,components)) {
    const sample = group.entries[0];
    const physical = group.choice.unit === "N" ? "force" : "moment";
    const other = physical === "force" ? "moment" : "force";
    const actual = reading(support,sample);
    assert.equal(actual.physical,physical + " · global · " + group.choice.component);
    const check = text => verifyReading(support,name,group,{...actual,physical:text},{});
    check(actual.physical);
    assert.throws(() => check(actual.physical.replace(physical + " · ","")), /Wrong drawing/);
    assert.throws(() => check(actual.physical.replace(physical,other)), /Wrong drawing/);
    assert.throws(() => verifyReading(support,name,{...group,choice:{...group.choice,dimension:other}},
      {...actual,physical:actual.physical.replace(physical,other)},{}), /Wrong drawing/);
  }
  const stress = declaration("pipe_lame_hoop_stress_v2");
  const rows = [];
  for (const component of ["lame_inner_hoop_stress","lame_outer_hoop_stress"]) {
    for (const section of ["nominal_section","reduced_section"]) {
      for (const station of ["end_i","end_j"]) rows.push(entry(stress.kind,rows.length,"Pa",component,station,section));
    }
  }
  const groups = drawingGroups(stress,rows);
  assert.equal(groups.length,12);
  assert.equal(groups.filter(g => g.aggregate).length,4);
  for (const group of groups) {
    assert.equal(group.entries.length,group.aggregate ? 2 : 1);
    const other = rows.find(row => !group.entries.includes(row));
    assert.throws(() => verifyReading(stress,name,group,reading(stress,other),{}));
  }
  rows[0].row.metadata.basis = "";
  assert.throws(() => drawingGroups(stress,rows), /section/);
});

test("the drawing shows the signed native value and the correct state for each family", () => {
  const d = declaration("nonlinear_support_active_set_state_code");
  const entries = ["ux","uy","uz"].map((axis,i) => entry(d.kind,i,"state_code","code",axis,null,i === 0 ? 3 : 0));
  const groups = drawingGroups(d,entries);
  assert.deepEqual(groups.map(g => g.choice.axis), ["ux","uy","uz"]);
  for (const [index,family,state] of [[0,"friction","Sliding"],[1,"rest","Lifted off"],[2,"gap","Open"]]) {
    const check = observation => verifyReading(d,name,groups[index],observation,{"support-a":family});
    const actual = {...reading(d,entries[index]), state};
    check(actual);
    for (const field of ["ordinal","id","value","state","entity","location","heading","place","kind","physical","sign","selection"]) {
      assert.throws(() => check({...actual,[field]:"other"}), /Wrong drawing/);
    }
  }
});

test("model input is unqualified, tied to its bend member and separate from case-only facts", async () => {
  const original = {component:"component:1:b",member:"b",value:5};
  const raw = entry(bend.kind,20,"unitless","flexibility","b",null,5);
  delete raw.row.basis_ref;
  raw.row.entity_ref = original.component;
  const item = {ordinal:20,value:5,sign:bend.sign,cells:[bend.label,original.component,"unstated","b","global",
    "flexibility","5.00000","unitless","5 unitless",bend.kind,raw.row.id]};
  const page = row => ({offset:0,total:1,rows:[row]});
  const rows = modelReadings(bend,[original],page(raw),page(item));
  const modelInput = await inspectDrawing(bend,"Model input",rows,{},async (kind,choice) => {
    assert.equal(choice.station,"");
    return {...reading(bend,rows[0],"Model input"),member:"b"};
  });
  const fact = declaration("linear_solver_mode_basis");
  const value = entry(fact.kind,21,"mode_code","mode","a",null,1);
  const group = drawingGroups(fact,[value])[0];
  const actual = reading(fact,value);
  assert.throws(() => verifyReading(fact,name,group,{...actual,scale:true},{}));
  for (const patch of [{colours:1}, {colours:undefined}, {labels:false}, {grid:false}]) {
    assert.throws(() => verifyReading(fact,name,group,{...actual,drawn:{...actual.drawn,...patch}},{}),/Wrong drawing/);
  }
  const witnesses = {[fact.kind]:[verifyReading(fact,name,group,actual,{})]};
  const report = {display:{job:"fresh"},cases:[{modelInput,witnesses}]};
  const verify = record => verifyWitnesses(record,{...request,count:{bends:1}},[{id:"a",required:{[fact.kind]:1}}]);
  verify(report);
  for (const damage of [r => {r.cases[0].modelInput[0].reading.member = "c";}, r => {r.cases[0].modelInput[0].count++;},
    r => {r.cases[0].modelInput[0].reading.case = "load_case:b";}, r => {r.cases[0].modelInput[0].reading.solve = "old";},
    r => {r.cases[0].witnesses = {};}, r => {r.cases[0].modelInput[0].choice.station = "b";}]) {
    const copy = structuredClone(report);
    damage(copy);
    assert.throws(() => verify(copy));
  }
  for (const change of [r => {r.row.basis_ref = basis;}, r => {r.row.metadata.location = "other";},
    r => {r.row.entity_ref = "other";}, r => {r.ordinal++;}, r => {r.row.value++;}]) {
    const changed = structuredClone(raw);
    change(changed);
    assert.throws(() => modelReadings(bend,[original],page(changed),page(item)), /bend/);
  }
});

test("dependent selectors handle omitted singletons and reject stale or missing split controls", async () => {
  const kind = "support_reaction_component_v2";
  const entries = ["Fx","Fy","Mx","My"].map((c,i) => entry(kind,i,i < 2 ? "N" : "N*m",c,"node"));
  const d = declaration(kind);
  const choice = drawingGroups(d,entries)[3].choice;
  for (const separate of [true,false]) {
    const selected = new Map([["Colour by", ""], ["Colour component","Fx"],
      [separate ? "Colour dimension" : "Colour unit",separate ? "force" : "N"]]);
    const select = label => selected.has(label) ? {value:selected.get(label)} : undefined;
    const change = async (label, target) => {
      if (!selected.has(label)) throw Error("Missing " + label);
      if (selected.has("Colour component") && (label === "Colour dimension" || label === "Colour unit")) {
        selected.set("Colour component","Mx");
      }
      selected.set(label,target);
    };
    const run = paint => chooseDrawing(kind,choice,["dimension","component"],select,change,paint);
    if (!separate) {
      await assert.rejects(run(async () => {}), /Missing Colour dimension/);
      continue;
    }
    await run(async () => {});
    assert.equal(selected.get("Colour component"),"My");
    assert.equal(selected.get("Colour dimension"),"moment");
    await assert.rejects(run(async () => selected.set("Colour dimension","force")), /Lost dimension/);
    await assert.rejects(run(async () => selected.set("Colour component","Fx")), /Lost component/);
    selected.delete("Colour component");
    await assert.rejects(run(async () => {}), /Missing Colour component/);
  }
});

test("an aggregate must cover all its own stations without adding to the row count", async () => {
  const d = declaration("element_global_end_force_v1");
  const entries = ["end_i","end_j"].map((station,i) => entry(d.kind,i,"N","Fx",station));
  const choices = await inspectDrawing(d,name,entries,{},async (kind,choice,needed) => {
    assert.deepEqual(needed,["station"]);
    const meaning=choice.station === "end_j" ? "End j" : choice.station === "end_i" ? "End i" : "peak at each place";
    return {...reading(d,choice.station === "end_j" ? entries[1] : entries[0]),
      key:"Absolute values on the original geometry · " + meaning};
  });
  assert.deepEqual(choices.map(c => [c.choice.station,c.count]), [["end_i",1],["end_j",1],["",2]]);
  const model = entry(bend.kind,3,"unitless","flexibility","member",null,5);
  delete model.row.basis_ref;
  const modelInput = await inspectDrawing(bend,"Model input",[model],{},async () =>
    ({...reading(bend,model,"Model input"),member:"member"}));
  const verify = rows => verifyWitnesses({display:{job:"fresh"},cases:[{modelInput,witnesses:{[d.kind]:rows}}]},
    {...request,count:{bends:1}},[{id:"a",required:{[d.kind]:2}}]);
  verify(choices);
  for (const [i,j] of [[0,1],[1,2],[2,0]]) {
    const wrong = structuredClone(choices);
    wrong[i].reading.key = choices[j].reading.key;
    assert.throws(() => verify(wrong), /Wrong drawing/);
  }
  const wrong = structuredClone(choices);
  wrong[0].reading.selection = "model:" + d.kind;
  assert.throws(() => verify(wrong), /Wrong drawing/);
  assert.throws(() => verify(choices.slice(0,2)), /station coverage/);
  assert.throws(() => verify([...choices,choices[0]]), /group/);
  const mixed = structuredClone(choices);
  mixed[2].count = 1;
  assert.throws(() => verify(mixed), /station coverage/);
});

test("a case reading requires a cleared view, and a spatial result requires submitted colours", () => {
  const resource = {options:{onAfterMainFrame() {}}, renderer:{}, contextSnapshot:{generation:1},
    submissionSequence:1, gridVisible:true, overlayLabelUpdater() {}, resultColours:null};
  const drawing = {current:{resource,index:{revision:2}}};
  const surface = {parentElement:{"__reactFiber$trial":{memoizedProps:{drawing}}}};
  resource.renderer.domElement = surface;
  const observed = observeDrawing(surface);
  const submit = () => resource.options.onAfterMainFrame(resource,100,++resource.submissionSequence,{});
  try {
    resource.resultColours = new Map([["node",1]]);
    submit();
    assert.equal(observed.result(1).colours,1);
    assert.equal(observed.result(1,true),null);
    resource.resultColours = null;
    assert.equal(observed.result(1,true),null);
    submit();
    assert.equal(observed.result(2),null);
    assert.equal(observed.result(2,true).colours,0);
    assert.equal(observed.result(3,true),null);
    resource.resultColours = new Map();
    submit();
    assert.equal(observed.result(2,true),null);
    assert.equal(observed.result(2),null);
  } finally {
    observed.close();
  }
});
