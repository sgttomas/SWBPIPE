// Why: The key also contains source rows. Only its heading identifies the coloured case.
export function selectedDrawing(rack, {basis, colour, key}) {
  const item = rack.cases.find(c => basis === "load_case:" + c.id);
  const kind = rack.kinds.find(d => d.kind === colour);
  return item && kind && kind.place !== "case" && key === kind.label + " · " + basis;
}

// Why: A count from the solve cannot establish which quantities the inputs required.
export function verifyInventory(rack, cases, quantities) {
  const expected = new Map();
  const declarations = new Map(rack.kinds.map(d => [d.kind, d]));
  expected.set("model/curved_bend_macro_element_review", rack.count.bends);
  for (const item of cases) {
    for (const [kind, count] of Object.entries(item.required)) expected.set(item.id + "/" + kind, count);
  }
  if (!Array.isArray(quantities)) throw Error("No solved quantity inventory");
  for (const {basis, kind, quantity, units, place, axes, section, sign, combine, count} of quantities) {
    const name = basis === null ? "model" : basis?.ref_type === "load_case" ? basis.ref_id : undefined;
    const key = name + "/" + kind;
    const d = declarations.get(kind);
    if (!d || !expected.has(key) || expected.get(key) !== count || d.label !== quantity || d.sign !== sign ||
        d.place !== place || d.axes !== axes || d.section !== section || d.combine !== combine) {
      throw Error("Unexpected solved quantity " + key);
    }
    if (!units || typeof units !== "object" || Array.isArray(units) ||
        Object.keys(units).length !== Object.keys(d.units).length ||
        Object.entries(d.units).some(([symbol, rule]) => !Object.hasOwn(units, symbol) ||
          units[symbol]?.dimension !== rule.dimension || units[symbol]?.family !== rule.family)) {
      throw Error("Wrong solved unit declaration for " + key);
    }
    expected.delete(key);
  }
  if (expected.size) throw Error("Omitted solved quantities " + [...expected.keys()].join(", "));
}

export function drawingGroups(definition, entries) {
  const groups = new Map();
  for (const entry of entries) {
    const {row} = entry;
    const {unit, metadata} = row;
    const location = metadata?.location ?? "";
    const member = ["member","connector"].includes(definition.place);
    const axis = definition.place === "support" && /^[ur][xyz]$/i.test(location) ? location : "";
    const section = metadata?.basis?.match(/(?:^|;)\s*section_basis=([^;\s]+)/)?.[1] ?? "";
    if (definition.section === "published_basis" && !["nominal_section","reduced_section"].includes(section)) {
      throw Error("Missing physical section for " + row.id);
    }
    const choice = {
      dimension:definition.units[unit].dimension, unit, frame:metadata?.coordinate_system ?? "",
      component:metadata?.component ?? "", axis, section, station:member && row.basis_ref ? location : "",
    };
    const key = JSON.stringify(choice);
    if (!groups.has(key)) groups.set(key, {choice, entries:[]});
    groups.get(key).entries.push(entry);
  }
  const result = [...groups.values()];
  const aggregates = new Map();
  for (const group of result) {
    if (!group.choice.station) continue;
    const choice = {...group.choice, station:""};
    const key = JSON.stringify(choice);
    if (!aggregates.has(key)) aggregates.set(key,{choice, entries:[], aggregate:true, stations:0});
    const all = aggregates.get(key);
    all.stations++;
    all.entries.push(...group.entries);
  }
  return result.concat([...aggregates.values()].filter(g => g.stations > 1));
}

