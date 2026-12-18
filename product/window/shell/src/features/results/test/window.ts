import "../../../test/dom.js";
import { test } from "node:test";
import assert from "node:assert/strict";
import { cleanup, fireEvent, screen } from "@testing-library/react";
export { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
export { assert };
export * from "./page.js";

export function example(title: string, exercise: () => Promise<void>) {
  test(title, async () => {
    try {
      await exercise();
    } finally {
      cleanup();
    }
  });
}

export const click = (name: string) => fireEvent.click(screen.getByRole("button", {name}));
export const ready = () => screen.findByRole("table", { name: "Solved results" });

if (import.meta.main) example("the result trial starts without a table", async () => {
  assert.ok(screen.queryByRole("table") === null);
});
