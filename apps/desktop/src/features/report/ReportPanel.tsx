import type { PreviewComparisonUnavailable } from "../comparison/withinRunComparison";
import { N_INTENSIFIED, PREVIEW_INTENSIFIED_KIND } from "../results/knownSemanticLimitations";
import { LoadReferenceOutputGate, outputGateRefuses } from "../results/LoadReferenceOutputGate";
import { componentBodyNotices } from "../results/componentBody";
import { analysisResultHashScope } from "../results/analysisResultHashScope";
import { Download, FileText } from "lucide-react";
import type {
  AgentProposal,
  AnalysisRunEnvelope,
  DesignKnowledge,
  Diagnostic,
  EditorOperationIntent,
  LocalProjectSummary,
  LocalStorageCapability,
  MechanicsResult,
  PreviewModel,
  PreviewComparison,
  SelectedReviewTarget
} from "../../types";
import { buildUnitDisplaySummary, DEC018_UNIT_SYSTEM_REF } from "./renderableReportInput";
import { controlReportDomAndJson } from "./reportRedactionProjector";
import { isSpringHangerSupport, springHangerKind } from "./springHangerSupport";
import type { NumericalHealthView } from "../results/numericalHealth";
import { reportLineText } from "../results/numericalHealthText";
import { modelDocumentVersionCheckStatus } from "../../services/projectService";
import { designKnowledgeDiagnostics } from "../../services/designKnowledge";
import { ECCENTRIC_OFFSET_CONVENTION, ECCENTRIC_REDUCER_STRESS_BASIS } from "../component-creation/eccentricOffsetConvention";

