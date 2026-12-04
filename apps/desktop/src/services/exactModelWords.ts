// The sentences a person reads about the one blank model, which is an exact-route (EX) document, and about
// the values the exact route asks for where a model is authored (cleanup C1). Each sentence is held here once,
// and every path that shows it reads it from here.

/** The name a new blank project takes. */
export const BLANK_PROJECT_NAME = "Blank Local Model";

/** The blank's one diagnostic (BLANK_PROJECT_AUTHORING_TARGET). It names the one engineering setting a blank
 * states, its shear model, and where the person changes it. */
export const BLANK_PROJECT_MESSAGE =
  "Blank local model document is intentionally incomplete; no fixture entities, hidden loads or engineering values were inserted. Its one stated setting is shear deformation in straight members, included (Timoshenko), which the person can change in Loads › Analysis settings.";

/** What New Blank says once the blank is the session. The native smoke and the agent journey wait for its
 * prefix "Created blank local model document". */
export const BLANK_CREATED_MESSAGE =
  "Created blank local model document without fixture entities, engineering values or external file copies.";

/** Where an exact-route document's beam theory is changed, after its stated choice (Model settings). */
export const SHEAR_MODEL_EXACT_NOTE = "Change it in Loads › Analysis settings.";
/** The same, as the Inspector's closed Model settings line says it after the choice. */
export const SHEAR_MODEL_EXACT_WHERE = "set in Loads › Analysis settings";

/** The first sentence of Analysis settings on a document that carries the current pressure profile. */
export const PRESSURE_PROFILE_LEAD = "Load cases can carry pressure regions.";

// Materials on an exact-route document: the form asks for E and Poisson's ratio; G is shown as derived.
export const POISSON_RATIO_LABEL = "Poisson's ratio";
export const POISSON_RATIO_REFUSAL = "Enter Poisson's ratio, a number greater than −1 and less than 0.5.";
/** The derived shear modulus, once E and ν are both entered: `{G} {unit}` follows the colon. */
export function derivedShearModulusLine(shown: string): string {
  return `Shear modulus G = E / (2(1 + ν)): ${shown}, derived from E and ν; not entered.`;
}
export const DERIVED_SHEAR_MODULUS_PENDING = "Shear modulus: derived from E and ν once both are entered.";
export const DERIVED_SHEAR_MODULUS_LABEL = "Shear modulus (derived from E and ν)";
/** The Materials grid's column titles on an exact-route document. */
export const POISSON_COLUMN_TITLE = "Poisson";
export const DERIVED_SHEAR_COLUMN_TITLE = "Shear (derived)";
/** Library apply, E/ν mode, on an exact-route document. */
export const LIBRARY_E_NU_OPTION = "E/ν: E and ν with the isotropic E/ν basis; G is derived as E/(2(1+ν)), not stored";
export const LIBRARY_E_NU_NEEDS_NU =
  "E/ν mode needs poisson_ratio (ν), and the record has none. Choose a record that provides ν, or enter the material's E and ν in Create Material.";
export const LIBRARY_G_NOT_COPIED = "shear_modulus: not copied; this model derives G from E and ν.";

// A pipe's section on an exact-route document: corrosion allowance and mill tolerance start at 0.
export const CORROSION_ALLOWANCE_LABEL = "Corrosion allowance";
export const MILL_TOLERANCE_LABEL = "Mill tolerance";
/** A section field's label with the length unit it is entered in, as ruled: "Corrosion allowance ({length unit})". */
export function withLengthUnit(label: string, unit: string): string {
  return unit.trim() ? `${label} (${unit.trim()})` : label;
}
/** The product's default for both, prefilled in the form and written by the person's Apply (DEL-07-03 REQ-010). */
export const SECTION_ALLOWANCE_DEFAULT = "0";
export const SECTION_ALLOWANCE_FORM_NOTE =
  "Corrosion allowance and mill tolerance start at 0, the product's default for none; change either to your own value. The values shown are written to the model when you apply.";
export const SECTION_ALLOWANCE_SHEET_NOTE =
  "Corrosion allowance and mill tolerance start at 0, the product's default for none, and carry down the sheet like other section values; change either to your own value.";
/** The run sheet's refusal of a cleared cell with nothing above it, or `-`, on an exact-route document: the member is
 * never zeroed and never absent (Agent 0's ruling, PR 703 round one). */
export const CORROSION_ALLOWANCE_SHEET_REFUSAL = "Enter a corrosion allowance, 0 for none.";
export const MILL_TOLERANCE_SHEET_REFUSAL = "Enter a mill tolerance, 0 for none.";
/** The run sheet's stored source note on an exact-route document's operations (PR 703 round two); a document without
 * the exact contract keeps `RUN_SHEET_SOURCE_NOTE` (runSheetBatch.ts), which stays true there. Agent 0's ruled text. */
export const RUN_SHEET_EXACT_SOURCE_NOTE =
  "Run-sheet row values as entered or shown inherited; a corrosion allowance or mill tolerance not entered is the product's stated default, 0, as shown in the row; no other value is suggested or defaulted.";
export const SHARED_SECTION_ALLOWANCE_NOTE =
  "A shared section holds outside diameter and wall thickness. Corrosion allowance and mill tolerance belong to each pipe and are entered where the pipe is made, starting at 0.";

// A load case on an exact-route document.
/** A case's Pressure summary for an explicit empty region list, and for a case not given one. */
export const CASE_NO_PRESSURE_SUMMARY = "no pressure (no pressure regions)";
export const CASE_REGIONS_NOT_GIVEN_SUMMARY = "not given";
/** The regions editor's fact line for an explicit empty region list. */
export const CASE_NO_PRESSURE_FACT = "This case carries no pressure: it has no pressure regions.";
