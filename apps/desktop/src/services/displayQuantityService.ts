import { invokeWithIngress } from "./nativeIngress";
import { loadWasmEngine } from "./wasmEngine/loadWasmEngine";
export type DisplayQuantityRequest = {
  id: string;
  value: number;
  from_unit: string;
  to_unit: string;
  dimension_id: string;
};
export type DisplayQuantityResult = {
  id: string;
  status: "converted";
  value: number;
  unit: string;
} | {
  id: string | null;
  status: "unavailable";
  message: string;
};
/** `act`: converted for the person's own act (a point they placed), not for a view's showing; only what a refusal of the
 * window's writes says again depends on it (DEL-07-07). */
export async function convertDisplayQuantities(
  items: DisplayQuantityRequest[],
  options: { act?: true } = {}
): Promise<DisplayQuantityResult[]> {
  const input = { items };
  const result = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window
    ? await invokeWithIngress<{
      items: DisplayQuantityResult[];
      error?: {
        code: string;
        message: string;
      };
    }>("convert_display_quantities", { input }, options)
    : JSON.parse((await loadWasmEngine()).convertDisplayQuantitiesJson(JSON.stringify(input)));
  if (result.error) {
    throw new Error(`${result.error.code}: ${result.error.message}`);
  }
  return result.items;
}
