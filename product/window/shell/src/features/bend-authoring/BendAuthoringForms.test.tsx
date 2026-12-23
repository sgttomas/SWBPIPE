import {assert,it,describe,trial,props,row,enter,click,input,screen,wire,pipe,node} from "../geometry-tools/trial.js";
import {BendAuthoringForms,directionalPair} from "./BendAuthoringForms.js";
import {buildCreateComponentIntent,CONNECTOR_BASIS,defaultComponentDraft,isComponentDraftValid,type ComponentDraft} from "../component-creation/componentIntent.js";

describe("bend realization",() => {
  for (const place of ["end","whole_bend"]) it(`asks for both k values, their source and an explicit pair of directional SIFs at ${place}`,async () => {
    const {calls} = trial(BendAuthoringForms,props([row("bend","elbow",{radius:{value:20,unit:"in"}})]));
    enter("Existing bend","elbow");
    assert.equal(input("Bend flexibility in plane").value,"");
    assert.equal(input("Bend flexibility out of plane").value,"");
    assert.equal(screen.getByLabelText("elbow · Radius").textContent,"20 in");
    enter("Bend flexibility in plane","2");
    enter("Bend flexibility out of plane","1.3");
    enter("Bend source of k","Test geometry");
    enter("Bend in-plane SIF i_ip","1.1");
    await click("Realize bend");
    assert.equal(calls.length,0);
    assert.match(screen.getByRole("alert").textContent!,/both directional SIFs/);
    enter("Bend out-of-plane SIF i_op","1.6");
    enter("SIF pair ID","pair");
    assert.equal(input("SIF location").value,"");
    enter("SIF location",place);
    assert.equal(screen.queryByLabelText("SIF distance"),null);
    enter("Source of SIFs","Test intensification");
    await click("Realize bend");
    assert.equal(calls.length,1);
    assert.equal(calls[0].name,"apply_changes");
    assert.deepEqual(calls[0].changes.map(item => item.operation),["set_field","create_intensification","set_source_note","set_source_note"]);
    assert.deepEqual(calls[0].changes[0].arguments.values,{
      flexibility_in_plane:{value:2,unit:"1"},flexibility_out_of_plane:{value:1.3,unit:"1"},modifier_source:"Test geometry",
    });
    assert.deepEqual(calls[0].changes[1].arguments.values,{
      element:"elbow",place,in_plane:{value:1.1,unit:"1"},out_of_plane:{value:1.6,unit:"1"},
    });
  });
  it("takes the directional pair both or neither",() => {
    assert.equal(directionalPair("",""),undefined);
    for (const bad of ["","-1","0","Infinity"]) assert.throws(() => directionalPair(bad,"1"),/both directional/);
  });
  it("offers marker conversion only at a node joining two pipes",() => {
    trial(BendAuthoringForms,props([node("corner",1,0,0),node("a",0,0,0),
      pipe("P","a","corner"),pipe("Q","corner","b"),row("bend","marker",{from_node:"corner"})]));
    enter("Corner node","corner");
    assert.ok(input("Convert an existing bend marker in place"));
    enter("Corner node","a");
    assert.equal(screen.queryByRole("button",{name:"Insert bend at corner"}),null);
  });
});

describe("the objective connector form", () => {
  const connector:ComponentDraft = {
    ...defaultComponentDraft("expansion_joint"),id:"joint",primaryPipeRef:"pipe:S1",connectorBasis:CONNECTOR_BASIS,
    connectorAxes: "1 0 0; 0 1 0; 0 0 1", endINodeAxes: "1 0 0; 0 1 0; 0 0 1", endJNodeAxes: "1 0 0; 0 1 0; 0 0 1",
    endIOffset: "0 0 0", endJOffset: "0 0 0", offsetUnit: "m", qRefTranslation: "0 0 0", qRefTranslationUnit: "m",
    qRefRotation: "0 0 0", qRefRotationUnit: "rad", referenceState: "stress_free", installedTemperature: "20", installedTemperatureUnit: "degC",
    translationScale: "0.5", translationScaleUnit: "m",
    workMatrixUpperTriangle: "800000 0 0 0 0 0 225000 0 0 0 0 225000 0 0 0 620000 0 0 480000 0 480000",
    stiffnessSourceReference: "invented", measurementRestraints: "invented", basisTransformReference: "none", validityStatement: "invented analytical control",
    installedGeometry: "authored model geometry", hardwareKind: "untied", pressureModel: "unpressurized", provenance: "invented",
  };
  const project = row("project","P",{pressure_treatment:"exact_pressure_v3"});
  const records = [pipe("pipe:S1","node:A","node:B")];
  it("builds the objective connector replacing the selected span, with the entered frames",() => {
    assert.ok(isComponentDraftValid(project,records,connector));
    assert.ok(!isComponentDraftValid(project,records,{...connector,workMatrixUpperTriangle:"1 2 3"}));
    assert.ok(!isComponentDraftValid(project,records,{...connector,connectorAxes:"1 0 0; 0 1 0"}));
    assert.ok(!isComponentDraftValid(row("project","P"),records,connector));
    const payload = wire(buildCreateComponentIntent(project,records,connector)).at(-1).arguments.values;
    assert.equal(payload.replaces_span,"pipe:S1");
    assert.equal(Object.keys(payload).filter(key => key.startsWith("work_")).length,21);
  });
  it("authors effective area and explicit tie rods",() => {
    const rod = { id:"rod:a",offsetI:"-0.05 0 0",offsetJ:"0.05 0 0",offsetUnit:"m",stiffness:"10000",stiffnessUnit:"kN/m",
      referenceExtension:"-0.025",referenceExtensionUnit:"mm",sourceReference:"invented rod" };
    const draft = {...connector,hardwareKind:"explicit_axial_rods_v1",tieRods:JSON.stringify([rod]),
      pressureModel:"constant_effective_area_reference_v1",effectiveArea:"0.004",effectiveAreaUnit:"m^2",
      pressureBasis:"internal_differential_zero_external_v1",pressureSourceReference:"invented explicit area"};
    assert.ok(!isComponentDraftValid(project,records,{...draft,effectiveArea:""}));
    assert.ok(!isComponentDraftValid(project,records,{...draft,tieRods:"[]"}));
    const changes = wire(buildCreateComponentIntent(project,records,draft));
    assert.deepEqual(changes.at(-1).arguments.values.effective_area,{value:0.004,unit:"m^2"});
    assert.deepEqual(changes.at(-1).arguments.values.rods,["rod:a"]);
  });
});
