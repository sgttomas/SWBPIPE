import type { Session, Snapshot } from "../../session.js";

type Quantity = {value: number; unit: string};
type RecordView = {
  id: string;
  kind: string;
  fields: Record<string, {entered?: {value: string | Quantity}}>;
};
type NativeView = { revision: number; state: string; document: {project: RecordView; records: RecordView[]} };
export type Reading = readonly [label: string, value: string];
export type Group = {title: string; readings: Reading[]};
export type Overview = {state: string; groups: Group[]};

const words = new Map([
  ["exact_pressure_v3", "Exact pressure v3"],
  ["homogeneous_isotropic_E_nu_v1", "Isotropic, E and ν"],
  ["euler_bernoulli", "Euler–Bernoulli"],
  ["timoshenko_annulus_energy_v1", "Timoshenko annulus energy"],
]);

function isText(value: string | Quantity): value is string {
  return typeof value === "string";
}

function reading(record: RecordView, field: string): string {
  const value = record.fields[field]?.entered?.value;
  if (value === undefined) return "Not entered";
  if (isText(value)) return words.get(value) || value;
  return String(value.value) + (value.unit === "1" ? "" : " " + value.unit);
}

/** Keep only the text being shown. Field validation and admission belong to the native reader. */
export async function overview(session: Session, view: NonNullable<Snapshot["view"]>): Promise<Overview> {
  const current = await session.send("read_model", "{}") as NativeView;
  if (view.state !== current.state || view.revision !== current.revision) {
    throw Error("The open model changed during the read");
  }
  const {project, records} = current.document;
  const groups: Group[] = [{title:"Model",readings:[
    ["Model records",String(records.length)],
    ["Up axis",reading(project,"up")],
    ["Pressure treatment",reading(project,"pressure_treatment")],
    ["Shear model",reading(project,"shear_model")],
  ]}];
  for (const item of records) {
    if (item.kind === "material") {
      groups.push({title:"Material · " + item.id,readings:[
        ["Constitutive basis",reading(item,"constitutive_basis")],
        ["Elastic modulus",reading(item,"elastic_modulus")],
        ["Poisson ratio",reading(item,"poisson_ratio")],
      ]});
    }
    if (item.kind === "section") {
      groups.push({title:"Section · " + item.id,readings:[
        ["Outside diameter",reading(item,"outside_diameter")],
        ["Wall thickness",reading(item,"wall_thickness")],
        ["Corrosion allowance",reading(item,"corrosion_allowance")],
      ]});
    }
  }
  return {state: current.state, groups};
}
