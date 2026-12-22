import {assert,test,formTrial,row,enter,input} from "../support-configuration/formTrial.js";
import components from "./RigidDraftFields.js";

test("enters reference F1 with body and centre of gravity in m and end sizes in mm",async () => {
  const {apply} = await formTrial(components,["insert_component_symbol"],[row("node","n1"),row("node","n2")]);
  enter("Component kind","flange");
  for (const name of ["Body length","End A size","End B size","Centre of gravity","Component weight"]) assert.equal(input(name+" unit").value,"");
  enter("Component ID","F1");enter("From node","n1");enter("To node","n2");enter("Geometry source","Invented geometry");
  enter("Body length","0.15");enter("Body length unit","m");
  enter("End A size","270");enter("End A size unit","mm");enter("End B size","270");enter("End B size unit","mm");
  enter("Component weight","350");enter("Component weight unit","N");
  enter("Centre of gravity X","-0.075");enter("Centre of gravity Y","0");enter("Centre of gravity Z","0");
  enter("Centre of gravity unit","mm");
  assert.equal(input("Body length unit").value,"m");assert.equal(input("End A size unit").value,"mm");
  assert.equal(input("Centre of gravity X").value,"-0.075");
  enter("Centre of gravity unit","m");enter("Stiffness behaviour reference","Rigid");
  enter("Stiffness scale","10");enter("Stiffness scale source reference","Invented scale");
  const [change] = await apply("Insert component");
  assert.equal(change.operation,"insert_component_symbol");
  assert.deepEqual(change.arguments,{target:"F1",record:"flange",position:2,values:{
    from_node:"n1",to_node:"n2",geometry_source:"Invented geometry",
    rigid_body_length:{value:0.15,unit:"m"},end_a_size:{value:270,unit:"mm"},end_b_size:{value:270,unit:"mm"},
    component_weight:{value:350,unit:"N"},centre_of_gravity_x:{value:-0.075,unit:"m"},
    centre_of_gravity_y:{value:0,unit:"m"},centre_of_gravity_z:{value:0,unit:"m"},
    stiffness_behaviour_reference:"Rigid",stiffness_scale:{value:10,unit:"1"},modifier_source:"Invented scale",
  }});
});

test("changing the component kind clears incompatible fields",async () => {
  await formTrial(components,["insert_component_symbol"]);
  enter("Component kind","valve");enter("Component weight","12");enter("Component weight unit","kg");
  enter("Component kind","reducer");
  assert.equal(input("Component weight").value,"");assert.equal(input("Component weight unit").value,"");
});
