import { CompactSelect } from "../workspace/CompactSelect";
import { useHandOver } from "../workspace/handOvers";
import { useEffect, useRef, useState } from "react";
import type { EditorOperationIntent, EntityRef, OperationOutcomeDiagnostic, PreviewModel } from "../../types";
import { canonicalJsonString } from "../../services/hashService";
export type RichFormProps = {
  getPreparationEpoch?: () => number;
  model: PreviewModel;
  preparationEpoch?: number;
  selection: EntityRef;
  queuedIntents?: EditorOperationIntent[];
  onQueueIntent: (intent: EditorOperationIntent) => void;
  operationBusy?: boolean;
};
export type DraftRecord = {
  [key: string]: unknown;
};
export const clone = <T,>(value: T): T => JSON.parse(JSON.stringify(value)) as T;
export const record = (value: unknown): DraftRecord => value && typeof value === "object" && !Array.isArray(value) ? value as DraftRecord : {};
export function setMember(value: DraftRecord, key: string, next: unknown): DraftRecord {
  const result = { ...value };
  if (next === undefined || next === "")
    delete result[key];
  else
    result[key] = next;
  return result;
}
export function requireText(value: unknown, label: string): string {
  if (typeof value !== "string" || !value.trim())
    throw new Error(`${label} is required.`);
  return value;
}
/** Parse only explicit quantity slots. Blank input is never coerced to zero. */
export function parseQuantities(value: unknown, path = "Input"): unknown {
  if (Array.isArray(value))
    return value.map((v, i) => parseQuantities(v, `${path} ${i + 1}`));
  if (value && typeof value === "object") {
    const obj = record(value);
    if ("unit" in obj || ("value" in obj && !("dof" in obj))) {
      if ((typeof obj.value !== "number" && typeof obj.value !== "string") || String(obj.value).trim() === "" || !Number.isFinite(Number(obj.value)))
        throw new Error(`${path} requires a finite value.`);
      return {
        ...obj,
        value: Number(obj.value),
        unit: requireText(obj.unit, `${path} unit`)
      };
    }
    return Object.fromEntries(Object.entries(obj).map(([k, v]) => [k, parseQuantities(v, `${path} ${k.replaceAll("_", " ")}`)]));
  }
  return value;
}
export function TextField({ label, value, onChange, choices, compactSelect = false }: {
  label: string;
  value: unknown;
  onChange: (value: string) => void;
  choices?: readonly string[];
  compactSelect?: boolean;
}) {
  const entered = typeof value === "string" ? value : "";
  return <label className="form-field">{label}
    {choices && compactSelect ? <CompactSelect
      aria-label={label}
      value={entered}
      onValueChange={onChange}
      options={[{ value: "", label: "Not provided" }, ...Array.from(new Set([...choices, ...(entered ? [entered] : [])])).map(v => ({ value: v, label: v.replaceAll("_", " ") }))]}
    /> : choices ? <select
      aria-label={label}
      value={entered}
      onChange={e => onChange(e.target.value)}
    >
      <option value="">Not provided</option>{Array.from(new Set([...choices, ...(entered ? [entered] : [])])).map(v => <option key={v} value={v}>{v.replaceAll("_", " ")}</option>)}</select> : <input
      aria-label={label}
      value={entered}
      onChange={e => onChange(e.target.value)}
    />}</label>;
}
/** A label inside a sentence: words lower-cased, symbols ("R", "SIF", "k_x") kept as written. */
function sentenceCase(label: string): string {
  return label.split(" ").map((word) => /^[A-Z]$|[A-Z].*[A-Z]|[a-z][A-Z]|_/.test(word) ? word : word.toLowerCase()).join(" ");
}

export function QuantityField({ label, value, onChange, dimension }: {
  label: string;
  value: unknown;
  onChange: (value: unknown) => void;
  dimension: string;
}) {
  const q = record(value);
  return <fieldset className="quantity-field">
    <legend>{label}</legend>
    <p>Expected dimension: {dimension}. Enter an explicit compatible unit; validation checks compatibility.</p>
    <div className="quantity-field-row"><label>Value<input
      aria-label={`${label} value`}
      inputMode="decimal"
      value={q.value === undefined ? "" : String(q.value)}
      onChange={e => onChange({ ...q, value: e.target.value })}
    />
    </label>
    <label>Unit<input
      aria-label={`${label} unit`}
      value={typeof q.unit === "string" ? q.unit : ""}
      onChange={e => onChange({ ...q, unit: e.target.value })}
    />
    </label></div>{value !== undefined && <button type="button" onClick={() => onChange(undefined)}>Clear {sentenceCase(label)}</button>}</fieldset>;
}
export function makeRichIntent(target: EditorOperationIntent["target"], kind: EditorOperationIntent["change"]["change_kind"], path: string, before: string, after: unknown, label: string): EditorOperationIntent {
  const id = `${target.ref}:${path}`;
  return {
    operation_id: `op:rich:${id}`,
    operation_kind: kind === "create_support" ? "create" : "modify",
    operation_status: "proposed",
    author_type: "user",
    source: {
      source_ref: "apps/desktop/src/features/rich-authoring",
      source_channel: "local_desktop_preview",
      source_role: "gui_editor"
    },
    target,
    change: {
      change_id: `change:rich:${id}`,
      change_kind: kind,
      field_label: label,
      field_path: path,
      before,
      after: JSON.stringify(after),
      unit: "none",
      dimension: "dimensionless",
      source_note: "Explicit user-authored values and units; missing optional fields remain absent."
    },
    validation: {
      schema_validation: "not_run",
      constraint_validation: "not_run",
      unit_validation: "not_run",
      diff_preview_status: "not_generated",
      application_status: "not_applied"
    },
    audit_boundary: {
      mutation_route: "structured_operations_only",
      direct_model_mutation_allowed: false,
      requires_user_acceptance: true,
      mutates_accepted_model_state: false
    },
    professional_boundary: {
      human_review_required: true,
      software_makes_compliance_claim: false,
      software_makes_certification_claim: false,
      software_makes_sealing_claim: false,
      software_makes_approval_claim: false,
      software_makes_authentication_claim: false
    },
    rationale: `User-authored ${label.toLowerCase()}; requires validation and review before application.`
  };
}
/**
 * An operation engine check made on the very intent a press would queue. It runs inside the claimed
 * press, after the selection's preparation epoch is captured and while the form is busy, so a change
 * of selection, model or pending changes while the engine answers refuses the press as stale: its
 * findings are not shown and nothing is queued. A refusal (refuses) queues nothing.
 */
