import {display, elements, entered, isQuantity, value, type Entry, type Row, type Sheet} from "./runSheetModel.js";

export type Column = Readonly<{
  key: string;
  label: string;
  field: string;
  condition?: string;
  choices?: string[];
  quantity?: boolean;
}>;
export type Offer = {record: string; entry: Entry};
export type Offers = Map<string, Offer>;
export type Typed = Record<string, string>;

export function columns(rows: Row[]): Column[] {
  const refs = (kind:string): string[] => rows.filter(row => row.kind === kind).map(row => row.id);
  const list: Column[] = [
    {key:"material", field:"material", label:"Material", choices:refs("material")},
    {key:"section", field:"section", label:"Section", choices:refs("section")},
    {key:"installation_temperature", field:"installation_temperature", label:"Installation temperature", quantity:true},
    {key:"exposed_to_wind", field:"exposed_to_wind", label:"Wind exposure", choices:["true","false"]},
  ];
  for (const [label, key] of [["Insulation","insulation"],["Lining","lining"],["Coating","coating"]]) {
    for (const part of ["thickness","density"]) {
      const field = key + "_" + part;
      list.push({key:field, field, label:label+" "+part, quantity:true});
    }
  }
  for (const condition of refs("condition")) {
    for (const [field,label] of [["temperature","Temperature"],["pressure","Gauge pressure"],
      ["contents_name","Contents"],["contents_density","Contents density"]]) {
      list.push({key:condition+"."+field, field, condition, label:label+" · "+condition, quantity:field!=="contents_name"});
    }
  }
  return list;
}

function same(a: Entry, b: Entry) {
  const x=a.value, y=b.value;
  if (isQuantity(x)) {
    if (isQuantity(y)) return x.unit===y.unit && Object.is(x.value,y.value);
    return false;
  }
  return x===y;
}

export function owner(rows: Row[], row: Row, column: Column) {
  if (!column.condition) return row;
  return rows.find(item => item.kind === "operating_values" &&
    value(item,"element") === row.id && value(item,"condition") === column.condition);
}

function replacedSpans(rows: Row[]) {
  return new Set(rows.filter(row => row.kind==="expansion_joint").map(row => value(row,"replaces_span")));
}

function activeRows(rows: Row[]) {
  const replaced = replacedSpans(rows);
  return rows.filter(row => elements.has(row.kind) && !replaced.has(row.id));
}

export function offers(rows: Row[], node: string): Offers {
  const proposed: Offers = new Map();
  if (!node) return proposed;
  const members = activeRows(rows);
  const incoming = members.filter(row => value(row,"to_node") === node);
  const neighbours = incoming.length ? incoming :
    members.filter(row => ["from_node","branch_node","run_node"].some(key => value(row,key) === node));
  if (!neighbours.length) return proposed;
  for (const column of columns(rows)) {
    const [first,...others] = neighbours.map<Row|undefined>(row => owner(rows,row,column));
    if (!first) continue;
    const entry = entered(first,column.field);
    if (!entry) continue;
    if (others.every(row => {
      const next = row && entered(row,column.field);
      return next && same(entry,next);
    })) proposed.set(column.key,{record:first.id,entry});
  }
  return proposed;
}

/** Follow source identities through successive carries, including assignments saved with a condition. */
export function reached(rows: Row[], from: Row, column: Column): Set<string> {
  const source = owner(rows,from,column);
  const elements = new Set<string>();
  if (!source) return elements;
  const children = new Map<string, Row[]>();
  for (const row of rows) {
    const origin = entered(row, column.field)?.source.origin;
    if (!origin) continue;
    if (!origin.record) continue;
    if (origin.kind === "carried" && origin.field === column.field) {
      const entries: Row[] = children.get(origin.record) || [];
      entries.push(row);
      children.set(origin.record,entries);
    }
  }
  const visited = new Set([source.id]);
  const replaced = replacedSpans(rows);
  for (const id of visited) {
    const group: Row[] = children.get(id) || [];
    for (const child of group) {
      if (visited.has(child.id)) continue;
      visited.add(child.id);
      const member = child.kind === "operating_values" ? String(value(child,"element")) : child.id;
      if (!replaced.has(member)) elements.add(member);
    }
  }
  return elements;
}

export function cell(draft: Typed, carried: Offers, key: string) {
  if (Object.hasOwn(draft,key)) return {text:draft[key], mark:draft[key] ? "Entered" : "Cleared"};
  const offer=carried.get(key);
  if (!offer) return {text:"",mark:""};
  const credit=offer.entry.source.pending ? " · assistant, pending" : "";
  return {text:display(offer.entry.value),mark:"Carried from "+offer.record+credit};
}

export function visibleRows(sheet: Sheet) {
  return activeRows(sheet.document.records);
}
