import { assert, client, example, identity, page } from "./test/window.js";
import { locateResult } from "./locateResult.js";

// Why: The skew stop's directional reading and force magnitude have equal values but different frames and operands.
const component = "support_reaction_component_v2";
const along = "support_reaction_along_direction_v1";
const force = "support_reaction_force_magnitude_v2";
const moment = "support_reaction_moment_magnitude_v2";
const terms = ["9:case:skew", "6:case:b"];
const axes = ["Fx", "Fy", "Fz", "Mx", "My", "Mz"];
const stop = "result:combination:C_SIGNED:support-action:6:stop_B:";
const rotation = "result:combination:C_SIGNED:support-action:5:rot_B:";
const reaction = "The support acts on the pipe at the attached node. Positive force follows the named model axis and a positive couple follows the right-hand rule about it.";
const direction = "The support acts on the pipe. Positive is along the authored restraint direction.";
const magnitude = "Unsigned magnitude of the support action on the pipe at its attachment. Forces and couples have separate magnitudes.";

const labels = {
  [component]: "Support reaction component", [along]: "Support reaction along direction",
  [force]: "Support reaction force magnitude", [moment]: "Support reaction moment magnitude",
};
const combined = "Linear combination of factored values. ";
const warning = "Unsigned inputs have no direction. Different sources can govern different components. " +
  "In either case, do not infer a simultaneous load or displaced shape. ";
const signedGroup = "Check each row. Unsigned values have no direction. Different sources can govern different components. " +
  "The following applies only to signed values. ";

const samples = [
  [31, component, "Fx", 766.1178930254185, "766.118", "result:support-action:9:case:skew:6:stop_B:Fx", [], reaction],
  [39, along, "along_direction", 1276.8631550423643, "1276.86", "result:support-along-direction-v1:9:case:skew6:stop_B", [], direction],
  [37, force, "force_magnitude", 1276.8631550423643, "1276.86", "result:support-action:9:case:skew:6:stop_B:force_magnitude", [], magnitude],
  [30, moment, "moment_magnitude", 4.284769780759844, "4.28477", "result:support-action:9:case:skew:5:rot_B:moment_magnitude", [], magnitude],
  [346, component, "Fx", 1533.4905240338915, "1533.49", stop + "Fx", terms.map(t => "result:support-action:" + t + ":6:stop_B:Fx"), reaction],
  [352, along, "along_direction", 2555.8175400564855, "2555.82", stop + "along_direction", terms.map(t => "result:support-along-direction-v1:" + t + "6:stop_B"), direction],
  [353, force, "force_magnitude", 2555.8175400564855, "2555.82", stop + "force_magnitude", axes.map(a => stop + a), magnitude],
  [345, moment, "moment_magnitude", 5.71302637434646, "5.71303", rotation + "moment_magnitude", axes.map(a => rotation + a), magnitude],
] as const;

for (const [ordinal, kind, axis, value, number, id, sources, convention] of samples) {
  example("support reading " + ordinal + " keeps its own " + axis + " scalar and ordered sources", async () => {
    const { session } = await client();
    const entity = kind === moment ? "rot_B" : "stop_B";
    const unit = kind === moment ? "N*m" : "N";
    const frame = kind === along ? "support_direction" : "global";
    const metadata = { component: axis, coordinate_system: frame, location: "node" };
    const basis = sources.length ? { ref_type: "combination", ref_id: "C_SIGNED" } : { ref_type: "load_case", ref_id: "case:skew" };
    const norm = convention === magnitude;
    const sign = !sources.length ? convention : combined + (norm
      ? "The value is the norm of the combined components. " + warning
      : warning + "This convention applies only to signed inputs. ") + convention;
    const group = !sources.length ? convention : norm
      ? magnitude + " Do not infer a simultaneous load or shape." : signedGroup + convention;
    const row = { id, kind, entity_ref: entity, basis_ref: basis, value, unit, metadata,
      source_result_refs: sources.length ? sources : undefined };
    const shown = number + " " + unit;
    const entry = { ordinal, row, shown, si_shown: shown, si_value: value, si_unit: unit };
    const item = { ordinal, value, sign, sources, cells: [labels[kind], entity, basis.ref_type + ":" + basis.ref_id, "node",
      frame, axis, number, unit, value + " " + unit, kind, id, sign] };
    const close = value * (1 + Number.EPSILON);
    assert.notEqual(close, value);
    assert.equal(close.toPrecision(6), number);
    for (const current of [true, false]) for (const si of [false, true]) {
      const table = page({ current, rows: [item], columns: page().columns.map(([key, title]) =>
        [si && key === "unit" ? "si_unit" : key, title] as const) });
      const lookup = (record: object = {}, change: object = {}, place = "support", statement = group) =>
        locateResult({ ...session, send: async () => ({
          identity, current, place, quantity: labels[kind], names: { [entity]: { kind: "support" } },
          sign: statement, combine: norm ? "magnitude" : "signed_component",
          entries: [{ ...entry, ...change, row: { ...row, ...record } }],
        }) }, table, item, current ? 2 : 5);
      const link = await lookup();
      assert.deepEqual(link?.key, { kind: "support", id: entity });
      assert.equal(link?.reading?.value, shown);
      assert.equal(link?.reading?.frame, frame);
      assert.equal(link?.reading?.component, axis);
      assert.deepEqual(link?.reading?.row?.source_result_refs, row.source_result_refs);
      if (!sources.length) await assert.rejects(lookup({}, {}, "support", "Contradiction"), /disagree/);
      if (sources.length) {
        await assert.rejects(lookup({ source_result_refs: [...sources].reverse() }), /disagree/);
        await assert.rejects(lookup({ source_result_refs: undefined }), /disagree/);
      } else {
        await assert.rejects(lookup({ source_result_refs: [stop + "Fy"] }), /disagree/);
      }
      await assert.rejects(lookup({ value: close }, { si_value: close }), /disagree/);
      await assert.rejects(lookup({ unit: unit === "N" ? "N*m" : "N" }), /disagree/);
      await assert.rejects(lookup({}, {}, "member"), /disagree/);
      for (const field of [{ location: "other" }, { component: "Fy" },
        { coordinate_system: frame === "global" ? "support_direction" : "global" }]) {
        await assert.rejects(lookup({ metadata: { ...metadata, ...field } }), /disagree/);
      }
    }
  });
}

