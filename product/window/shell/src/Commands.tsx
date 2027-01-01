import { useEffect, useRef, useState } from "react";
import { documentSave, saveAsHint } from "./features/model-file/modelDocumentSave.js";
import type { CommandNotice, DirectCommand } from "./panels.js";
import { revisions, type Revisions, type Session } from "./session.js";

import {checkPreview, commit, needsPreview} from "./features/geometry-tools/previewGuard.js";
import type {Preview} from "./features/geometry-tools/previewPredicate.js";
import {PreviewDetails} from "./features/entry/controls.js";

function guardedBatch(name: string, args: string) {
  const input = JSON.parse(args);
  if (name === "apply_changes") {
    return Array.isArray(input?.changes) && needsPreview(input.changes) ? args : undefined;
  }
  if (!input?.target || !needsPreview([{operation:name,arguments:input}])) return;
  // Why: Preserve every argument digit when enclosing a single command for the native check.
  return '{"changes":[{"id":"command","operation":' + JSON.stringify(name) + ',"arguments":' + args + '}]}';
}

type Input = Readonly<{ name: string; expected: Revisions }>;

function caption(name: string) {
  return name.charAt(0).toUpperCase() + name.slice(1).replaceAll("_", " ");
}

export function Commands({ session, directCommands }: {
  session: Session;
  directCommands: ReadonlyMap<string, DirectCommand>;
}) {
  const [show, setShow] = useState(false);
  const [filter, setFilter] = useState("");
  const [input, setInput] = useState<Input>();
  const [busy, setBusy] = useState(false);
  const pending = useRef(false);
  const [preview,setPreview] = useState<Preview>();
  const generation = useRef(0);
  const [notice, setNotice] = useState<CommandNotice>();
  const [failure, setFailure] = useState<{name:string; reason:string}>();
  useEffect(() => {
    const signal = notice?.until;
    if (!signal) return;
    const clear = () => setNotice(current => current === notice ? undefined : current);
    if (signal.aborted) clear();
    else signal.addEventListener("abort", clear);
    return () => signal.removeEventListener("abort", clear);
  }, [notice]);
  const close = () => {
    ++generation.current;
    setPreview(undefined);
    setShow(false);
    setFilter("");
    setInput(undefined);
    setFailure(undefined);
  };
  const send = async (name: string, args: string, expected: Revisions, observe?: DirectCommand) => {
    if (pending.current) return;
    pending.current = true;
    setNotice(undefined);
    setFailure(undefined);
    setBusy(true);
    let action: ReturnType<DirectCommand> | undefined;
    try {
      if (observe) {
        const handler = observe(session.snapshot);
        if (typeof handler?.complete !== "function" || typeof handler.fail !== "function") {
          throw Error("Invalid response handler for " + caption(name));
        }
        action = handler;
      }
      const batch = guardedBatch(name,args);
      let reply: unknown;
      if (batch !== undefined) {
        if (!expected.model || session.snapshot().view?.revision !== expected.model) {
          throw Error("The model changed. Open the command again.");
        }
        if (!preview) {
          const attempt = generation.current;
          const result = await checkPreview(session,expected.model,batch);
          if (attempt === generation.current) setPreview(result);
          return;
        }
        reply = await commit(session,expected.model,batch,preview);
      } else reply = await session.send(name, args, expected);
      const result = action ? action.complete(reply) : {message: caption(name) + " requested"};
      if (typeof result?.message !== "string" || !result.message.trim()) {
        throw Error("No confirmation for " + caption(name));
      }
      close();
      setNotice(result);
    } catch (error) {
      setPreview(undefined);
      const reason = error instanceof Error ? error.message : String(error ?? "");
      setFailure({name, reason:reason.trim() ? String(error) : caption(name) + " failed"});
      action?.fail(error);
    } finally {
      pending.current = false;
      setBusy(false);
    }
  };
  const extra = notice?.update?.(session.snapshot());
  const description = (name:string, text:string) => documentSave(name) ? "Save As · " + saveAsHint + " " + text : text;
  const choices = [...session.offered].filter(([name, info]) => name !== "solve"
    && (caption(name) + " " + description(name, info.description)).toLowerCase().includes(filter.trim().toLowerCase()));
  return <div className="commands" aria-busy={busy} onKeyDown={event => {
    if (event.key === "Escape" && show) { event.preventDefault(); close(); }
  }}>
    <span className="notice" role="status" aria-labelledby="commands-label">
      {notice && <span>{notice.message}
        {notice.detail && <> · <bdi title={notice.detail}>{notice.detail}</bdi></>}
      </span>}
      {extra && <span>{extra.note}{extra.warning && <span role="alert">{extra.warning}</span>}</span>}
    </span>
    <button type="button" aria-label="Commands" disabled={busy} aria-expanded={show} onClick={() => {
      if (show) close();
      else setShow(true);
    }}><span id="commands-label">Commands</span> <span aria-hidden="true">⌄</span></button>
    {session.offered.has("solve") &&
      <button className="primary" type="button" disabled={busy} aria-label="Solve"
        onClick={() => send("solve", '{"mode":"sparse_interactive"}', revisions(session.snapshot()))}>
        <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><path d="M3 1.5L12 7 3 12.5Z" fill="currentColor" /></svg>
        Solve
      </button>}
    {show && <div className="command-picker">
      {input ? <form onSubmit={event => {
        event.preventDefault();
        const field = event.currentTarget.elements.namedItem("arguments") as HTMLTextAreaElement;
        void send(input.name, field.value, input.expected);
      }}>
        <h2>{caption(input.name)}</h2>
        <p>{session.offered.get(input.name)!.description}</p>
        <label>Arguments (JSON)<textarea name="arguments" onChange={() => {
          ++generation.current;
          setPreview(undefined);
        }} rows={6} required disabled={busy} defaultValue="{}" /></label>
        {preview && preview.basisRevision === session.snapshot().view?.revision && <PreviewDetails preview={preview}/>}
        <div className="form-actions">
          <button type="button" disabled={busy} onClick={close}>Cancel</button>
          <button type="submit" disabled={busy} className="primary">{preview ? "Commit change" : "Run"}</button>
        </div>
      </form> : <>
        <input type="search" placeholder="Find a command" aria-label="Find a command" value={filter} disabled={busy}
          onChange={event => setFilter(event.currentTarget.value)} />
        <div role="menu" aria-label="Available commands">
          {choices.map(([name, info]) => (
            <button key={name} role="menuitem" type="button" aria-label={caption(name)}
              aria-describedby={documentSave(name) ? name + "-hint" : undefined} disabled={busy} onClick={() => {
              if (info.operation || (info.arguments && Object.keys(info.arguments).length)) {
                setInput({ name, expected: revisions(session.snapshot()) });
              } else void send(name, "{}", revisions(session.snapshot()), directCommands.get(name));
            }}>
              {documentSave(name) ? <>
                <span id={name + "-caption"}>{caption(name)}</span>
                <small id={name + "-hint"} aria-labelledby={name + "-caption"}>{description(name, info.description)}</small>
              </> : <><span>{caption(name)}</span><small>{info.description}</small></>}
            </button>
          ))}
        </div>
        {!choices.length && <p>No matching commands.</p>}
      </>}
    </div>}
    {failure && <div className="command-error" role="alert">
      {documentSave(failure.name) ? <div>
        <strong id="save-message">Save message</strong>
        <div aria-labelledby="save-message">{failure.reason}</div>
        <p>Your work stays open. To retry, dismiss this message and choose {caption(failure.name)} again.</p>
      </div> : failure.reason}
      <button type="button" onClick={() => setFailure(undefined)}>Dismiss</button>
    </div>}
  </div>;
}
