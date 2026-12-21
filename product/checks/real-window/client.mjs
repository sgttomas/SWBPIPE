let sequence = 0;

/**
 * Discover the offer with `list: true` or call one named tool. Both use the
 * loopback endpoint `url` with the session's bearer `secret`. Resolves with the result and rejects on
 * any transport, protocol or tool error.
 */
export async function callTool({ url, secret, name, args, list = false, timeoutMs = 15000 }) {
  const endpoint = new URL(url);
  if (!["127.0.0.1", "[::1]", "localhost"].includes(endpoint.hostname)) throw new Error(`not a loopback endpoint: ${endpoint.hostname}`);
  if (list && (name !== undefined || args !== undefined)) throw Error("Keep discovery and tool calls separate");
  sequence += 1;
  const id = sequence;
  const response = await fetch(endpoint, {
    method: "POST",
    headers: { "content-type": "application/json", authorization: `Bearer ${secret}` },
    body: JSON.stringify({ jsonrpc: "2.0", id, method: list ? "tools/list" : "tools/call",
      params: list ? {} : { name, arguments: args } }),
    redirect: "error",
    signal: AbortSignal.timeout(timeoutMs),
  });
  if (!response.ok) throw new Error(`tool endpoint answered HTTP ${response.status}`);
  const message = await response.json();
  if (message?.jsonrpc !== "2.0" || message.id !== id) throw new Error("tool endpoint answered another request");
  if (message.error) throw new Error(`tool error ${message.error.code}: ${message.error.message}`);
  if (!Object.hasOwn(message, "result")) throw new Error("tool endpoint gave no result");
  return message.result;
}
