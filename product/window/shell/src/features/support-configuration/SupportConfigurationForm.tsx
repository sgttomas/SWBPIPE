import { CompactSelect } from "../workspace/CompactSelect";
import { useEffect, useId, useMemo, useState, type ReactNode } from "react";
import { clone, makeRichIntent, parseQuantities, QueueFeedback, QuantityField, record, requireText, setMember, TextField, useRichQueue, type DraftRecord, type RichFormProps } from "../rich-authoring/formSupport";
import { VirtualTargetPicker } from "../workspace/VirtualTargetPicker";
import { EngineFeedback, useEngineCheckedQueue } from "../condition-sets/engineCheckedQueue";
import { DIRECTION_AXES, EMPTY_DIRECTION_TEXT, parseDirectionEntry, STORED_DIRECTION_NOTE, storedDirectionText, type DirectionText } from "./supportDirection";
import "./supportConfiguration.css";
const DOFS = ["UX", "UY", "UZ", "RX", "RY", "RZ"];
/** Product labels for the stored support family enums (also shown by the property inspector). */
export const FAMILIES = [
  { value: "anchor", label: "Anchor" },
  { value: "guide", label: "Guide" },
  { value: "line_stop", label: "Line stop" },
  { value: "vertical_support", label: "Vertical support" },
  { value: "spring", label: "Spring" },
  { value: "variable_spring_hanger", label: "Variable spring hanger" },
  { value: "spring_hanger", label: "Spring hanger" },
  { value: "constant_effort_support", label: "Constant-effort support" },
  { value: "nonlinear", label: "Nonlinear support" }
] as const;

function FamilyField({ value, onChange }: { value: unknown; onChange: (value: string) => void }) {
  const recognized = FAMILIES.some(family => family.value === value);
  const preservedLabel = value === undefined
    ? "Not provided (preserved)"
    : value === null
      ? "Null source value (preserved)"
      : `Unsupported source value ${JSON.stringify(value)} (preserved)`;
  return <label>Support family
    <CompactSelect
      aria-label="Support family"
      value={recognized ? String(value) : ""}
      onValueChange={selected => {
        if (FAMILIES.some(family => family.value === selected)) onChange(selected);
      }}
      options={[...(!recognized ? [{ value: "", label: preservedLabel, disabled: true }] : []), ...FAMILIES]}
    />
  </label>;
}
/** The members `update_support configuration` replaces (rich_authoring.rs CONFIG). A stored
 * `direction` is not among them, so the applier keeps it through every configuration edit
 * (S-K1 condition (a)); it is never part of this payload. */
/** Mirrors the engine's `non_rigid_source_kind` (core/product_physics/src/lib.rs:9069), which
 *  moves with it: a support with no nonlinear member that acts through the stiffness or the loads
 *  and so carries no reaction a friction normal can read. The hanger type, trimmed and non-empty,
 *  is read before the trimmed family (`support_hanger_type`, lib.rs:15411); the family `spring`
 *  and `snubber` are compared as entered. */
function actsThroughStiffnessOrLoad(candidate: unknown): boolean {
  const s = record(candidate);
  const hangerType = record(s.hanger).hanger_type;
  const type = (typeof hangerType === "string" && hangerType.trim()) || (typeof s.family === "string" ? s.family.trim() : "");
  return ["constant_effort_support", "variable_spring_hanger", "spring_hanger"].includes(type) || s.family === "spring" || s.family === "snubber";
}
/** The DOFs a friction normal may be derived from (DEL-04-04, Friction normal source): a
 *  translational DOF a support rigidly restrains, or a one-way or lift-off support's own
 *  translational DOF; never a gap, friction, spring, spring hanger, variable spring hanger,
 *  constant-effort support or snubber. */
