import {assert, describe, it, reconnectModel, wire, props} from "./trial.js";
import {buildGeometryBatch,emptyGeometryDraft,geometryPayload,orphanCleanupNode,reconnectPayload,type GeometryDraft} from "./geometryDraft.js";
import {reconnectCandidates,reconnectOperationExample} from "./reconnectExample.js";
import {encode} from "../entry/encoding.js";

const draft = (over: Partial<GeometryDraft> = {}): GeometryDraft =>
  ({ ...emptyGeometryDraft(), action: "reconnect", pipeRefs: ["pipe:P"], reconnectEnd: "to", targetNode: "node:C", ...over });

describe("reconnect geometry draft", () => {
  it("builds the exact payload and refuses incomplete drafts", () => {
    const model = reconnectModel();
    const expected = {previous:"node:B",end:"to",node:"node:C"};
    assert.deepEqual(geometryPayload(model,draft()),expected);
    assert.deepEqual(wire(reconnectPayload(model,draft({yReference:{x:"0",y:"1",z:"0"}}))),{...expected,local_y:[0,1,0]});
    assert.throws(() => reconnectPayload(model,draft({pipeRefs:["pipe:P","pipe:Q"]})),/exactly one source pipe/);
    assert.throws(() => reconnectPayload(model,draft({reconnectEnd:""})),/Choose which end/);
    assert.throws(() => reconnectPayload(model,draft({targetNode:"node:absent"})),/is not a node/);
    assert.throws(() => reconnectPayload(model,draft({yReference:{x:"1",y:"",z:""}})),/all three/);
    assert.deepEqual(buildGeometryBatch(model,draft()),[
      {operation:"reconnect_pipe_run",arguments:{target:"pipe:P",connection:expected}},
    ]);
  });
  it("groups create_node and reconnect and keeps original engineering tokens", () => {
    const model = reconnectModel();
    const batch = buildGeometryBatch(model,draft({toNewPoint:true,newNode:{id:"node:N",label:"",provenance:""},
      newPoint:{x:"9007199254740993",y:"5",z:"0"},pointUnit:"m",yReference:{x:"0",y:"0",z:"1"}}));
    assert.deepEqual(batch.map(op => op.operation),["create_node","reconnect_pipe_run"]);
    assert.equal(wire(batch)[1].arguments.connection.node,"node:N");
    assert.match(encode(batch),/"value":9007199254740993,/);
  });
  it("offers and appends delete_node only when nothing else names the node left", () => {
    const model = reconnectModel();
    assert.equal(orphanCleanupNode(model,draft()),null);
    assert.equal(orphanCleanupNode(model,draft({reconnectEnd:"from"})),null);
    const free = model.filter(row => row.kind !== "support");
    assert.equal(orphanCleanupNode(free,draft({reconnectEnd:"from"})),"node:A");
    const batch = buildGeometryBatch(free,draft({reconnectEnd:"from",deleteOrphan:true}));
    assert.deepEqual(batch.map(op => op.operation),["reconnect_pipe_run","delete_node"]);
    assert.throws(() => buildGeometryBatch(model,draft({deleteOrphan:true})),/still in use/);
  });
  it("checks candidate examples without applying them", async () => {
    const data = props(reconnectModel());
    assert.equal(reconnectCandidates(data.records)[0].target,"node:C");
    let tries = 0;
    const example = await reconnectOperationExample({...data,read:async name => {
      assert.equal(name,"check_changes");
      if (++tries === 1) throw Error("Cannot join here");
    }});
    assert.equal(tries,2);
    assert.match(example,/Example only.*node:D/);
  });
});
