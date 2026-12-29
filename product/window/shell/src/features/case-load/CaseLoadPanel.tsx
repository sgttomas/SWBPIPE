import { useEffect, useId, useReducer, useRef, useState } from "react";
import type { Panel, PanelProps } from "../../panels.js";
import { identityLabel, RecordOptions } from "../entry/recordOptions.js";
import { apply, components, inventory, loadLabel, units, type Inventory, type Reading, type View } from "./entry.js";
import registration from "./panel.json" with { type: "json" };

function field(label: string) {
  return <label>{label}<input name={label} type="text" /></label>;
}

function select(label: string, items: string[], choose?: (value: string) => void) {
  return <label>{label}
    <select name={label} defaultValue="" onChange={event => choose?.(event.currentTarget.value)}>
      <option value="">Choose…</option>
      {items.map(item => <option key={item} value={item}>{item}</option>)}
    </select>
  </label>;
}

function CaseFields() {
  return <>
    {field("Case ID")}
    {field("Category")}
    <small>Use your own category. It doesn’t restrict the loads you can add.</small>
    {select("Initial loads", ["Start empty"])}
    {select("Pressure regions", ["No pressure regions"])}
  </>;
}

const allUnits = [...units.values()].flat();

function LoadFields({model}: {model: Inventory}) {
  const [options, setOptions] = useState(allUnits);
  const changeAction = (action: string) => setOptions(units.get(action) || allUnits);
  return <>
    {field("Load ID")}
    <label>Load case<select name="Load case" defaultValue="">
      <RecordOptions ids={model.cases.map(row => row.id)}/>
    </select></label>
    <label>Target node<select name="Target node" defaultValue="">
      <RecordOptions ids={model.nodes}/>
    </select></label>
    <div className="action-frame">
      {select("Action", [...units.keys()], changeAction)}
      {select("Axes", ["Model"])}
    </div>
    <fieldset className="components">
      <legend>Signed components</legend>
      {components.map(axis => <div className="component" key={axis}>
        {field(axis)}
        {select(axis + " unit", options)}
      </div>)}
      <small>Leave unused components blank.</small>
    </fieldset>
  </>;
}

type Case = Inventory["cases"][number];

function caseList(ids: string[]) {
  return ids.map(id => {
    const label = identityLabel(id);
    return label === id && id.includes(", ") ? JSON.stringify(id) : label;
  }).join(", ");
}

function CaseRow({id, loads, points, loadKinds, inspect, busy, selected, onSelect}: Case & Pick<PanelProps,"selected"|"onSelect">
  & Pick<Inventory,"loadKinds">
  & {inspect: (id: string) => void; busy: boolean}) {
  const label = useId();
  const name = identityLabel(id);
  function link(load: string) {
    const kind=loadKinds.get(load);
    const title = loadLabel(load);
    if (!onSelect || !kind) return title;
    return <button type="button" className="case-link" disabled={busy} aria-label={"Select "+title+" in "+name}
      aria-pressed={selected?.kind===kind && selected.id===load}
      onClick={()=>onSelect({kind,id:load})}>{title}</button>;
  }
  const caption = <span id={label}>Case {name}</span>;
  return <li>
    {onSelect ? <button type="button" className="case-link" disabled={busy}
      aria-label={"Select load case "+name} aria-pressed={selected?.kind==="case" && selected.id===id}
      onClick={()=>onSelect({kind:"case", id})}>{caption}</button> : caption}
    <output aria-labelledby={label}>{!loads ? "Loads not entered" : !loads.length ? "No loads" :
      loads.map((load,i)=><span key={load}>{i!==0 && ", "}{link(load)}</span>)}</output>
    {points.length > 0 && <button type="button" disabled={busy} aria-label={"Inspect loads in " + name}
      onClick={() => inspect(id)}>Inspect</button>}
  </li>;
}

function Component({item, choose}: {item: Reading; choose: (item: Reading) => void}) {
  const label = useId();
  return <div className="load-reading">
    <span id={label}>{item.label}</span>
    <output aria-labelledby={label}>{item.shown}</output>
    {item.command && <button type="button" aria-label={"Edit " + item.label} onClick={() => choose(item)}>Edit</button>}
    {item.pending && <small><span>Assistant entry</span> · pending</small>}
  </div>;
}

export function CaseLoadPanel({session, snapshot, selected, onSelect}: PanelProps) {
  const view = snapshot.view;
  const [load, setLoad] = useState(false);
  const [opened, inspect] = useState<string>();
  if (!view) return <p>Waiting for the native model.</p>;
  return <RevisionEntry key={view.revision} session={session} view={view} load={load} setLoad={setLoad}
    opened={opened} inspect={inspect} selected={selected} onSelect={onSelect}/>;
}

