import { KnownSemanticNotices } from "../results/KnownSemanticNotices";
import { checkedJsonText } from "../../services/hashService";
import { hasNativeMechanicsInvocation } from "../../services/previewService";
import { hasCurrentSourceContract } from "../results/resultReader";
import { numericalResultStanding } from "../results/resultStanding";
import { surfaceOutputRefusal } from "../results/outputPolicy";
import { retainedPrecisionSummaryLine } from "../results/retainedPrecisionDisclosure";
import { LoadReferenceDisclosure, loadReferenceDisclosure } from "../results/loadReferenceDisclosure";
import { useEffect, useState } from "react";
import { buildCurrentResultExport, type JsonObject } from "./resultExportAdapter";
import type { CurrentSessionInputManifestEvidence } from "../../services/inputManifestService";
import { Download, FileJson } from "lucide-react";
import { useOptionalSessionResults } from "../workspace/WorkspaceSessionContext";
import type { AnalysisRunEnvelope, Diagnostic, MechanicsResult, ObjectRef, PreviewModel } from "../../types";

function liveResultBinding(model: PreviewModel, result: MechanicsResult | null, analysisRun: AnalysisRunEnvelope | null, inputManifest?: CurrentSessionInputManifestEvidence | null): string | null {
  try {
    // T6S-3 (RR decision 2): an explicit gate on this surface's entry in the output
    // policy. A retained-precision successor is admitted only at numerically eligible
    // standing with the live native capture; epoch 8's exact routes, load/reference-state
    // results included, add no policy refusal and take Rust's standing below.
    if (!result || !analysisRun || !inputManifest || !hasCurrentSourceContract(result) || surfaceOutputRefusal(result, model, "result-export") !== null
      || !hasNativeMechanicsInvocation(result, model, inputManifest.manifest.solver_basis.solver_mode)
      || !numericalResultStanding(result, model).eligible) return null;
    return checkedJsonText({ model, result, analysisRun, inputManifest });
  } catch { return null; }
}

/** What the line in the link's place states (`data-state`), when no link is shown:
 * - `idle`: the panel was given no result to export, and the session holds none and shows no
 *   historical run (or the panel is outside a session); also a result given without its run
 *   record (no build starts), and a Current session result the caller did not pass;
 * - `held`: the panel was given no result, and the session holds or shows one that is not
 *   offered for it, `data-held` saying why: for the session's result, by its numerical standing
 *   (`numericallyEligible`), `not_eligible` (not eligible, or none could be read; another
 *   Current requirement may also be unmet) or `not_current` (eligible, so another Current
 *   requirement is unmet); with no session result, a historical run shown in Results (the
 *   bundled reference, a run restored with a project: App shows it exactly while
 *   `historicalRun` is set) is `not_current`, whatever its own standing;
 * - `assembling`: the document for the panel's present props is being built;
 * - `not_offered`: after the export began, the live binding (the checked text of the model, the
 *   result, the run record and the input manifest, `liveResultBinding`) no longer matches the
 *   fingerprint taken when the build began: an in-place change to one of the four once the
 *   builder has returned (a change while it runs is refused by whichever of the builder's checks
 *   sees it), or the binding ceasing to admit the result with none of the four changed, when
 *   the native capture it reads is invalidated (`hasNativeMechanicsInvocation`); either is seen
 *   when the build's document arrives, at a render after the link is published, or at the
 *   click. A copy's admission reads its capture and not its job's liveness
 *   (previewService.ts, `hasNativeMechanicsInvocation`), while a handle's reads both
 *   (`nativeRegistrationHolds`); ordinary native disposal ends the job and invalidates the
 *   shared capture together (`disposeNativeResult`), and the C2 gate's next render then
 *   removes this panel (C2ResultGate.tsx, `retired`). A result the binding does not admit when
 *   the build begins is refused by the builder, which checks each of the same conditions
 *   (`refused`);
 * - `refused`: that build was refused; the line is its finding. */
export type ResultExportLineState = "idle" | "held" | "assembling" | "not_offered" | "refused";
export type ResultExportHeld = "not_eligible" | "not_current";
export const RESULT_EXPORT_IDLE_TEXT = "Run mechanics preview with valid Current input proof to assemble a local result JSON for review.";
export const RESULT_EXPORT_ASSEMBLING_TEXT = "Assembling the local result JSON for this result.";
export const RESULT_EXPORT_HELD_TEXT: Readonly<Record<ResultExportHeld, string>> = {
  not_eligible: "This result is not offered as a local result JSON: it has no numerical standing eligible for export. Results shows its standing.",
  not_current: "This result is not offered as a local result JSON: the export takes only a Current result, solved in this session from the model as it now is. Run mechanics to make one.",
};
export const RESULT_EXPORT_NOT_OFFERED_TEXT = "The local result JSON is not offered: this result is not admitted for export, or its model, its values or the records of its run changed after this export began. Run mechanics again.";

