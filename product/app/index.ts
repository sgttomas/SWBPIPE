// Why: Ambient declarations invalidate the client on additions and removals in incremental builds.
type Capabilities = SWBPIPE.WindowCapabilities;

export type Invoke = (command: string, original: Uint8Array) => Promise<unknown>;
export type Send = (source: string) => Promise<unknown>;
type Methods = { readonly [K in keyof Capabilities]: Send };

type Listen = (name: string, handler: (event: { payload: unknown }) => void,
  options: { target: string }) => Promise<() => void>;

/** Subscribe before reading the opening view. Dispose the listener when the view closes. */
export function observeSession(listen: Listen, receive: (message: unknown) => void) {
  return listen("session-change", ({ payload }) => receive(payload), { target: "main" });
}

/** Bind the commands advertised by this session. Send original numeric tokens to native validation. */
export async function connect(invoke: Invoke) {
  const encode = new TextEncoder();
  const request = JSON.stringify({ id: "catalogue", request: "startup", arguments: {} });
  const available = await invoke("read_capabilities", encode.encode(request)) as Capabilities;
  const methods = Object.keys(available).map((key) => [
    key,
    (source: string) => invoke(key, encode.encode(source)),
  ]);
  const commands = Object.fromEntries(methods) as Methods;
  return { commands: { ...commands }, descriptions: { ...available } };
}