export function ReportPanel({
  model,
  knowledge,
  result,
  analysisRun,
  comparison,
  comparisonUnavailable = null,
  editorIntents,
  projectOperation,
  projectSummary,
  proposal,
  selectedReviewTarget,
  storageCapability,
  numericalHealth = null
}: {
  model: PreviewModel;
  knowledge: DesignKnowledge | null;
  result: MechanicsResult | null;
  /** DEL-07-05 numerical health of `result`: one line per load case before the diagnostics. */
  numericalHealth?: NumericalHealthView | null;
  analysisRun: AnalysisRunEnvelope | null;
  comparison: PreviewComparison | null;
  /** W-12 S3c: the record of a chosen within-run comparison the builder refused. */
  comparisonUnavailable?: PreviewComparisonUnavailable | null;
  editorIntents: EditorOperationIntent[];
  projectOperation: string;
  projectSummary: LocalProjectSummary | null;
  proposal: AgentProposal | null;
  selectedReviewTarget: SelectedReviewTarget | null;
  storageCapability: LocalStorageCapability | null;
}) {
  const resultRefs = result ? selectedResultRefs(result) : [];
  const diagnostics = result ? reportDiagnostics({ model, knowledge, result }) : [];
  const unitSystemDisclosure = result ? reportUnitSystemDisclosure(model, result) : null;
  const componentProvenance = result ? reportComponentProvenance(model, result) : [];
  const componentStressModifierEvidence = result ? reportComponentStressModifierEvidence(model, result) : [];
  const springHangerEvidence = result ? reportSpringHangerEvidence(model, result) : [];
  const severitySummary = countDiagnosticsBySeverity(diagnostics);
  const run = analysisRun?.analysis_run;
  const resultHashCount = run?.result_refs.reduce((count, item) => count + item.hash_refs.length, 0) ?? 0;
  const resultHashScope = analysisResultHashScope(analysisRun?.schema_version);
  const envelopeHash = run?.hashes.find((item) => item.payload_scope === resultHashScope);
  const loadBasisRefs = run?.load_basis_refs?.map((item) => item.ref).join(", ") ?? "not generated";
  const persistenceEvidence = reportPersistenceEvidence({
    model,
    result,
    analysisRun,
    editorIntents,
    projectOperation,
    projectSummary,
    proposal,
    storageCapability
  });
  const exportPacket = result
    ? reportExportPacket({
        model,
        result,
        analysisRun,
        comparison,
        comparisonUnavailable,
        editorIntents,
        persistenceEvidence,
        proposal,
        selectedReviewTarget,
        unitSystemDisclosure,
	        componentProvenance,
	        componentStressModifierEvidence,
	        springHangerEvidence,
	        resultRefs,
	        diagnostics
	      })
    : null;
  const controlledReport = exportPacket ? controlReportDomAndJson(exportPacket) : null;
  return (
    <section className="panel report-panel" aria-label="Report packet" data-testid="report-panel">
      <div className="panel-title">
        <FileText size={16} />
        Report Packet
      </div>
      {result && controlledReport && !controlledReport.blocked ? (
        <>
          <div className="report-actions">
        <LoadReferenceOutputGate result={result} testIdPrefix="report">
        <ControlledExportLink
              className="report-export-link"
              data-testid="report-export-link"
              download={suggestedFileName("reportPacket")}
              href={jsonDataHref(exportPacket)}
            >
              <Download size={14} aria-hidden="true" />
              Local JSON
        </ControlledExportLink>
        </LoadReferenceOutputGate>
            <span data-testid="report-export-summary">
              {exportPacket ? packetSummaryWords(exportPacket, controlledReport.summary.redacted_count) : "not available"}
            </span>
          </div>
          {controlledReport.summary.redacted_count > 0 ? (
            <p className="muted" data-testid="report-redaction-blocked">
              {packetWithheldWords(controlledReport.summary.redacted_count, !outputGateRefuses(result, "report"))}
            </p>
          ) : (
          <div className="report-list" data-testid="report-packet-body">
            <ReportLine label="Model" value={result.model_ref} />
            {unitSystemDisclosure ? (
              <ReportLine
                label="Unit system"
                value={formatUnitSystemDisclosure(unitSystemDisclosure)}
                testId="report-unit-system"
              />
            ) : null}
            <ReportLine label="Mechanics" value={result.status.mechanics.replaceAll("_", " ")} />
            <ReportLine label="Rule check" value={result.status.rule_check.replaceAll("_", " ")} />
            <ReportLine
              label="Professional acceptance"
              value={result.status.professional_acceptance.replaceAll("_", " ")}
            />
            <ReportLine
              label="Component provenance"
              value={formatComponentProvenanceSummary(componentProvenance)}
              testId="report-component-provenance"
            />
            <ReportLine
              label="Component stress modifiers"
              value={formatComponentStressModifierSummary(componentStressModifierEvidence, result)}
              testId="report-component-stress-modifiers"
            />
            <ReportLine
              label="Spring hanger inputs"
              value={formatSpringHangerSummary(springHangerEvidence)}
              testId="report-spring-hanger-inputs"
            />
            <ReportLine
              label="Selected result refs"
              value={resultRefs.join(", ")}
              testId="report-selected-result-refs"
            />
            {/* W-15 slice d: a selected component-body row is identified as a reference-section stress. */}
            {componentBodyNotices(result, { resultIds: resultRefs }).length > 0 ? (
              <ReportLine
                label="Component bodies"
                value={componentBodyNotices(result, { resultIds: resultRefs }).join("; ")}
                testId="report-component-bodies"
              />
            ) : null}
            <ReportLine
              label="Selected review target"
              value={formatSelectedReviewTarget(selectedReviewTarget)}
              testId="report-selected-review-target"
            />
            {(numericalHealth?.route === "generic" ? numericalHealth.cases : []).map((item) => (
              <ReportLine
                key={item.caseId}
                label={item.caseId}
                value={reportLineText(item.state)}
                testId={`report-numerical-health-${item.caseId}`}
              />
            ))}
            <ReportLine
              label="Diagnostic scope"
              value="model, design knowledge, and computed mechanics findings"
              testId="report-diagnostic-scope"
            />
            <ReportLine
              label="Diagnostics"
              value={`${diagnostics.length} review finding${diagnostics.length === 1 ? "" : "s"}`}
            />
            <ReportLine
              label="Diagnostic severity"
              value={formatDiagnosticSeverity(severitySummary)}
              testId="report-diagnostic-summary"
            />
            {run ? (
              <>
                <ReportLine
                  label="Analysis run"
                  value={`${analysisRun.deliverable_id}; ${run.run_id}`}
                  testId="report-analysis-run"
                />
                <ReportLine label="Load basis refs" value={loadBasisRefs} testId="report-load-basis-refs" />
                <ReportLine
                  label="Run immutability"
                  value={run.immutability_policy.mutation_policy.replaceAll("_", " ")}
                />
                <ReportLine
                  label="Result hashes"
                  value={`${resultHashCount} result value hash${resultHashCount === 1 ? "" : "es"}`}
                />
                <ReportLine
                  label="Envelope hash"
                  value={envelopeHash ? `${envelopeHash.algorithm}; ${envelopeHash.payload_scope}` : "not available"}
                />
                <ReportLine label="Run boundary" value={boundarySummary(run.professional_boundary)} />
              </>
            ) : null}
            {reportComparisonLine(comparison, comparisonUnavailable) !== null ? (
              <ReportLine
                label="Comparison"
                value={reportComparisonLine(comparison, comparisonUnavailable)!}
                testId="report-comparison-summary"
              />
            ) : null}
            <ReportLine
              label="Project persistence"
              value={formatPersistenceSummary(persistenceEvidence)}
              testId="report-project-persistence"
            />
            <ReportLine
              label="Export readiness"
              value={formatExportInventorySummary(persistenceEvidence)}
              testId="report-export-readiness"
            />
            <ReportLine
              label="Storage boundary"
              value={formatStorageBoundary(persistenceEvidence)}
              testId="report-storage-boundary"
            />
            <ReportLine
              label="Editor intents"
              value={formatEditorIntentSummary(editorIntents)}
              testId="report-editor-intent-summary"
            />
            {editorIntents[0] ? (
              <>
                <ReportLine
                  label="Latest editor intent"
                  value={formatEditorIntentOperation(editorIntents[0])}
                  testId="report-editor-intent-operation"
                />
                <ReportLine
                  label="Editor intent boundary"
                  value={editorIntentBoundarySummary(editorIntents[0])}
                  testId="report-editor-intent-boundary"
                />
              </>
            ) : null}
            <ReportLine label="Proposal" value={proposal?.proposal_id ?? "not generated"} />
            {proposal ? (
              <>
                <ReportLine
                  label="Proposal operation"
                  value={formatProposalOperation(proposal)}
                  testId="report-proposal-operation"
                />
                <ReportLine
                  label="Proposal boundary"
                  value={proposalBoundarySummary(proposal)}
                  testId="report-proposal-boundary"
                />
              </>
            ) : null}
          </div>
          )}
        </>
      ) : (
        <p className="muted" data-testid="report-redaction-blocked">
          {result && controlledReport?.blocked
            ? `The report packet is not shown: the export check stopped it (${controlledReport.summary.finding_count} ${controlledReport.summary.finding_count === 1 ? "finding" : "findings"}). Nothing of it is listed here or offered for saving.`
            : "Run the bounded preview mechanics path to assemble a report packet from computed result and diagnostic IDs."}
        </p>
      )}
      <small className="report-note">
        Uses invented or cleared preview data for {model.project.id}; private rule criteria are not bundled.
      </small>
    </section>
  );
}

/** The packet's one-line summary: what it holds, and whether values were blanked in it. */
function packetSummaryWords(packet: { selected_result_refs: readonly unknown[]; diagnostic_refs: readonly unknown[] }, blanked: number): string {
  const refs = packet.selected_result_refs.length;
  const diagnostics = packet.diagnostic_refs.length;
  return `Packet: ${refs} result ${refs === 1 ? "reference" : "references"} and ${diagnostics} ${diagnostics === 1 ? "diagnostic" : "diagnostics"}; ${
    blanked > 0 ? `${blanked} private or unlabelled ${blanked === 1 ? "value" : "values"} blanked` : "no private values"
  }.`;
}

/** Why the packet's details are not listed, and what the person can do instead. The packet's JSON
 * is offered only where this result's output gate admits it (`LoadReferenceOutputGate`). */