export function ResultExportPanel({
  model,
  result,
  analysisRun,
  inputManifest
}: {
  model: PreviewModel;
  result: MechanicsResult | null;
  analysisRun: AnalysisRunEnvelope | null;
  inputManifest?: CurrentSessionInputManifestEvidence | null;
}) {
  const [packet,setPacket] = useState<JsonObject|null>(null);
  // The build's outcome, for the exact props it was started for: settled with nothing
  // published (finding null) or refused (its finding). Absent while a build is pending.
  const [settled,setSettled] = useState<{ of: readonly unknown[]; finding: string|null }|null>(null);
  const session = useOptionalSessionResults();
  // Bind completed packet to the exact props so an edit cannot expose a stale
  // downloadable document while the asynchronous proof check is running.
  const [binding,setBinding] = useState<object[]|null>(null);
  const [publicationFingerprint, setPublicationFingerprint] = useState<string|null>(null);
  const retainedSummary = retainedPrecisionSummaryLine(result, model);
  const currentFingerprint = liveResultBinding(model, result, analysisRun, inputManifest);
  // Epoch 8 (design §5.4): shown only while the live binding admits the result.
  const loadReferenceLine = currentFingerprint !== null ? loadReferenceDisclosure(result, "result-export") : null;
  const currentPacket = binding?.[0]===model && binding?.[1]===result && binding?.[2]===analysisRun && binding?.[3]===inputManifest
    && currentFingerprint !== null && currentFingerprint === publicationFingerprint ? packet : null;
  useEffect(()=>{let active=true;const of=[model,result,analysisRun,inputManifest];setPacket(null);setSettled(null);setBinding(null);setPublicationFingerprint(null);
    const capturedFingerprint = liveResultBinding(model, result, analysisRun, inputManifest);
    if(result&&analysisRun)buildCurrentResultExport({model,result,analysisRun,inputManifest}).then(doc=>{if(!active)return;if(capturedFingerprint !== null && liveResultBinding(model,result,analysisRun,inputManifest) === capturedFingerprint){setPacket(doc);setBinding([model,result,analysisRun,inputManifest!]);setPublicationFingerprint(capturedFingerprint);}setSettled({of,finding:null});}).catch(error=>{if(active)setSettled({of,finding:String(error)});});
    return ()=>{active=false;};
  },[model,result,analysisRun,inputManifest]);
  // The line's state is read from what is held now; an outcome for other props states nothing.
  const outcome = settled?.of[0]===model && settled.of[1]===result && settled.of[2]===analysisRun && settled.of[3]===inputManifest ? settled : null;
  const held: ResultExportHeld | null = result || session === null ? null
    : session.result !== null ? (session.currentSolvedResult === null ? (session.numericallyEligible ? "not_current" : "not_eligible") : null)
    : session.historicalRun !== null ? "not_current" : null;
  const lineState: ResultExportLineState = !result || !analysisRun ? (held ? "held" : "idle")
    : outcome === null ? "assembling" : outcome.finding !== null ? "refused" : "not_offered";
  const lineText = lineState === "refused" ? outcome!.finding : lineState === "assembling" ? RESULT_EXPORT_ASSEMBLING_TEXT
    : lineState === "held" ? RESULT_EXPORT_HELD_TEXT[held!] : lineState === "not_offered" ? RESULT_EXPORT_NOT_OFFERED_TEXT : RESULT_EXPORT_IDLE_TEXT;
  return (
    <section className="panel result-export-panel" aria-label="Result export audit" data-testid="result-export-panel">
      <div className="panel-title">
        <FileJson size={16} aria-hidden="true" />
        Result Export
      </div>
      <KnownSemanticNotices result={result} testIdPrefix="result-export" />
      {retainedSummary ? <p className="muted" data-testid="result-export-retained-precision-summary">{retainedSummary}</p> : null}
      <LoadReferenceDisclosure text={loadReferenceLine} surface="result-export" />
      {currentPacket ? (
        <>
          <div className="report-actions" onClickCapture={(event) => {
            if (liveResultBinding(model,result,analysisRun,inputManifest) !== publicationFingerprint) {
              event.preventDefault(); event.stopPropagation();
              setPacket(null); setBinding(null); setPublicationFingerprint(null);
            }
          }}>
        <ControlledExportLink
              className="report-export-link"
              data-testid="result-export-link"
              nativeCurrentBinding={binding}
              download={`openpipestress-preview-results-${safeFileToken(currentPacket.result_envelope.run_ref.ref_id)}.json`}
              href={jsonDataHref(currentPacket)}
            >
              <Download size={14} aria-hidden="true" />
              Local result JSON
        </ControlledExportLink>
            <span data-testid="result-export-summary">
              available; rows={currentPacket.result_envelope.result_sets[0]?.values.length ?? 0}; sets=
              {currentPacket.result_envelope.result_sets.length}; diagnostics={currentPacket.result_envelope.diagnostics.length}
            </span>
          </div>
          <div className="report-list" data-testid="result-export-body">
            <ExportLine
              label="Format"
              value={`${currentPacket.export_format_status.baseline_format}; additional_formats=${currentPacket.export_format_status.additional_formats}`}
              testId="result-export-format"
            />
            <ExportLine
              label="State binding"
              value={`${currentPacket.result_envelope.model_ref.ref_id}; ${currentPacket.result_envelope.run_ref.ref_id}`}
              testId="result-export-state-binding"
            />
            <ExportLine
              label="Units"
              value={`${unitCount(currentPacket)} explicit units; dimensions=${dimensionSummary(currentPacket)}`}
              testId="result-export-units"
            />
            <ExportLine
              label="Unit witnesses"
              value={`count=${currentPacket.result_envelope.unit_preservation_witnesses.length}; conversion=${String(
                currentPacket.result_envelope.unit_preservation_witnesses.some((item: JsonObject) => item.conversion_performed)
              )}`}
              testId="result-export-unit-witnesses"
            />
            <ExportLine
              label="Reproducibility"
              value={`deterministic_ordering=${String(currentPacket.result_envelope.reproducibility.deterministic_ordering)}; run_hashes=${currentPacket.result_envelope.reproducibility.run_hashes.length}`}
              testId="result-export-reproducibility"
            />
            <ExportLine
              label="Boundary"
              value={boundarySummary(currentPacket.result_envelope.professional_boundary)}
              testId="result-export-boundary"
            />
          </div>
        </>
      ) : (
        <p className="muted" role="status" data-testid="result-export-empty" data-state={lineState} data-held={held ?? undefined}>
          {lineText}
        </p>
      )}
      <small className="report-note">
        Result export is a local JSON envelope; stress-neutral CSV/JSON preview is available after a
        mechanics run, while public transport and local FEA package formats remain TBD.
      </small>
    </section>
  );
}

