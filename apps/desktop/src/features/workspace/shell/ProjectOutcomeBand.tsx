import { useLayoutEffect, useRef } from "react";
import { X } from "lucide-react";
import { useSessionProject } from "../WorkspaceSessionContext";
import { noticeParts } from "../projectStatus";
import { withoutContained, type Said } from "../outcomeWords";

/**
 * DEL-07-11 REQ-011: the band's region directly under the toolbar, across the window and in the
 * page's flow (never over the work). An outcome that requires its full statement and a notice are
 * two different things, and neither replaces the other (Agent 0):
 * - the statement: an outcome that was not done, or written without its reply being confirmed,
 *   said in full as an alert led by the status's words;
 * - beneath it, one notice region (a stored run withheld at an open, a saved file whose
 *   durability is uncertain, a copy not taken up, the reference inspection's retention, a late
 *   backup outcome, a superseded export), without them. A notice that tells of a write is not
 *   replaced by a later one: the later one is shown beneath it in the same region, which scrolls
 *   when its parts exceed its height (reachable by keyboard and pointer; its Close stays in view),
 *   and its Close closes what is shown (repairs 5 and 6).
 * Each closes by its own Close. The next project command's start clears the statement and leaves a
 * notice that is still true; never on a timer. What arrives while a prompt holds the window is held
 * and shown when the prompt closes; the prompt's Cancel does not remove it. Details shows a
 * publication's details where it has some. Nothing here takes focus; a Close returns focus to
 * where it was before it.
 */