function packetWithheldWords(blanked: number, jsonOffered: boolean): string {
  return [
    `The packet's details are not listed here: ${blanked} of its ${blanked === 1 ? "value is" : "values are"} this project's own data or ${blanked === 1 ? "carries" : "carry"} no label that clears ${blanked === 1 ? "it" : "them"} for sharing, and this column shows only what could be shared.`,
    jsonOffered
      ? "Local JSON above saves the packet with those values blanked."
      : "This result's packet cannot be saved from the desktop; the notice above says why.",
    "To read every value yourself, render the report with its local private box ticked."
  ].join(" ");
}

function ReportLine({ label, value, testId }: { label: string; value: string; testId?: string }) {
  return (
    <div className="report-line" data-testid={testId}>
      <span>{label}</span>
      <strong>{value}</strong>
    </div>
  );
}

function selectedResultRefs(result: MechanicsResult): string[] {
  return [
    result.summary.max_displacement?.result_ref,
    result.summary.max_open_formula_stress?.result_ref,
    result.results.find((item) => item.kind === "component_user_stress_multiplier_review")?.id,
    result.results.find((item) => item.id === "result:force:pipe-P-120:axial")?.id,
    result.results.find((item) => item.id === "result:force:pipe-P-120:axial:end-j")?.id,
    result.results.find((item) => item.id === "result:force:pipe-P-120:midspan:axial")?.id,
    result.results.find((item) => item.id === "result:force:pipe-P-120:quarter-1:shear-y")?.id,
    result.results.find((item) => item.id === "result:force:pipe-P-120:shear-y")?.id,
    result.results.find((item) => item.id === "result:combination:combination-C-OPER-ALT:force:pipe-P-120:axial")?.id,
    result.results.find(
      (item) => item.id === "result:combination:combination-C-OPER-ALT:force:pipe-P-120:quarter-1:shear-y"
    )?.id,
    result.results.find((item) => item.id === "result:pressure-thrust:component-C-150")?.id,
    result.results.find(
      (item) => item.id === "result:combination:combination-C-OPER-ALT:pressure-thrust:component-C-150"
    )?.id,
    result.results.find((item) => item.id === "result:stress:pipe-P-120:end-j:torsional-shear")?.id,
    result.results.find((item) => item.id === "result:stress:pipe-P-120:quarter-1:torsional-shear")?.id
  ].filter((value): value is string => Boolean(value));
}

function reportDiagnostics({
  model,
  knowledge,
  result
}: {
  model: PreviewModel;
  knowledge: DesignKnowledge | null;
  result: MechanicsResult;
}): Diagnostic[] {
  return [...model.diagnostics, ...designKnowledgeDiagnostics(knowledge, model), ...result.diagnostics];
}

/** W-15 slice c (Design `eccentric-reducer-offset.md` §4, P11): a reducer with a
 * declared eccentric offset reports the entered offset, its convention and the
 * reference-section meaning of its body's stress rows, scaled or not. Other
 * components keep their record unchanged. */
function eccentricOffsetProvenance(component: PreviewModel["components"][number]) {
  const offset = component.kind === "reducer" ? component.geometry?.eccentric_offset : undefined;
  return offset
    ? { eccentric_offset: offset, eccentric_offset_convention: ECCENTRIC_OFFSET_CONVENTION, eccentric_reducer_stress_basis: ECCENTRIC_REDUCER_STRESS_BASIS }
    : {};
}

export function reportComponentProvenance(model: PreviewModel, result: MechanicsResult) {
  return model.components.map((component) => {
    const modifierRows = result.results.filter(
      (item) => item.kind === "component_user_stress_multiplier_review" && item.entity_ref === component.id
    );
    return {
      component_ref: component.id,
      component_kind: component.kind,
      node_ref: component.node,
      provenance: component.provenance,
      geometry_source_ref: componentGeometrySourceRef(component),
      modifier_source_ref: component.modifiers?.source_reference ?? "not provided",
      solver_consumption: component.mechanics_interface?.solver_consumption ?? "not provided",
      rule_check_consumption: component.mechanics_interface?.rule_check_consumption ?? "not provided",
      user_entered_sif: component.modifiers?.sif_user_value ?? null,
      user_entered_header_sif: component.modifiers?.branch_header_sif_user_value ?? null,
      user_entered_branch_sif: component.modifiers?.branch_branch_sif_user_value ?? null,
      user_entered_flexibility_factor: component.modifiers?.flexibility_factor_user_value ?? null,
      rigid_pipe_ref: component.geometry?.rigid_pipe_ref ?? null,
      rigid_body_length: component.geometry?.rigid_body_length ?? null,
      weight: component.geometry?.weight ?? null,
      center_of_gravity: component.geometry?.center_of_gravity ?? null,
      ...eccentricOffsetProvenance(component),
      stiffness_behavior_ref: component.geometry?.stiffness_behavior_reference ?? null,
      user_entered_stiffness_scale: component.modifiers?.stiffness_scaling_user_value ?? null,
      user_entered_linear_stiffness: component.modifiers?.linear_stiffness_user_value ?? null,
      user_entered_rotational_stiffness: component.modifiers?.rotational_stiffness_user_value ?? null,
      expansion_joint_pipe_ref: component.geometry?.expansion_joint_pipe_ref ?? null,
      effective_area: component.geometry?.effective_area ?? null,
      movement_limit: component.geometry?.movement_limit ?? null,
      hardware_reference: component.geometry?.hardware_reference ?? null,
      manufacturer_reference: component.geometry?.manufacturer_reference ?? null,
      pressure_thrust_reference: component.geometry?.pressure_thrust_reference ?? null,
      user_entered_axial_stiffness: component.modifiers?.axial_stiffness_user_value ?? null,
      user_entered_lateral_stiffness: component.modifiers?.lateral_stiffness_user_value ?? null,
      user_entered_angular_stiffness: component.modifiers?.angular_stiffness_user_value ?? null,
      user_entered_torsional_stiffness: component.modifiers?.torsional_stiffness_user_value ?? null,
      stress_modifier_result_refs: modifierRows.map((item) => item.id),
      private_payload_included: false,
      protected_content_included: false,
      release_or_professional_claim: false
    };
  });
}

