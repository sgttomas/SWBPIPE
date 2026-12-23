import {assert,enter,field,loadModel,submit,test,trial} from "./trial.js";

for (const [kind,target,item,direction,unit,key] of [
  ["concentrated_moment","node","n","rotation_x","kN*m","moment_x"],
  ["distributed_force","pipe","span","global_z","N/m","z"],
  ["thermal","pipe","span","","degF","interval"],
  ["imposed_displacement","support","end","UY","in","movement_y"],
]) test(kind+" retains its target kind, dimension and entered value",async()=>{
  const {sent}=trial(loadModel());
  enter("Load kind",kind);
  enter("Load case","A");
  enter("Load ID","L");
  enter("Target "+target,item);
  if (direction) {enter("Direction",direction);enter("Axes","model");}
  enter("Magnitude unit",unit);
  enter("Magnitude","-0.0");
  assert.equal(field("Magnitude unit").value,unit);
  await submit("Add load");
  assert.equal(sent[0].changes[0].operation,"create_primitive_load");
  assert.match(sent[0].source,/"value":-0\.0,/);
  const values=sent[0].changes[0].arguments.values as Record<string,unknown>;
  assert.deepEqual(values[key],{value:-0,unit});
  assert.deepEqual(values[target==="pipe" ? kind==="thermal" ? "elements" : "element" : target],kind==="thermal" ? [item] : item);
});
