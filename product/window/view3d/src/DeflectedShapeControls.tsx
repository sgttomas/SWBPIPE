import { useLayoutEffect, useState } from "react";
import { stepFactor125, type DeformationOverlay } from "./deformationOverlay.js";

export const DEFLECTION_PHASE_STEPS = 24;
export function formatFactor(value: number): string {
  return String(Number(value.toPrecision(6)));
}

export function deflectionLabel(deformation:DeformationOverlay,caseLabel:string):string {
  if (deformation.state === "unavailable") return deformation.reason;
  return caseLabel + " · ×" + formatFactor(deformation.factor * deformation.phase);
}

/** Scale the drawing uniformly. Editing the factor never changes the result. */
export function DeflectedShapeControls({ deformation, onFactorChange, ghost, onGhostChange, onPhaseChange }: {
  deformation: DeformationOverlay;
  onFactorChange: (factor?:number) => void;
  ghost: boolean;
  onGhostChange: (ghost:boolean) => void;
  onPhaseChange: (phase:number) => void;
}) {
  const {factor,phase} = deformation;
  const [draft,setDraft] = useState(formatFactor(factor));
  const [error,setError] = useState<string>();
  const disabled=deformation.state==="unavailable";
  useLayoutEffect(()=>{setDraft(formatFactor(factor));setError(undefined);},[factor]);

  function commitDraft() {
    const value = Number(draft.trim());
    if (!Number.isFinite(value) || value <= 0) {
      setError("Enter a positive number.");
      return;
    }
    setError(undefined);
    onFactorChange(value);
  }

  return <div className="view-factors" role="group" aria-label="Deflected shape">
    <div className="factor-line">
      <button type="button" aria-label="Smaller magnification factor" disabled={disabled}
        onClick={()=>onFactorChange(stepFactor125(factor,"smaller"))}>−</button>
      <label>× <input value={draft} aria-label="Magnification factor" aria-invalid={Boolean(error)}
        onChange={event=>setDraft(event.currentTarget.value)} onBlur={commitDraft}
        onKeyDown={event=>{
          if (event.key==="Enter") commitDraft();
          if (event.key==="Escape") {event.preventDefault();setDraft(formatFactor(factor));setError(undefined);}
        }}/></label>
      <button type="button" aria-label="Larger magnification factor" disabled={disabled}
        onClick={()=>onFactorChange(stepFactor125(factor,"larger"))}>+</button>
      <button type="button" onClick={()=>onFactorChange()}>Auto scale</button>
    </div>
    {error && <span role="alert">{error}</span>}
    {deformation.state === "available" ? <>
      <label>Deflection {Math.round(phase*100)}%
        <input aria-label="Deflection fraction" type="range" min={0} max={DEFLECTION_PHASE_STEPS}
          value={Math.round(phase*DEFLECTION_PHASE_STEPS)}
          onChange={event=>onPhaseChange(Number(event.currentTarget.value)/DEFLECTION_PHASE_STEPS)}/>
      </label>
      <label><input type="checkbox" checked={ghost} onChange={event=>onGhostChange(event.target.checked)}/>
        Dim original geometry</label>
    </> : <span>{deformation.reason}</span>}
  </div>;
}