function reportComponentStressModifierEvidence(model: PreviewModel, result: MechanicsResult) {
  return result.results
    .filter((item) => item.kind === "component_user_stress_multiplier_review")
    .map((item) => {
      const component = model.components.find((candidate) => candidate.id === item.entity_ref);
      return {
        result_ref: item.id,
        component_ref: item.entity_ref,
        component_kind: component?.kind ?? "component",
        value: item.value,
        unit: item.unit,
        source_result_refs: item.source_result_refs ?? [],
        recovery_basis: item.metadata?.basis ?? "not provided",
        sign_convention: item.metadata?.sign_convention ?? "not provided",
        modifier_source_ref: component?.modifiers?.source_reference ?? "not provided",
        solver_consumption: component?.mechanics_interface?.solver_consumption ?? "not provided",
        private_payload_included: false,
        protected_content_included: false,
        release_or_professional_claim: false
      };
    });
}

function reportSpringHangerEvidence(model: PreviewModel, result: MechanicsResult) {
  return model.supports
    .filter((support) => isSpringHangerSupport(support))
    .map((support) => {
      const rows = result.results.filter(
        (item) =>
          (item.kind === "spring_hanger_user_input_review" ||
            item.kind === "constant_effort_user_input_review") &&
          item.entity_ref === support.id
      );
      return {
        support_ref: support.id,
        support_family: support.family ?? "not provided",
        node_ref: support.node,
        hanger_type: support.hanger?.hanger_type ?? "not provided",
        stiffness_dof: support.stiffness?.dof ?? support.hanger?.stiffness?.dof ?? null,
        user_entered_stiffness: support.stiffness?.value ?? support.hanger?.stiffness?.value ?? null,
        installed_load: support.hanger?.installed_load ?? null,
        cold_load: support.hanger?.cold_load ?? null,
        hot_load: support.hanger?.hot_load ?? null,
        constant_load: support.hanger?.constant_load ?? null,
        travel_range: support.hanger?.travel_range ?? null,
        movement_limit: support.hanger?.movement_limit ?? null,
        source_reference: support.hanger?.source_reference ?? "not provided",
        manufacturer_reference: support.hanger?.manufacturer_reference ?? "not provided",
        load_side_review_reference: support.hanger?.load_side_review_reference ?? "not provided",
        mechanics_consumption: support.hanger?.mechanics_consumption ?? "not provided",
        provenance: support.provenance,
        result_refs: rows.map((item) => item.id),
        result_evidence: rows.map((item) => ({
          result_ref: item.id,
          result_kind: item.kind,
          value: item.value,
          unit: item.unit,
          evidence_basis: item.metadata?.basis ?? "not provided",
          sign_convention: item.metadata?.sign_convention ?? "not provided"
        })),
        private_payload_included: false,
        protected_content_included: false,
        release_or_professional_claim: false
      };
    });
}

function formatComponentProvenanceSummary(records: ReturnType<typeof reportComponentProvenance>): string {
  if (records.length === 0) return "0 components";
  const stressRows = records.reduce((count, item) => count + item.stress_modifier_result_refs.length, 0);
  const bendRecords = records.filter((item) => item.component_kind === "bend" || item.component_kind === "elbow");
  const rigidRecords = records.filter((item) => isRigidComponentKind(item.component_kind));
  const expansionJointRecords = records.filter((item) => item.component_kind === "expansion_joint");
  const primary = bendRecords[0] ?? rigidRecords[0] ?? expansionJointRecords[0] ?? records[0];
  const rigidSummary = rigidRecords.length
    ? `; rigid=${rigidRecords.map((item) => `${item.component_ref}->${item.rigid_pipe_ref ?? "TBD"}`).join(",")}`
    : "";
  const eccentric = records.filter((item) => "eccentric_offset" in item);
  const eccentricSummary = eccentric.length
    ? `; eccentric_reducer=${eccentric.map((item) => item.component_ref).join(",")} (${ECCENTRIC_REDUCER_STRESS_BASIS})`
    : "";
  const expansionJointSummary = expansionJointRecords.length
    ? `; expansion_joint=${expansionJointRecords
        .map((item) => `${item.component_ref}->${item.expansion_joint_pipe_ref ?? "TBD"}`)
        .join(",")}`
    : "";
  return [
    `${records.length} component${records.length === 1 ? "" : "s"}`,
    `${stressRows} stress modifier row${stressRows === 1 ? "" : "s"}`,
    `${primary.component_ref}; source=${primary.modifier_source_ref}; solver=${primary.solver_consumption}${rigidSummary}${eccentricSummary}${expansionJointSummary}`
  ].join("; ");
}

// T0R: SIF×k review rows are retired records (B3; only source-blocks-1's ordinary
// cases still carry them), never presented as stress; preview-physics-2
// intensified measures carry their frozen label.
export function formatComponentStressModifierSummary(
  records: Pick<ReturnType<typeof reportComponentStressModifierEvidence>[number], "component_ref">[],
  result: MechanicsResult | null
): string {
  const intensified = result?.results.filter((item) => item.kind === PREVIEW_INTENSIFIED_KIND) ?? [];
  if (records.length === 0 && intensified.length === 0) return "none applied";
  const parts: string[] = [];
  if (records.length > 0) {
    const components = [...new Set(records.map((item) => item.component_ref))].join(", ");
    parts.push(`${records.length} retired SIF×k review row${records.length === 1 ? "" : "s"} (not a stress); components=${components}`);
  }
  if (intensified.length > 0) {
    const components = [...new Set(intensified.map((item) => item.entity_ref))].join(", ");
    parts.push(`${intensified.length} intensified measure row${intensified.length === 1 ? "" : "s"} (${N_INTENSIFIED}); components=${components}`);
  }
  return parts.join("; ");
}

export function formatSpringHangerSummary(records: ReturnType<typeof reportSpringHangerEvidence>): string {
  if (records.length === 0) return "0 spring hanger records";
  // The variable/constant-effort split is the solver's (`springHangerKind`): the same normalized
  // reading that counted the record, so a padded or family-only hanger falls in its group. A record's
  // "not provided" is the placeholder for an absent value; a literal "not provided" cannot decide here,
  // because a support whose reading is that text is not a hanger and has no record.
  const kinds = records.map((item) =>
    springHangerKind({
      family: item.support_family === "not provided" ? undefined : item.support_family,
      hanger: { hanger_type: item.hanger_type === "not provided" ? undefined : item.hanger_type }
    })
  );
  const variableCount = kinds.filter((kind) => kind === "variable").length;
  const constantCount = kinds.filter((kind) => kind === "constant_effort").length;
  const rowCount = records.reduce((count, item) => count + item.result_refs.length, 0);
  return `${records.length} hanger record${records.length === 1 ? "" : "s"}; variable=${variableCount}; constant_effort=${constantCount}; rows=${rowCount}`;
}

