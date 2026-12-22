import {test} from "node:test";
import assert from "node:assert/strict";
import {buildCreateComponentIntent, CENTER_OF_GRAVITY_CONVENTION, defaultComponentDraft, isComponentDraftValid,
  rigidInterfacesValid, tieRodIdsDistinct, CONNECTOR_BASIS, type ComponentDraft} from "./componentIntent.js";
import {encode} from "../entry/encoding.js";

test("tie-rod ids are distinct both raw and encoded",() => {
  assert.ok(tieRodIdsDistinct(["rod:a","rod:b"]));
  for (const pair of [["rod:a","rod:a"],["rod:a"," rod:a "],["rod:a","rod-a"],["a:b:c","a-b:c"]]) {
    assert.equal(tieRodIdsDistinct(pair),false);
  }
});

const source = {author:"person",origin:{kind:"entered"},pending:false};
const project = {id:"project",kind:"project",source,fields:{}};
const records = ["n1","n2"].map(id => ({...project,id,kind:"node"}));
const valve = (extra: Partial<ComponentDraft> = {}):ComponentDraft => ({
  ...defaultComponentDraft("valve"),id:"v",node:"n1",endNode:"n2",geometrySourceReference:"invented",
  rigidBodyLength:"0.3",endASize:"0.1",endBSize:"0.1",weight:"420",
  centerOfGravityX:"0.12",centerOfGravityY:"0.02",centerOfGravityZ:"0",
  centerOfGravityUnit:"m",endASizeUnit:"m",endBSizeUnit:"m",lengthUnit:"m",forceUnit:"N",
  stiffnessBehaviorReference:"s",...extra,
});
const payload = (draft:ComponentDraft) => JSON.parse(encode(buildCreateComponentIntent(project,records,draft)[0].arguments.values));

test("enters the scale with its source, refuses partial entries and defaults nothing",() => {
  const draft = valve({rigidStiffnessScale:"15",rigidScaleSourceReference:"user scale"});
  assert.ok(rigidInterfacesValid(draft));
  const created = payload(draft);
  assert.deepEqual(created.stiffness_scale,{value:15,unit:"1"});
  assert.equal(created.modifier_source,"user scale");
  assert.deepEqual(created.centre_of_gravity_x,{value:0.12,unit:"m"});
  assert.equal(payload(valve()).stiffness_scale,undefined);
  for (const extra of [{rigidStiffnessScale:"15"},{rigidScaleSourceReference:"source"},
    {rigidStiffnessScale:"0",rigidScaleSourceReference:"source"}]) assert.equal(rigidInterfacesValid(valve(extra)),false);
  assert.match(CENTER_OF_GRAVITY_CONVENTION,/global X\/Y\/Z from the component's node/);
});

for (const kind of ["valve","flange","reducer","rigid"] as const) {
  test("keeps each "+kind+" quantity's entered value and unit independent",() => {
    const draft = valve({kind,lengthUnit:"m",endASize:"270",endASizeUnit:"mm",endBSize:"10",endBSizeUnit:"in",centerOfGravityUnit:"ft"});
    assert.ok(isComponentDraftValid(project,records,draft));
    const values = payload(draft);
    assert.deepEqual(values.rigid_body_length,{value:0.3,unit:"m"});
    assert.deepEqual(values.end_a_size,{value:270,unit:"mm"});
    assert.deepEqual(values.end_b_size,{value:10,unit:"in"});
    assert.deepEqual(values.centre_of_gravity_y,{value:0.02,unit:"ft"});
    for (const key of ["lengthUnit","endASizeUnit","endBSizeUnit","centerOfGravityUnit","forceUnit"] as const) {
      assert.equal(isComponentDraftValid(project,records,{...draft,[key]:""}),false);
      assert.equal(defaultComponentDraft(kind)[key],"");
    }
  });
}

test("one connector insertion carries three explicit frames and its 21 ordered work coefficients",() => {
  const field = (value:string) => ({entered:{source,value}});
  const exact = {...project,fields:{pressure_treatment:field("exact_pressure_v3")}};
  const span = {...project,id:"P",kind:"pipe",fields:{from_node:field("n1"),to_node:field("n2")}};
  const axes = "1 0 0; 0 1 0; 0 0 1";
  const draft = {...defaultComponentDraft("expansion_joint"),id:"joint",primaryPipeRef:"P",
    connectorBasis:CONNECTOR_BASIS,connectorAxes:axes,endINodeAxes:axes,endJNodeAxes:axes,
    endIOffset:"0 0 0",endJOffset:"0 0 0",offsetUnit:"mm",referenceState:"stress_free",
    qRefTranslation:"0 0 0",qRefTranslationUnit:"mm",qRefRotation:"0 0 0",qRefRotationUnit:"rad",
    installedTemperature:"20",installedTemperatureUnit:"degC",translationScale:"1",translationScaleUnit:"m",
    workMatrixUpperTriangle:"1 0 0 0 0 0 2 0 0 0 0 3 0 0 0 4 0 0 5 0 6",installedGeometry:"invented",
    hardwareKind:"untied",pressureModel:"unpressurized",stiffnessSourceReference:"invented",
    measurementRestraints:"fixed",basisTransformReference:"identity",validityStatement:"test only"};
  const changes = buildCreateComponentIntent(exact,[...records,span],draft);
  assert.deepEqual(changes.map(edit => edit.operation),["create_joint_input","create_joint_input","create_joint_input","insert_component_symbol"]);
  const values = JSON.parse(encode(changes[3].arguments.values));
  assert.equal(values.from_node,"n1");assert.equal(values.to_node,"n2");
  assert.equal(values.end_i_axes,changes[0].arguments.target);
  assert.equal(values.joint_axes,changes[2].arguments.target);
  assert.equal(values.work_ty_ty.value,2);assert.equal(values.work_rz_rz.value,6);
  assert.equal(Object.keys(values).filter(key => key.startsWith("work_")).length,21);
  assert.throws(() => buildCreateComponentIntent(exact,[...records,span],{...draft,connectorBasis:""}));
});
