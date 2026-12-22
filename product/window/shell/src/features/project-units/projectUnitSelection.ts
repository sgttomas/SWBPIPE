import {projectDisplayUnits} from "@swbpipe/tables";

export const PROJECT_UNIT_KEYS = ["length", "force", "moment", "pressure", "stress", "temperature", "angle"] as const;
export type ProjectUnitKey = typeof PROJECT_UNIT_KEYS[number];
export type ProjectUnitMap = Record<ProjectUnitKey, string>;
export const SI_PROJECT_UNITS: Readonly<ProjectUnitMap> = Object.freeze({
  length: "m", force: "N", moment: "N*m", pressure: "Pa", stress: "Pa", temperature: "degC", angle: "rad"
});
export const US_CUSTOMARY_PROJECT_UNITS: Readonly<ProjectUnitMap> = Object.freeze({
  length: "in", force: "lbf", moment: "lbf*in", pressure: "psi", stress: "psi", temperature: "degF", angle: "deg"
});

export const PROJECT_UNIT_LABELS: Readonly<Record<ProjectUnitKey, string>> = Object.freeze({
  length: "Length",
  force: "Force",
  moment: "Moment",
  pressure: "Pressure",
  stress: "Stress",
  temperature: "Temperature",
  angle: "Angle"
});

export type ProjectUnitPresetId = "si" | "us_customary" | "custom";

export const PROJECT_UNIT_PRESETS: ReadonlyArray<{ id: Exclude<ProjectUnitPresetId, "custom">; label: string; units: Readonly<ProjectUnitMap> }> = [
  { id: "si", label: "SI", units: SI_PROJECT_UNITS },
  { id: "us_customary", label: "US customary", units: US_CUSTOMARY_PROJECT_UNITS }
];

export function projectUnitPresetFor(units: Readonly<ProjectUnitMap>): ProjectUnitPresetId {
  const preset = PROJECT_UNIT_PRESETS.find((candidate) => PROJECT_UNIT_KEYS.every((key) => candidate.units[key] === units[key]));
  return preset?.id ?? "custom";
}

/** The same canonical choices offered by the property inspector. */
export function projectUnitChoices(key: ProjectUnitKey): readonly string[] {
  return projectDisplayUnits.get("display_" + key) ?? [];
}

export type ProjectUnitProblem = { key: ProjectUnitKey; symbol: string; message: string };

export function projectUnitSelectionProblems(units: Readonly<Record<string, unknown>>): ProjectUnitProblem[] {
  const problems: ProjectUnitProblem[] = [];
  for (const key of PROJECT_UNIT_KEYS) {
    const raw = units[key];
    const symbol = typeof raw === "string" ? raw : "";
    if (!symbol) problems.push({ key, symbol, message: `Choose a ${key} unit.` });
    else if (!projectUnitChoices(key).includes(symbol)) {
      problems.push({key, symbol, message: `${symbol} is not a catalog unit for ${key}.`});
    }
  }
  return problems;
}

export type ComposedDefaultKind = "distributed_force" | "linear_stiffness" | "thermal_expansion";

export const COMPOSED_DEFAULTS: ReadonlyArray<{ kind: ComposedDefaultKind; label: string; dimension: string }> = [
  { kind: "distributed_force", label: "Distributed force", dimension: "force_per_length" },
  { kind: "linear_stiffness", label: "Linear stiffness", dimension: "linear_stiffness" },
  { kind: "thermal_expansion", label: "Thermal expansion", dimension: "thermal_expansion_coefficient" }
];

/**
 * How a project unit key reads. A key is absent only when the property is
 * missing or `undefined`. A present key that is not a usable symbol (non-string,
 * empty or whitespace-only) is invalid: it is never read as absent, so it never
 * lets a composition stand in for it.
 */
export type ProjectUnitKeyRead =
  | { state: "absent" }
  | { state: "valid"; symbol: string }
  | { state: "invalid"; notice: string };

export function readProjectUnitKey(units: Readonly<Record<string, unknown>>, key: string): ProjectUnitKeyRead {
  if (!Object.hasOwn(units, key) || units[key] === undefined) return { state: "absent" };
  const value = units[key];
  if (typeof value !== "string") return { state: "invalid", notice: `The ${key} unit is invalid. Choose a symbol.` };
  if (!value.trim()) return { state: "invalid", notice: `The ${key} unit is empty. Choose a symbol.` };
  return { state: "valid", symbol: value };
}

export type CompositionKind = ComposedDefaultKind | "moment" | "acceleration" | "area";

const COMPOSITIONS: Readonly<Record<CompositionKind, { parts: readonly string[]; compose: (parts: string[]) => string; dimension: string }>> = {
  distributed_force: { parts: ["force", "length"], compose: ([force, length]) => `${force}/${length}`, dimension: "force_per_length" },
  linear_stiffness: { parts: ["force", "length"], compose: ([force, length]) => `${force}/${length}`, dimension: "linear_stiffness" },
  thermal_expansion: { parts: ["temperature"], compose: ([temperature]) => `1/${temperature}`, dimension: "thermal_expansion_coefficient" },
  moment: { parts: ["force", "length"], compose: ([force, length]) => `${force}*${length}`, dimension: "moment" },
  acceleration: { parts: ["length"], compose: ([length]) => `${length}/s^2`, dimension: "acceleration" },
  area: { parts: ["length"], compose: ([length]) => `${length}^2`, dimension: "area" }
};

/** The composed symbol from the project keys, or null when a part is absent or invalid. */
export function composedDefaultSymbol(kind: CompositionKind, units: Readonly<Record<string, unknown>>): string | null {
  const { parts, compose } = COMPOSITIONS[kind];
  const symbols: string[] = [];
  for (const part of parts) {
    const read = readProjectUnitKey(units, part);
    if (read.state !== "valid") return null;
    symbols.push(read.symbol);
  }
  return compose(symbols);
}

/** A composition describes a possible unit. It never selects one or substitutes for a missing key. */
export function composedDefaultsFor(units: Readonly<Record<string, unknown>>) {
  return COMPOSED_DEFAULTS.flatMap(({kind,label,dimension}) => {
    const symbol = composedDefaultSymbol(kind, units);
    return symbol ? [{kind,label,symbol,dimension}] : [];
  });
}
