import {it,assert,choose,open,press,project,screen} from "./trial.js";
import {SI_PROJECT_UNITS} from "./projectUnitSelection.js";

it("reads undo and redo views, including a previously absent unit, without reapplying",async()=>{
  const original=project({force:"N"});
  const authored=project({force:"lbf"});
  const withMoment=project({force:"lbf",moment:SI_PROJECT_UNITS.moment});
  const {sent,publish}=await open(original);
  choose("Project force unit","lbf");
  await press("Set force unit");
  await publish(authored,2);
  choose("Project moment unit","N*m");
  await press("Set moment unit");
  for (const [index,row] of [withMoment,authored,original,authored,withMoment].entries()) {
    await publish(row,index+3);
    for (const field of ["force","moment"]) {
      assert.equal(screen.getByLabelText("study · Display "+field).textContent,
        row.fields["display_"+field]?.entered?.value ?? "Not entered");
    }
  }
  assert.deepEqual(sent().map(x=>x.expected.model),[1,2]);
});
