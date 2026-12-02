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
/** `background`: converted for a view's own showing (a table's sort and edit eligibility), not because the person acted;
 * a refusal of the window's writes then says no closed notice again (DEL-07-07). */
export async function convertDisplayQuantities(
  items: DisplayQuantityRequest[],
  options: { background?: boolean } = {}
): Promise<DisplayQuantityResult[]> {
  const input = { items };
  const result = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window
    ? await invokeWithIngress<{
      items: DisplayQuantityResult[];
      error?: {
        code: string;
        message: string;
      };
    }>("convert_display_quantities", { input }, { background: options.background === true })
    : JSON.parse((await loadWasmEngine()).convertDisplayQuantitiesJson(JSON.stringify(input)));
  if (result.error) {
    throw new Error(`${result.error.code}: ${result.error.message}`);
  }
  return result.items;
}
