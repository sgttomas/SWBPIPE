import {assert, test, formTrial, enter, click, screen, input, node, row, encode} from "../support-configuration/formTrial.js";
import boundaries from "./BoundaryAuthoringPanel.js";
import {boundaryMembers, buildBoundaryBatch, DOFS, emptyBoundaryDraft, type BoundaryDraft} from "./boundaryDraft.js";

function draft(node:string):BoundaryDraft {
  const value = emptyBoundaryDraft();
  Object.assign(value, { boundaryId: "boundary:test", label: "Invented boundary", kind: "equipment_nozzle", equipmentReference: "invented equipment", nozzleReference: "invented nozzle", node, provenance: "invented UI test", coordinateSystem: "global" });
  for (const dof of DOFS) value.dofs[dof].mode = "free";
  value.dofs.UX.mode = "rigid"; value.dofs.RZ.mode = "rigid";
  value.dofs.UY = { mode: "spring", value: "10", unit: "N/m" };
  return value;
}

test("clears explicit modes and shows actual remaining members after deletion",async () => {
  const member = row("support","boundary:test:spring:UY",{
    family:"linear_spring",node:node.id,spring_stiffness:{value:25,unit:"lbf/in"},
  },"spring_stiffness");
  const {edits} = await formTrial(boundaries,["create_support"],[node,member]);
  const toggle = "Supports with boundary member IDs (1)";
  const field = "boundary:test:spring:UY · Spring stiffness";
  assert.equal(screen.queryByLabelText(field),null);
  click(toggle);
  assert.equal(screen.getByLabelText(field).textContent,"25 lbf/in");
  assert.equal(screen.getByLabelText(field+" source").textContent,"Pending · Entered · assistant");
  click(toggle);
  assert.equal(screen.queryByLabelText(field),null);
  enter("UX mode","rigid");
  click("Clear / cancel boundary draft");
  assert.equal(input("UX mode").value,"");
  assert.equal(edits().length,0);
});

test("human choices send one rigid-first group preserving the equipment and nozzle notes",async () => {
  const {apply} = await formTrial(boundaries,["create_support"],[node]);
  for (const [label, value] of [["Boundary ID", "boundary:test"], ["Boundary label", "Invented boundary"], ["Boundary kind", "equipment_nozzle"], ["Equipment reference", "invented equipment"], ["Nozzle reference", "invented nozzle"], ["Boundary provenance", "invented UI test"], ["Boundary coordinate system", "global"]]) enter(label, value);
  enter("Boundary node",node.id);
  screen.getByText("5 mm");
  for (const dof of DOFS) enter(dof+" mode","free");
  screen.getByText(/All DOFs are free/);
  enter("UX mode","rigid"); enter("RZ mode","rigid"); enter("UY mode","spring");
  enter("UY stiffness value","10"); enter("UY stiffness unit","N/m");
  const edits = await apply("Create boundary");
  assert.deepEqual(edits.map(edit => edit.operation),["create_support","create_support"]);
  assert.deepEqual(edits.map(edit => edit.arguments.target),["boundary:test:rigid","boundary:test:spring:UY"]);
  assert.deepEqual(edits[1].arguments.values,{
    node:node.id,name:"Invented boundary / spring UY",family:"linear_spring",restraints:["UY"],
    stiffness_axis:"UY",spring_stiffness:{value:10,unit:"N/m"},
    notes:"equipment_nozzle · invented equipment / nozzle invented nozzle · global · invented UI test",
  });
});

test("orders mixed translational and rotational springs and trims form references once",() => {
  const value = draft(node.id);
  value.dofs.RX = {mode:"spring",value:"125",unit:"N*m/rad"};
  value.equipmentReference = "  invented equipment  "; value.nozzleReference = "  invented nozzle  ";
  const batch = buildBoundaryBatch([node],value);
  assert.deepEqual(batch.map(change => change.arguments.target),["boundary:test:rigid","boundary:test:spring:UY","boundary:test:spring:RX"]);
  assert.deepEqual(batch.map(change => change.arguments.position),[1,2,3]);
  const spring = JSON.parse(encode(batch[2].arguments.values));
  assert.deepEqual(spring.rotational_stiffness,{value:125,unit:"N*m/rad"});
  assert.equal(spring.stiffness_axis,undefined);
  assert.match(spring.notes,/invented equipment \/ nozzle invented nozzle/);
});

test("blocks missing, partial and colliding entries before dispatch",() => {
  const value = draft(node.id);
  assert.throws(() => boundaryMembers([node,row("support","boundary:test:rigid")],value),/already exists/);
  assert.throws(() => boundaryMembers([],value),/existing unique/);
  value.dofs.UY.unit="";
  assert.throws(() => boundaryMembers([node],value),/stiffness unit/);
  value.dofs.UY.mode="";
  assert.throws(() => boundaryMembers([node],value),/explicit mode/);
});
