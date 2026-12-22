import {assert,cell,enter,field,loadModel,row,screen,submit,test,trial} from "./trial.js";

test("an offered project unit must be selected and the chosen unit is sent",async()=>{
  const {sent}=trial(loadModel(),{project:row("project","p",{display_force:cell("kN")})});
  enter("Load case","A");
  enter("Load ID","pull");
  enter("Load kind","concentrated_force");
  enter("Target node","n");
  enter("Axes","model");
  enter("Direction","global_y");
  enter("Magnitude","-2.4");
  assert.ok(screen.getByText(/Offered project unit · kN/));
  assert.equal(field("Magnitude unit").value,"");
  await submit("Add load");
  assert.equal(sent.length,0);
  enter("Magnitude unit","lbf");
  await submit("Add load");
  assert.deepEqual(sent[0].changes[0].arguments.values,{node:"n",axes:"model",force_y:{value:-2.4,unit:"lbf"}});
});

test("imposed rotation has no inherited displacement magnitude or unit",async()=>{
  const {sent}=trial(loadModel());
  enter("Load case","A");
  enter("Load ID","rotate");
  enter("Load kind","imposed_displacement");
  enter("Target support","end");
  enter("Axes","model");
  enter("Direction","UX");
  enter("Magnitude","12");
  enter("Magnitude unit","mm");
  enter("Direction","RZ");
  assert.equal(field("Magnitude").value,"");
  assert.equal(field("Magnitude unit").value,"");
  enter("Magnitude","-0.005");
  enter("Magnitude unit","rad");
  await submit("Add load");
  assert.deepEqual(sent[0].changes[0].arguments.values,{support:"end",axes:"model",rotation_z:{value:-0.005,unit:"rad"}});
});
