import { test } from "node:test";
import assert from "node:assert/strict";
import { buildDrawing,commitDrawing,convertPoint,fieldsFor,runs,supports,type RouteDraft } from "./routeDraft.js";
import { cantilever,commands,fixture,record,testHost } from "./fixture.test.js";

const start={start_id:"from",start_x:"-.2",start_y:"2",start_z:"-0",start_unit:"m"};
const end={end_id:"to",end_x:"1",end_y:"2",end_z:"3",end_unit:"ft"};
const draft={id:"P1",kind:"pipe",local_y:"0 0 1",material:"alloy",section:"size",...start,...end};

test("a fresh point and an existing point yield only their own changes, in a single revision",async()=>{
  const model=cantilever([record("section","size"),record("material","alloy")]);
  const before=structuredClone(model);
  const {host,calls}=testHost();
  const fresh=await commitDrawing(host,model,draft);
  assert.equal(calls.length,1);
  assert.equal(calls[0].name,"apply_changes");
  assert.equal(calls[0].revision,4);
  assert.deepEqual(fresh.changes.map(c=>c.operation),["vertex","vertex","tube"]);
  assert.deepEqual(fresh.changes.map(c=>c.arguments.position),[7,8,9]);
  assert.deepEqual(calls[0].args.changes,fresh.changes);
  const [first,second,pipe]=fresh.changes;
  assert.deepEqual(first.arguments.values.z,{value:-0,unit:"m"});
  assert.deepEqual(second.arguments.values.z,{value:3,unit:"ft"});
  assert.deepEqual(pipe.arguments.values,{from_node:"from",to_node:"to",material:"alloy",section:"size",
    local_y_x:{value:0,unit:"1"},local_y_y:{value:0,unit:"1"},local_y_z:{value:1,unit:"1"}});
  const joined=buildDrawing(host,model,{...draft,start:"a",end:"b"});
  assert.equal(joined.changes.length,1);
  assert.equal(joined.changes[0].arguments.values.from_node,"a");
  assert.equal(joined.changes[0].arguments.values.to_node,"b");
  assert.deepEqual(model,before);
});

test("a fitting uses the catalogue's record discriminator, a support has one attachment and only explicit fields",()=>{
  const {host}=testHost();
  const view=cantilever();
  for (const kind of runs) {
    const form:RouteDraft={id:"new",kind,start:"a",end:"b"};
    if (["valve","flange"].includes(kind)) form.use_pipe_section="false";
    if (["pipe","expansion_joint"].includes(kind)) form.local_y="1,0,0";
    if (kind==="expansion_joint") form.replaces_span="previous";
    const {changes}=buildDrawing(host,view,form);
    assert.equal(changes.length,kind==="expansion_joint"?2:1);
    const target=changes.at(-1)!;
    assert.equal(target.operation,kind==="pipe"?"tube":"fit");
    assert.equal(target.arguments.record,kind==="pipe"?undefined:kind);
    assert.equal("carried" in target.arguments,false);
    assert.equal("material" in target.arguments.values,false);
    assert.equal("section" in target.arguments.values,false);
  }
  for (const kind of supports) {
    const built=buildDrawing(host,view,{kind,start:"a",restraints:"UX, UZ",id:"new"});
    assert.deepEqual(built.changes.map(c=>c.arguments.values),[{node:"a",family:kind,restraints:["UX","UZ"]}]);
  }
  assert.deepEqual(buildDrawing(host,view,{kind:"gap",id:"gap",start:"a",restraints:"UX",sense:"both",gap:"2 mm"})
    .changes[0].arguments.values.gap,{value:2,unit:"mm"});
});

test("no reused identity, invented units, non-finite point, incomplete orientation or ambiguous command",async()=>{
  const view=cantilever();
  const {host,calls}=testHost();
  const invalid:RouteDraft[]=[{id:"a"},{end_id:"P1"},{start_id:"to"},{start:"missing"},{start:"b",end:"b"},
    {start_unit:""},{end_y:""},{end_x:"NaN"},{end_x:"1e999"},{local_y:"0 0"},{local_y:""},{kind:"missing"},
    {kind:"valve",use_pipe_section:"guess"},{kind:"gap",gap:"2"},{kind:"gap",sense:"above"}];
  for (const patch of invalid) {
    await assert.rejects(commitDrawing(host,view,{...draft,...patch}));
  }
  const offered = new Map(commands);
  offered.set("extra",{operation:{action:"create",record:"node"}});
  assert.throws(()=>buildDrawing({...host,offered},view,draft),/creation command/);
  assert.deepEqual(calls,[]);
  const blank=fixture(new Map(),[]);
  assert.equal(buildDrawing(host,{...blank,document:{...blank.document,records:[]}},draft).changes[0].arguments.position,0);
  assert.equal(new Set(fieldsFor("expansion_joint").map(f=>f.key)).size,fieldsFor("expansion_joint").length);
});