export function verifyReading(definition, basisName, group, reading, supports) {
  const {kind, label, place} = definition;
  const {choice, entries} = group;
  const wrong = () => { throw Error("Wrong drawing source or value for " + basisName + " " + kind + " " + JSON.stringify(choice)); };
  const source = entries.find(e => String(e.ordinal) === reading.ordinal);
  if (!source) wrong();
  const {row, shown} = source;
  const location = row.metadata?.location ?? "";
  const dimension = definition.units[row.unit]?.dimension;
  if (!dimension || choice.unit !== row.unit || choice.dimension !== dimension) wrong();
  const physical = [dimension, choice.frame || definition.axes, choice.component, choice.section]
    .filter(Boolean).join(" · ").replaceAll("_"," ");
  if (reading.sign !== definition.sign || reading.physical !== physical) wrong();
  if (reading.selection !== (basisName === "Model input" ? "model:" + kind : kind)) wrong();
  if (choice.station || group.aggregate) {
    const at = choice.station;
    const text = at === "end_i" ? "End i" : at === "end_j" ? "End j" : at.replaceAll("_"," ");
    const meaning = at ? text : "peak at each place";
    if (!reading.key?.split("\n").includes("Absolute values on the original geometry · " + meaning)) wrong();
  }
  if (reading.heading !== label + " · " + basisName || reading.kind !== kind || reading.place !== place ||
      reading.id !== row.id || reading.value !== (shown ?? "Unavailable") ||
      reading.entity !== row.entity_ref || (reading.location ?? "") !== location ||
      (basisName === "Model input" && reading.member !== location) ||
      reading.drawn?.revision !== 2 || !Number.isSafeInteger(reading.drawn.sequence) ||
      !Number.isFinite(reading.drawn.at)) wrong();
  if (kind === "nonlinear_support_active_set_state_code") {
    const family = supports[row.entity_ref];
    const states = {rest:["Lifted off","Resting"], gap:["Open","Closed"],
      friction:{0:"Out of contact", 2:"Holding", 3:"Sliding"}};
    const state = (states[family] ?? ["Inactive","Active"])[row.value];
    if (!family || !state || reading.state !== state) wrong();
  }
  if (reading.drawn.grid !== true || reading.drawn.labels !== true) wrong();
  if (place === "case" ? reading.scale !== false || reading.drawn.colours !== 0 :
      !Number.isSafeInteger(reading.drawn.colours) || reading.drawn.colours < 1) wrong();
  return {choice, aggregate:!!group.aggregate, count:entries.length, source, reading};
}

export async function chooseDrawing(kind, choice, needed, select, change, paint) {
  await change("Colour by", kind);
  function required(field) {
    return needed.includes(field) || !!select("Colour " + field);
  }
  for (const [field, option] of Object.entries(choice)) {
    if (required(field)) await change("Colour " + field, option);
  }
  await paint();
  for (const [field, option] of Object.entries(choice)) {
    if (required(field) && select("Colour " + field)?.value !== option) throw Error("Lost " + field + " for " + kind);
  }
}

export async function inspectDrawing(definition, basisName, entries, supports, show) {
  const splits = drawingGroups(definition, entries);
  const observations = [];
  for (const group of splits) {
    const needed = [];
    let possible = splits;
    for (const [field, value] of Object.entries(group.choice)) {
      if (possible.some(other => other.choice[field] !== value)) needed.push(field);
      possible = possible.filter(other => other.choice[field] === value);
    }
    const reading = await show(definition.kind, group.choice, needed, basisName);
    observations.push(verifyReading(definition, basisName, group, reading, supports));
  }
  return observations;
}

export function verifyWitnesses(report, rack, expected) {
  const declarations = new Map(rack.kinds.map(d => [d.kind,d]));
  function coverage(kind, basis, count, witnesses, activeCase) {
    if (!Array.isArray(witnesses) || !witnesses.length) throw Error("Missing drawing evidence for " + kind);
    const definition = declarations.get(kind);
    const seen = new Set();
    const stations = new Map();
    let sum = 0;
    for (const {choice, aggregate, count:n, source, reading} of witnesses) {
      const {row} = source;
      const ref = row.basis_ref;
      const actual = ref ? ref.ref_type + ":" + ref.ref_id : "Model input";
      const [group] = drawingGroups(definition, [source]);
      const related = JSON.stringify({...group.choice, station:""});
      if (group.choice.station) {
        if (!stations.has(related)) stations.set(related, {count:0, locations:0});
        const total = stations.get(related);
        if (aggregate) {
          group.choice.station = "";
          total.aggregate = n;
        } else {
          total.locations++;
          total.count += n;
        }
      } else if (aggregate) throw Error("Unexpected aggregate for " + kind);
      const key = JSON.stringify(group.choice);
      if (reading.solve !== report.display.job || reading.case !== activeCase ||
          row.kind !== kind || actual !== basis || !Number.isSafeInteger(n) || n < 1 ||
          seen.has(key) || Object.keys(group.choice).some(field => group.choice[field] !== choice[field])) {
        throw Error("Wrong drawing group for " + kind);
      }
      verifyReading(definition, basis, {...group,aggregate}, reading, rack.supports);
      seen.add(key);
      if (!aggregate) sum += n;
    }
    for (const total of stations.values()) {
      if (total.aggregate !== (total.locations > 1 ? total.count : undefined)) throw Error("Wrong station coverage for " + kind);
    }
    if (sum !== count) throw Error("Incomplete drawing groups for " + kind);
  }
  for (const [index, {id, required}] of expected.entries()) {
    const {witnesses,modelInput} = report.cases[index];
    const activeCase = "load_case:" + id;
    coverage("curved_bend_macro_element_review", "Model input", rack.count.bends, modelInput, activeCase);
    for (const [kind,count] of Object.entries(required)) coverage(kind, activeCase, count, witnesses?.[kind], activeCase);
  }
}
