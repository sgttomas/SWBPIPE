import { numeric as decimalValue } from "../entry/controls.js";

export type DraftRecord = Record<string,unknown>;

function record(value: unknown): DraftRecord {
  return typeof value === "object" && value !== null && !Array.isArray(value) ? value as DraftRecord : {};
}

function setMember(row: DraftRecord, key: string, value: unknown) {
  const next = {...row};
  if (value === "" || value === undefined) delete next[key];
  else next[key] = value;
  return next;
}

export const clone = <T,>(value: T): T => structuredClone(value);

/** Converts entered text in quantity slots (`{value, unit}`) and in the named
 * plain-number keys to JSON numbers. A blank entry is an absent key; an empty
 * quantity is an absent quantity. Text that is not a finite number cannot be a
 * JSON number, so it is reported instead of being sent. Every other key is
 * passed through unchanged. */
export function toPayload(value: unknown, numberKeys: readonly string[] = ["factor"], path = "Input"): unknown {
  if (Array.isArray(value)) return value.map((item, index) => toPayload(item, numberKeys, `${path} ${index + 1}`));
  if (!value || typeof value !== "object") return value;
  const entries = Object.entries(value as DraftRecord);
  // A quantity is `{value, unit}` with a scalar value. A record whose only key
  // is `value` but whose value is itself an object (for example a partly
  // filled boundary_motion row) is a structure, so it is passed through and the
  // engine names what is missing (T1_WP7_FINAL_REVIEW N4).
  const draft = value as DraftRecord;
  const scalarValue = !Object.hasOwn(draft, "value") || draft.value === null || typeof draft.value !== "object";
  if (entries.length > 0 && entries.every(([key]) => key === "value" || key === "unit") && scalarValue) {
    const out: DraftRecord = {};
    for (const [key, item] of entries) {
      if (key === "value") {
        const number = numeric(item, `${path} value`);
        if (number !== undefined) out.value = number;
      } else if (typeof item === "string" ? item !== "" : item !== undefined) out[key] = item;
    }
    return Object.keys(out).length ? out : undefined;
  }
  const out: DraftRecord = {};
  for (const [key, item] of entries) {
    const label = `${path} ${key.replaceAll("_", " ")}`;
    const next = numberKeys.includes(key) ? numeric(item, label) : toPayload(item, numberKeys, label);
    if (next !== undefined) out[key] = next;
  }
  return out;
}

function numeric(value: unknown, label: string): unknown {
  if (typeof value === "number" && Number.isFinite(value)) return value;
  if (value === undefined || value === null || (typeof value === "string" && value.trim() === "")) return undefined;
  const text = String(value).trim();
  try {
    return decimalValue(text);
  } catch {
    throw new Error(label + " must be a finite number.");
  }
}

/** Discriminant change keeps only the keys that belong to the new variant. */
export function switchVariant(current: unknown, tag: string, value: string, variants: Record<string, readonly string[]>): DraftRecord | undefined {
  if (!value) return undefined;
  const allowed = variants[value] ?? [];
  const source = record(current);
  const next: DraftRecord = { [tag]: value };
  for (const key of allowed) if (source[key] !== undefined) next[key] = source[key];
  return next;
}

export function Text({ label, value, onChange, choices }: { label: string; value: unknown; onChange: (value: string) => void; choices?: readonly string[] }) {
  const entered = typeof value === "string" ? value : "";
  return <label>{label}
    {choices ? <select aria-label={label} value={entered} onChange={e => onChange(e.target.value)}>
      <option value="">Not provided</option>
      {Array.from(new Set([...choices, ...(entered ? [entered] : [])])).map(item => <option key={item} value={item}>{item}</option>)}
    </select> : <input aria-label={label} value={entered} onChange={e => onChange(e.target.value)} />}
  </label>;
}

export function NumberText({ label, value, onChange }: { label: string; value: unknown; onChange: (value: string) => void }) {
  return <label>{label}<input aria-label={label} inputMode="decimal" value={value === undefined || value === null ? "" : String(value)} onChange={e => onChange(e.target.value)} /></label>;
}

/** A quantity slot: an explicit value and an explicit unit, no default unit. */
export function Quantity({ label, dimension, value, onChange }: { label: string; dimension: string; value: unknown; onChange: (value: unknown) => void }) {
  const q = record(value);
  const edit = (key: "value" | "unit", text: string) => {
    const next = setMember(q, key, text);
    onChange(Object.keys(next).length ? next : undefined);
  };
  return <fieldset>
    <legend>{label} ({dimension}; unit required)</legend>
    <label>Value<input aria-label={`${label} value`} inputMode="decimal" value={q.value === undefined ? "" : String(q.value)} onChange={e => edit("value", e.target.value)} /></label>
    <label>Unit<input aria-label={`${label} unit`} value={typeof q.unit === "string" ? q.unit : ""} onChange={e => edit("unit", e.target.value)} /></label>
  </fieldset>;
}

export function member(value: DraftRecord, key: string, next: unknown): DraftRecord {
  return setMember(value, key, next);
}

export function rows(value: unknown): DraftRecord[] | undefined {
  return Array.isArray(value) ? value as DraftRecord[] : undefined;
}

export function replaceAt<T>(list: T[], index: number, next: T): T[] {
  return list.map((item, i) => i === index ? next : item);
}
