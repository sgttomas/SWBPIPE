import { useLayoutEffect, useRef, type KeyboardEvent, type ReactNode } from "react";
import type { Entry } from "./quantitySortProjection.js";
import { adjacentRow, pageRows } from "./tableGeometry.js";

export function OverflowRail({children, active, select}: {
  children: ReactNode;
  active?: Entry;
  select: (index: number) => void;
}) {
  const list = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const current = list.current?.querySelector('[data-record-id][aria-pressed="true"]');
    current?.scrollIntoView?.({block:"nearest"});
  }, [active]);

  function navigate(event: KeyboardEvent<HTMLDivElement>) {
    if (event.altKey || event.ctrlKey || event.metaKey || event.nativeEvent.isComposing) return;
    const items = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('[data-record-id]')];
    const index = items.findIndex(item => item === event.target);
    if (index < 0) return;
    const next = adjacentRow(index, event.key, items.length, pageRows(event.currentTarget, items[index]));
    if (next === undefined) return;
    event.preventDefault();
    items[next].focus();
    select(next);
  }

  return <div className="record-list" role="group" aria-label="Model records" ref={list} onKeyDown={navigate}>
    {children}
  </div>;
}
