// RT-R6 CSV adapter of the displacement extremes table (DEL-08-04-R14; Design `csv-export.md`
// §2). It reads the view the panel renders (`displacementExtremesView`): every page of the
// current filter, in the view's order. It recomputes nothing and reads nothing from the page. Each
// extreme states its case's numerical standing (REQ-019) and, where that case is not one whose solver
// checks found no problem and some chosen case is, the extreme over those cases, as the panel gives it.
import type { CsvExport } from "../result-export/CsvExportControl";
import { csvExportFileName, type CsvProvenance } from "../result-export/csvTable";
import { joinColumnGroups, quantityColumns, textColumn } from "../result-export/csvValues";
import {
  DISPLACEMENT_COMPONENTS,
  type DisplacementExtreme,
  type DisplacementExtremesView
} from "./displacementExtremes";
import { CHECKS_PASSED_NO_CASE, CHECKS_PASSED_VALUE_NONE, checksPassedNotNeededText, checksPassedValueName } from "./summaryStanding";

export const DISPLACEMENT_EXTREMES_CSV_KIND = "displacement-extremes";
/** The panel's text for a cell with no extreme and no note, and a node without supports. */
export const DISPLACEMENT_NO_EXTREME = "none";
export const DISPLACEMENT_NO_SUPPORT = "no support";

/** Whether `extreme`'s `which` is given a value among the cases whose solver checks found no problem:
 * its case is not one, and some chosen case is. */
export function displacementShowsChecksPassed(extreme: DisplacementExtreme, which: "max" | "min"): boolean {
  const value = extreme[which];
  return Boolean(value && !value.standing.checksPassed && extreme.checksPassed);
}

export function displacementExtremesCsv(input: {
  view: DisplacementExtremesView;
  provenance: CsvProvenance;
  softwareVersion: string;
  unitBasis: string;
}): CsvExport {
  const { view } = input;
  const rows = view.rows;
  const groups = [
    textColumn("Node id", rows.map((row) => row.nodeId)),
    textColumn("Node", rows.map((row) => row.label)),
    textColumn("Supports", rows.map((row) => (row.supports.length > 0 ? row.supports.map((item) => `${item.label} (${item.supportId}): ${item.kindText}`).join("; ") : DISPLACEMENT_NO_SUPPORT)))
  ];
  for (const component of DISPLACEMENT_COMPONENTS) {
    for (const which of ["max", "min"] as const) {
      const label = `${component.label} ${which}`;
      const extremes = rows.map((row) => row.extremes[component.id]);
      groups.push(quantityColumns(label, extremes.map((extreme) => {
        const value = extreme[which];
        return value ? { value: value.value, unit: value.unit } : { absent: extreme.note ?? DISPLACEMENT_NO_EXTREME };
      })));
      groups.push(textColumn(`${label} case key`, extremes.map((extreme) => extreme[which]?.caseKey ?? "")));
      groups.push(textColumn(`${label} case`, extremes.map((extreme) => extreme[which]?.caseLabel ?? "")));
      groups.push(textColumn(`${label} result id`, extremes.map((extreme) => extreme[which]?.resultId ?? "")));
      groups.push(textColumn(`${label} standing`, extremes.map((extreme) => extreme[which]?.standing.text ?? "")));
      // The second value: where the extreme's case is not one whose solver checks found no problem.
      const second = `${label}, ${checksPassedValueName(which).toLowerCase()}`;
      const passed = extremes.map((extreme) => (displacementShowsChecksPassed(extreme, which) ? extreme.checksPassed![which] : null));
      groups.push(quantityColumns(second, extremes.map((extreme, index) => {
        const value = passed[index];
        if (value) return { value: value.value, unit: value.unit };
        if (displacementShowsChecksPassed(extreme, which)) return { absent: CHECKS_PASSED_VALUE_NONE };
        return { absent: extreme[which] ? (extreme.checksPassed ? checksPassedNotNeededText(which) : CHECKS_PASSED_NO_CASE) : extreme.note ?? DISPLACEMENT_NO_EXTREME };
      })));
      groups.push(textColumn(`${second} case key`, passed.map((value) => value?.caseKey ?? "")));
      groups.push(textColumn(`${second} case`, passed.map((value) => value?.caseLabel ?? "")));
      groups.push(textColumn(`${second} result id`, passed.map((value) => value?.resultId ?? "")));
    }
  }
  const { columns, rows: cells } = joinColumnGroups(rows.length, groups);
  const cases = view.chosenCases.map((item) => item.label).join("; ");
  return {
    table: {
      preamble: {
        table: DISPLACEMENT_EXTREMES_CSV_KIND,
        softwareVersion: input.softwareVersion,
        ...input.provenance,
        caseOrFilter: `nodes: ${view.filter.label}; cases: ${cases || "none chosen"}; sort: ${view.sort.component ?? "node order"}`,
        unitBasis: input.unitBasis
      },
      columns,
      rows: cells
    },
    fileName: csvExportFileName(DISPLACEMENT_EXTREMES_CSV_KIND, view.filter.id)
  };
}
