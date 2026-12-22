/** The equal-part split checked against the independent stated formula,
 * including the corrections needed when a later split rounds differently. */
import {assert,it,node,pipe,splitPartsModel,convert} from "./trial.js";
import {buildSplitIntoPartsBatch,emptySplitPartsRequest,planSplitIntoParts,type SplitPartsRequest} from "./splitIntoParts.js";

const request = (pipeId:string, parts:number):SplitPartsRequest => ({
  ...emptySplitPartsRequest(pipeId),parts:String(parts),nodeIdPattern:"node:S{k}",nodeLabelPattern:"S{k}",
  pipeIdPattern:"pipe:S{k}",pipeLabelPattern:"S-{k}",provenance:"invented split",firstNumber:"10",step:"10",
});

function stated(a:{x:number;y:number;z:number},b:{x:number;y:number;z:number},k:number,n:number) {
  const t = k / n;
  const c = (p:number,q:number) => {const v = p + (q - p) * t; return v === 0 ? 0 : v;};
  return {x:c(a.x,b.x),y:c(a.y,b.y),z:c(a.z,b.z)};
}

it("every node equals one split of the original pipe at k / N",async () => {
  const planned = await planSplitIntoParts(splitPartsModel(),request("pipe:S",7),convert);
  assert.ok(planned.ok);
  const a = {x:0.1,y:1.25,z:12.345}, b = {x:7.3,y:-3.7,z:0.017};
  assert.ok(planned.corrections > 0);
  const changes = buildSplitIntoPartsBatch(planned);
  let start = a;
  for (let k = 1; k < 7; k++) {
    const id = "node:S"+k*10;
    const expected = stated(a,b,k,7);
    assert.equal(planned.nodes[k-1].id,id);
    assert.deepEqual(planned.nodes[k-1].position,expected);
    const correction = changes.find(edit => edit.operation === "set_field" && edit.arguments.target === id &&
      !("name" in (edit.arguments.values as object)))?.arguments.values as Record<string,{value:number}>|undefined;
    const actual = stated(start,b,1,8-k);
    for (const key of ["x","y","z"] as const) {
      if (correction?.[key]) actual[key] = correction[key].value;
      assert.ok(Object.is(actual[key],expected[key]),"Mismatch on "+key+" at "+k);
    }
    start = actual;
  }
});
it("stores the formula's binary64 interpolation, including the last bit",async () => {
  const model = [node("D",6.9705855667666725,-3.7,9),node("E",-2.5521381070139633,-3.7,9),pipe("H","D","E")];
  const plan = await planSplitIntoParts(model,request("H",8),convert);
  assert.ok(plan.ok);
  assert.equal(plan.nodes[6].position.x,-1.3617976477913842);
  assert.notEqual(plan.nodes[6].position.x,-1.3617976477913838);
});
it("refuses a piece that rounds to zero length",async () => {
  const ulp = 2 ** -36;
  const model = [node("D",1e5,-3.7,9),node("E",1e5+2*ulp,-3.7,9),pipe("H","D","E")];
  const plan = await planSplitIntoParts(model,request("H",8),convert);
  assert.ok(!plan.ok);
  assert.match(plan.reason,/zero-length/);
});
it("keeps coordinate units, converts mixed endpoints and normalizes signed zero",async () => {
  const model = [node("D",1,0,-0),node("E",132,0,-0,"in"),pipe("H","D","E")];
  const plan = await planSplitIntoParts(model,request("H",2),convert);
  assert.ok(plan.ok);
  assert.deepEqual(plan.nodes[0].position,{x:6,y:0,z:0});
  assert.deepEqual(plan.units,{x:"ft",y:"ft",z:"ft"});
});
