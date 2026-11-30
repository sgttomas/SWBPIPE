// RT-R6 CSV adapter of the support load summary (DEL-08-04-R14). It
// reads the summaries the panel renders (`buildSupportLoadSummaries`): the shown support, with
// its maximum and minimum rows (`support-loads`), or every support with one row per support and
// case (`support-loads-all`). It recomputes nothing and reads nothing from the page. Each case row
// states its numerical standing (REQ-019); each maximum and minimum states its case's standing, and
// where that case is not one whose solver checks found no problem and some case is, the lines of
// the extremes over those cases follow (`checksPassed`), as the panel gives them: both read
// `supportSecondValue`, the one rule (`summaryStanding.ts` `secondValue`).
import type { CsvExport } from "../result-export/CsvExportControl";
import { csvExportFileName, type CsvProvenance } from "../result-export/csvTable";
import { joinColumnGroups, quantityColumns, textColumn, type CsvQuantityEntry } from "../result-export/csvValues";
import {
  SUPPORT_LOAD_COLUMNS,
  type SupportLoadExtreme,
  type SupportLoadExtremeValue,
  type SupportLoadRow,
  type SupportLoadSummaries,
  type SupportLoadSummary,
  type SupportLoadValue,
  supportSecondValue
} from "./supportLoadSummary";
import { checksPassedValueName } from "./summaryStanding";

export const SUPPORT_LOADS_CSV_KIND = "support-loads";
export const SUPPORT_LOADS_ALL_CSV_KIND = "support-loads-all";

/** The panel's text for a row's absent reactions (`SupportLoadSummaryPanel`). */
export const SUPPORT_LOAD_ABSENCE_TEXT: Readonly<Record<NonNullable<SupportLoadRow["reactionAbsence"]>, string>> = Object.freeze({
  attribution_withheld: "Reaction attribution withheld by the solver",
  no_rows: "No reaction rows",
  frame_not_global: "Reaction rows in another frame; not tabulated"
});
/** The panel's text for a cell with no emitted value, and an extreme with none. */
export const SUPPORT_LOAD_NOT_EMITTED = "not emitted";
export const SUPPORT_LOAD_NO_EXTREME = "none";

export function supportLoadAbsenceText(row: SupportLoadRow): string | null {
  return row.reactionAbsence ? `${SUPPORT_LOAD_ABSENCE_TEXT[row.reactionAbsence]}${row.reactionAbsenceDetail ? ` (${row.reactionAbsenceDetail})` : ""}` : null;
}

type Line = Readonly<{
  summary: SupportLoadSummary;
  row: "case" | "maximum" | "minimum" | "maximum, checks passed" | "minimum, checks passed";
  caseKey: string;
  caseLabel: string;
  envelope: string;
  standing: string;
  status: string;
  /** Each value with its case and, on an extreme line, its case's standing. */
  values: ReadonlyArray<Readonly<{ value: SupportLoadValue | null; caseKey: string; caseLabel: string; standing: string; absent: string }>>;
}>;

function caseLine(summary: SupportLoadSummary, row: SupportLoadRow): Line {
  const absence = supportLoadAbsenceText(row);
  return {
    summary, row: "case", caseKey: row.case.key, caseLabel: row.case.label, envelope: row.case.envelope ? "range envelope" : "",
    standing: row.standing.text, status: absence ?? "",
    values: SUPPORT_LOAD_COLUMNS.map((item) => {
      const value = row.values[item.id] ?? null;
      const absent = item.of === "support" && absence ? absence : SUPPORT_LOAD_NOT_EMITTED;
      // A case line's values take the line's own Standing.
      return { value: item.of === "support" && absence ? null : value, caseKey: row.case.key, caseLabel: row.case.label, standing: "", absent };
    })
  };
}

const extremeEntry = (value: SupportLoadExtremeValue | null, absent: string) =>
  ({ value, caseKey: value?.caseKey ?? "", caseLabel: value?.caseLabel ?? "", standing: value?.standing.text ?? "", absent });

/** Whether `extreme`'s `which` is given a second value on screen (`supportSecondValue`'s `shown`). */
export function showsChecksPassed(extreme: SupportLoadExtreme | undefined, which: "max" | "min"): boolean {
  return supportSecondValue(extreme, which)?.shown ?? false;
}

/** The maximum and minimum lines, and, where any column gives a second value, the line of the values
 * among the cases whose solver checks found no problem; each other column of that line states why it
 * gives none (`supportSecondValue`'s words). */
