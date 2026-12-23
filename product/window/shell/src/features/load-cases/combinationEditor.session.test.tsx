import {assert,cases,enter,field,submit,test,trial} from "./trial.js";
import {seismicTemplateIntents, seismicTemplateProblem, type SeismicTemplateDraft} from "./seismicTemplate.js";

test("three-axis static seismic has no default factors and commits one dependency-ordered native batch",async()=>{
  const {sent}=trial(cases("base","X","Y","Z"));
  enter("Load task","Three-axis static seismic");
  enter("Base case","base");
  assert.equal(field("Axis-state factor (+1)").value,"");
  assert.equal(field("Base factor (−1)").value,"");
  for (const axis of ["X","Y","Z"]) {
    enter(axis+" axis-state case",axis);
    enter(axis+" difference ID","d"+axis);
    enter(axis+" difference factor (dimensionless)","0.75");
  }
  enter("Unsigned combination ID","sum");
  enter("Unsigned method","SRSS");
  await submit("Create seismic combinations");
  assert.equal(sent.length,0);
  enter("Axis-state factor (+1)","+1");
  enter("Base factor (−1)","-1");
  await submit("Create seismic combinations");
  assert.equal(sent.length,1);
  const {changes}=sent[0];
  assert.equal(changes.length,13);
  assert.deepEqual(changes.map(c=>c.arguments.position),Array.from({length:13},(_,i)=>i+4));
  assert.deepEqual(changes.filter(c=>c.operation==="create_combination").map(c=>c.arguments.target),["dX","dY","dZ","sum"]);
  assert.deepEqual(changes[2].arguments.values,{combination:"dX",operand:"base",factor:{unit:"1",value:-1}});
  assert.deepEqual(changes[12].arguments.values,{combination:"sum",operand:"dZ",factor:{unit:"1",value:0.75}});
});

test("the seismic template refuses repeated states and occupied IDs",()=>{
  const draft:SeismicTemplateDraft={axisIds:{x:"X",y:"Y",z:"Z"},baseId:"base",add:"1",subtract:"-1",basis:"absolute",
    factors:{x:"1",y:"2",z:"3"},differenceIds:{x:"a",y:"b",z:"c"},combinationId:"total"};
  const records=cases("base","X","Y","Z");
  assert.equal(seismicTemplateProblem(records,draft),null);
  assert.match(seismicTemplateProblem(records,{...draft,baseId:"X"})!,/distinct cases/);
  assert.match(seismicTemplateProblem(records,{...draft,combinationId:"a"})!,/distinct/);
  assert.match(seismicTemplateProblem(records,{...draft,combinationId:"base"})!,/already exists/);
});

test("generated term IDs never capture a combination ID the person entered",()=>{
  const changes=seismicTemplateIntents(cases("base","X","Y","Z"),{
    axisIds:{x:"X",y:"Y",z:"Z"},baseId:"base",add:"1",subtract:"-1",basis:"absolute",
    factors:{x:"1",y:"2",z:"3"},differenceIds:{x:"a",y:"b",z:"c"},combinationId:"a:term:1"
  });
  const ids=changes.map(change=>change.arguments.target);
  assert.equal(new Set(ids).size,ids.length);
  assert.equal(ids[9],"a:term:1");
});
