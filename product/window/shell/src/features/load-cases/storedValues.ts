// A value not supported by the controls is shown as stored. Never interpret a
// missing choice as No, or a malformed record as an empty choice.
export type Stored<T> =
  | Readonly<{ state: "absent" }>
  | Readonly<{ state: "form"; value: T }>
  | Readonly<{ state: "not-form"; json: string }>;

export function storedJson(value: unknown): string {
  const text = JSON.stringify(value);
  return text === undefined ? String(value) : text;
}

const notForm = (value: unknown) => Object.freeze({ state: "not-form" as const, json: storedJson(value) });

export function readTestCondition(value: unknown): Stored<boolean> {
  if (value === undefined) return {state: "absent"};
  if (typeof value !== "boolean") return notForm(value);
  return {state:"form",value};
}

const KEY_MEMBERS = new Set(["temperature_condition","pressure_condition","contents_condition"]);
const MARK_MEMBERS = new Set(["use_added_weight","use_wind_exposure"]);
export const conditionFields = [...KEY_MEMBERS,...MARK_MEMBERS];

export function readConditionUse(value: unknown): Stored<Record<string,string|boolean>> {
  if (value === undefined) return {state:"absent"};
  if (!value || typeof value !== "object" || Array.isArray(value)) return notForm(value);
  for (const [member,item] of Object.entries(value)) {
    if (KEY_MEMBERS.has(member) ? !(typeof item === "string" && item.trim() !== "") : MARK_MEMBERS.has(member) ? typeof item !== "boolean" : true) return notForm(value);
  }
  return {state:"form",value:value as Record<string,string|boolean>};
}