export type QueueEngineCheck = Readonly<{
  validate: (intent: EditorOperationIntent, model: PreviewModel) => Promise<OperationOutcomeDiagnostic[]>;
  show: (diagnostics: OperationOutcomeDiagnostic[]) => void;
  refuses: (diagnostics: OperationOutcomeDiagnostic[]) => boolean;
  refusal: string;
}>;
const STALE_QUEUE_CONTEXT = "The selection, model or pending changes changed. Review this draft and queue it again.";
/** Parent props are consulted again after each asynchronous step (Rust canonicalization, an engine check). */
export function useRichQueue(props: RichFormProps) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const latest = useRef(props);
  latest.current = props;
  const fallbackEpoch = useRef(0);
  const fallbackContext = useRef<{
    model: PreviewModel;
    operationBusy: boolean;
    preparationEpoch: number | undefined;
    queuedIntents: EditorOperationIntent[] | undefined;
    selectionId: string;
    selectionType: EntityRef["type"];
  } | null>(null);
  const previousContext = fallbackContext.current;
  const nextContext = {
    model: props.model,
    operationBusy: Boolean(props.operationBusy),
    preparationEpoch: props.preparationEpoch,
    queuedIntents: props.queuedIntents,
    selectionId: props.selection.id,
    selectionType: props.selection.type
  };
  if (previousContext && (
    previousContext.model !== nextContext.model ||
    previousContext.operationBusy !== nextContext.operationBusy ||
    previousContext.preparationEpoch !== nextContext.preparationEpoch ||
    previousContext.queuedIntents !== nextContext.queuedIntents ||
    previousContext.selectionId !== nextContext.selectionId ||
    previousContext.selectionType !== nextContext.selectionType
  )) fallbackEpoch.current += 1;
  fallbackContext.current = nextContext;
  const live = useRef(false);
  const pending = useRef(false);
  const handOver = useHandOver();
  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
    };
  }, []);
  const readPreparationEpoch = (current: RichFormProps) =>
    current.getPreparationEpoch?.() ?? current.preparationEpoch ?? fallbackEpoch.current;
  const queue = async (target: EditorOperationIntent["target"], kind: EditorOperationIntent["change"]["change_kind"], path: string, before: unknown, after: unknown, label: string, absent = false, check?: QueueEngineCheck) => {
    if (pending.current || props.operationBusy)
      return;
    const captured = props;
    const capturedPreparationEpoch = readPreparationEpoch(captured);
    const stale = (current: RichFormProps) => readPreparationEpoch(current) !== capturedPreparationEpoch || current.model !== captured.model || current.selection.id !== captured.selection.id || current.selection.type !== captured.selection.type || current.operationBusy || current.queuedIntents !== captured.queuedIntents;
    const snapshot = clone(after);
    const old = before === undefined ? undefined : clone(before);
    pending.current = true;
    setBusy(true);
    setError("");
    setNotice("");
    // Rule 2 (`useHandOver`): from the press until the change is queued or refused.
    return handOver(async (attempt) => {
      try {
        if (props.queuedIntents?.some(i => i.target.ref === target.ref && (i.change.field_path === path || i.change.change_kind === "create_support")))
          throw new Error("Review or remove the pending change for this record before queuing another.");
        const canonical = absent ? "not_present" : await canonicalJsonString(old);
        const why = attempt.stands();
        if (why) {
          attempt.notQueued(why);
          return;
        }
        if (stale(latest.current))
          throw new Error(STALE_QUEUE_CONTEXT);
        const intent = makeRichIntent(target, kind, path, canonical, snapshot, label);
        if (check) {
          const diagnostics = await check.validate(intent, captured.model);
          const stillWhy = attempt.stands();
          if (stillWhy) {
            attempt.notQueued(stillWhy);
            return;
          }
          if (stale(latest.current))
            throw new Error(STALE_QUEUE_CONTEXT);
          check.show(diagnostics);
          if (check.refuses(diagnostics))
            throw new Error(check.refusal);
        }
        attempt.within(() => latest.current.onQueueIntent(intent));
        setNotice(`${label} queued for validation and review.`);
      }
      catch (e) {
        attempt.notQueued(e instanceof Error ? e.message : String(e), setError);
      }
      finally {
        pending.current = false;
        if (live.current)
          setBusy(false);
      }
    });
  };
  return {
    busy: busy || Boolean(props.operationBusy),
    error,
    notice,
    setError,
    setNotice,
    queue
  };
}
export function QueueFeedback({ error, notice }: {
  error: string;
  notice: string;
}) {
  return <>{error && <p role="alert">{error}</p>}
    {notice && <p role="status">{notice}</p>}</>;
}
