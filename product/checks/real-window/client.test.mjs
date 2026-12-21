import { test } from "node:test";
import assert from "node:assert/strict";
import { callTool } from "./client.mjs";
import { serveStub } from "./stub.mjs";

test("the same client discovers a server's offer without invoking a tool", async t => {
  const seen=[];
  t.mock.method(globalThis,"fetch",async (_url,options)=>{
    assert.equal(options.redirect,"error");
    const packet=JSON.parse(options.body);
    seen.push(packet);
    return Response.json({jsonrpc:"2.0",id:packet.id,result:{tools:[{name:"inspect"}]}});
  });
  const result=await callTool({url:"http://127.0.0.1",secret:"trial",list:true});
  assert.deepEqual(result.tools,[{name:"inspect"}]);
  assert.equal(seen.length,1);
  assert.equal(seen[0].method,"tools/list");
  assert.deepEqual(seen[0].params,{});
  await assert.rejects(callTool({url:"http://127.0.0.1",secret:"trial",list:true,name:"unintended"}),/separate/);
  assert.equal(seen.length,1);
});

test("the stub receives the tool name and arguments the client sent, and the client reports what the stub returned", async (t) => {
  const stub = await serveStub();
  t.after(stub.close);
  const result = await callTool({ url: stub.url, secret: stub.secret, name: "echo", args: { text: "inert", n: 2 } });
  assert.deepEqual(stub.received, [{ name: "echo", arguments: { text: "inert", n: 2 }, result }]);
  assert.deepEqual(result, { content: [{ type: "text", text: "{\"text\":\"inert\",\"n\":2}" }] });
});

test("a call without the session's secret, to an unknown tool or to no stub at all fails", async (t) => {
  const stub = await serveStub();
  t.after(stub.close);
  await assert.rejects(callTool({ url: stub.url, secret: "wrong", name: "echo", args: {} }), /HTTP 401/);
  await assert.rejects(callTool({ url: stub.url, secret: stub.secret, name: "missing", args: {} }), /no such tool/);
  assert.deepEqual(stub.received, []);
  const closed = await serveStub();
  await closed.close();
  await assert.rejects(callTool({ url: closed.url, secret: closed.secret, name: "echo", args: {} }));
});

test("the client calls only a loopback endpoint", async () => {
  await assert.rejects(callTool({ url: "http://example.invalid/", secret: "s", name: "echo", args: {} }), /not a loopback endpoint/);
});

test("concurrent calls each get their own answer", async (t) => {
  const stub = await serveStub();
  t.after(stub.close);
  const answers = await Promise.all([1, 2, 3].map((n) => callTool({ url: stub.url, secret: stub.secret, name: "echo", args: { n } })));
  assert.deepEqual(answers.map((a) => JSON.parse(a.content[0].text).n), [1, 2, 3]);
});