export function ProjectOutcomeBand({ promptOpen }: { promptOpen: boolean }) {
  const { projectStatus, projectNotice, closeProjectStatement, closeProjectNotice } = useSessionProject();
  // Where focus last was outside the band's region while any of it is shown, for a Close to return it there.
  const returnFocus = useRef<HTMLElement | null>(null);
  const statementRef = useRef<HTMLElement | null>(null);
  const noticeRef = useRef<HTMLElement | null>(null);
  const statement = promptOpen ? null : projectStatus.statement;
  const notice = promptOpen ? null : projectNotice;
  const shown = statement !== null || notice !== null;
  // Learned in the commit, before paint: nothing can focus or press Close before the target is known (a passive effect
  // left about one frame in which Close returned focus to the body). Forgotten whenever the region closes, by any means,
  // so a later band never returns focus to an element remembered for an earlier one.
  useLayoutEffect(() => {
    if (!shown) return;
    const outside = (target: EventTarget | null) => target instanceof HTMLElement && target !== document.body
      && !statementRef.current?.contains(target) && !noticeRef.current?.contains(target);
    if (outside(document.activeElement)) returnFocus.current = document.activeElement as HTMLElement;
    const remember = (event: FocusEvent) => { if (outside(event.target)) returnFocus.current = event.target as HTMLElement; };
    document.addEventListener("focusin", remember);
    return () => {
      document.removeEventListener("focusin", remember);
      returnFocus.current = null;
    };
  }, [shown]);
  // The region's measured foot (its bottom edge in the window), published on the shell as `--layout-outcome-band-bottom`
  // and removed when nothing is shown: every overlay placed below the toolbar starts below it (styles.css), whatever
  // stands above the toolbar (the browser preview's in-window menu). Measured in the commit and again whenever either
  // slot's size changes (a wrap at the narrow window, Details opened).
  const hasStatement = statement !== null;
  const hasNotice = notice !== null;
  useLayoutEffect(() => {
    const sections = [statementRef.current, noticeRef.current].filter((section): section is HTMLElement => section !== null);
    const shell = sections[0]?.parentElement ?? null;
    if (!shell) return;
    const publish = () => shell.style.setProperty("--layout-outcome-band-bottom", `${Math.max(...sections.map((section) => section.getBoundingClientRect().bottom))}px`);
    publish();
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(publish);
    for (const section of sections) observer?.observe(section);
    return () => {
      observer?.disconnect();
      shell.style.removeProperty("--layout-outcome-band-bottom");
    };
  }, [hasStatement, hasNotice]);
  const returnFocusAfter = (close: () => void) => {
    const target = returnFocus.current;
    close();
    if (target?.isConnected) target.focus();
  };
  if (!shown) return null;
  return (
    <>
      {statement ? (
        <section
          className="shell-outcome-band"
          aria-label="Outcome of the last project command"
          data-testid="project-outcome-band"
          data-alert="true"
          ref={statementRef}
        >
          {/* Announced without taking focus. The first line (Agent 0's form): the lead, a colon, the outcome and what to do
              in a person's words, and the refusal's code at its end; the service's own words behind Details. */}
          <p className="shell-outcome-band-text" role="alert">
            {statement.lead ? <><strong className="shell-outcome-band-lead" data-testid="project-outcome-band-lead">{statement.lead}</strong>{statement.said.line ? ": " : "."}</> : null}
            {statement.said.line ? <span data-testid="project-outcome-band-message">{statement.said.line}</span> : null}
            <OutcomeCode code={statement.said.code} testId="project-outcome-band-code" />
          </p>
          {statement.said.details.length > 0 ? (
            <details className="shell-outcome-band-details" data-testid="project-outcome-band-details">
              <summary>Details</summary>
              {withoutContained(statement.said.details).map((paragraph, index) => <p key={index}>{paragraph}</p>)}
            </details>
          ) : null}
          <button type="button" className="shell-outcome-band-close" data-testid="project-outcome-band-close" aria-label="Close message"
            onClick={() => returnFocusAfter(() => closeProjectStatement(statement.seq))}>
            <X size={14} aria-hidden="true" />
            <span>Close</span>
          </button>
        </section>
      ) : null}
      {notice ? (() => {
        const parts = noticeParts(notice);
        // The notice's join (commit 13): every part's Details, a paragraph contained word for word in another not repeated.
        const all = parts.flatMap((part) => part.said.details.map((paragraph, index) => ({ key: `${part.seq}-${index}`, paragraph })));
        const kept = new Set(withoutContained(all.map((item) => item.paragraph)));
        const details = all.filter((item) => kept.has(item.paragraph) && all.find((other) => other.paragraph === item.paragraph) === item);
        return (
        <section
          className="shell-outcome-band"
          aria-label="Notice about the project"
          data-testid="project-notice-band"
          ref={noticeRef}
          // Repair 6: the region has a bound and scrolls within it (styles.css); a keyboard reaches it to scroll.
          tabIndex={0}
        >
          <p className="shell-outcome-band-text" role="status">
            <span data-testid="project-notice-band-message">
              {parts.length === 1 ? <NoticeLine said={parts[0].said} /> : parts.map((part) => (
                <span key={part.seq} className="shell-outcome-band-part" data-testid="project-notice-band-part"><NoticeLine said={part.said} /></span>
              ))}
            </span>
          </p>
          {details.length > 0 ? (
            <details className="shell-outcome-band-details" data-testid="project-notice-band-details">
              <summary>Details</summary>
              {details.map((item) => <p key={item.key}>{item.paragraph}</p>)}
            </details>
          ) : null}
          {/* Closes what is shown: every part up to the last one rendered (a part joined after this render stays). */}
          <button type="button" className="shell-outcome-band-close" data-testid="project-notice-band-close" aria-label="Close notice"
            onClick={() => returnFocusAfter(() => closeProjectNotice(parts[parts.length - 1].seq))}>
            <X size={14} aria-hidden="true" />
            <span>Close</span>
          </button>
        </section>
        );
      })() : null}
    </>
  );
}

/** A refusal's code at the end of its first line: plain, selectable text in the quieter style (Agent 0). */
function OutcomeCode({ code, testId }: { code: string | null; testId: string }) {
  return code ? <> <span className="shell-outcome-band-code" data-testid={testId}>{code}</span></> : null;
}

/** One notice's first line and its code (rule 6: no lead). */
function NoticeLine({ said }: { said: Said }) {
  return <>{said.line}<OutcomeCode code={said.code} testId="project-notice-band-code" /></>;
}