test("a captured point requests the native unit conversion against the exact open revision",async()=>{
  const point={x:1,y:-.25,z:0};
  const {host}=testHost();
  const result=await convertPoint({...host,async send(name,raw,expected){
    assert.equal(name,"convert_quantities");
    assert.deepEqual(expected,{model:4});
    const items=JSON.parse(raw).items;
    return {items:items.map((q:{id:string;value:number})=>({id:q.id,status:"converted",value:q.value*1000,unit:"mm"}))};
  }},4,point,"mm");
  assert.deepEqual(result,{x:1000,y:-250,z:0});
  await assert.rejects(convertPoint({...host,send:async()=>({items:[]})},4,point,"mm"),/converted/);
});

test("the dash explicitly places no restrained axes and a true pressure tangent stays Boolean",()=>{
  const {host}=testHost();
  const view=cantilever();
  const placement=buildDrawing(host,view,{kind:"rest",start:"b",id:"new",restraints:"-"});
  assert.deepEqual(placement.changes[0].arguments.values.restraints,[]);
  const expansion=buildDrawing(host,view,{...draft,kind:"expansion_joint",start:"a",end:"b",
    replaces_span:"span",includes_pressure_dependent_tangent:"true"});
  assert.equal(expansion.changes[1].arguments.values.includes_pressure_dependent_tangent,true);
});

test("the joint sends all 21 independent work coefficients, mounting offsets and reference conditions",()=>{
  const {host}=testHost();
  const model=cantilever();
  const text={
    reference_state:"stress_free",motion_basis:"symmetric_midpoint_small_rotation_v1",joint_axes:"local",
    end_i_axes:"first",end_j_axes:"second",source_reference:"Mounting sketch",
    measurement_restraints:"Both ends supported",basis_transform_reference:"Model directions",
    temperature_applicability:"fixed_installed_parameters_v1",validity_statement:"Trial model",
    calibration:"constant_structural_elasticity_v1",installed_geometry:"2 m at installation",
    stiffness_representation:"scaled_work_coefficients_v1",stiffness_source_reference:"Trial stiffness",
    stiffness_measurement_restraints:"Restrained first end",stiffness_basis_transform_reference:"Joint axes",
    pressure_model:"unpressurized",hardware:"untied",
  };
  const measures:Record<string,{value:number;unit:string}>={
    installed_reference_temperature:{value:20,unit:"degC"},
    translation_scale:{value:1000,unit:"mm"},rotation_scale:{value:1,unit:"rad"},
  };
  for(const key of ["end_i_offset","end_j_offset","reference_translation","reference_rotation"]) {
    for(const direction of ["x","y","z"]) measures[key+"_"+direction]={value:0,unit:key==="reference_rotation"?"rad":"mm"};
  }
  const coefficients=[
    "tx_tx","tx_ty","tx_tz","tx_rx","tx_ry","tx_rz",
    "ty_ty","ty_tz","ty_rx","ty_ry","ty_rz","tz_tz","tz_rx","tz_ry","tz_rz",
    "rx_rx","rx_ry","rx_rz","ry_ry","ry_rz","rz_rz",
  ];
  for(const [i,key] of coefficients.entries()) {
    const [a,b]=key.split("_");
    measures["work_"+key]={value:a===b ? 1000+i : -i/4,unit:"N*m"};
  }
  const input=Object.fromEntries(Object.entries(measures).map(([key,q])=>[key,q.value+" "+q.unit]));
  const joint={...text,...input,id:"coupling",kind:"expansion_joint",start:"a",end:"b",local_y:"0 1 0",
    replaces_span:"original",includes_pressure_dependent_tangent:"false"};
  const {changes}=buildDrawing(host,model,joint);
  assert.deepEqual(changes.map(c=>c.id),["original","coupling"]);
  assert.deepEqual(changes[1].arguments.values,{
    ...changes[0].arguments.values,...text,...measures,includes_pressure_dependent_tangent:false,replaces_span:"original",
  });
  const form=fieldsFor(joint.kind);
  assert.deepEqual(form.filter(f=>f.form==="text").map(f=>f.key).sort(),Object.keys(text).sort());
  assert.deepEqual(form.filter(f=>f.form==="measure").map(f=>f.key).sort(),Object.keys(measures).sort());
  assert.deepEqual(form.filter(f=>f.form==="choice"),[
    {key:"includes_pressure_dependent_tangent",form:"choice",options:["true","false"]}]);
  assert.throws(()=>buildDrawing(host,model,{...joint,local_y:""}),{message:"Enter Local y."});
});