function componentGeometrySourceRef(component: PreviewModel["components"][number]): string {
  return (
    component.geometry?.bend_geometry_source_reference ??
    component.geometry?.branch_geometry_source_reference ??
    component.geometry?.rigid_component_source_reference ??
    component.geometry?.expansion_joint_source_reference ??
    "not provided"
  );
}

function isRigidComponentKind(kind: string): boolean {
  return ["valve", "flange", "reducer", "rigid", "specialty"].includes(kind);
}

function countDiagnosticsBySeverity(diagnostics: Diagnostic[]): Record<Diagnostic["severity"], number> {
  return diagnostics.reduce(
    (counts, item) => {
      counts[item.severity] += 1;
      return counts;
    },
    { blocking: 0, error: 0, warning: 0, info: 0 }
  );
}

function formatDiagnosticSeverity(counts: Record<Diagnostic["severity"], number>): string {
  return `${counts.warning} warning${counts.warning === 1 ? "" : "s"}; ${counts.info} info; ${counts.error} error${counts.error === 1 ? "" : "s"}; ${counts.blocking} blocking`;
}

function formatSelectedReviewTarget(selectedReviewTarget: SelectedReviewTarget | null): string {
  if (!selectedReviewTarget) return "not selected";
  return `${selectedReviewTarget.target_type}: ${selectedReviewTarget.id}`;
}

function boundarySummary(boundary: Record<string, boolean>): string {
  if (
    boundary.human_review_required &&
    !boundary.software_makes_compliance_claim &&
    !boundary.software_makes_certification_claim &&
    !boundary.software_makes_sealing_claim &&
    !boundary.software_makes_approval_claim
  ) {
    return "human_review_required=true; professional_claim=false";
  }
  return "review boundary requires attention";
}

function formatProposalOperation(proposal: AgentProposal): string {
  return [
    proposal.operation.operation_id,
    proposal.operation.operation_kind,
    proposal.operation.operation_status,
    proposal.validation.application_status
  ].join("; ");
}

function proposalBoundarySummary(proposal: AgentProposal): string {
  if (
    proposal.audit_boundary.requires_user_acceptance &&
    !proposal.audit_boundary.mutates_accepted_model_state &&
    proposal.audit_boundary.acceptance_recorded_as_review_only &&
    proposal.professional_boundary.human_review_required &&
    !proposal.professional_boundary.software_makes_compliance_claim &&
    !proposal.professional_boundary.software_makes_approval_claim
  ) {
    return "review-only; requires user acceptance; does not mutate accepted model state";
  }
  return "proposal boundary requires attention";
}

function reportExportPacket({
  model,
  result,
  analysisRun,
  comparison,
  comparisonUnavailable = null,
  editorIntents,
  persistenceEvidence,
  proposal,
  selectedReviewTarget,
  unitSystemDisclosure,
  componentProvenance,
  componentStressModifierEvidence,
  springHangerEvidence,
  resultRefs,
  diagnostics
}: {
  model: PreviewModel;
  result: MechanicsResult;
  analysisRun: AnalysisRunEnvelope | null;
  comparison: PreviewComparison | null;
  /** W-12 S3c: the record of a chosen within-run comparison the builder refused. */
  comparisonUnavailable?: PreviewComparisonUnavailable | null;
  editorIntents: EditorOperationIntent[];
  persistenceEvidence: ReturnType<typeof reportPersistenceEvidence>;
  proposal: AgentProposal | null;
  selectedReviewTarget: SelectedReviewTarget | null;
  unitSystemDisclosure: ReturnType<typeof reportUnitSystemDisclosure> | null;
  componentProvenance: ReturnType<typeof reportComponentProvenance>;
  componentStressModifierEvidence: ReturnType<typeof reportComponentStressModifierEvidence>;
  springHangerEvidence: ReturnType<typeof reportSpringHangerEvidence>;
  resultRefs: string[];
  diagnostics: Diagnostic[];
}) {
  const run = analysisRun?.analysis_run;
  const diagnosticSummary = countDiagnosticsBySeverity(diagnostics);
  return {
    schema_version: "0.1.0",
    document_kind: "openpipestress.technical_preview.report_packet_export",
    export_scope: "local_browser_download_preview",
	    deliverable_refs: [
	      "DEL-03-03",
	      "DEL-04-03",
	      "DEL-05-03",
      "DEL-08-01",
      "DEL-08-03",
      "DEL-08-04",
      "DEL-08-06",
      "DEL-07-01",
      "DEL-07-03",
      "DEL-07-04",
      "DEL-07-06",
      "DEL-07-08",
      "DEL-09-04",
      "DEL-09-05",
      "DEL-10-03",
      "DEL-10-04",
      "DEL-10-05",
      "DEL-03-04",
      "DEL-03-05",
      "DEL-03-06",
      "DEL-15-04",
      "DEL-17-04",
      "DEL-17-05",
      "DEL-17-06",
      "DEL-17-07",
      "DEL-17-08",
      "DEL-17-09",
      "DEL-02-05",
      "DEL-12-01",
      "DEL-12-03",
      "DEL-12-04",
      "DEL-12-05",
      "DEL-12-02"
    ],
    model_ref: result.model_ref,
    project_ref: model.project.id,
    analysis_run_ref: run?.run_id ?? "not generated",
    deliverable_ref: analysisRun?.deliverable_id ?? "not generated",
    selected_result_refs: resultRefs,
    selected_review_target: selectedReviewTarget,
    component_provenance: componentProvenance,
    component_stress_modifier_evidence: componentStressModifierEvidence,
    component_stress_modifier_count: componentStressModifierEvidence.length,
	    spring_hanger_evidence: springHangerEvidence,
	    spring_hanger_evidence_count: springHangerEvidence.length,
	    diagnostic_refs: diagnostics.map((item) => item.id ?? item.code),
    diagnostic_summary: {
      total: diagnostics.length,
      by_severity: diagnosticSummary
    },
    load_basis_refs: run?.load_basis_refs.map((item) => item.ref) ?? [],
    unit_system_disclosure: unitSystemDisclosure ?? reportUnitSystemDisclosure(model, result),
    hash_refs: {
      result_value_count: run?.result_refs.reduce((count, item) => count + item.hash_refs.length, 0) ?? 0,
      envelope_hash_scopes: run?.hashes.map((item) => item.payload_scope) ?? []
    },
    run_audit: run ? runAuditExport({ analysisRun, result }) : null,
    ...reportComparisonFields(comparison, comparisonUnavailable),
    persistence_evidence: persistenceEvidence,
    editor_intent_refs: editorIntents.map((intent) => intent.operation_id),
    editor_intent_summary: editorIntentExportSummary(editorIntents),
    editor_operation_intents: editorIntents.map(editorIntentExport),
    proposal_ref: proposal?.proposal_id ?? "not generated",
    proposal_operation: proposal ? proposalOperationExport(proposal) : null,
    data_boundary: model.data_boundary,
    professional_boundary: run?.professional_boundary ?? {
      human_review_required: true,
      software_makes_compliance_claim: false,
      software_makes_certification_claim: false,
      software_makes_sealing_claim: false,
      software_makes_approval_claim: false,
      software_makes_authentication_claim: false
    },
    private_payload_included: false,
    protected_content_included: false,
    release_or_professional_claim: false
  };
}

