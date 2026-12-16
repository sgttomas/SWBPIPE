import { useLayoutEffect, useRef, useState } from "react";
import type { Surface, Surfaces } from "./Window.js";

type Key = { kind: string; id: string };

function surface(name: string, selected: Key, next: Key): Surface {
  const keyText = (key: Key) => key.kind + " " + key.id;
  return {
    selected,
    select: key => {
      document.getElementById(name + "-out")!.textContent = keyText(key);
    },
    content: function StandIn({ selected: key, select, geometry, menu }) {
      const [colour, setColour] = useState("");
      const button = useRef<HTMLButtonElement>(null);
      useLayoutEffect(() => {
        setColour(getComputedStyle(button.current!).borderTopColor);
      }, []);
      const keys = geometry ? [
        ...geometry.connections,
        ...geometry.points.map(point => ({ kind: "node", id: point.id })),
      ] : [];
      const known = (wanted: Key) => keys.some(item => item.kind === wanted.kind && item.id === wanted.id);
      return <div>
        <button type="button" className="surface-trial" ref={button} onClick={event => {
          menu({ key: key!, request: { anchor: {x: 165, y: 175}, returnFocus: event.currentTarget },
            entries: [{ kind: "command", id: "choose", label: name + " ACTION_LABEL", run: () => select(next) }] });
        }}>{name} actions</button>
        <span id={name + "-key"}>{name} input</span>
        <output aria-labelledby={name + "-key"}>{key && known(key) ? keyText(key) : "Unknown key"}</output>
        <span id={name + "-style"}>{name} colour</span>
        <output aria-labelledby={name + "-style"}>{colour}</output>
        <span id={name + "-reply"}>{name} reply</span>
        <output id={name + "-out"} aria-labelledby={name + "-reply"}>{known(next) ? "Waiting" : "Unknown destination"}</output>
      </div>;
    }
  };
}

export const surfaces: Surfaces = {
  viewport: surface("View", {kind: "node", id: "a"}, {kind: "node", id: "b"}),
  table: surface("Table", {kind: "support", id: "fixed"}, {kind: "pipe", id: "span"}),
};
