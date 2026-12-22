/** The generated operations compared with hand values. Invented model, ft. */
import {assert,describe,it,convert,splitPartsModel,props} from "./trial.js";
import {buildSplitIntoPartsBatch,emptySplitPartsRequest,planSplitIntoParts,type SplitPartsRequest} from "./splitIntoParts.js";

const request = (pipeId:string,parts:string,extra:Partial<SplitPartsRequest>={}):SplitPartsRequest => ({
  ...emptySplitPartsRequest(pipeId),parts,nodeIdPattern:"node:S{k}",nodeLabelPattern:"S{k}",
  pipeIdPattern:"pipe:S{k}",pipeLabelPattern:"S-{k}",provenance:"invented split",firstNumber:"10",step:"10",...extra,
});

describe("equal-part split",() => {
  it("two splits and one exact placement where the second split rounds differently",async () => {
    const model = splitPartsModel();
    const planned = await planSplitIntoParts(model,request("pipe:S","3"),convert);
    assert.ok(planned.ok);
    const batch = buildSplitIntoPartsBatch(planned);
    assert.deepEqual(batch.filter(item => item.operation === "split_pipe_run").map(item => item.arguments),[
      {target:"pipe:S",split:{fraction:0.3333333333333333,new_node:"node:S10",new_pipe:"pipe:S10"}},
      {target:"pipe:S10",split:{fraction:0.5,new_node:"node:S20",new_pipe:"pipe:S20"}},
    ]);
    assert.deepEqual(batch.filter(item => item.operation === "set_field" && "x" in (item.arguments.values as object)),[
      {operation:"set_field",arguments:{target:"node:S20",record:"node",values:{x:{value:4.8999999999999995,unit:"ft"}}}},
    ]);
    assert.deepEqual(model,splitPartsModel());
    const bits = (v:number[]) => v.map(x => Object.is(x,0) ? "+0" : String(x));
    assert.deepEqual(planned.nodes.map(n => [n.id,n.label,...bits([n.position.x,n.position.y,n.position.z])]),[
      ["node:S10","S10","2.5","-0.3999999999999999","8.235666666666667"],
      ["node:S20","S20","4.8999999999999995","-2.05","4.126333333333333"],
    ]);
    assert.deepEqual(planned.pieces.map(p => [p.id,p.from,p.to]),[
      ["pipe:S","node:A","node:S10"],["pipe:S10","node:S10","node:S20"],["pipe:S20","node:S20","node:B"],
    ]);
    assert.equal(planned.corrections,1);
  });

  for (const [name,req] of [
    ["one part",request("pipe:H","1")],
    ["fractional parts",request("pipe:H","2.5")],
    ["integer fraction lost to rounding",request("pipe:H","3.0000000000000000001")],
    ["outside the upper bound",request("pipe:H","100.000000000000000001")],
    ["part limit",request("pipe:H","101")],
    ["unsafe step",request("pipe:H","2",{step:"9007199254740991.1"})],
    ["overflow in step",request("pipe:H","3",{step:"9007199254740991"})],
    ["missing token",request("pipe:H","2",{nodeIdPattern:"node"})],
    ["missing labels",request("pipe:H","2",{pipeLabelPattern:""})],
    ["missing provenance",request("pipe:H","2",{provenance:""})],
    ["unknown pipe",request("missing","2")],
    ["reused identity",request("pipe:H","2",{nodeIdPattern:"pipe:S{k}"})],
  ] as const) it("refuses "+name,async () => {
    const planned = await planSplitIntoParts(props().records,req,convert);
    assert.ok(!planned.ok);
    assert.throws(() => buildSplitIntoPartsBatch(planned));
  });
});