/** The report JSON packet's unit disclosure. The packet displays no values: the rendered
 * report's display rule (Pa shown in MPa, six significant digits; DEL-08-01 Design
 * `report-package-current-results.md` §2.3 item 5) is not applied to it, so it keeps its own
 * policy text and performs no conversion. */
export const REPORT_PACKET_QUANTITY_DISPLAY_POLICY = "display result-row values with their explicit units; no report-time conversion";

export function reportUnitSystemDisclosure(model: PreviewModel, result: MechanicsResult) {
  const displaySummary = buildUnitDisplaySummary(model, result);
  return {
    unit_system_ref: DEC018_UNIT_SYSTEM_REF,
    catalog_ref: DEC018_UNIT_SYSTEM_REF,
    catalog_status: "DEC-018 accepted catalog reference; report packet preserves entered/result units",
    ...displaySummary,
    quantity_display_policy: REPORT_PACKET_QUANTITY_DISPLAY_POLICY,
    conversion_performed: false,
    private_payload_included: false,
    protected_content_included: false,
    release_or_professional_claim: false
  };
}

function formatUnitSystemDisclosure(disclosure: ReturnType<typeof reportUnitSystemDisclosure>): string {
  const modelUnits = Object.entries(disclosure.model_units)
    .map(([dimension, unit]) => `${dimension}=${unit}`)
    .join(", ");
  const resultUnits = disclosure.result_units.join(", ") || "none";
  return [
    disclosure.unit_system_ref.ref_id,
    `model_units=${modelUnits || "none"}`,
    `result_units=${resultUnits}`,
    `conversion=${String(disclosure.conversion_performed)}`
  ].join("; ");
}

