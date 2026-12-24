import assert from "node:assert/strict";
import {test} from "node:test";

const person = {author:"person",pending:false,origin:{kind:"entered"}};
const assistant = {author:"assistant",pending:true,origin:{kind:"entered_by_assistant"}};
const q = (value,unit) => ({value,unit});
const axes = ["x","y","z"];
const amount = text => {
  const [value,unit,...rest] = text.split(" ");
  assert.ok(unit && !rest.length && Number.isFinite(Number(value)),text);
  return q(Number(value),unit);
};

export const elements = new Map([
  ["Straight pipe","pipe"],["Bend","bend"],["Tee","tee"],["Branch","branch"],["Reducer","reducer"],
  ["Valve","valve"],["Flange","flange"],["Rigid element","rigid"],["Expansion joint","expansion_joint"],
]);
export const supports = new Map([
  ["Anchor","anchor"],["Guide","guide"],["Line stop","line_stop"],["Rest with lift-off","rest"],
  ["Gap","gap"],["Friction support","friction"],["Linear spring","linear_spring"],
  ["Variable spring","variable_spring_hanger"],["Constant-effort hanger","constant_effort_support"],["Snubber","snubber"],
]);

const quantity = {
  "Bend radius":"radius","Bend angle":"angle","In-plane flexibility":"flexibility_in_plane",
  "Out-of-plane flexibility":"flexibility_out_of_plane","Connection angle":"connection_angle",
  "Header size":"header_size","Run size":"run_size","Body length":"rigid_body_length",
  "End A size":"end_a_size","End B size":"end_b_size",Weight:"component_weight",
  "Installed temperature":"installed_reference_temperature","Translation scale":"translation_scale",
  "Rotation scale":"rotation_scale",Clearance:"gap","Friction coefficient":"friction_coefficient",
  "Normal load":"reference_load","Spring stiffness":"spring_stiffness","Installed load":"installed_load",
  "Cold load":"cold_load","Hot load":"hot_load",Travel:"travel","Constant load":"constant_load",
  "Elastic stiffness":"snubber_stiffness",
};
for (const axis of axes) {
  for (const [label,key] of Object.entries({"COG":"centre_of_gravity","Start offset":"end_i_offset",
    "End offset":"end_j_offset","Reference translation":"reference_translation","Reference rotation":"reference_rotation"})) {
    quantity[label+" "+axis.toUpperCase()] = key+"_"+axis;
  }
}
const coordinates = ["tx","ty","tz","rx","ry","rz"];
for (const [i,x] of coordinates.entries()) {
  for (const y of coordinates.slice(i)) quantity["Work "+x+" / "+y] = "work_"+x+"_"+y;
}
const text = {
  "Element label":"name","Support label":"name","Geometry source":"geometry_source","Flexibility source":"modifier_source",
  "Branch node":"branch_node","Connection type":"connection_type","Stiffness behaviour reference":"stiffness_behaviour_reference",
  "Replaced pipe ID":"replaces_span","Motion basis":"motion_basis","Reference state":"reference_state",
  "Start axes ID":"end_i_axes","End axes ID":"end_j_axes","Joint axes ID":"joint_axes","Joint source":"source_reference",
  "Measurement restraints":"measurement_restraints","Basis transform reference":"basis_transform_reference",
  "Validity statement":"validity_statement","Temperature applicability":"temperature_applicability",
  Calibration:"calibration","Installed geometry":"installed_geometry","Stiffness representation":"stiffness_representation",
  "Stiffness source":"stiffness_source_reference","Stiffness measurement restraints":"stiffness_measurement_restraints",
  "Stiffness basis transform":"stiffness_basis_transform_reference","Pressure model":"pressure_model",Hardware:"hardware",
  Sense:"sense","Stiffness axis":"stiffness_axis","Hanger type":"hanger_type","Support source":"source_reference",
  Response:"snubber_response",
};

function record(kind,id,values,source=person) {
  assert.ok(kind && id);
  const fields = {};
  for (const [key,value] of Object.entries(values)) fields[key] = {entered:{source,value}};
  return {kind,id,source,fields};
}
export const field = (row,key) => row.fields[key]?.entered?.value;
const show = v => typeof v==="object" ? v.value+" "+v.unit : String(v);

export function assistantRecord(step) {
  const {target,values} = step.call.arguments.arguments;
  const kind = step.id==="assistant-source" ? "pipe" : "operating_values";
  return record(kind,target,values,assistant);
}

function componentData(typed) {
  const result={};
  for (const [label,value] of Object.entries(typed)) {
    if (Object.hasOwn(quantity,label)) result[quantity[label]]=amount(value);
    if (Object.hasOwn(text,label)) result[text[label]]=value;
  }
  if ("Pressure-dependent tangent" in typed) result.includes_pressure_dependent_tangent=typed["Pressure-dependent tangent"]==="true";
  if ("Pipe section" in typed) result.use_pipe_section=typed["Pipe section"]==="Use section";
  return result;
}

const common = {Material:"material",Section:"section","Installation temperature":"installation_temperature",
  "Wind exposure":"exposed_to_wind","Insulation thickness":"insulation_thickness","Insulation density":"insulation_density",
  "Lining thickness":"lining_thickness","Lining density":"lining_density","Coating thickness":"coating_thickness",
  "Coating density":"coating_density"};
const operating = {Temperature:"temperature","Gauge pressure":"pressure",Contents:"contents_name","Contents density":"contents_density"};
const choice = text => text==="" || text==="Choose…" ? undefined : text;

