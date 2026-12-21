import { useState, type ReactNode } from "react";
import type { DirectCommand } from "./panels.js";
import { revisions, type Revisions, type Session } from "./session.js";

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
  const [message, setMessage] = useState<ReactNode>("");
  const [failure, setFailure] = useState("");
  const close = () => {
    setShow(false);
    setFilter("");
    setInput(undefined);
    setFailure("");
  };
  const send = async (run: DirectCommand) => {
    setMessage("");
    setFailure("");
    setBusy(true);
    try {
      const result = await run(session);
      close();
      setMessage(result);
    } catch (error) {
      setFailure(String(error));
    } finally {
      setBusy(false);
    }
  };
  const request = (name: string, args: string, expected?: Revisions): DirectCommand => async client => {
    await client.send(name, args, expected);
    return caption(name) + " requested";
  };
  const choices = [...session.offered].filter(([name, info]) => name !== "solve"
    && (caption(name) + " " + info.description).toLowerCase().includes(filter.trim().toLowerCase()));
  return <div className="commands" aria-busy={busy} onKeyDown={event => {
    if (event.key === "Escape" && show) { event.preventDefault(); close(); }
  }}>
    <span className="notice" role="status">{message}</span>
    <button type="button" aria-label="Commands" disabled={busy} aria-expanded={show} onClick={() => {
      if (show) close();
      else setShow(true);
    }}>Commands <span aria-hidden="true">⌄</span></button>
    {session.offered.has("solve") &&
      <button className="primary" type="button" disabled={busy} aria-label="Solve"
        onClick={() => send(request("solve", '{"mode":"sparse_interactive"}'))}>
        <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><path d="M3 1.5L12 7 3 12.5Z" fill="currentColor" /></svg>
        Solve
      </button>}
    {show && <div className="command-picker">
      {input ? <form onSubmit={event => {
        event.preventDefault();
        const field = event.currentTarget.elements.namedItem("arguments") as HTMLTextAreaElement;
        void send(request(input.name, field.value, input.expected));
      }}>
        <h2>{caption(input.name)}</h2>
        <p>{session.offered.get(input.name)!.description}</p>
        <label>Arguments (JSON)<textarea name="arguments" rows={6} required defaultValue="{}" /></label>
        <div className="form-actions">
          <button type="button" onClick={close}>Cancel</button>
          <button type="submit" disabled={busy} className="primary">Run</button>
        </div>
      </form> : <>
        <input type="search" placeholder="Find a command" aria-label="Find a command" value={filter}
          onChange={event => setFilter(event.currentTarget.value)} />
        <div role="menu" aria-label="Available commands">
          {choices.map(([name, info]) => (
            <button key={name} role="menuitem" type="button" aria-label={caption(name)} disabled={busy} onClick={() => {
              if (info.operation || (info.arguments && Object.keys(info.arguments).length)) {
                setInput({ name, expected: revisions(session.snapshot()) });
              } else void send(directCommands.get(name) ?? request(name, "{}"));
            }}><span>{caption(name)}</span><small>{info.description}</small></button>
          ))}
        </div>
        {!choices.length && <p>No matching commands.</p>}
      </>}
    </div>}
    {failure && <div className="command-error" role="alert">{failure}<button type="button" onClick={() => setFailure("")}>Dismiss</button></div>}
  </div>;
}
