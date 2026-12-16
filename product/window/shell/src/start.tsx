import { createRoot } from "react-dom/client";
import { flushSync } from "react-dom";
import type { Invoke } from "@swbpipe/app";
import { openSession } from "./session.js";
import { Window, type Surfaces } from "./Window.js";
import { panels, type Panel } from "./panels.js";

export async function start(host: HTMLElement, additions: readonly Panel[], invoke: Invoke,
  listen: Parameters<typeof openSession>[1], surfaces?: Surfaces) {
  const root = createRoot(host);
  try {
    panels(additions);
    const session = await openSession(invoke, listen);
    window.addEventListener("pagehide", session.close, { once: true });
    flushSync(() => root.render(<Window session={session} additions={additions} surfaces={surfaces} />));
    document.body.dataset.ready = "true";
  } catch (error) {
    root.render(<p role="alert">Could not open the native session. {String(error)}</p>);
  }
}