function extremeLines(summary: SupportLoadSummary): Line[] {
  const extremes = new Map(summary.extremes.map((item) => [item.column, item] as const));
  const lines: Line[] = (["max", "min"] as const).map((which) => ({
    summary, row: which === "max" ? "maximum" : "minimum", caseKey: "", caseLabel: which === "max" ? "Maximum" : "Minimum",
    envelope: "", standing: "", status: "",
    values: SUPPORT_LOAD_COLUMNS.map((item) => {
      const extreme = extremes.get(item.id);
      return extremeEntry(extreme?.[which] ?? null, extreme?.note ?? SUPPORT_LOAD_NO_EXTREME);
    })
  }));
  for (const which of ["max", "min"] as const) {
    if (!SUPPORT_LOAD_COLUMNS.some((item) => showsChecksPassed(extremes.get(item.id), which))) continue;
    lines.push({
      summary, row: which === "max" ? "maximum, checks passed" : "minimum, checks passed", caseKey: "", caseLabel: checksPassedValueName(which),
      envelope: "", standing: "", status: "",
      values: SUPPORT_LOAD_COLUMNS.map((item) => {
        const extreme = extremes.get(item.id);
        const second = supportSecondValue(extreme, which);
        if (!second) return extremeEntry(null, extreme?.note ?? SUPPORT_LOAD_NO_EXTREME);
        return extremeEntry(second.value, second.text ?? "");
      })
    });
  }
  return lines;
}

function table(lines: readonly Line[]) {
  const groups = [
    textColumn("Support id", lines.map((line) => line.summary.supportId)),
    textColumn("Support", lines.map((line) => line.summary.label)),
    textColumn("Node id", lines.map((line) => line.summary.nodeId)),
    textColumn("Row", lines.map((line) => line.row)),
    textColumn("Case key", lines.map((line) => line.caseKey)),
    textColumn("Case", lines.map((line) => line.caseLabel)),
    textColumn("Envelope", lines.map((line) => line.envelope)),
    textColumn("Standing", lines.map((line) => line.standing)),
    textColumn("Status", lines.map((line) => line.status)),
    textColumn("Sign convention", lines.map((line) => line.summary.signConvention ?? "no reaction rows listed"))
  ];
  SUPPORT_LOAD_COLUMNS.forEach((item, index) => {
    const entries: CsvQuantityEntry[] = lines.map((line) => {
      const value = line.values[index];
      return value.value ? { value: value.value.value, unit: value.value.unit } : { absent: value.absent };
    });
    groups.push(quantityColumns(item.label, entries));
    groups.push(textColumn(`${item.label} result id`, lines.map((line) => line.values[index].value?.resultId ?? "")));
    groups.push(textColumn(`${item.label} case key`, lines.map((line) => (line.values[index].value ? line.values[index].caseKey : ""))));
    groups.push(textColumn(`${item.label} standing`, lines.map((line) => line.values[index].standing)));
  });
  return joinColumnGroups(lines.length, groups);
}

type Context = Readonly<{ provenance: CsvProvenance; softwareVersion: string; unitBasis: string }>;

/** The shown support's table: its case rows, then its maximum and minimum rows. */
export function supportLoadCsv(input: Context & { summary: SupportLoadSummary }): CsvExport {
  const { summary } = input;
  const { columns, rows } = table([...summary.rows.map((row) => caseLine(summary, row)), ...extremeLines(summary)]);
  return {
    table: {
      preamble: {
        table: SUPPORT_LOADS_CSV_KIND, softwareVersion: input.softwareVersion, ...input.provenance,
        caseOrFilter: `support ${summary.supportId}; every case row`, unitBasis: input.unitBasis
      },
      columns, rows
    },
    fileName: csvExportFileName(SUPPORT_LOADS_CSV_KIND, summary.supportId)
  };
}

/** Every support in one file: one row per support and case, in support and case order. */
export function supportLoadsAllCsv(input: Context & { summaries: SupportLoadSummaries }): CsvExport {
  const lines = input.summaries.supports.flatMap((summary) => summary.rows.map((row) => caseLine(summary, row)));
  const { columns, rows } = table(lines);
  return {
    table: {
      preamble: {
        table: SUPPORT_LOADS_ALL_CSV_KIND, softwareVersion: input.softwareVersion, ...input.provenance,
        caseOrFilter: "every support; every case row", unitBasis: input.unitBasis
      },
      columns, rows
    },
    fileName: csvExportFileName(SUPPORT_LOADS_ALL_CSV_KIND)
  };
}
