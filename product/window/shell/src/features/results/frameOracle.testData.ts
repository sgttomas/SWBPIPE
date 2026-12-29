import type { ResultRow } from "../result-export/csvTable.js";

const readings = {
  mm: ["Nodal displacement Y", "global_nodal_displacement_y", "Positive along model Y."],
  rad: ["Nodal rotation Y", "global_nodal_rotation_y", "Positive by the right-hand rule about model Y."],
  N: ["Local shear force Y", "element_local_shear_force_y",
    "Positive force along local Y on the member. At each end the node acts on the member. At a cut the j-side acts on the i-side. Local X points toward j."],
};

const supplied: ["model" | "member" | "unstated", keyof typeof readings, number | null][] = [
  ["model", "rad", null], ["member", "N", -32], ["unstated", "mm", 2],
  ["model", "rad", 0.003], ["model", "mm", -5], ["model", "mm", null],
  ["member", "N", 12], ["model", "mm", 5], ["model", "rad", 0],
  ["model", "mm", -9], ["member", "N", 32], ["unstated", "mm", null],
  ["model", "rad", -0.003], ["model", "mm", 0.5], ["member", "N", -50],
  ["model", "rad", 0.002], ["model", "rad", -0.007], ["model", "mm", 13],
];

export const frameRows: readonly ResultRow[] = supplied.map(([frame, unit, value], ordinal) => {
  const [quantity, kind, sign] = readings[unit];
  const entity = (frame === "member" ? "M-" : "N-") + ordinal;
  const basis = ["load_case:A", "load_case:B", "load_case:C", "combination:D"][ordinal % 4];
  const station = frame === "member" ? "end_i" : frame === "model" ? "node" : "";
  return { ordinal, value, sign, sources: [], cells: [
    quantity, entity, basis, station, frame, station ? "Y" : "", value?.toPrecision(6) ?? "", unit,
    value === null ? "" : value + " " + unit, kind, "row-" + ordinal, sign,
  ] };
});

// DEL-07-01 REQ-004. First numeric appearances give N, mm, rad across all frames
// and rad, mm within model. Ties and the blank tail retain publication order.
export const frameOrder = {
  all: {
    publication: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17],
    ascending: [6, 1, 10, 14, 13, 2, 4, 7, 9, 17, 8, 15, 3, 12, 16, 0, 5, 11],
    descending: [14, 1, 10, 6, 17, 9, 4, 7, 2, 13, 16, 3, 12, 15, 8, 0, 5, 11],
  },
  model: {
    publication: [0, 3, 4, 5, 7, 8, 9, 12, 13, 15, 16, 17],
    ascending: [8, 15, 3, 12, 16, 13, 4, 7, 9, 17, 0, 5],
    descending: [16, 3, 12, 15, 8, 17, 9, 4, 7, 13, 0, 5],
  },
  member: { publication: [1, 6, 10, 14], ascending: [6, 1, 10, 14], descending: [14, 1, 10, 6] },
  unstated: { publication: [2, 11], ascending: [2, 11], descending: [2, 11] },
} as const;
