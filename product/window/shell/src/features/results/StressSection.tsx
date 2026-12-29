import { useEffect, useId, useMemo, useState, type RefObject } from "react";
import type { SolvedView, ViewReading } from "@swbpipe/app";
import type { Session } from "../../session.js";
import { sameSource } from "../result-export/csvProvenance.js";
import type { ResultRow, ResultTable, Source } from "../result-export/csvTable.js";
import { cell, filterKey } from "../result-export/csvValues.js";

type Published = Pick<ViewReading, "ordinal" | "row">;
type Page = {
  identity: Source; current: boolean; offset: number; total: number; located: number | null;
  rows: readonly Published[];
};
type Inventory = { source: Source; kinds: ReadonlyMap<string, string> };

function declarations(view: SolvedView, solve: string, solved: number, revision: number): Inventory {
  const source = { solve, revision: solved, state: view.state };
  if (!sameSource(view, source) || view.current !== (revision === solved) || !view.quantities) {
    throw Error("Section declarations belong to another solve.");
  }
  const kinds = new Map<string, string>();
  for (const { kind, section } of view.quantities) {
    if (kinds.has(kind) && kinds.get(kind) !== section) throw Error("Conflicting section declarations.");
    kinds.set(kind, section);
  }
  return { source, kinds };
}

export function useSections(session: Session, solve: string, solved: number, revision?: number) {
  // Why: The view includes all geometry. Keep only the declarations across row, page and unit changes.
  const { view, openedAt } = session.snapshot();
  const owner = useMemo(() => Symbol(), [session, view, openedAt, solve, solved, revision]);
  const [answer, setAnswer] = useState<{ owner: typeof owner; inventory?: Inventory }>();
  const offered = session.offered.has("read_solved_view");
  useEffect(() => {
    if (!offered || revision === undefined) return;
    let obsolete = false;
    session.send("read_solved_view", JSON.stringify({ solve, revision: solved }), { model: revision })
      .then(data => declarations(data as SolvedView, solve, solved, revision))
      .catch(() => undefined)
      .then(inventory => { if (!obsolete) setAnswer({ owner, inventory }); });
    return () => { obsolete = true; };
  }, [owner, offered, session, solve, solved, revision]);
  return { owner, offered, answer: answer?.owner === owner ? answer : undefined };
}

type Props = {
  sections: ReturnType<typeof useSections>;
  session: Session; page: ResultTable; item: ResultRow; revision: number;
  pending: boolean;
  available: RefObject<{ owner: symbol; location: { source?: Source; reading?: Partial<Published> } } | undefined>;
};

const sectionId = /:(nominal|reduced|mill)[_-]section$/;

function section(page: ResultTable, item: ResultRow, row: Published["row"], declared: string) {
  const key = (column: Parameters<typeof filterKey>[2]) => filterKey(page, item, column);
  const basis = row.basis_ref;
  const meta = row.metadata;
  const stored = cell(page, item, "unit");
  const source = cell(page, item, "source_value");
  const amount = source.slice(0, -row.unit.length - 1);
  if (row.kind !== key("kind") || row.entity_ref !== key("entity") || row.id !== key("id") ||
      !basis || basis.ref_type + ":" + basis.ref_id !== key("case") ||
      !Object.is(row.value, item.value) || !row.unit || (stored && stored !== row.unit) ||
      !source.endsWith(" " + row.unit) || !amount.trim() || !Object.is(Number(amount), row.value) ||
      meta?.location !== key("station") || meta.component !== key("component") ||
      (meta.coordinate_system?.trim() ? meta.coordinate_system : "unstated") !== key("frame")) {
    return "Unavailable";
  }
  // Why: The two sections can have identical values. The recovery suffix and final ID segment must agree.
  const method = meta.basis;
  const fixed = declared === "nominal" || declared === "reduced";
  if (fixed && (typeof method !== "string" || !/section_basis\s*=/i.test(method))) {
    const named = sectionId.exec(row.id);
    if (named && named[1] !== declared) return "Unavailable";
    return declared === "nominal" ? "Nominal" : "Reduced";
  }
  if (typeof method !== "string") return "Unstated";
  const suffix = /; section_basis=(nominal|reduced|mill)_section$/.exec(method);
  if (!suffix) return "Unstated";
  const recovery = method.slice(0, suffix.index).trim();
  if (!recovery || /section_basis\s*=/i.test(recovery)) return "Unstated";
  const name = suffix[1];
  if (fixed && name !== declared) return "Unavailable";
  if (sectionId.exec(row.id)?.[1] !== name) return "Unavailable";
  return name === "nominal" ? "Nominal" : name === "reduced" ? "Reduced" : "Mill";
}

type Request = Omit<Props, "sections" | "pending"> & { owner: symbol; declared: string };

async function read({ session, page, item, revision, available, owner, declared }: Request) {
  const { solve, revision: solved } = page.identity;
  const ordinal = item.ordinal;
  const location = available.current?.owner === owner ? available.current.location : undefined;
  const reading = location?.reading;
  if (reading?.ordinal === ordinal && reading.row && location?.source && sameSource(location.source, page.identity)) {
    return section(page, item, reading.row, declared);
  }
  if (!session.offered.has("read_result_page")) return "Unavailable";
  // Why: Reading by publication ordinal preserves the CSV selection that another preparation would replace.
  const query = { offset: ordinal, limit: 1, locate: ordinal };
  const raw = await session.send("read_result_page", JSON.stringify({ solve, revision: solved, query }),
    { model: revision }) as Page;
  if (!sameSource(raw.identity, page.identity) || raw.current !== (revision === solved) ||
      !Number.isSafeInteger(raw.total) || raw.total <= ordinal || raw.offset !== ordinal ||
      raw.located !== ordinal || raw.rows.length !== 1 || raw.rows[0].ordinal !== ordinal) {
    return "Unavailable";
  }
  return section(page, item, raw.rows[0].row, declared);
}

export function StressSection(props: Props) {
  const label = useId();
  const { session, page, item, revision, pending, available, sections } = props;
  const { owner, answer, offered } = sections;
  const inventory = answer?.inventory;
  // Why: A page-only reader may suggest a candidate by ID. Only the matching raw publication can name it.
  const candidate = sectionId.test(filterKey(page, item, "id"));
  const declared = !offered && candidate ? "published_basis" :
    inventory && sameSource(inventory.source, page.identity)
      ? inventory.kinds.get(filterKey(page, item, "kind")) : undefined;
  const applicable = declared === "published_basis" || declared === "nominal" || declared === "reduced";
  const request = useMemo(() => applicable && !pending
    ? { session, page, item, revision, available, owner, declared } : undefined,
    [session, page, item, revision, pending, available, owner, declared, applicable]);
  const [reply, setReply] = useState<{ request: typeof request; value: string }>();
  useEffect(() => {
    if (!request) return;
    let obsolete = false;
    read(request).catch(() => "Unavailable").then(value => {
      if (!obsolete) setReply({ request, value });
    });
    return () => { obsolete = true; };
  }, [request]);
  const loading = offered && !answer;
  if (loading && !candidate) return <span aria-busy="true" />;
  if (declared === "not_applicable" || (!declared && !candidate)) return null;
  const value = !loading && !applicable ? "Unavailable" :
    request && reply?.request === request ? reply.value : undefined;
  return <span className="result-reading" aria-busy={!value}>
    <span id={label}>Section basis</span>
    <output aria-labelledby={label}>{value ?? "Reading…"}</output>
  </span>;
}
