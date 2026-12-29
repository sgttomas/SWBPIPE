import { useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore, type ComponentType } from "react";
import { RunSheet } from "@swbpipe/tables";
import { Viewport } from "@swbpipe/view3d";
import { Commands } from "./Commands.js";
import { useModelSelection } from "./features/workspace/modelSelection.js";
import { registerPanels, type Panel } from "./panels.js";
import { revisions, type Geometry, type Revisions, type Session, type Snapshot } from "./session.js";
import { EntityContextMenu, type RecordKey } from "./features/workspace/contextMenu/EntityContextMenu.js";
import { type ContextMenuEntry, type ContextMenuRequest } from "./features/workspace/contextMenu/ContextMenu.js";

type Menu = Readonly<{ key: RecordKey; request: ContextMenuRequest; entries: readonly ContextMenuEntry[] }>;
type OpenPanel = { panel: Panel; solve?: string; updated?: string };
type SurfaceProps = Readonly<{
  geometry?: Geometry;
  selected?: RecordKey;
  select: (record: RecordKey) => void;
  menu: (request: Menu) => void;
}>;
export type Surface = Readonly<{
  content: ComponentType<SurfaceProps>;
  select: SurfaceProps["select"];
  selected?: RecordKey;
}>;

export type Surfaces = Readonly<{ viewport: Surface; table: Surface }>;

type Navigation = ReturnType<typeof useModelSelection>;

function View({session, snapshot, menu, navigation}: {
  session: Session; snapshot: Snapshot; menu: SurfaceProps["menu"]; navigation: Navigation;
}) {
  const revision=snapshot.view?.revision;
  const editable=session.offered.has("apply_changes") && session.offered.has("convert_quantities");
  if (revision && editable) {
    const previews=snapshot.runs.filter(run=>run.outcome?.report.result_available)
      .map(run=>({solve:run.id,revision:run.revision,name:run.previewName}));
    return <Viewport host={session} revision={revision} previews={previews}
      selected={navigation.selected} onSelect={navigation.pick} menu={menu}
      locate={navigation.request} onReturnToModel={navigation.returnToModel}/>;
  }
  return <div className="empty-view">
    <strong>{snapshot.view ? snapshot.view.geometry.points.length : 0} nodes</strong>
    <span>Drawing unavailable in this session</span>
  </div>;
}

function Table({session,revision,menu,navigation}: {
  session: Session; revision?: number; menu: SurfaceProps["menu"]; navigation: Navigation;
}) {
  const unavailable = <div className="empty-table">Layout entry unavailable</div>;
  if (!revision) return unavailable;
  if (!session.offered.has("convert_quantities") || !session.offered.has("apply_changes")) return unavailable;
  return <RunSheet host={session} revision={revision} selected={navigation.selected}
    onSelect={navigation.select} menu={menu}/>;
}

