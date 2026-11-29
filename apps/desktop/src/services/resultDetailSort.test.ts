import { describe, expect, it } from "vitest";
import { RESULT_DETAIL_KINDS, RESULT_DETAIL_VERSION, ResultDetailMalformed, decodeRowsPage, queryResultRows, type ResultDetailInvoke } from "./resultDetail";

// The rows response's layout checks under an order by value and a located row
// (`query_preview_mechanics_job_rows {sort, locate}`; `resultSort.ts`).

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any
const ROWS: Record<number, Json> = {
  0: { id: "a", value: 5, unit: "N" },
  1: { id: "b", value: "x", unit: "N" },
  2: { id: "c", value: -12.5, unit: "N*m" },
  3: { id: "d", value: -5, unit: "N" },
  10: { id: "k", value: 3, unit: "N" }
};

function response(ordinals: number[], extra: Json = {}, total = 11): Uint8Array {
  const texts = ordinals.map((ordinal) => JSON.stringify(ROWS[ordinal]));
  const header = { document_kind: RESULT_DETAIL_KINDS.rows, version: RESULT_DETAIL_VERSION, job_id: "j", total, offset: 0, returned: ordinals.length, truncated: false, ordinals, lengths: texts.map((text) => new TextEncoder().encode(text).length), ...extra };
  return encode(header, texts);
}

function encode(header: Json, texts: string[]): Uint8Array {
  const head = new TextEncoder().encode(JSON.stringify(header));
  const body = new TextEncoder().encode(texts.join(""));
  const out = new Uint8Array(16 + head.length + body.length);
  out.set(new TextEncoder().encode("SWBDETv1"), 0);
  new DataView(out.buffer).setBigUint64(8, BigInt(head.length), true);
  out.set(head, 16);
  out.set(body, 16 + head.length);
  return out;
}

describe("a sorted rows response", () => {
  it("is read in the stated order when it follows the rule", () => {
    const page = decodeRowsPage(response([0, 3, 10, 2, 1], { sort: "magnitude_descending" }), "magnitude_descending");
    expect(page.rows.map((row) => row.ordinal)).toEqual([0, 3, 10, 2, 1]);
  });

  it("is refused when its order is not the one asked for, or not the rule's", () => {
    const refused = (bytes: Uint8Array, sort: Parameters<typeof decodeRowsPage>[1]) => expect(() => decodeRowsPage(bytes, sort)).toThrow(ResultDetailMalformed);
    refused(response([0, 3], { sort: "magnitude_ascending" }), "magnitude_descending");
    refused(response([0, 3]), "magnitude_descending");
    refused(response([3, 0], { sort: "magnitude_descending" }), "magnitude_descending");
    refused(response([10, 0], { sort: "magnitude_descending" }), "magnitude_descending");
    refused(response([0, 0], { sort: "magnitude_descending" }), "magnitude_descending");
    // Publication order keeps its own check: ascending ordinals and no stated order.
    refused(response([3, 0]), "publication");
    refused(response([0, 3], { sort: "magnitude_descending" }), "publication");
  });

  it("states a located row's position, or none, and is refused for another row's", () => {
    expect(decodeRowsPage(response([0], { sort: "magnitude_descending", located: { ordinal: 10, index: 2 } }), "magnitude_descending", 10).located).toBe(2);
    expect(decodeRowsPage(response([0], { located: { ordinal: 4, index: null } }), "publication", 4).located).toBeNull();
    expect(decodeRowsPage(response([0])).located).toBeUndefined();
    expect(() => decodeRowsPage(response([0], { located: { ordinal: 3, index: 1 } }), "publication", 10)).toThrow(ResultDetailMalformed);
    expect(() => decodeRowsPage(response([0], { located: { ordinal: 10, index: 11 } }), "publication", 10)).toThrow(ResultDetailMalformed);
    expect(() => decodeRowsPage(response([0], { located: { ordinal: 10, index: 1 } }))).toThrow(ResultDetailMalformed);
  });

  it("asks for an order and a located row only when given, so a plain query is the request it was", async () => {
    const sent: Json[] = [];
    const invoke: ResultDetailInvoke = async (_command, args) => { sent.push(args); return response([0]); };
    await queryResultRows(invoke, "j", {}, 0, 1);
    expect(sent[0]).toEqual({ jobId: "j", filter: {}, offset: 0, limit: 1 });
    const sorted: ResultDetailInvoke = async (_command, args) => { sent.push(args); return response([0], { sort: "magnitude_descending", located: { ordinal: 3, index: 1 } }); };
    await queryResultRows(sorted, "j", {}, 0, 1, "magnitude_descending", 3);
    expect(sent[1]).toEqual({ jobId: "j", filter: {}, offset: 0, limit: 1, sort: "magnitude_descending", locate: 3 });
  });

  // PR 626 review finding 2 (the reviewer's probe): a page with ordinals 3 and 10 at positions 3 and 4.
  it("is refused when a located row disagrees with the page it came with", () => {
    const at = (located: Json) => encode({ document_kind: RESULT_DETAIL_KINDS.rows, version: RESULT_DETAIL_VERSION, job_id: "j", total: 11, offset: 3, returned: 2, truncated: false, ordinals: [3, 10], lengths: [3, 10].map((o) => new TextEncoder().encode(JSON.stringify(ROWS[o])).length), sort: "magnitude_descending", located }, [3, 10].map((o) => JSON.stringify(ROWS[o])));
    expect(decodeRowsPage(at({ ordinal: 3, index: 3 }), "magnitude_descending", 3).located).toBe(3);
    expect(decodeRowsPage(at({ ordinal: 0, index: 1 }), "magnitude_descending", 0).located).toBe(1);
    expect(decodeRowsPage(at({ ordinal: 0, index: null }), "magnitude_descending", 0).located).toBeNull();
    for (const located of [{ ordinal: 3, index: 4 }, { ordinal: 3, index: null }, { ordinal: 3, index: 9 }, { ordinal: 0, index: 3 }]) {
      expect(() => decodeRowsPage(at(located), "magnitude_descending", located.ordinal), JSON.stringify(located)).toThrow(ResultDetailMalformed);
    }
  });
});
