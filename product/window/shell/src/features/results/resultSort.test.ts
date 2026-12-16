import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { emulateDetailFilter } from "../../test-support/resultDetailEmulation";
import { pageFollowsSortRule, resultSortPermutation, sortResultRows, type ResultSortOrder } from "./resultSort";
import type { RowLabels } from "./resultSemantics";

/** The fixture's filters read no family, so its rows need no semantics. */
const LABELS: RowLabels = { semantics: () => { throw new Error("no semantics"); }, family: () => "other", dimension: () => null, category: () => "physical_quantity" };

/** The order by value on the whole-value route, against the hand-worked orders of
 * `fixtures/results/result_sort_cases.json`, which the native query is checked against too
 * (`result_detail_tests.rs`), so both routes give the same order for the same rows. */
type SortCase = { name: string; order: ResultSortOrder; filter: Record<string, unknown>; page_size: number; expected: number[] };
const FIXTURE = JSON.parse(readFileSync(resolve(__dirname, "../../../../../fixtures/results/result_sort_cases.json"), "utf8")) as { results: Record<string, unknown>[]; cases: SortCase[] };

describe("the results tables' order by value", () => {
  it("parses negative zero as negative zero, so the tie of 0 and -0 is exercised", () => {
    expect(Object.is(FIXTURE.results[5].value, -0)).toBe(true);
  });

  for (const item of FIXTURE.cases) {
    it(`${item.name}: the rows the filter admits, in the hand-worked order, page by page`, () => {
      // The filter is the native query's (its TypeScript oracle), so the sort sees the same rows.
      const admitted = emulateDetailFilter(FIXTURE.results as never, LABELS, item.filter as never);
      const ordered = sortResultRows(admitted.map((ordinal) => ({ ...FIXTURE.results[ordinal], ordinal })), item.order).map((row) => row.ordinal);
      expect(ordered).toEqual(item.expected);
      // Pages of the sorted rows rejoin to the whole order, and each page passes the layout check.
      const pages: number[][] = [];
      for (let at = 0; at < ordered.length; at += item.page_size) pages.push(ordered.slice(at, at + item.page_size));
      expect(pages.flat()).toEqual(item.expected);
      if (item.order !== "publication") {
        for (const page of pages) expect(pageFollowsSortRule(page.map((ordinal) => ({ ordinal, row: FIXTURE.results[ordinal] })), item.order)).toBe(true);
      }
    });
  }

  it("is stable for ties and leaves the input untouched", () => {
    const rows = [{ value: 2, unit: "mm" }, { value: -2, unit: "mm" }, { value: 2, unit: "mm" }];
    const before = JSON.stringify(rows);
    expect(resultSortPermutation(rows, "magnitude_descending")).toEqual([0, 1, 2]);
    expect(resultSortPermutation(rows, "magnitude_ascending")).toEqual([0, 1, 2]);
    expect(JSON.stringify(rows)).toBe(before);
  });

  it("the page check refuses a page out of the rule's order", () => {
    const rows = FIXTURE.results;
    const at = (ordinals: number[]) => ordinals.map((ordinal) => ({ ordinal, row: rows[ordinal] }));
    expect(pageFollowsSortRule(at([3, 0]), "magnitude_descending")).toBe(false); // a tie out of publication order
    expect(pageFollowsSortRule(at([10, 0]), "magnitude_descending")).toBe(false); // 3 N before 5 N
    expect(pageFollowsSortRule(at([1, 0]), "magnitude_descending")).toBe(false); // a row without a number first
    expect(pageFollowsSortRule(at([0, 2, 3]), "magnitude_descending")).toBe(false); // a unit group split
    expect(pageFollowsSortRule(at([9, 1]), "magnitude_descending")).toBe(false); // rows without a number out of order
  });
});