function ExportLine({ label, value, testId }: { label: string; value: string; testId: string }) {
  return (
    <div className="report-line" data-testid={testId}>
      <span>{label}</span>
      <strong>{value}</strong>
    </div>
  );
}

function unitCount(packet: JsonObject): number {
  return new Set(packet.result_envelope.result_sets.flatMap((set: JsonObject) => set.values.map((value: JsonObject) => value.unit))).size;
}

function dimensionSummary(packet: JsonObject): string {
  return Array.from(new Set(packet.result_envelope.result_sets.flatMap((set: JsonObject) => set.values.map((value: JsonObject) => value.dimension))))
    .sort()
    .join(", ");
}

function boundarySummary(boundary: Record<string, boolean>): string {
  if (
    boundary.human_review_required &&
    !boundary.software_makes_compliance_claim &&
    !boundary.software_makes_certification_claim &&
    !boundary.software_makes_sealing_claim &&
    !boundary.software_makes_approval_claim &&
    !boundary.software_makes_authentication_claim
  ) {
    return "human_review_required=true; professional_claim=false";
  }
  return "professional boundary requires attention";
}

function jsonDataHref(payload: unknown): string {
  return `data:application/json;charset=utf-8,${encodeURIComponent(JSON.stringify(payload))}`;
}

function safeFileToken(value: string): string {
  return value.replace(/[^a-z0-9]+/gi, "-").replace(/^-+|-+$/g, "").toLowerCase();
}

function safeRefToken(value: string): string {
  return value.replace(/[^a-zA-Z0-9:_-]+/g, "-").replace(/^-+|-+$/g, "") || "ref";
}
import { ControlledExportLink } from "../redaction-controls/ControlledExportLink";
