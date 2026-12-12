import { randomBytes } from "node:crypto";
import { createServer } from "node:http";

const BODY_LIMIT = 64 * 1024;

const tools = {
  echo: (args) => ({ content: [{ type: "text", text: JSON.stringify(args) }] }),
};

/**
 * Serve the stub tools on a loopback port behind a fresh bearer secret. Every call that reaches a tool is kept in
 * `received`, with the result the stub returned, so a check can compare them with what the client sent and
 * reported.
 */
export async function serveStub() {
  const secret = randomBytes(24).toString("hex");
  const received = [];
  const server = createServer((request, response) => {
    const answer = (status, message) => {
      response.writeHead(status, { "content-type": "application/json" });
      response.end(JSON.stringify(message));
    };
    if (request.method !== "POST" || request.headers.authorization !== `Bearer ${secret}`) return answer(401, { error: "unauthorised" });
    let body = "";
    request.setEncoding("utf8");
    request.on("data", (chunk) => {
      body += chunk;
      if (body.length > BODY_LIMIT) request.destroy();
    });
    request.on("end", () => {
      let message;
      try {
        message = JSON.parse(body);
      } catch {
        return answer(400, { jsonrpc: "2.0", id: null, error: { code: -32700, message: "parse error" } });
      }
      const { id, method, params } = message ?? {};
      const tool = method === "tools/call" ? tools[params?.name] : undefined;
      if (!tool) return answer(200, { jsonrpc: "2.0", id, error: { code: -32601, message: "no such tool" } });
      const result = tool(params.arguments);
      received.push({ name: params.name, arguments: params.arguments, result });
      return answer(200, { jsonrpc: "2.0", id, result });
    });
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address();
  return { url: `http://127.0.0.1:${port}/`, secret, received, close: () => new Promise((resolve) => server.close(resolve)) };
}