export function normalSourceDofs(candidate: { restraints: string[] }): string[] {
  const translational = (d: string) => ["UX", "UY", "UZ"].includes(d.toUpperCase());
  const nonlinear = record(record(candidate).nonlinear);
  if (record(candidate).nonlinear === undefined || record(candidate).nonlinear === null)
    return actsThroughStiffnessOrLoad(candidate) ? [] : candidate.restraints.filter(translational);
  const behavior = String(nonlinear.behavior ?? "");
  const own = typeof nonlinear.dof === "string" ? nonlinear.dof : "";
  return ["one_way", "one-way", "oneway", "lift_off", "lift-off", "liftoff"].includes(behavior) && translational(own) ? [own] : [];
}
const CONFIG = ["family", "restraints", "stiffness", "hanger", "nonlinear", "provenance"];
function projection(support: unknown): DraftRecord {
  const s = record(support);
  return Object.fromEntries(CONFIG.filter(k => s[k] !== undefined).map(k => [k, clone(s[k])]));
}
/** The editable draft of a stored support. The format reads `nonlinear: null` as
 * a linear support, as the applier and solver do, so the draft treats it as
 * absent (W-13 S2, known gap from the S1a review); the stored projection stays
 * the staleness `before`. */
function draftProjection(support: unknown): DraftRecord {
  const draft = projection(support);
  if (draft.nonlinear === null) delete draft.nonlinear;
  return draft;
}
export function SupportConfigurationForm(props: RichFormProps) {
  if (!["support", "node", "project"].includes(props.selection.type))
    return null;
  const support = props.selection.type === "support" ? props.model.supports.find(s => s.id === props.selection.id) : undefined;
  if (props.selection.type === "support" && !support)
    return null;
  return <SupportEditor
    key={`${props.selection.type}:${props.selection.id}`}
    {...props}
    support={support}
  />;
}
function StiffnessFields({ label, value, onChange }: {
  label: string;
  value: unknown;
  onChange: (value: unknown) => void;
}) {
  const s = record(value);
  return <fieldset>
    <legend>{label}</legend>
    <TextField
      label={`${label} DOF`}
      value={s.dof}
      compactSelect
      choices={DOFS}
      onChange={dof => onChange(setMember(s, "dof", dof))}
    />
    <QuantityField
      dimension={String(s.dof).toUpperCase().startsWith("R") ? "rotational stiffness (moment per angle)" : String(s.dof).toUpperCase().startsWith("U") ? "linear stiffness (force per length)" : "stiffness — select a DOF"}
      label={`${label} quantity`}
      value={s.value}
      onChange={q => onChange(setMember(s, "value", q))}
    />
    <button type="button" onClick={() => onChange(undefined)}>Remove {label.toLowerCase()}</button>
  </fieldset>;
}
/** R-6/R-7 S-K1: the optional Direction (x, y, z) of a support being created. Never prefilled;
 * the operation engine judges admission when the creation is queued (DEL-07-02 Work
 * `support-direction.md`). */
function DirectionFields({ value, onChange }: { value: DirectionText; onChange: (value: DirectionText) => void }) {
  const noteId = useId();
  return <fieldset aria-describedby={noteId} data-testid="support-direction-fields">
    <legend>Direction (x, y, z)</legend>
    <p id={noteId}>Optional. A pure direction in global axes, with no unit, written exactly as entered and never normalized. Leave all three blank for none. A direction is taken on a record that acts on exactly one translational DOF, has no nonlinear behavior, and is an explicit Line stop or Spring or carries a hanger; that DOF then only marks the support as translational. On a hanger it is the way the hanger pushes the pipe. A direction off the global axes is refused where the document has a pressure contract and, when the model is solved, where the model has a nonlinear support and in a case that needs force scaling. The engine checks it when the creation is queued and shows a refusal from that check here by name.</p>
    {DIRECTION_AXES.map(axis => <label key={axis}>{axis}<input
      aria-label={`Direction ${axis}`}
      inputMode="decimal"
      value={value[axis]}
      onChange={e => onChange({ ...value, [axis]: e.target.value })}
    /></label>)}
  </fieldset>;
}
/** A titled run of related fields inside a section. It only groups and titles controls that
 * follow one another anyway: their order, names, values and shared field layout are their own. */
