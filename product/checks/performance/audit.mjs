// Why: A complete comparison after timing avoids adding the cost of reading every page to the solve.
export async function auditCase(result, expected, declarations, array, table, basisName, show, mark) {
  result.counts = {};
  result.witnesses = {};
  const mismatch = (kind, ordinal) => { throw Error("Display mismatch " + basisName + " " + kind + " " + ordinal); };
  for (const definition of declarations) {
    const {kind, label, sign, place, combine, units} = definition;
    const reading = await array(kind);
    if (reading.quantity !== label || reading.sign !== sign || reading.place !== place ||
        reading.combine !== combine || reading.entries.length !== (expected.required[kind] ?? 0)) {
      mismatch(kind, "declaration or count");
    }
    if (!reading.entries.length) continue;
    const entries = reading.entries;
    const ids = new Set();
    const filter = {case:basisName, kinds:[kind]};
    for (let offset = 0; offset < entries.length; offset += 1000) {
      const page = await table(offset, 1000, filter);
      const si = await table(offset, 1000, filter, "si");
      if (![page, si].every(p => p.offset === offset && p.total === entries.length &&
          p.rows.length === Math.min(1000, entries.length - offset))) mismatch(kind, offset);
      for (const [index, stored] of page.rows.entries()) {
        const entry = entries[offset + index];
        const {ordinal, row, shown, si_shown, si_value, si_unit} = entry;
        if (ids.has(row.id) || !row.id || row.kind !== kind || !Object.hasOwn(units, row.unit) ||
            row.basis_ref?.ref_type + ":" + row.basis_ref?.ref_id !== basisName ||
            !Number.isSafeInteger(ordinal) || ordinal <= (entries[offset + index - 1]?.ordinal ?? -1)) {
          result.mismatch = {entry,previous:entries[offset+index-1]?.ordinal,duplicate:ids.has(row.id)};
          mismatch(kind, ordinal);
        }
        ids.add(row.id);
        mark(ordinal);
        for (const [item, value, unit, text] of [[stored,row.value,row.unit,shown], [si.rows[index],si_value,si_unit,si_shown]]) {
          const cells = item.cells;
          // Why: TableRow.value always retains the source number. Only the cells change display units.
          if (item.ordinal !== ordinal || item.sign !== sign || item.value !== row.value || cells[0] !== label ||
              cells[1] !== row.entity_ref || cells[2] !== basisName || cells[3] !== (row.metadata?.location ?? "") ||
              cells[4] !== (row.metadata?.coordinate_system || "unstated") || cells[5] !== (row.metadata?.component ?? "") ||
              cells[7] !== unit || cells[9] !== kind || cells[10] !== row.id ||
              JSON.stringify(item.sources) !== JSON.stringify(row.source_result_refs ?? []) ||
              (value === null ? text !== null || cells[6] !== "" :
                !Number.isFinite(value) || text !== cells[6] + " " + unit)) {
            result.mismatch = {entry, item};
            mismatch(kind, ordinal);
          }
        }
      }
    }
    result.counts[kind] = entries.length;
    result.witnesses[kind] = await show(definition, basisName, entries);
  }
}

export function modelReadings(definition, bends, raw, page) {
  const rows = raw.rows;
  if (![raw,page].every(p => p.offset === 0 && p.total === bends.length && p.rows.length === bends.length)) {
    throw Error("Incomplete model-only readings");
  }
  const expected = new Map(bends.map(b => [b.member,b]));
  return rows.map(({ordinal, row}, i) => {
    const item = page.rows[i];
    const cells = item.cells;
    const member = row.metadata?.location;
    const bend = expected.get(member);
    if (!bend || row.basis_ref != null || row.kind !== definition.kind || row.unit !== "unitless" ||
        row.entity_ref !== bend.component || row.value !== bend.value || !row.id ||
        item.ordinal !== ordinal || !Number.isSafeInteger(ordinal) || ordinal <= (rows[i-1]?.ordinal ?? -1) ||
        item.value !== row.value || item.sign !== definition.sign || cells[0] !== definition.label ||
        cells[1] !== row.entity_ref || cells[2] !== "unstated" || cells[3] !== member ||
        cells[4] !== row.metadata.coordinate_system || cells[5] !== row.metadata.component ||
        !cells[6] || cells[7] !== row.unit || cells[9] !== row.kind || cells[10] !== row.id) {
      throw Error("Wrong bend input or table row at " + ordinal);
    }
    expected.delete(member);
    return {ordinal,row,shown:cells[6] + " " + row.unit};
  });
}
