import { useRef } from "react";
import type { FocusEvent } from "react";
import { X } from "lucide-react";
import { projectBand } from "../projectOutcome";
import { useSessionProject } from "../WorkspaceSessionContext";

/**
 * DEL-07-11 REQ-011: the band directly under the toolbar, across the window and in the page's
 * flow (never over the work). An outcome that was not done, or that was written without its
 * reply being confirmed, is said here in full as an alert led by the status's words; a notice
 * (a stored run withheld at an open, a saved file whose durability is uncertain, the reference
 * inspection's retention) without them. Details shows the publication's details where it has
 * some. One band: a later one replaces it. It stays until the person closes it or the next
 * project command starts; never on a timer. One that arrives while a prompt holds the window is
 * shown when the prompt closes. It never takes focus; Close returns focus to where it was.
 */
export function ProjectOutcomeBand({ promptOpen }: { promptOpen: boolean }) {
  const { projectStatus, projectBandClosed, closeProjectBand } = useSessionProject();
  // Where focus was before the keyboard came into the band, for Close to return it there.
  const returnFocus = useRef<HTMLElement | null>(null);
  const band = projectBand(projectStatus);
  const shown = band !== null && band.seq > projectBandClosed && !promptOpen;
  const rememberFocus = (event: FocusEvent<HTMLElement>) => {
    const from = event.relatedTarget;
    if (from instanceof HTMLElement && !event.currentTarget.contains(from)) returnFocus.current = from;
  };
  const close = () => {
    const target = returnFocus.current;
    returnFocus.current = null;
    closeProjectBand();
    if (target?.isConnected) target.focus();
  };
  if (!shown) return null;
  return (
    <section
      className="shell-outcome-band"
      aria-label="Outcome of the last project command"
      data-testid="project-outcome-band"
      data-alert={band.alert || undefined}
      onFocus={rememberFocus}
    >
      {/* Announced without taking focus: an alert for not done and not confirmed, a status for a notice. */}
      <p className="shell-outcome-band-text" role={band.alert ? "alert" : "status"}>
        {band.lead ? <strong className="shell-outcome-band-lead" data-testid="project-outcome-band-lead">{band.lead}</strong> : null}
        <span data-testid="project-outcome-band-message">{band.message}</span>
      </p>
      {band.details ? (
        <details className="shell-outcome-band-details" data-testid="project-outcome-band-details">
          <summary>Details</summary>
          <p>{band.details}</p>
        </details>
      ) : null}
      <button type="button" className="shell-outcome-band-close" data-testid="project-outcome-band-close" aria-label="Close message" onClick={close}>
        <X size={14} aria-hidden="true" />
        <span>Close</span>
      </button>
    </section>
  );
}