export function Window({ session, additions, surfaces }: {
  session: Session; additions: readonly Panel[]; surfaces?: Surfaces;
}) {
  const { registry, directCommands } = useMemo(() => registerPanels(additions), [additions]);
  const snapshot = useSyncExternalStore(session.subscribe, session.snapshot);
  const navigation = useModelSelection(session, snapshot);
  const [shown, show] = useState<OpenPanel>();
  const input = useRef<Revisions | null>(null);
  const active = shown?.panel;
  const [choosing, setChoosing] = useState(false);
  const [menu, setMenu] = useState<Menu>();
  function open(panel?: Panel, solve?: string) {
    input.current = null;
    setChoosing(false);
    show(panel && { panel, solve });
  }
  const close = () => open();
  const solveActions = [...registry.values()].flatMap(panel => {
    const label = panel.solveAction?.(session);
    return label ? [{ id: panel.id, label, open: (solve: string) => open(panel, solve) }] : [];
  });
  useLayoutEffect(() => {
    let before = session.snapshot();
    return session.subscribe(() => {
      const after = session.snapshot();
      if (before.openedAt !== after.openedAt) {
        input.current = null;
        show(current => current && { panel: current.panel });
      }
      for (const candidate of registry.values()) {
        if (!candidate.reveal?.(before, after)) continue;
        // Why: An event can arrive after the person has started typing or moved on from a running job.
        const editing = input.current && input.current.model === revisions(after).model;
        const progress = before.runs !== after.runs && before.runs.length === after.runs.length;
        show(current => {
          if (current?.panel.id === candidate.id) return current;
          if (current && (editing || progress)) return { ...current, updated: candidate.title };
          return { panel: candidate };
        });
      }
      if (before.view !== after.view) setMenu(undefined);
      before = after;
    });
  }, [registry, session]);
  const inspectors = [...registry.values()].filter(panel => panel.selectionAction);
  const viewport = surfaces?.viewport;
  const table = surfaces?.table;
  const props = { geometry: snapshot.view?.geometry, menu: setMenu };
  const stale = snapshot.runs.filter(run => run.outcome?.report.result_available &&
    (!run.outcome.current || run.revision !== snapshot.view?.revision));
  return <main className="app-shell" aria-label="Workspace" onKeyDown={event => {
    if (event.key === "Escape" && !event.defaultPrevented) {
      if (choosing) setChoosing(false);
      else close();
    }
  }}>
    <header className="toolbar" aria-label="Workspace toolbar">
      <h1><svg aria-hidden="true" width="28" height="28" viewBox="0 0 28 28">
        <path d="M3 19H10Q14 19 14 15V12Q14 8 18 8H25M3 15V23M25 4V12"
          fill="none" stroke="currentColor" strokeWidth="3" /></svg>SWBPIPE</h1>
      <nav aria-label="Panels">
        <button type="button" aria-label="Panels" aria-expanded={choosing} onClick={() => setChoosing(!choosing)}>
          Panels <span aria-hidden="true">⌄</span>
        </button>
        {navigation.selected && inspectors.filter(panel => panel.id !== active?.id).map(panel =>
          <button className="inspect-selection" key={panel.id} type="button"
            title={panel.title + " · " + navigation.selected!.id}
            onClick={() => open(panel)}>{panel.selectionAction}</button>)}
        {choosing && <div className="panel-picker">
          {[...registry.values()].map(panel => <button type="button" key={panel.id} aria-pressed={panel.id === active?.id}
            title={panel.example} onClick={() => open(panel === active ? undefined : panel)}>{panel.title}</button>)}
        </div>}
      </nav>
      <Commands key={session.windowKey} session={session} directCommands={directCommands} />
    </header>
    <div className="work" key={navigation.document}>
      <div className="surfaces">
        <section className="viewport" aria-label="3D view">
          <h2>3D view</h2>
          {viewport ? <viewport.content {...props} selected={viewport.selected} select={viewport.select} /> :
            <View session={session} snapshot={snapshot} menu={setMenu} navigation={navigation} />}
        </section>
        <section className="layout" aria-label="Layout table">
          <h2>Layout table</h2>
          {table ? <table.content {...props} selected={table.selected} select={table.select} /> :
            <Table session={session} revision={snapshot.view?.revision} menu={setMenu} navigation={navigation}/>}
        </section>
      </div>
      {active && <aside aria-label={active.title} onChangeCapture={() => { input.current = revisions(snapshot); }}>
        <div className="panel-heading"><h2>{active.title}</h2>
          <button type="button" className="close" aria-label="Close panel" onClick={close}>×</button>
        </div>
        <div className="panel-body">
          <active.content key={active.id} snapshot={snapshot} session={session} close={close}
            selected={navigation.selected} onSelect={navigation.select} onLocateResult={navigation.locate}
            drawingNavigation={navigation.drawingNavigation}
            initialSolve={shown.solve} solveActions={solveActions} />
        </div>
      </aside>}
    </div>
    <footer className="status" aria-label="Session status">
      <span className="session-indicator" />Native session
      {stale.length > 0 && <span className="stale-preview">
        <span id="stale-count">Stale results</span>{" "}
        <output aria-labelledby="stale-count" title={stale.map(run =>
          (run.previewName ?? run.id)+" · revision "+run.revision).join(", ")}>{stale.length}</output>
      </span>}
      <span id="revision-label">Revision</span>
      <strong aria-labelledby="revision-label">{snapshot.view ? snapshot.view.revision : "Unavailable"}</strong>
      {navigation.selected && <span className="selected-record" title={navigation.selected.id}>
        <span id="selection-label">Selected</span>{" "}
        <output aria-labelledby="selection-label">{navigation.selected.kind.replaceAll("_", " ")} · {navigation.selected.id}</output>
      </span>}
      {shown?.updated && <span role="status">{shown.updated} updated</span>}
    </footer>
    {menu && <EntityContextMenu target={menu.key} env={{ entries: () => menu.entries }} request={menu.request}
      leading={inspectors.map(panel => ({
        kind: "command", id: "inspect-" + panel.id, label: panel.title + " · " + menu.key.id,
        run: () => {navigation.select(menu.key); open(panel);},
      }))}
      onClose={() => setMenu(undefined)} />}
  </main>;
}