example("a directed reaction retains signed zero without assuming an unstated frame", async () => {
  const { session } = await client();
  const item = { ordinal: 229, value: -0, sign: direction, sources: [], cells: [
    labels[along], "support-1", "load_case:Example", "", "unstated", "", "-0.00000", "N", "-0 N", along, "r229", direction,
  ] };
  const lookup = (value: number) => locateResult({ ...session, send: async () => ({
    identity, current: true, place: "support", quantity: labels[along], sign: direction, entries: [{
      ordinal: item.ordinal, shown: "-0.00000 N", si_shown: "-0.00000 N", si_value: -0, si_unit: "N",
      row: { id: "r229", kind: along, unit: "N", value, entity_ref: "support-1",
        basis_ref: { ref_type: "load_case", ref_id: "Example" } },
    }],
  }) }, page({ rows: [item] }), item, 2);
  assert.equal((await lookup(-0))?.reading?.frame, "unstated");
  await assert.rejects(lookup(0), /disagree/);
});

for (const kind of [component, "synthetic_support_local_reaction_v1"]) {
  example(kind + " checks the entered amount, converted sign and signed zero", async () => {
    const { session } = await client();
    const label = kind === component ? labels[component] : "Trial local reaction";
    for (const si of [false, true]) for (const value of [-100, -0]) {
      const unit = si ? "N" : "lbf";
      const stored = value ? "-100.000" : "-0.00000";
      const converted = value ? "-444.822" : "-0.00000";
      const amount = value ? "-100" : "-0";
      const row = { kind, unit: "lbf", value, id: "r12", entity_ref: "support-1",
        basis_ref: { ref_type: "load_case", ref_id: "Example" } };
      const entry = { ordinal: 12, row, si_unit: "N", si_value: value ? -444.82216152604997 : -0,
        shown: stored + " lbf", si_shown: converted + " N" };
      const lookup = (patch: object = {}, source = amount + " lbf") => {
        const item = { ordinal: 12, sign: reaction, sources: [], value, cells: [
          label, row.entity_ref, "load_case:Example", "", "unstated", "", si ? converted : stored, unit,
          source, kind, row.id, reaction,
        ] };
        const table = page({ rows: [item], columns: page().columns.map(([key, title]) =>
          [si && key === "unit" ? "si_unit" : key, title] as const) });
        return locateResult({ ...session, send: async () => ({
          identity, current: true, place: "support", quantity: label, sign: reaction, combine: "signed_component",
          entries: [{ ...entry, ...patch }],
        }) }, table, item, 2);
      };
      assert.equal((await lookup())?.reading?.value, si ? entry.si_shown : entry.shown);
      for (const source of ["999 lbf", " lbf", amount + " N", value ? "-100.00000000000001 lbf" : "0 lbf"]) {
        await assert.rejects(lookup({}, source), /disagree/);
      }
      if (si) for (const change of [{ si_value: -entry.si_value }, { si_value: Number.NaN },
        { si_value: null }, { si_value: 0 }, { si_unit: "lbf" }]) {
        await assert.rejects(lookup(change), /disagree/);
      }
    }
  });
}