function reportPersistenceEvidence({
  model,
  result,
  analysisRun,
  editorIntents,
  projectOperation,
  projectSummary,
  proposal,
  storageCapability
}: {
  model: PreviewModel;
  result: MechanicsResult | null;
  analysisRun: AnalysisRunEnvelope | null;
  editorIntents: EditorOperationIntent[];
  projectOperation: string;
  projectSummary: LocalProjectSummary | null;
  proposal: AgentProposal | null;
  storageCapability: LocalStorageCapability | null;
}) {
  const run = analysisRun?.analysis_run;
  const operationRecordCount = editorIntents.length + (proposal ? 1 : 0);
  const mechanicsExportsReady = Boolean(result && run);
  const storageMode = projectSummary?.storage_mode ?? "not_persisted_this_session";
  const validationStatus = projectSummary ? "preview_current" : "preview_not_persisted";
  const versionCheckStatus = modelDocumentVersionCheckStatus(model);
  const readinessByExportId = {
    project_storage_audit: "available",
    project_validation_preflight: "available",
    telemetry_boundary_review: "available",
    secret_private_library_boundary_review: "available",
    security_threat_model_review: "available",
    editor_contract_review: "available",
    missing_data_warning_blocking_review: "available",
    rule_completeness_review: "available",
    agent_proposal_review: proposal ? "available" : "pending_agent_proposal",
    accessibility_usability_baseline_review: "available",
    design_authoring_comparison_workspace: "available",
    validation_release_evidence_review: "available",
    build_package_readiness: "available",
    result_envelope: mechanicsExportsReady ? "available" : "pending_mechanics_run",
    stress_neutral_csv_json_package: mechanicsExportsReady ? "available" : "pending_mechanics_run",
    headless_runner_envelope: "available",
    adapter_framework_envelope: "available",
    local_fea_handoff_package: mechanicsExportsReady ? "available" : "pending_mechanics_run",
    external_prover_boundary_metadata: "available",
    review_geometry_export: "available",
    conservative_pcf_export: "available",
    caepipe_mbf_export: "available",
    caepipe_external_run_evidence: "available",
    export_adapter_sdk_registry: "available",
    native_json_package: mechanicsExportsReady ? "available" : "pending_mechanics_run",
    report_packet: mechanicsExportsReady ? "available" : "pending_mechanics_run",
    report_protected_content_lint: "available",
    handoff_package: mechanicsExportsReady ? "available" : "pending_mechanics_run",
    operation_review_ledger: operationRecordCount > 0 ? "available" : "empty_operation_queue"
  };
  const availableCount = Object.values(readinessByExportId).filter((value) => value === "available").length;

  return {
    schema_version: "0.1.0",
    document_kind: "openpipestress.technical_preview.report_persistence_export_context",
    source_export_manifest_ref: "openpipestress.technical_preview.export_review_manifest",
    storage_audit: {
      document_kind: "openpipestress.technical_preview.local_project_persistence_audit",
      deliverable_refs: ["DEL-02-05", "DEL-12-01", "DEL-12-02"],
      project_ref: model.project.id,
      persisted_project_ref: projectSummary?.project_id ?? "not_persisted_this_session",
      last_operation: projectOperation,
      storage_engine: storageCapability?.engine ?? "storage_check_pending",
      storage_mode: storageMode,
      pending_operation_count: operationRecordCount,
      editor_intent_count: editorIntents.length,
      persisted_editor_intent_count: projectSummary?.editor_intent_count ?? 0,
      proposal_operation_count: proposal ? 1 : 0,
      persisted_proposal_count: projectSummary?.proposal_count ?? 0,
      persisted_selected_review_target_count: projectSummary?.selected_review_target_count ?? 0,
      persisted_selected_review_target_ref: projectSummary?.selected_review_target_ref ?? "not_selected",
      persisted_mechanics_result_count: projectSummary?.persisted_mechanics_result_count ?? 0,
      persisted_analysis_run_count: projectSummary?.persisted_analysis_run_count ?? 0,
      persisted_analysis_run_ref: projectSummary?.persisted_analysis_run_ref ?? "not_persisted",
      copied_external_files: Boolean(projectSummary?.copied_external_files),
      accepted_model_state_mutated: false
    },
    validation_preflight: {
      document_kind: "openpipestress.technical_preview.project_validation_preflight",
      deliverable_refs: ["DEL-02-05", "DEL-12-01"],
      validation_status: validationStatus,
      version_check_status: versionCheckStatus,
      migration_status: projectSummary?.migration_status ?? "not_persisted_this_session",
      round_trip_status: "semantic_categories_declared",
      persisted_editor_intent_count: projectSummary?.editor_intent_count ?? 0,
      persisted_proposal_count: projectSummary?.proposal_count ?? 0,
      persisted_selected_review_target_count: projectSummary?.selected_review_target_count ?? 0,
      persisted_selected_review_target_ref: projectSummary?.selected_review_target_ref ?? "not_selected",
      persisted_mechanics_result_count: projectSummary?.persisted_mechanics_result_count ?? 0,
      persisted_analysis_run_count: projectSummary?.persisted_analysis_run_count ?? 0,
      persisted_analysis_run_ref: projectSummary?.persisted_analysis_run_ref ?? "not_persisted",
      accepted_model_state_mutated: false
    },
    export_inventory: {
      expected_export_count: Object.keys(readinessByExportId).length,
      available_count: availableCount,
      readiness_by_export_id: readinessByExportId,
      operation_record_count: operationRecordCount
    },
    boundary: {
      export_scope: "local_browser_download_preview",
      local_only_project_store: true,
      repository_default_private_write: false,
      external_file_copy_performed: Boolean(projectSummary?.copied_external_files),
      network_required: Boolean(storageCapability?.network_required),
      daemon_required: Boolean(storageCapability?.daemon_required),
      telemetry_enabled: Boolean(storageCapability?.telemetry_enabled),
      accepted_model_state_mutated: false,
      private_payload_included: false,
      protected_content_included: false,
      release_or_professional_claim: false
    }
  };
}

function formatPersistenceSummary(evidence: ReturnType<typeof reportPersistenceEvidence>): string {
  return [
    `storage=${evidence.storage_audit.storage_mode}`,
    `validation=${evidence.validation_preflight.validation_status}`,
    `round_trip=${evidence.validation_preflight.round_trip_status}`
  ].join("; ");
}

function formatExportInventorySummary(evidence: ReturnType<typeof reportPersistenceEvidence>): string {
  return [
    `${evidence.export_inventory.available_count} of ${evidence.export_inventory.expected_export_count} local exports ready`,
    `storage=${evidence.export_inventory.readiness_by_export_id.project_storage_audit}`,
    `validation=${evidence.export_inventory.readiness_by_export_id.project_validation_preflight}`,
    `telemetry=${evidence.export_inventory.readiness_by_export_id.telemetry_boundary_review}`,
    `secrets=${evidence.export_inventory.readiness_by_export_id.secret_private_library_boundary_review}`,
    `threats=${evidence.export_inventory.readiness_by_export_id.security_threat_model_review}`,
    `accessibility=${evidence.export_inventory.readiness_by_export_id.accessibility_usability_baseline_review}`,
    `workspace=${evidence.export_inventory.readiness_by_export_id.design_authoring_comparison_workspace}`,
    `evidence=${evidence.export_inventory.readiness_by_export_id.validation_release_evidence_review}`
  ].join("; ");
}

function formatStorageBoundary(evidence: ReturnType<typeof reportPersistenceEvidence>): string {
  return [
    `network=${String(evidence.boundary.network_required)}`,
    `telemetry=${String(evidence.boundary.telemetry_enabled)}`,
    `private/protected payload=false`,
    `accepted_state_mutated=${String(evidence.boundary.accepted_model_state_mutated)}`
  ].join("; ");
}

function runAuditExport({ analysisRun, result }: { analysisRun: AnalysisRunEnvelope | null; result: MechanicsResult }) {
  const run = analysisRun?.analysis_run;
  if (!run) return null;
  return {
    deliverable_id: analysisRun.deliverable_id,
    package_id: analysisRun.package_id,
    model_state_ref: run.model_state_ref,
    analysis_run_ref: {
      object_type: "AnalysisRun",
      ref: run.run_id
    },
    run_kind: run.run_kind,
    analysis_status: run.analysis_status,
    result_row_count: result.results.length,
    result_ref_count: run.result_refs.length,
    result_value_hash_count: run.result_refs.reduce((count, item) => count + item.hash_refs.length, 0),
    hash_scopes: run.hashes.map((item) => item.payload_scope),
    input_manifest_refs: run.reproducibility.input_manifest_refs,
    determinism_notes: run.reproducibility.determinism_notes,
    unresolved_tbd: run.reproducibility.unresolved_tbd,
    immutability_policy: run.immutability_policy,
    professional_boundary: run.professional_boundary
  };
}