type EntryProps = Pick<PanelProps, "selected" | "onSelect"> & {
  session: PanelProps["session"];
  view: View;
  load: boolean;
  setLoad: (load: boolean) => void;
  opened?: string;
  inspect: (id?: string) => void;
};

function RevisionEntry({session, view, load, setLoad, opened, inspect, selected, onSelect}: EntryProps) {
  const [model, setModel] = useState<Inventory>();
  const [editing, edit] = useState<Reading>();
  const [opening, reopen] = useReducer(n => n + 1, 0);
  const [problem, setProblem] = useState<Error | string>();
  const [busy, setBusy] = useState(false);
  const pending = useRef(false);
  useEffect(() => {
    // Why: Each revision owns its own form and read, so a later reply cannot populate a newer form.
    void inventory(session, view).then(setModel).catch(setProblem);
  }, [session, view]);
  if (!model) {
    return problem ? <p role="alert">{String(problem)}</p> : <p aria-busy="true">Reading cases…</p>;
  }
  const submit = async (form: HTMLFormElement) => {
    if (pending.current) return;
    pending.current = true;
    setBusy(true);
    setProblem(undefined);
    try {
      const data = new window.FormData(form);
      await apply(session, model, load, name => {
        if (!data.has(name)) throw Error("Missing field " + name + ".");
        return String(data.get(name));
      }, editing);
    } finally {
      pending.current = false;
      setBusy(false);
    }
  };
  const active = model.cases.find(row => row.id === opened);
  if (active?.points.length) {
    const choose = (item?: Reading) => {
      setProblem(undefined);
      edit(item);
      // Why: Edit starts a fresh form even when the same component is chosen again.
      if (item) reopen();
    };
    const others = (id: string) => model.cases.filter(row => row !== active && row.loads?.includes(id)).map(row => row.id);
    const shared = editing ? others(editing.load) : [];
    return <div className="case-entry" aria-busy={busy}>
      <fieldset disabled={busy}>
        <button type="button" onClick={() => { choose(); inspect(); }}>Back to cases</button>
        <strong>Point loads in {identityLabel(active.id)}</strong>
        {active.points.map(point => {
          const cases = others(point.id);
          const name = loadLabel(point.id);
          const chosen = selected?.kind === "point_load" && selected.id === point.id;
          return <div key={point.id} className="load-details" data-selected={chosen}>
            <div className="load-heading">
              <strong>{name}</strong>
              {onSelect && <button type="button" aria-pressed={chosen} aria-label={"Show " + name + " in model"}
                onClick={() => onSelect({kind:"point_load",id:point.id})}>Show in model</button>}
            </div>
            <small>{point.place}</small>
            {cases.length > 0 && <p>Also used in {caseList(cases)}</p>}
            {point.readings.map(item => <Component key={item.key} item={item} choose={choose}/>)}
          </div>;
        })}
      </fieldset>
      {editing && <form key={opening} autoComplete="off" className="load-change"
        onSubmit={event => { event.preventDefault(); void submit(event.currentTarget).catch(setProblem); }}>
        <fieldset disabled={busy}>
          <legend>Change {editing.label}</legend>
          {shared.length > 0 && <p>This change updates {loadLabel(editing.load)} in {caseList([active.id, ...shared])}.</p>}
          <div className="action-frame">
            <label>New value<input name="New value" type="text" autoFocus /></label>
            {select("New unit", editing.choices)}
          </div>
          {problem && <p role="alert" className="issue">{String(problem)}</p>}
          <div className="case-actions">
            <button type="button" onClick={() => choose()}>Cancel</button>
            <button type="submit" className="primary">Apply change</button>
          </div>
        </fieldset>
      </form>}
    </div>;
  }
  return <div className="case-entry" aria-busy={busy}>
    <div className="case-actions">
      {["New case", "Point load"].map((title, index) =>
        <button type="button" key={title} aria-pressed={load === Boolean(index)} disabled={busy}
          onClick={() => { setProblem(undefined); setLoad(Boolean(index)); }}>{title}</button>)}
    </div>
    <form key={String(load)} autoComplete="off"
      onSubmit={event => { event.preventDefault(); void submit(event.currentTarget).catch(setProblem); }}>
      <fieldset disabled={busy}>
        {load ? <LoadFields model={model}/> : <CaseFields/>}
      </fieldset>
      {problem && <p role="alert" className="issue">{String(problem)}</p>}
      <button type="submit" className="primary" disabled={busy}>{load ? "Add point load" : "Define case"}</button>
    </form>
    <div className="case-members">
      <h3>Loads by case</h3>
      {model.cases.length ? <ul>{model.cases.map(row => <CaseRow key={row.id} {...row} inspect={inspect} busy={busy}
        loadKinds={model.loadKinds} selected={selected} onSelect={onSelect}/>)}</ul>
        : <small>No cases in this model.</small>}
    </div>
  </div>;
}

export default {...registration, content: CaseLoadPanel} satisfies Panel;
