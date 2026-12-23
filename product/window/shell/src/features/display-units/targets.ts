import {projectDisplayUnits, type TableRow} from "@swbpipe/tables";
import {isProjectUnitKey} from "../project-units/missingProjectUnit.js";
import {storedExportProjectUnit} from "../project-units/exportProjectUnits.js";

export type DisplayUnitPreference = "entered" | "SI" | "US" | "project";

/** Catalog symbols only. The native side converts each quantity. */
export const DISPLAY_TARGETS: Readonly<Record<string, { SI: string; US?: string }>> = {
  dimensionless: { SI: "1", US: "1" }, slope: { SI: "1", US: "1" },
  length: { SI: "m", US: "in" }, displacement: { SI: "m", US: "in" },
  mass: { SI: "kg", US: "lb" }, time: { SI: "s", US: "s" },
  temperature: { SI: "K", US: "degF" }, temperature_interval: { SI: "K", US: "degF" },
  angle: { SI: "rad", US: "deg" }, rotation: { SI: "rad", US: "deg" },
  force: { SI: "N", US: "lbf" }, force_per_length: { SI: "N/m", US: "lbf/ft" },
  moment: { SI: "N*m", US: "lbf*ft" }, pressure: { SI: "Pa", US: "psi" },
  stress: { SI: "Pa", US: "psi" }, area: { SI: "m^2", US: "in^2" },
  volume: { SI: "m^3", US: "in^3" }, density: { SI: "kg/m^3", US: "lb/in^3" },
  linear_stiffness: { SI: "N/m", US: "lbf/in" }, rotational_stiffness: { SI: "N*m/rad" },
  velocity: { SI: "m/s" }, acceleration: { SI: "m/s^2" },
  thermal_conductivity: { SI: "W/(m*K)" }, specific_heat: { SI: "J/(kg*K)" },
  thermal_expansion_coefficient: { SI: "1/K" }, second_moment_area: { SI: "m^4", US: "in^4" },
  section_modulus: { SI: "m^3", US: "in^3" }, mass_per_length: { SI: "kg/m", US: "lb/ft" },
  frequency: {SI:"Hz", US:"Hz"}, volume_per_length: { SI: "m^3/m", US: "in^2" }
};

export function projectTarget(project:TableRow | undefined, dimension:string) {
  const key = dimension === "temperature_interval" ? "temperature" : dimension;
  return project && isProjectUnitKey(key) ? storedExportProjectUnit(project,key) : undefined;
}

const otherSymbols = new Map<string,string>([
  ["1","dimensionless"],["kg","mass"],["lb","mass"],["s","time"],["Hz","frequency"],
  ["kg/m","mass_per_length"],["lb/ft","mass_per_length"],["m/s","velocity"],["m/s^2","acceleration"],
  ["kg/m^3","density"],["lb/in^3","density"],["N*m/rad","rotational_stiffness"],
  ["1/K","thermal_expansion_coefficient"],["1/degC","thermal_expansion_coefficient"],["1/degF","thermal_expansion_coefficient"],
]);

/** Identical symbols may represent different quantities. Keep the record's field meaning. */
export function displayDimension(field:string, unit:string) {
  if (field === "interval") return "temperature_interval";
  if (field === "elastic_modulus" || field === "shear_modulus") return "stress";
  if (unit === "C") return "temperature";
  for (const [key,symbols] of projectDisplayUnits) {
    if (symbols.includes(unit)) return key.slice("display_".length);
  }
  if (/^(k?N|lbf)\/(mm|m|in|ft)$/.test(unit)) {
    return /stiffness$|^(axial|lateral_y|lateral_z)$/.test(field) ? "linear_stiffness" : "force_per_length";
  }
  const power = /^(?:mm|m|in)\^([234])$/.exec(unit);
  if (power) return power[1] === "2" ? "area" : power[1] === "3" ? "section_modulus" : "second_moment_area";
  return otherSymbols.get(unit) ?? "";
}