function proposalOperationExport(proposal: AgentProposal) {
  return {
    proposal_id: proposal.proposal_id,
    prompt: proposal.prompt,
    operation_id: proposal.operation.operation_id,
    operation_kind: proposal.operation.operation_kind,
    operation_status: proposal.operation.operation_status,
    affected_entity_ids: proposal.operation.affected_entity_ids,
    changes: proposal.operation.changes,
    rationale: proposal.rationale,
    assumptions: proposal.assumptions,
    validation: proposal.validation,
    audit_boundary: proposal.audit_boundary,
    professional_boundary: proposal.professional_boundary
  };
}

function formatEditorIntentSummary(editorIntents: EditorOperationIntent[]): string {
  if (editorIntents.length === 0) return "none queued";
  const latest = editorIntents[0];
  return `${editorIntents.length} queued; latest=${latest.operation_id}; ${latest.validation.application_status}`;
}

function formatEditorIntentOperation(intent: EditorOperationIntent): string {
  return [
    intent.queue_id ?? "unqueued",
    intent.operation_id,
    intent.operation_kind,
    intent.operation_status,
    intent.source?.source_role ?? "gui_editor",
    `${intent.target.object_type}:${intent.target.ref}`,
    `${intent.change.field_path}=${intent.change.after}`,
    intent.validation.application_status
  ].join("; ");
}

function editorIntentBoundarySummary(intent: EditorOperationIntent): string {
  if (
    intent.audit_boundary.requires_user_acceptance &&
    !intent.audit_boundary.direct_model_mutation_allowed &&
    !intent.audit_boundary.mutates_accepted_model_state &&
    intent.professional_boundary.human_review_required &&
    !intent.professional_boundary.software_makes_compliance_claim &&
    !intent.professional_boundary.software_makes_approval_claim
  ) {
    return "review-only; requires user acceptance; does not mutate accepted model state";
  }
  return "editor intent boundary requires attention";
}

function editorIntentExportSummary(editorIntents: EditorOperationIntent[]) {
  return {
    queued_count: editorIntents.length,
    latest_operation_id: editorIntents[0]?.operation_id ?? "not queued",
    application_statuses: [...new Set(editorIntents.map((intent) => intent.validation.application_status))],
    requires_user_acceptance: editorIntents.some((intent) => intent.audit_boundary.requires_user_acceptance),
    mutates_accepted_model_state: editorIntents.some((intent) => intent.audit_boundary.mutates_accepted_model_state),
    direct_model_mutation_allowed: editorIntents.some((intent) => intent.audit_boundary.direct_model_mutation_allowed),
    release_or_professional_claim: false
  };
}

function editorIntentExport(intent: EditorOperationIntent) {
  return {
    queue_id: intent.queue_id ?? "unqueued",
    operation_id: intent.operation_id,
    operation_kind: intent.operation_kind,
    operation_status: intent.operation_status,
    author_type: intent.author_type,
    source: intent.source ?? {
      source_ref: "apps/desktop/src/features/model-tree/PropertyInspector.tsx",
      source_channel: "local_desktop_preview",
      source_role: "gui_editor"
    },
    target: intent.target,
    change: intent.change,
    validation: intent.validation,
    audit_boundary: intent.audit_boundary,
    professional_boundary: intent.professional_boundary,
    rationale: intent.rationale,
    accepted_model_state_mutated: false,
    protected_content_included: false,
    private_payload_included: false,
    release_or_professional_claim: false
  };
}

/** The report's Comparison line: the comparison's summary, or the chosen pair's
 * refusal (W-12 S3c); null when there is neither. */
export function reportComparisonLine(comparison: PreviewComparison | null, comparisonUnavailable: PreviewComparisonUnavailable | null): string | null {
  if (comparison) return formatComparisonSummary(comparison);
  return comparisonUnavailable ? `${comparisonUnavailable.comparison_id}; not included: ${comparisonUnavailable.reason}` : null;
}

/** The report export packet's comparison members, in their order. Without an
 * unavailable record they are exactly those before W-12 S3c. */
export function reportComparisonFields(comparison: PreviewComparison | null, comparisonUnavailable: PreviewComparisonUnavailable | null) {
  return {
    comparison_ref: comparison?.comparison_id ?? comparisonUnavailable?.comparison_id ?? "not generated",
    ...(comparisonUnavailable ? { comparison_unavailable: comparisonUnavailable } : {}),
    comparison_summary: comparison ? comparisonExportSummary(comparison) : null,
    comparison_top_deltas: comparison?.result_deltas.slice(0, 8) ?? [],
    comparison_professional_boundary: comparison?.professional_boundary ?? null
  };
}

function formatComparisonSummary(comparison: PreviewComparison): string {
  return [
    comparison.comparison_id,
    `${comparison.summary.comparable_result_pairs} mapped pairs`,
    `${comparison.summary.unmatched_left_results} reference-only`,
    `${comparison.summary.unmatched_right_results} target-only`,
    comparison.summary.tolerance_status,
    `profile=${comparison.summary.tolerance_profile_ref}`
  ].join("; ");
}

function comparisonExportSummary(comparison: PreviewComparison) {
  return {
    comparison_id: comparison.comparison_id,
    deliverable_id: comparison.deliverable_id,
    package_id: comparison.package_id,
    comparison_kind: comparison.comparison_kind,
    left_basis_ref: comparison.left.basis_ref.ref,
    right_basis_ref: comparison.right.basis_ref.ref,
    comparable_result_pairs: comparison.summary.comparable_result_pairs,
    unmatched_left_results: comparison.summary.unmatched_left_results,
    unmatched_right_results: comparison.summary.unmatched_right_results,
    mapping_basis: comparison.summary.mapping_basis,
    tolerance_status: comparison.summary.tolerance_status,
    tolerance_profile_ref: comparison.summary.tolerance_profile_ref,
    diagnostic_refs: comparison.diagnostics.map((item) => item.id ?? item.code),
    private_payload_included: false,
    protected_content_included: false,
    release_or_professional_claim: false
  };
}

function jsonDataHref(value: unknown): string {
  return `data:application/json;charset=utf-8,${encodeURIComponent(JSON.stringify(value, null, 2))}`;
}

import { ControlledExportLink } from "../redaction-controls/ControlledExportLink";
import { suggestedFileName } from "../fileNames";
