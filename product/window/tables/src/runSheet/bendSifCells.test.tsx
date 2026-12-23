import {example,assert,cell,fill,press,ready,render,screen,straight,trial,waitFor} from "./test/actions.js";
import {RunSheet} from "./RunSheet.js";

for (const place of ["start","end","whole_bend"]) {
example(`both factors enter the bend's batch at the chosen location ${place}`,async()=>{
  const t=trial();
  render(<RunSheet {...t.props}/>);
  await ready();press("Add row");straight();
  fill("Element kind","bend");
  for(const label of ["In-plane SIF","Out-of-plane SIF"]) {
    assert.equal(cell(label).getAttribute("placeholder"),"Value and unit");
  }
  const location=cell("SIF location") as HTMLSelectElement;
  assert.equal(location.value,"");
  assert.deepEqual([...location.options].map(o=>o.label),["Choose…","start","end","Whole bend including both ends"]);
  for (const [label,input] of Object.entries({"Bend radius":"1 m","Bend angle":"180 deg","Geometry source":"Invented elbow",
    "In-plane flexibility":"1.25 1","Out-of-plane flexibility":"1.4 1","Flexibility source":"Test values",
    "In-plane SIF":"2.5 1","Out-of-plane SIF":"3.125 1","SIF location":place})) fill(label,input);
  press("Enter row");
  await waitFor(()=>assert.equal(t.selected.length,1));
  assert.ok(screen.queryByRole("alert")===null);
  const result=JSON.parse(t.calls.at(-1)!.source).changes;
  assert.equal(result.length,4);
  assert.equal(result[2].arguments.record,"bend");
  assert.equal(result[2].arguments.values.modifier_source,"Test values");
  assert.deepEqual(result[3],{id:"span.sif",operation:"factor",arguments:{target:"span.sif",position:6,values:{
    element:"span",place,in_plane:{value:2.5,unit:"1"},out_of_plane:{value:3.125,unit:"1"},
  }}});
});
}
