import {decimal} from "@swbpipe/tables";

class NumberToken {
  readonly digits: string;
  constructor(input: string) { this.digits = decimal(input); }
}

export function numeric(raw: string): unknown {
  return new NumberToken(raw);
}

// Why: Neither JSON.parse/stringify nor Number preserves the digits used by native validation.
export function encode(value: unknown): string {
  if (value instanceof NumberToken) return value.digits;
  if (typeof value === "number") {
    if (!Number.isFinite(value)) throw Error("Enter a finite number.");
    if (Object.is(value, -0)) return "-0.0";
  }
  if (Array.isArray(value)) return "[" + value.map(encode).join(",") + "]";
  if (value && typeof value === "object") {
    const fields = Object.entries(value).filter(([,item]) => item !== undefined);
    return "{" + fields.map(([key,item]) => JSON.stringify(key) + ":" + encode(item)).join(",") + "}";
  }
  const token = JSON.stringify(value);
  if (token === undefined) throw Error("A value is missing.");
  return token;
}