test("each fitting and support presents its own admissible fields and choice sets",()=>{
  const shapes=(kind:string)=>fieldsFor(kind).map(f=>[f.key,f.form,...f.options??[]].join(" ")).sort();
  const expected=(list:string[],text:string[],quantity:string[],choices:string[]=[])=>{
    const target=[...text.map(k=>k+" text"),...quantity.map(k=>k+" measure"),...choices].sort();
    for(const kind of list) assert.deepEqual(shapes(kind),target,kind);
  };
  expected(["anchor","guide","line_stop","pipe"],[],[]);
  expected(["bend"],["modifier_source","geometry_source"],
    ["radius","angle","flexibility_out_of_plane","flexibility_in_plane"]);
  expected(["tee","branch"],["branch_node","connection_type","geometry_source"],
    ["run_size","header_size","connection_angle"]);
  expected(["valve","flange","reducer","rigid"],["stiffness_behaviour_reference","geometry_source","modifier_source"],
    ["end_a_size","end_b_size","component_weight","stiffness_scale","rigid_body_length",
      "centre_of_gravity_x","centre_of_gravity_y","centre_of_gravity_z"]);
  const sense="sense choice positive negative both";
  expected(["rest"],[],[],[sense]);
  expected(["gap"],[],["gap"],[sense]);
  expected(["friction"],[],["friction_coefficient","reference_load"]);
  expected(["snubber"],[],["snubber_stiffness"],["snubber_response choice rigid elastic"]);
  const axis="stiffness_axis choice UX UY UZ";
  expected(["linear_spring"],[],["spring_stiffness"],[axis]);
  for(const kind of ["spring_hanger","variable_spring_hanger"]) {
    expected([kind],["source_reference"],["travel","installed_load","hot_load","cold_load","spring_stiffness"],
      ["hanger_type choice "+kind,axis]);
  }
  expected(["constant_effort_support"],["source_reference"],["constant_load","travel"],
    ["hanger_type choice constant_effort_support"]);
});

test("the failing field is identified and no partly built command reaches the session",async()=>{
  const {host,calls}=testHost();
  const model=cantilever();
  const bad:[RouteDraft,string][]=[
    [{id:"P1",start_id:"P1"},"This ID is in use: P1"],
    [{start:"unknown"},"No such node: unknown"],
    [{kind:"other"},"Choose a component or support."],
    [{start:"b",end:"b"},"Choose different end nodes."],
    [{end_unit:""},"Enter End unit."],
    [{start_x:"xx"},"Enter a finite number for start_x."],
    [{local_y:"0 1"},"Enter three components of local Y."],
    [{local_y:"0 ? 0"},"Enter a finite number for local Y."],
    [{kind:"valve",use_pipe_section:"x"},"Choose whether to use the pipe section."],
    [{kind:"gap",sense:"wrong"},"Choose Sense."],
    [{kind:"bend",radius:"20"},"Enter the value and unit for Radius."],
    [{kind:"bend",radius:"20 mm extra"},"Enter the value and unit for Radius."],
  ];
  for(const [delta,message] of bad) {
    await assert.rejects(commitDrawing(host,model,{...draft,...delta}),{message});
  }
  await assert.rejects(commitDrawing({...host,offered:new Map()},model,draft),
    {message:"Cannot identify a creation command for node."});
  assert.deepEqual(calls,[]);
  for(const kind of ["flange","valve"]) {
    for(const use of ["true","false"]) {
      const plan=buildDrawing(host,model,{...draft,kind,use_pipe_section:use});
      assert.equal(plan.changes.at(-1)!.arguments.values.use_pipe_section,use==="true");
    }
  }
});