function FieldGroup({ title, children }: { title: string; children: ReactNode }) {
  return <fieldset className="support-subgroup">
    <legend className="support-subgroup-title">{title}</legend>
    {children}
  </fieldset>;
}
function SupportEditor(props: RichFormProps & {
  support?: RichFormProps["model"]["supports"][number];
}) {
  const { support } = props;
  const [create, setCreate] = useState(!support);
  const initial = () => support && !create ? draftProjection(support) : { restraints: [] };
  const [draft, setDraft] = useState<DraftRecord>(initial);
  const [id, setId] = useState("");
  const [label, setLabel] = useState("");
  const [node, setNode] = useState(props.selection.type === "node" ? props.selection.id : "");
  const [directionText, setDirectionText] = useState<DirectionText>(EMPTY_DIRECTION_TEXT);
  const storedDirection = support && !create ? storedDirectionText(support) : null;
  useEffect(() => {
    setDraft(support && !create ? draftProjection(support) : { restraints: [] });
  }, [support, create]);
  const state = useRichQueue(props);
  // A creation that carries a direction is checked by the operation engine before it is
  // queued, so the document rules' and the skew admission's codes show here by name.
  const engine = useEngineCheckedQueue(props, undefined, support?.id);
  const busy = state.busy || engine.busy;
  const set = (key: string, value: unknown) => setDraft(d => setMember(d, key, value));
  const hanger = record(draft.hanger), nonlinear = record(draft.nonlinear);
  const setH = (key: string, value: unknown) => set("hanger", setMember(hanger, key, value));
  const setN = (key: string, value: unknown) => set("nonlinear", setMember(nonlinear, key, value));
  const restraints = Array.isArray(draft.restraints) ? draft.restraints as string[] : [];
  const source = record(nonlinear.normal_reaction_source);
  const eligible = useMemo(() => props.model.supports.filter(s => s.id !== (create ? id : support?.id) && normalSourceDofs(s).length > 0), [create, id, props.model.supports, support?.id]);
  const selectedSource = eligible.find(s => s.id === source.support_ref);
  const nodeOptions = useMemo(() => props.model.nodes.map((candidate) => ({ value: candidate.id, label: candidate.label || candidate.id })), [props.model.nodes]);
  const eligibleSupportOptions = useMemo(() => eligible.map((candidate) => ({ value: candidate.id, label: candidate.label || candidate.id, keywords: [candidate.node] })), [eligible]);
  const collisions = [props.model.nodes, props.model.pipe_segments, props.model.supports, props.model.components, props.model.materials ?? [], props.model.sections ?? [], props.model.load_cases, props.model.combinations ?? []].flat().some(e => e.id === id) || Boolean(props.queuedIntents?.some(i => i.target.ref === id && i.operation_kind === "create"));
  async function submit() {
    engine.reset();
    try {
      const after = record(parseQuantities(draft));
      for (const key of ["stiffness"]) {
        if (after[key] !== undefined) {
          const stiffness = record(after[key]);
          requireText(stiffness.dof, "Stiffness DOF");
          if (stiffness.value === undefined)
            throw new Error("Enter stiffness value and unit, or remove stiffness.");
        }
      }
      if (after.hanger !== undefined && record(after.hanger).stiffness !== undefined) {
        const s = record(record(after.hanger).stiffness);
        requireText(s.dof, "Hanger stiffness DOF");
        if (s.value === undefined)
          throw new Error("Enter hanger stiffness value and unit, or remove hanger stiffness.");
      }
      if (after.nonlinear !== undefined) {
        const n = record(after.nonlinear);
        requireText(n.behavior, "Nonlinear behavior");
        requireText(n.dof, "Nonlinear DOF");
        requireText(n.initial_state, "Initial state");
        if (n.normal_reaction_source !== undefined) {
          const src = record(n.normal_reaction_source);
          requireText(src.support_ref, "Reaction source support");
          requireText(src.dof, "Reaction source DOF");
          if (!selectedSource || !normalSourceDofs(selectedSource).some(d => d.toUpperCase() === String(src.dof).toUpperCase()))
            throw new Error("Select a support that rigidly restrains the degree of freedom (an anchor, guide, line stop or vertical support), or a one-way or lift-off support, as the normal’s source.");
        }
        if (n.normal_reaction !== undefined && n.normal_reaction_source !== undefined)
          throw new Error("Use either an entered normal reaction or a derived source, not both.");
      }
      if (create) {
        requireText(id, "Support ID");
        requireText(label, "Support label");
        requireText(node, "Support node");
        requireText(after.provenance, "Support provenance");
        if (collisions)
          throw new Error("Support ID already exists or is queued. Enter a unique ID.");
        const direction = parseDirectionEntry(directionText);
        const payload = { id, label, node, ...after, ...(direction ? { direction } : {}) };
        if (direction) {
          state.setError("");
          await engine.submit(() => makeRichIntent({ object_type: "Support", ref: id }, "create_support", "supports", "not_present", payload, "Support creation"));
        }
        else
          await state.queue(
            { object_type: "Support", ref: id },
            "create_support",
            "supports",
            undefined,
            payload,
            "Support creation",
            true
          );
      }
      else if (support)
        await state.queue(
          { object_type: "Support", ref: support.id },
          "update_support",
          "configuration",
          projection(support),
          after,
          "Support configuration"
        );
    }
    catch (e) {
      state.setError(e instanceof Error ? e.message : String(e));
    }
  }
  return <section id="rich-support-form" tabIndex={-1} aria-label="Support configuration">
    <h3>Support configuration</h3>
    <p>Choose the support family and enter its physical inputs. Family names do not supply restraints or engineering values. Missing inputs remain missing; validation determines readiness.</p>
    <fieldset disabled={busy}>
      <legend>{create ? "Create support" : "Edit support"}</legend>{support && <label>
        <input
          type="checkbox"
          checked={create}
          onChange={e => { setCreate(e.target.checked); setDirectionText(EMPTY_DIRECTION_TEXT); engine.reset(); }}
        />Create a new support</label>}
      {create ? <>
        <TextField
          label="Support ID"
          value={id}
          onChange={setId}
        />
        {id && collisions && <p role="alert">Support ID already exists or is queued.</p>}
        <TextField
          label="Support label"
          value={label}
          onChange={setLabel}
        />
        <VirtualTargetPicker label="Support node" value={node} options={nodeOptions} onChange={setNode} testId="support-node-picker" />
      </> : <p className="support-identity">{support?.label} — {support?.id}, node {support?.node}</p>}
      {storedDirection !== null && <p data-testid="support-direction-stored">Direction (x, y, z), stored: <output aria-label="Stored direction">{storedDirection}</output> — {STORED_DIRECTION_NOTE}. Configuration edits keep it; the operation engine refuses one that would make it inadmissible.</p>}
      <FamilyField value={draft.family} onChange={value => set("family", value)} />
      <fieldset className="support-dofs">
        <legend>Restrained degrees of freedom</legend>{DOFS.map(dof => <label key={dof}>
          <input
            type="checkbox"
            aria-label={`Restrain ${dof}`}
            checked={restraints.some(r => r.toUpperCase() === dof)}
            onChange={e => set("restraints", e.target.checked ? [...restraints, dof] : restraints.filter(r => r.toUpperCase() !== dof))}
          />
          {dof}</label>)}</fieldset>
      <TextField
        label="Support provenance"
        value={draft.provenance}
        onChange={v => set("provenance", v)}
      />
      {draft.stiffness !== undefined ? <StiffnessFields
        label="Support stiffness"
        value={draft.stiffness}
        onChange={v => set("stiffness", v)}
      /> : <button type="button" onClick={() => set("stiffness", {})}>Add support stiffness</button>}
      <label>
        <input
          type="checkbox"
          checked={draft.hanger !== undefined}
          onChange={e => set("hanger", e.target.checked ? {} : undefined)}
        />Include hanger data</label>
      {draft.hanger !== undefined && <fieldset className="support-section">
        <legend>Hanger</legend>
        <TextField
          label="Hanger type"
          value={hanger.hanger_type}
          compactSelect
          choices={["variable_spring_hanger", "spring_hanger", "constant_effort_support"]}
          onChange={v => setH("hanger_type", v)}
        />
        <p>Variable hangers require explicit stiffness, installed/cold/hot loads, travel or movement limit, and source. Constant-effort supports require constant load, travel or movement limit, and source.</p>{hanger.stiffness !== undefined ? <StiffnessFields
          label="Hanger stiffness"
          value={hanger.stiffness}
          onChange={v => setH("stiffness", v)}
        /> : <button type="button" onClick={() => setH("stiffness", {})}>Add hanger stiffness</button>}
        <FieldGroup title="Loads">
          {["installed_load", "cold_load", "hot_load", "constant_load"].map(key => <QuantityField
            dimension="force"
            key={key}
            label={`Hanger ${key.replaceAll("_", " ")}`}
            value={hanger[key]}
            onChange={v => setH(key, v)}
          />)}
        </FieldGroup>
        <FieldGroup title="Travel">
          {["travel_range", "movement_limit"].map(key => <QuantityField
            dimension="length"
            key={key}
            label={`Hanger ${key.replaceAll("_", " ")}`}
            value={hanger[key]}
            onChange={v => setH(key, v)}
          />)}
        </FieldGroup>
        <FieldGroup title="Sources and references">
          {["manufacturer_reference", "source_reference", "load_side_review_reference", "mechanics_consumption"].map(key => <TextField
            key={key}
            label={`Hanger ${key.replaceAll("_", " ")}`}
            value={hanger[key]}
            onChange={v => setH(key, v)}
          />)}
        </FieldGroup></fieldset>}
      <label>
        <input
          type="checkbox"
          checked={draft.nonlinear !== undefined}
          onChange={e => set("nonlinear", e.target.checked ? {} : undefined)}
        />Include nonlinear behavior</label>
      {draft.nonlinear !== undefined && <fieldset className="support-section">
        <legend>Nonlinear behavior</legend>
        <FieldGroup title="Behavior and state">
        <TextField
          label="Nonlinear behavior"
          value={nonlinear.behavior}
          compactSelect
          choices={["one_way", "gap", "lift_off", "friction"]}
          onChange={v => setN("behavior", v)}
        />
        <TextField
          label="Nonlinear DOF"
          value={nonlinear.dof}
          compactSelect
          choices={DOFS}
          onChange={v => setN("dof", v)}
        />
        <TextField
          label="Initial state"
          value={nonlinear.initial_state}
          compactSelect
          choices={["active", "inactive", "sticking", "sliding"]}
          onChange={v => setN("initial_state", v)}
        />
        {["active_when", "contact_when", "closes_when"].map(key => <TextField
          key={key}
          label={key.replaceAll("_", " ")}
          value={nonlinear[key]}
          compactSelect
          choices={key === "closes_when" ? ["positive_displacement", "negative_displacement"] : ["positive_reaction", "negative_reaction"]}
          onChange={v => setN(key, v)}
        />)}
        </FieldGroup>
        <FieldGroup title="Gap, friction and normal reaction">
        {["gap", "friction_coefficient", "normal_reaction"].map(key => <QuantityField
          dimension={key === "gap" ? "length" : key === "normal_reaction" ? "force" : "dimensionless coefficient"}
          key={key}
          label={key.replaceAll("_", " ")}
          value={nonlinear[key]}
          onChange={v => setN(key, v)}
        />)}
        </FieldGroup>
        <label>
          <input
            type="checkbox"
            checked={nonlinear.normal_reaction_source !== undefined}
            onChange={e => setN("normal_reaction_source", e.target.checked ? {} : undefined)}
          />Derive normal reaction from a support</label>{nonlinear.normal_reaction_source !== undefined && <>
            <VirtualTargetPicker
              label="Reaction source support"
              value={String(source.support_ref ?? "")}
              options={eligibleSupportOptions}
              onChange={v => setN("normal_reaction_source", setMember(setMember(source, "dof", undefined), "support_ref", v))}
              testId="reaction-source-support-picker"
            />
            <TextField
              label="Reaction source DOF"
              value={source.dof}
              compactSelect
              choices={selectedSource ? normalSourceDofs(selectedSource) : []}
              onChange={v => setN("normal_reaction_source", setMember(source, "dof", v))}
            />
            <p>Choose a degree of freedom that a support rigidly restrains (an anchor, guide, line stop or vertical support), or a one-way or lift-off support’s. Clear any entered normal reaction to use this source.</p>
          </>}
      </fieldset>}
      {create && <DirectionFields value={directionText} onChange={next => { setDirectionText(next); engine.reset(); }} />}
      <button type="button" onClick={() => void submit()}>{create ? "Queue support creation" : "Queue support configuration"}</button>
    </fieldset>
    <QueueFeedback {...state} />
    <EngineFeedback error={engine.error} notice={engine.notice} diagnostics={engine.diagnostics} testId="support-direction-engine" />
  </section>;
}
