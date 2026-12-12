let sequence = 0;

/**
 * Call one tool as a harness would, with no harness and no provider: a JSON-RPC `tools/call` posted to the
 * loopback endpoint `url` with the session's bearer `secret`. Resolves with the tool's result and rejects on
 * any transport, protocol or tool error.
 */
export async function callTool({ url, secret, name, args, timeoutMs = 15000 }) {
  const endpoint = new URL(url);
  if (!["127.0.0.1", "[::1]", "localhost"].includes(endpoint.hostname)) throw new Error(`not a loopback endpoint: ${endpoint.hostname}`);
  sequence += 1;
  const id = sequence;
  const response = await fetch(endpoint, {
    method: "POST",
    headers: { "content-type": "application/json", authorization: `Bearer ${secret}` },
    body: JSON.stringify({ jsonrpc: "2.0", id, method: "tools/call", params: { name, arguments: args } }),
    signal: AbortSignal.timeout(timeoutMs),
  });
  if (!response.ok) throw new Error(`tool endpoint answered HTTP ${response.status}`);
  const message = await response.json();
  if (message?.jsonrpc !== "2.0" || message.id !== id) throw new Error("tool endpoint answered another request");
  if (message.error) throw new Error(`tool error ${message.error.code}: ${message.error.message}`);
  if (!Object.hasOwn(message, "result")) throw new Error("tool endpoint gave no result");
  return message.result;
}