function applyCell(label,key,typed,form,source,target) {
  const shown=choice(form[label]);
  const mark=form[label+" source"];
  if (Object.hasOwn(typed,label)) {
    assert.equal(mark,shown===undefined ? "Cleared" : "Entered",label);
    if (shown===undefined) return;
    const value = ["material","section","contents_name"].includes(key) ? shown :
      key==="exposed_to_wind" ? shown==="true" : amount(shown);
    target.fields[key]={entered:{value,source:person}};
    return;
  }
  const prior=source?.fields[key]?.entered;
  if (!prior) {
    assert.equal(shown,undefined,"Unexpected offer for "+label);
    return;
  }
  assert.equal(shown,show(prior.value),label);
  assert.equal(mark,"Carried from "+source.id+(prior.source.pending ? " · assistant, pending" : ""),label);
  const from = {author:"person",pending:false,origin:{kind:"carried",record:source.id,field:key}};
  target.fields[key]={entered:{value:prior.value,source:from}};
}

function predecessor(records,node) {
  const members=records.filter(r=>[...elements.values()].includes(r.kind) &&
    !records.some(joint=>joint.kind==="expansion_joint" && field(joint,"replaces_span")===r.id));
  return members.find(r=>field(r,"to_node")===node) ??
    members.find(r=>["from_node","run_node","branch_node"].some(f=>field(r,f)===node));
}

function metres(form,prefix) {
  const multiplier = {m:1,mm:0.001,in:0.0254,ft:0.3048}[form[prefix+" unit"]];
  assert.ok(multiplier,prefix);
  return Object.fromEntries(axes.map(axis=>{
    const raw=form[prefix+" "+axis.toUpperCase()];
    assert.ok(raw && Number.isFinite(Number(raw)),axis);
    return [axis,q(Number(raw)*multiplier,"m")];
  }));
}

export function entered(typed,form,records,placement) {
  for (const [name,value] of Object.entries(typed)) assert.equal(form[name],value,name);
  const supplied=componentData(typed);
  if (placement) {
    const axes=typed.Restraints;
    const family=supports.get(typed["Support kind"]);
    assert.ok(family,typed["Support kind"]);
    return [record("support",typed["Support ID"],{
      ...supplied,node:typed["Support node"],family,
      restraints:axes==="*" ? ["UX","UY","UZ","RX","RY","RZ"] : axes==="-" ? [] : axes.split(" "),
    })];
  }
  const id=typed["Element ID"], kind=elements.get(typed["Element kind"]);
  const from=typed["From node"] ?? typed["Start node ID"], to=typed["End node ID"];
  const added=[];
  if (!typed["From node"]) added.push(record("node",from,metres(typed,"Start")));
  const start=[...records,...added].find(r=>r.kind==="node" && r.id===from);
  assert.ok(start,"Missing start node "+from);
  const end=metres(typed,"Offset");
  for (const axis of axes) {
    const at=field(start,axis);
    assert.equal(at.unit,"m",axis);
    end[axis].value+=at.value;
  }
  assert.equal(form["End number source"],"End number" in typed ? "Entered" : "Offered");
  assert.ok(form["End number"]);
  added.push(record("node",to,{...end,number:form["End number"]}));
  const local=typed["Local Y"].split(" ").map(Number);
  const member=record(kind,id,{from_node:from,to_node:to,...supplied,
    local_y_x:q(local[0],"1"),local_y_y:q(local[1],"1"),local_y_z:q(local[2],"1")});
  const previous=predecessor(records,from);
  for (const [label,key] of Object.entries(common)) {
    if (label==="Section" && supplied.use_pipe_section===false) {
      assert.equal(form.Section,undefined);
      continue;
    }
    applyCell(label,key,typed,form,previous,member);
  }
  if (kind==="expansion_joint") {
    const span=record("pipe",typed["Replaced pipe ID"],{});
    for (const key of ["from_node","to_node","material","section","local_y_x","local_y_y","local_y_z"]) {
      span.fields[key]=member.fields[key];
    }
    added.push(span);
  }
  added.push(member);
  for (const condition of records.filter(r=>r.kind==="condition")) {
    const source=records.find(r=>r.kind==="operating_values" && field(r,"element")===previous?.id &&
      field(r,"condition")===condition.id);
    const row=record("operating_values",id+"."+condition.id,{condition:condition.id,element:id});
    for (const [label,key] of Object.entries(operating)) {
      applyCell(label+" · "+condition.id,key,typed,form,source,row);
    }
    if (Object.keys(row.fields).length>2) added.push(row);
  }
  if (typed["SIF location"]) added.push(record("intensification",id+".sif",{element:id,place:typed["SIF location"],
    in_plane:amount(typed["In-plane SIF"]),out_of_plane:amount(typed["Out-of-plane SIF"])}));
  return added;
}

if (import.meta.main) test("a control value needs its visible cell and an unchanged source needs its actual mark",()=>{
  const source=record("pipe","line",{material:"M"});
  const next=record("pipe","branch",{});
  assert.throws(()=>applyCell("Material","material",{},{Material:"M"},source,next),assert.AssertionError);
  assert.throws(()=>applyCell("Material","material",{},{Material:"M","Material source":"Entered"},source,next),assert.AssertionError);
  assert.throws(()=>entered({Restraints:"UX"},{Restraints:"UY"},[],true),assert.AssertionError);
});
