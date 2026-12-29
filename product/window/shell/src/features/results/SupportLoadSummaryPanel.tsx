import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import type { SolvedView } from "@swbpipe/app";
import type { Session } from "../../session.js";
import type { ResultTable, Source } from "../result-export/csvTable.js";
import { sameSource } from "../result-export/csvProvenance.js";
import { filterKey } from "../result-export/csvValues.js";

export const supportComponent = "support_reaction_component_v2";

type Supports = {
  source: Source;
  nodes: ReadonlyMap<string, string>;
};

function members(view: SolvedView, solve: string, solved: number, revision: number): Supports {
  if (view.solve !== solve || view.revision !== solved || !view.state ||
      view.geometry.revision !== solved || view.current !== (revision === solved)) {
    throw Error("The supports and geometry belong to a different solve.");
  }
  // Why: Supports without readings still belong in the picker, in the original model's order.
  const nodes = new Map<string, string>();
  const points = new Set(view.geometry.points.map(point => point.id));
  const connections = new Map(view.geometry.connections.filter(item => item.kind === "support")
    .map(item => [item.id, item.nodes.node]));
  for (const record of view.document.records) {
    if (record.kind !== "support") continue;
    const node = record.fields.node?.entered?.value;
    if (typeof node !== "string" || !points.has(node) || connections.get(record.id) !== node || nodes.has(record.id)) {
      throw Error("The support and node disagree in the solved model.");
    }
    nodes.set(record.id, node);
  }
  return { source: { solve, revision: solved, state: view.state }, nodes };
}

export function useSolvedSupports(session: Session, solve: string, solved: number, revision?: number) {
  const [reply, setReply] = useState<{ revision: number; supports?: Supports; failure?: string }>();
  useEffect(() => {
    setReply(undefined);
    if (revision === undefined) return;
    let obsolete = false;
    session.send("read_solved_view", JSON.stringify({ solve, revision: solved }), { model: revision })
      .then(data => members(data as SolvedView, solve, solved, revision))
      .then(supports => { if (!obsolete) setReply({ revision, supports }); })
      .catch(error => { if (!obsolete) setReply({ revision, failure: String(error) }); });
    return () => { obsolete = true; };
  }, [session, solve, solved, revision]);
  return revision !== undefined && reply?.revision === revision ? reply : undefined;
}

export function supportMismatch(supports: Supports, page: ResultTable, chosenId?: string) {
  if (chosenId !== undefined && !supports.nodes.has(chosenId)) return "The selected support is absent from this solve.";
  if (!sameSource(page.identity, supports.source)) return "The table and supports belong to different model states.";
  for (const item of page.rows) {
    const id = filterKey(page, item, "entity");
    if (filterKey(page, item, "kind") !== supportComponent || !supports.nodes.has(id) ||
        (chosenId !== undefined && id !== chosenId)) {
      return "The table does not match the selected support components.";
    }
  }
}

type Props = {
  nodes: Supports["nodes"];
  chosenId?: string;
  focusedId?: string;
  choose: (supportId?: string) => void;
};

export function SupportLoadSummaryPanel({ nodes, chosenId, focusedId, choose }: Props) {
  const picker = useRef<HTMLSelectElement>(null);
  const supports = [...nodes.keys()];
  const index = chosenId === undefined ? -1 : supports.indexOf(chosenId);
  const step = (delta: number) => {
    const next = supports[index + delta];
    if (next) {
      choose(next);
      picker.current?.focus();
    }
  };
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    if (event.defaultPrevented || event.nativeEvent.isComposing || !event.altKey ||
        event.ctrlKey || event.metaKey || event.shiftKey ||
        (event.key !== "ArrowLeft" && event.key !== "ArrowRight")) return;
    event.preventDefault();
    step(event.key === "ArrowRight" ? 1 : -1);
  };

  if (!supports.length) return <p role="status">The solved model has no supports.</p>;
  return (
    <section className="support-load-stepper" aria-label="Support components" onKeyDown={onKeyDown}>
      <button type="button" aria-label="Previous support" aria-keyshortcuts="Alt+ArrowLeft"
        disabled={index <= 0} onClick={() => step(-1)}>Previous support</button>
      <select ref={picker} aria-label="Support" value={chosenId ?? ""} onChange={event => choose(event.target.value || undefined)}>
        <option value="">All supports</option>
        {supports.map(id => <option key={id} value={id}>{id} · Node {nodes.get(id)}</option>)}
      </select>
      <button type="button" aria-label="Next support" aria-keyshortcuts="Alt+ArrowRight"
        disabled={index >= supports.length - 1} onClick={() => step(1)}>Next support</button>
      <output aria-label="Support position" aria-live="polite">
        {index < 0 ? supports.length === 1 ? "1 support" : "All " + supports.length + " supports" : "Support " + (index + 1) + " of " + supports.length}
      </output>
      {focusedId && nodes.has(focusedId) && focusedId !== chosenId &&
        <button type="button" onClick={() => { choose(focusedId); picker.current?.focus(); }}>
          Focus selected support {focusedId}
        </button>}
    </section>
  );
}
